//! Legacy x86 PCI IRQ routing-table parsing and router selection.
//!
//! The table layouts and router probe rules mirror
//! `arch/x86/pci/irq.c` and `arch/x86/include/asm/pci_x86.h` at the
//! pinned revision.  The payload supplies BIOS bytes and live PCI
//! objects; this module keeps the byte-level parser independently
//! testable and does not perform I/O itself.

use crate::probe::PciObjects;

pub const PIRQ_HEADER_LEN: usize = 32;
pub const PIRQ_SLOT_LEN: usize = 16;
const PIRQ_VERSION: u16 = 0x0100;

fn le16(data: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([data[off], data[off + 1]])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PirqSlot {
    pub bus: u8,
    pub devfn: u8,
    pub links: [u8; 4],
    pub bitmaps: [u16; 4],
    pub slot: u8,
}

/// A validated, borrowed `$PIR` table.  The borrow keeps the BIOS
/// storage owner explicit; no pointer is retained after the caller's
/// BIOS mapping lifetime.
#[derive(Clone, Copy)]
pub struct PirqTable<'a> {
    data: &'a [u8],
}

impl<'a> PirqTable<'a> {
    pub fn parse(data: &'a [u8]) -> Option<Self> {
        if data.len() < PIRQ_HEADER_LEN || data[..4] != *b"$PIR" {
            return None;
        }
        if le16(data, 4) != PIRQ_VERSION {
            return None;
        }
        let size = le16(data, 6) as usize;
        if size < PIRQ_HEADER_LEN || !size.is_multiple_of(PIRQ_SLOT_LEN) || size > data.len() {
            return None;
        }
        let sum = data[..size]
            .iter()
            .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
        if sum != 0 {
            return None;
        }
        Some(Self {
            data: &data[..size],
        })
    }

    pub fn rtr_bus(&self) -> u8 {
        self.data[8]
    }

    pub fn rtr_devfn(&self) -> u8 {
        self.data[9]
    }

    pub fn exclusive_irqs(&self) -> u16 {
        le16(self.data, 10)
    }

    pub fn rtr_vendor(&self) -> u16 {
        le16(self.data, 12)
    }

    pub fn rtr_device(&self) -> u16 {
        le16(self.data, 14)
    }

    pub fn slot_count(&self) -> usize {
        (self.data.len() - PIRQ_HEADER_LEN) / PIRQ_SLOT_LEN
    }

    pub fn slot(&self, index: usize) -> Option<PirqSlot> {
        if index >= self.slot_count() {
            return None;
        }
        let off = PIRQ_HEADER_LEN + index * PIRQ_SLOT_LEN;
        let d = &self.data[off..off + PIRQ_SLOT_LEN];
        let mut links = [0u8; 4];
        let mut bitmaps = [0u16; 4];
        for pin in 0..4 {
            links[pin] = d[2 + pin * 3];
            bitmaps[pin] = le16(d, 3 + pin * 3);
        }
        Some(PirqSlot {
            bus: d[0],
            devfn: d[1],
            links,
            bitmaps,
            slot: d[14],
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PirqRouter {
    /// Index in `PciObjects::dev_order`, not a raw config-space slot.
    pub slot: usize,
    pub name: &'static [u8],
    pub vendor: u16,
    pub device: u16,
}

/// Intel router names from `intel_router_probe`.  Other vendor handlers
/// remain explicit unsupported paths; returning `None` here must not be
/// interpreted as a successfully routed device.
fn intel_router_name(device: u16) -> Option<&'static [u8]> {
    match device {
        0x0482 => Some(b"PCEB/ESC"),
        0x0486 => Some(b"PSC/IB"),
        0x122e | 0x1234 | 0x7000 | 0x7110 | 0x7198 | 0x2410 | 0x2420 | 0x2440 | 0x244c | 0x2480
        | 0x248c | 0x24c0 | 0x24d0 | 0x2450 | 0x5031 | 0x2670 | 0x25a1 | 0x3a14 | 0x3a16
        | 0x3a18 | 0x3a1a | 0x2640 | 0x2641 | 0x27b8 | 0x27b9 | 0x27b0 | 0x27bd | 0x2810
        | 0x2811 | 0x2812 | 0x2814 | 0x2815 | 0x2910 | 0x2917 | 0x2912 | 0x2913 | 0x2914
        | 0x2919 | 0x1d40 | 0x1d41 | 0x27bc => Some(b"PIIX/ICH"),
        0x3b00..=0x3b1f | 0x1c41..=0x1c5f | 0x1e40..=0x1e5f | 0x2310..=0x231f => Some(b"PIIX/ICH"),
        _ => None,
    }
}

fn router_for_slot(o: &PciObjects, slot: usize) -> Option<PirqRouter> {
    let d = o.devs[o.dev_order[slot]];
    if !d.used || d.vendor != 0x8086 {
        return None;
    }
    Some(PirqRouter {
        slot,
        name: intel_router_name(d.device)?,
        vendor: d.vendor,
        device: d.device,
    })
}

/// `pirq_try_router` + `pirq_find_router`, restricted to the Intel
/// handlers represented here.  A table-supplied router identity takes
/// precedence; otherwise devices are tried in live bus order.
pub fn select_router(o: &PciObjects, table: &PirqTable<'_>) -> Option<PirqRouter> {
    if o.domain != 0 {
        return None;
    }
    // intel_router_probe refuses the entire platform on 440GX, even
    // when firmware supplies an otherwise supported PIIX identity.
    if o.dev_order[..o.ndev].iter().any(|&slot| {
        let d = &o.devs[slot];
        d.used && d.vendor == 0x8086 && matches!(d.device, 0x71a0 | 0x71a2)
    }) {
        return None;
    }
    let vendor = table.rtr_vendor();
    if vendor != 0 {
        let wanted_bus = table.rtr_bus();
        let wanted_devfn = table.rtr_devfn();
        if let Some(slot) = (0..o.ndev).find(|k| {
            let d = o.devs[o.dev_order[*k]];
            d.used && o.busnr == wanted_bus && d.devfn == wanted_devfn
        }) {
            // The first probe uses the table's vendor/device, while
            // the printed identity remains the selected live device.
            if vendor == 0x8086 {
                if let Some(name) = intel_router_name(table.rtr_device()) {
                    let d = o.devs[o.dev_order[slot]];
                    return Some(PirqRouter {
                        slot,
                        name,
                        vendor: d.vendor,
                        device: d.device,
                    });
                }
            }
            // pirq_try_router falls back to the same device. Only the
            // zero-vendor branch of pirq_find_router tries other slots.
            return router_for_slot(o, slot);
        }
        return None;
    }
    (0..o.ndev).find_map(|slot| router_for_slot(o, slot))
}
