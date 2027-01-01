// SPDX-License-Identifier: GPL-2.0-only
//! `arch/x86/kernel/probe_roms.c`: ROM signature/checksum scanning and the
//! corresponding `request_resource(&iomem_resource, ...)` transitions.
//!
//! The caller supplies byte reads. `None` models `get_kernel_nofault` failure;
//! the production caller uses the identity-mapped low ROM addresses.

#![no_std]

use resource::{ResourceTree, Rid, IORESOURCE_BUSY, IORESOURCE_MEM, IORESOURCE_READONLY, NIL};

const ROM_SIGNATURE: u16 = 0xaa55;
const ROM_STEP: u64 = 2048;
const ADAPTER_COUNT: usize = 6;
const ROM_FLAGS: u64 = IORESOURCE_BUSY | IORESOURCE_READONLY | IORESOURCE_MEM;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeRomsError {
    /// The inline model could not materialize a compile-time ROM resource.
    Capacity,
}

/// RIDs of the compile-time ROM resources materialized by the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RomResourceIds {
    pub system: Rid,
    pub extension: Rid,
    pub adapters: [Rid; ADAPTER_COUNT],
    pub video: Rid,
    /// Actual `request_resource` success bits in `as_array()` order.
    pub requested: [bool; 9],
}

impl RomResourceIds {
    /// Return all nine RIDs in declaration/allocation order.
    pub fn as_array(&self) -> [Rid; 9] {
        [
            self.system,
            self.extension,
            self.adapters[0],
            self.adapters[1],
            self.adapters[2],
            self.adapters[3],
            self.adapters[4],
            self.adapters[5],
            self.video,
        ]
    }
}

fn read16<F>(read: &mut F, address: u64) -> Option<u16>
where
    F: FnMut(usize) -> Option<u8>,
{
    let low = read(address as usize)?;
    let high = read(address.wrapping_add(1) as usize)?;
    Some(u16::from(low) | (u16::from(high) << 8))
}

fn romsignature<F>(read: &mut F, address: u64) -> bool
where
    F: FnMut(usize) -> Option<u8>,
{
    read16(read, address) == Some(ROM_SIGNATURE)
}

fn romchecksum<F>(read: &mut F, address: u64, length: u64) -> bool
where
    F: FnMut(usize) -> Option<u8>,
{
    let mut sum = 0u8;
    for offset in 0..length {
        let Some(byte) = read(address.wrapping_add(offset) as usize) else {
            return false;
        };
        sum = sum.wrapping_add(byte);
    }
    sum == 0
}

fn alloc(
    tree: &mut ResourceTree,
    start: u64,
    end: u64,
    name: &'static [u8],
) -> Result<Rid, ProbeRomsError> {
    let rid = tree.new_resource(start, end, name, ROM_FLAGS, 0);
    if rid == NIL {
        Err(ProbeRomsError::Capacity)
    } else {
        Ok(rid)
    }
}

/// Run `probe_roms` over caller-provided ROM bytes.
///
/// Resource creation follows the C static declarations. Insertion uses
/// `request_resource`, not `insert_resource`: conflicts are ignored just as in
/// the pinned caller, and no resource is re-homed by this producer.
pub fn probe_roms<F>(
    tree: &mut ResourceTree,
    root: Rid,
    mut read: F,
) -> Result<RomResourceIds, ProbeRomsError>
where
    F: FnMut(usize) -> Option<u8>,
{
    // Allocate every static ROM object before publishing any of them. If a
    // later allocation fails, the earlier objects are still private and can
    // be returned to the inline slot pool without disturbing tree links.
    let mut allocated = [NIL; 2 + ADAPTER_COUNT + 1];
    let allocation = (|| -> Result<(), ProbeRomsError> {
        allocated[0] = alloc(tree, 0xf0000, 0xfffff, b"System ROM")?;
        allocated[1] = alloc(tree, 0xe0000, 0xeffff, b"Extension ROM")?;
        for index in 0..ADAPTER_COUNT {
            allocated[index + 2] = alloc(
                tree,
                if index == 0 { 0xc8000 } else { 0 },
                0,
                b"Adapter ROM",
            )?;
        }
        allocated[2 + ADAPTER_COUNT] = alloc(tree, 0xc0000, 0xc7fff, b"Video ROM")?;
        Ok(())
    })();
    if let Err(error) = allocation {
        for rid in allocated {
            if rid != NIL {
                tree.free_resource(rid);
            }
        }
        return Err(error);
    }
    let system = allocated[0];
    let extension = allocated[1];
    let mut adapters = [NIL; ADAPTER_COUNT];
    adapters.copy_from_slice(&allocated[2..2 + ADAPTER_COUNT]);
    let video = allocated[2 + ADAPTER_COUNT];
    let mut requested = [false; 9];

    let mut video_start = 0xc0000u64;
    let mut video_end = 0xc7fffu64;
    let upper = 0xc8000u64;
    let mut start = video_start;
    while start < upper {
        if romsignature(&mut read, start) {
            video_start = start;
            tree.set_range(video, video_start, video_end);
            if let Some(length_byte) = read(start.wrapping_add(2) as usize) {
                let length = u64::from(length_byte) * 512;
                if length != 0 && romchecksum(&mut read, start, length) {
                    video_end = start.wrapping_add(length).wrapping_sub(1);
                    tree.set_range(video, video_start, video_end);
                }
                let rc = tree.request_resource(root, video);
                requested[8] = rc == 0;
                break;
            }
        }
        start = start.wrapping_add(ROM_STEP);
    }

    start = video_end.wrapping_add(1).wrapping_add(ROM_STEP - 1) & !(ROM_STEP - 1);
    if start < upper {
        start = upper;
    }

    let rc = tree.request_resource(root, system);
    requested[0] = rc == 0;
    let mut upper = 0xf0000u64;

    if romsignature(&mut read, 0xe0000) {
        let length = tree.resource_size(extension);
        if romchecksum(&mut read, 0xe0000, length) {
            let rc = tree.request_resource(root, extension);
            requested[1] = rc == 0;
            upper = 0xe0000;
        }
    }

    let mut index = 0usize;
    while index < ADAPTER_COUNT && start < upper {
        let mut advance = true;
        if romsignature(&mut read, start) {
            if let Some(length_byte) = read(start.wrapping_add(2) as usize) {
                let length = u64::from(length_byte) * 512;
                if length != 0
                    && start.wrapping_add(length) <= upper
                    && romchecksum(&mut read, start, length)
                {
                    let end = start.wrapping_add(length).wrapping_sub(1);
                    tree.set_range(adapters[index], start, end);
                    let rc = tree.request_resource(root, adapters[index]);
                    requested[index + 2] = rc == 0;
                    start = (end & !(ROM_STEP - 1)).wrapping_add(ROM_STEP);
                    index += 1;
                    advance = false;
                }
            }
        }
        if advance {
            start = start.wrapping_add(ROM_STEP);
        }
    }
    Ok(RomResourceIds {
        system,
        extension,
        adapters,
        video,
        requested,
    })
}
