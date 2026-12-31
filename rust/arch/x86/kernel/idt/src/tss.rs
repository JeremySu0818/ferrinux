// SPDX-License-Identifier: GPL-2.0-only
//! x86-64 TSS and I/O bitmap layout (asm/processor.h).

use core::mem::{offset_of, size_of};

const WORDS: usize = 65536 / u64::BITS as usize;

#[repr(C, packed)]
struct Hardware {
    reserved0: u32,
    rsp: [u64; 3],
    reserved1: u64,
    ist: [u64; 7],
    reserved2: u64,
    reserved3: u16,
    io_map_base: u16,
}

#[repr(C, align(4096))]
pub struct Tss {
    hardware: Hardware,
    prev_sequence: u64,
    prev_max: u32,
    bitmap: [u64; WORDS + 1],
    mapall: [u64; WORDS + 1],
}

/// entry_SYSCALL_64 uses sp2 as scratch before the first push.
pub const SP2: usize = offset_of!(Tss, hardware) + offset_of!(Hardware, rsp) + 2 * size_of::<u64>();
const MAP: u16 = offset_of!(Tss, bitmap) as u16;
const ALL: u16 = offset_of!(Tss, mapall) as u16;
const INVALID: u16 = ALL + size_of::<[u64; WORDS + 1]>() as u16;
pub const LIMIT: u64 = INVALID as u64 - 1;

impl Tss {
    pub const EMPTY: Self = Self {
        hardware: Hardware {
            reserved0: 0,
            rsp: [0; 3],
            reserved1: 0,
            ist: [0; 7],
            reserved2: 0,
            reserved3: 0,
            io_map_base: 0,
        },
        prev_sequence: 0,
        prev_max: 0,
        bitmap: [0; WORDS + 1],
        mapall: [0; WORDS + 1],
    };

    /// tss_setup_io_bitmap initializes both extra words before LTR.
    pub fn install(&mut self, rsp0: u64) {
        self.hardware.rsp[0] = rsp0;
        self.hardware.io_map_base = INVALID;
        self.prev_sequence = 0;
        self.prev_max = 0;
        self.bitmap.fill(u64::MAX);
        self.mapall[WORDS] = u64::MAX;
    }

    /// native_tss_update_io_bitmap for the BSP. Switching to mapall or
    /// invalidating the base leaves the last copied extent in the TSS.
    pub fn update(&mut self, level: u32, active: Option<(&[u64], u32, u64)>) {
        self.hardware.io_map_base = if level == 3 {
            ALL
        } else if let Some((words, max, sequence)) = active {
            if self.prev_sequence != sequence {
                assert_eq!(words.len(), WORDS);
                assert!(max.is_multiple_of(8));
                let count = self.prev_max.max(max) as usize / size_of::<u64>();
                self.bitmap[..count].copy_from_slice(&words[..count]);
                self.prev_max = max;
                self.prev_sequence = sequence;
            }
            MAP
        } else {
            INVALID
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_offsets_include_padding_and_both_extra_words() {
        assert_eq!(SP2, 20);
        assert_eq!(offset_of!(Hardware, io_map_base), 102);
        assert_eq!(offset_of!(Tss, prev_sequence), 104);
        assert_eq!((MAP, ALL, LIMIT), (120, 8320, 16519));
        assert_eq!(core::mem::align_of::<Tss>(), 4096);
        let mut tss = Tss::EMPTY;
        tss.install(0x1234);
        let rsp = tss.hardware.rsp;
        assert_eq!(rsp, [0x1234, 0, 0]);
        assert!(tss.bitmap.iter().all(|&w| w == u64::MAX));
        assert_eq!(tss.mapall[WORDS], u64::MAX);
        assert!(tss.mapall[..WORDS].iter().all(|&w| w == 0));
    }

    #[test]
    fn inactive_bases_preserve_dirty_extent_until_next_copy() {
        let mut tss = Tss::EMPTY;
        tss.install(0);
        let mut words = [u64::MAX; WORDS];
        words[WORDS - 1] = 0;
        tss.update(0, Some((&words, 8192, 1)));
        assert_eq!(tss.bitmap[WORDS - 1], 0);
        words[WORDS - 1] = u64::MAX;
        words[0] = 0;
        tss.update(3, Some((&words, 8, 2)));
        let base = tss.hardware.io_map_base;
        assert_eq!(base, ALL);
        tss.update(0, None);
        let base = tss.hardware.io_map_base;
        assert_eq!(base, INVALID);
        assert_eq!((tss.prev_max, tss.prev_sequence), (8192, 1));
        assert_eq!(tss.bitmap[WORDS - 1], 0);
        tss.update(0, Some((&words, 8, 2)));
        let base = tss.hardware.io_map_base;
        assert_eq!(base, MAP);
        assert_eq!(tss.bitmap[WORDS - 1], u64::MAX);
        assert_eq!((tss.prev_max, tss.prev_sequence), (8, 2));
        // Distinguish skipping a matching sequence and a short prefix copy.
        tss.bitmap[0] = 1;
        tss.bitmap[1] = 2;
        tss.update(0, Some((&words, 8, 2)));
        assert_eq!(tss.bitmap[0], 1);
        tss.update(0, Some((&words, 8, 3)));
        assert_eq!(&tss.bitmap[..2], &[0, 2]);
        assert_eq!(tss.bitmap[WORDS], u64::MAX);
    }
}
