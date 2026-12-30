// SPDX-License-Identifier: GPL-2.0-only
//! Host regressions for the pinned MPS byte layouts and bounded entry walk.

use mpparse::*;
use std::vec::Vec;

fn fix_mpf_checksum(bytes: &mut [u8]) {
    bytes[10] = 0;
    let sum = checksum(&bytes[..MPF_LEN]);
    bytes[10] = 0u8.wrapping_sub(sum);
}

fn fix_mpc_checksum(bytes: &mut [u8], length: usize) {
    bytes[7] = 0;
    let sum = checksum(&bytes[..length]);
    bytes[7] = 0u8.wrapping_sub(sum);
}

#[test]
fn floating_pointer_accepts_both_specs_and_checks_in_c_order() {
    let original = include_bytes!("fixtures/q35-mpf.bin");
    let parsed = MpfIntel::parse(original).unwrap();
    assert_eq!(parsed.physptr, 0x000f_66d0);
    assert_eq!(parsed.length, 1);
    assert_eq!(parsed.specification, 4);
    assert_eq!(parsed.feature1, 0);

    let mut spec1 = original.to_vec();
    spec1[9] = 1;
    fix_mpf_checksum(&mut spec1);
    assert_eq!(MpfIntel::parse(&spec1).unwrap().specification, 1);

    let mut bad = original.to_vec();
    bad[0] = b'X';
    assert_eq!(MpfIntel::parse(&bad), Err(MpfError::BadSignature));
    bad = original.to_vec();
    bad[8] = 2;
    assert_eq!(MpfIntel::parse(&bad), Err(MpfError::BadLength));
    bad = original.to_vec();
    bad[10] ^= 1;
    assert_eq!(MpfIntel::parse(&bad), Err(MpfError::BadChecksum));
    bad = original.to_vec();
    bad[9] = 2;
    fix_mpf_checksum(&mut bad);
    assert_eq!(MpfIntel::parse(&bad), Err(MpfError::BadSpecification));
    assert_eq!(MpfIntel::parse(&original[..15]), Err(MpfError::Truncated));
}

#[test]
fn q35_header_and_all_entries_match_the_c_oracle() {
    let table = MpcTable::parse(include_bytes!("fixtures/q35-mpc.bin")).unwrap();
    assert_eq!(table.len(), 208);
    assert_eq!(table.specification(), 4);
    assert_eq!(table.oem(), b"BOCHSCPU");
    assert_eq!(table.product_id(), b"0.1         ");
    assert_eq!(table.lapic(), 0xfee0_0000);

    let entries = table.entries().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(entries.len(), 19);
    assert_eq!(
        entries[0],
        MpcEntry::Processor(ProcessorEntry {
            apic_id: 0,
            apic_version: 20,
            flags: 3,
            cpu_feature: 0x0006_0fb1,
            feature_flag: 0x178b_fbfd,
        })
    );
    assert_eq!(
        entries[1],
        MpcEntry::Bus(BusEntry {
            bus_id: 0,
            bus_type: *b"PCI   ",
        })
    );
    assert_eq!(
        entries[2],
        MpcEntry::Bus(BusEntry {
            bus_id: 1,
            bus_type: *b"ISA   ",
        })
    );
    assert_eq!(
        entries[3],
        MpcEntry::IoApic(IoApicEntry {
            apic_id: 0,
            apic_version: 17,
            flags: 1,
            address: 0xfec0_0000,
        })
    );

    let irqs: Vec<_> = entries
        .iter()
        .filter_map(|entry| match entry {
            MpcEntry::IntSrc(value) => Some(*value),
            _ => None,
        })
        .collect();
    assert_eq!(
        irqs,
        vec![
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 1,
                src_bus: 0,
                src_bus_irq: 8,
                dst_apic: 0,
                dst_irq: 11
            },
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 1,
                src_bus: 0,
                src_bus_irq: 124,
                dst_apic: 0,
                dst_irq: 10
            },
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 0,
                dst_apic: 0,
                dst_irq: 2
            },
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 1,
                dst_apic: 0,
                dst_irq: 1
            },
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 3,
                dst_apic: 0,
                dst_irq: 3
            },
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 4,
                dst_apic: 0,
                dst_irq: 4
            },
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 6,
                dst_apic: 0,
                dst_irq: 6
            },
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 7,
                dst_apic: 0,
                dst_irq: 7
            },
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 8,
                dst_apic: 0,
                dst_irq: 8
            },
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 12,
                dst_apic: 0,
                dst_irq: 12
            },
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 13,
                dst_apic: 0,
                dst_irq: 13
            },
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 14,
                dst_apic: 0,
                dst_irq: 14
            },
            IntSrcEntry {
                irq_type: 0,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 15,
                dst_apic: 0,
                dst_irq: 15
            },
        ]
    );
    let lints: Vec<_> = entries
        .iter()
        .filter_map(|entry| match entry {
            MpcEntry::LintSrc(value) => Some(*value),
            _ => None,
        })
        .collect();
    assert_eq!(
        lints,
        vec![
            LintSrcEntry {
                irq_type: 3,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 0,
                dst_apic: 0,
                dst_lint: 0
            },
            LintSrcEntry {
                irq_type: 1,
                irq_flags: 0,
                src_bus: 1,
                src_bus_irq: 0,
                dst_apic: 255,
                dst_lint: 1
            },
        ]
    );
}

#[test]
fn mpc_header_validation_preserves_errors() {
    let original = include_bytes!("fixtures/q35-mpc.bin");
    assert!(matches!(
        MpcTable::parse(&original[..20]),
        Err(MpcError::Truncated)
    ));

    let mut bad = original.to_vec();
    bad[0] = b'X';
    assert!(matches!(MpcTable::parse(&bad), Err(MpcError::BadSignature)));

    bad = original.to_vec();
    bad[4..6].copy_from_slice(&43u16.to_le_bytes());
    assert!(matches!(MpcTable::parse(&bad), Err(MpcError::BadLength)));

    bad = original.to_vec();
    bad[8] ^= 1;
    assert!(matches!(MpcTable::parse(&bad), Err(MpcError::BadChecksum)));

    bad = original.to_vec();
    bad[6] = 2;
    let length = bad.len();
    fix_mpc_checksum(&mut bad, length);
    assert!(matches!(
        MpcTable::parse(&bad),
        Err(MpcError::BadSpecification)
    ));

    bad = original.to_vec();
    bad[36..40].fill(0);
    let length = bad.len();
    fix_mpc_checksum(&mut bad, length);
    assert!(matches!(MpcTable::parse(&bad), Err(MpcError::NullLapic)));
}

#[test]
fn mapped_short_header_preserves_declared_extent() {
    let mut short = include_bytes!("fixtures/q35-mpc.bin").to_vec();
    short[4..6].copy_from_slice(&40u16.to_le_bytes());
    fix_mpc_checksum(&mut short, 40);

    let table = MpcTable::parse_mapped(&short).unwrap();
    assert_eq!(table.len(), 40);
    assert_eq!(table.oem(), b"BOCHSCPU");
    assert_eq!(table.product_id(), b"0.1         ");
    assert_eq!(table.lapic(), 0xfee0_0000);
    assert!(table.entries().next().is_none());
    assert!(matches!(MpcTable::parse(&short), Err(MpcError::BadLength)));
}

#[test]
fn mapped_short_header_requires_initialized_header_bytes() {
    let mut short = include_bytes!("fixtures/q35-mpc.bin")[..40].to_vec();
    short[4..6].copy_from_slice(&40u16.to_le_bytes());
    fix_mpc_checksum(&mut short, 40);
    assert!(matches!(
        MpcTable::parse_mapped(&short),
        Err(MpcError::Truncated)
    ));
}

#[test]
fn c_mapped_reads_complete_final_entries_from_mapped_bytes() {
    let original = include_bytes!("fixtures/q35-mpc.bin");
    let first = MpcTable::parse(original)
        .unwrap()
        .entries()
        .next()
        .unwrap()
        .unwrap();

    let mut short = original.to_vec();
    short[4..6].copy_from_slice(&45u16.to_le_bytes());
    fix_mpc_checksum(&mut short, 45);
    let strict = MpcTable::parse(&short[..45]).unwrap();
    assert!(strict.has_truncated_entry());
    let mapped = MpcTable::parse_c_mapped(&short).unwrap();
    let entries = mapped.entries().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(entries, vec![first]);
    assert!(!mapped.has_truncated_entry());

    let mut longer = original.to_vec();
    longer[4..6].copy_from_slice(&65u16.to_le_bytes());
    fix_mpc_checksum(&mut longer, 65);
    let strict = MpcTable::parse(&longer[..65]).unwrap();
    assert!(strict.has_truncated_entry());
    let mapped = MpcTable::parse_c_mapped(&longer).unwrap();
    let entries = mapped.entries().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(entries.len(), 2);
    assert!(matches!(entries[1], MpcEntry::Bus(_)));
}

#[test]
fn c_mapped_preserves_truncation_and_unknown_entry_errors() {
    let original = include_bytes!("fixtures/q35-mpc.bin");
    let mut short = original[..45].to_vec();
    short[4..6].copy_from_slice(&45u16.to_le_bytes());
    fix_mpc_checksum(&mut short, 45);
    let table = MpcTable::parse_c_mapped(&short).unwrap();
    assert!(matches!(
        table.entries().next(),
        Some(Err(MpcError::TruncatedEntry {
            offset: 44,
            needed: 20,
            remaining: 1
        }))
    ));

    let mut unknown = original.to_vec();
    unknown[44] = 0xff;
    unknown[4..6].copy_from_slice(&45u16.to_le_bytes());
    fix_mpc_checksum(&mut unknown, 45);
    let table = MpcTable::parse_c_mapped(&unknown).unwrap();
    assert!(!table.has_truncated_entry());
    assert!(matches!(
        table.entries().next(),
        Some(Err(MpcError::UnknownEntry {
            offset: 44,
            entry_type: 0xff
        }))
    ));
}

#[test]
fn entry_walk_is_bounded_and_reports_unknown_entries() {
    let original = include_bytes!("fixtures/q35-mpc.bin");
    let mut unknown = original.to_vec();
    unknown[MPC_HEADER_LEN] = 0xff;
    let length = unknown.len();
    fix_mpc_checksum(&mut unknown, length);
    let table = MpcTable::parse(&unknown).unwrap();
    let mut entries = table.entries();
    assert_eq!(
        entries.next(),
        Some(Err(MpcError::UnknownEntry {
            offset: MPC_HEADER_LEN,
            entry_type: 0xff,
        }))
    );
    assert!(entries.next().is_none());

    let mut short = original[..45].to_vec();
    short[4..6].copy_from_slice(&45u16.to_le_bytes());
    let length = short.len();
    fix_mpc_checksum(&mut short, length);
    let table = MpcTable::parse(&short).unwrap();
    let mut entries = table.entries();
    assert_eq!(
        entries.next(),
        Some(Err(MpcError::TruncatedEntry {
            offset: MPC_HEADER_LEN,
            needed: 20,
            remaining: 1,
        }))
    );
    assert!(entries.next().is_none());

    let mut empty = original[..MPC_HEADER_LEN].to_vec();
    empty[4..6].copy_from_slice(&(MPC_HEADER_LEN as u16).to_le_bytes());
    let length = empty.len();
    fix_mpc_checksum(&mut empty, length);
    let table = MpcTable::parse(&empty).unwrap();
    assert_eq!(table.len(), MPC_HEADER_LEN);
    assert!(table.entries().next().is_none());
}

struct LateRecorder {
    applied: Vec<MpcEntry>,
    dumps: Vec<(usize, u8)>,
    fail_apply: bool,
}

impl LateRecorder {
    fn new() -> Self {
        Self {
            applied: Vec::new(),
            dumps: Vec::new(),
            fail_apply: false,
        }
    }
}

impl LateMpcOps for LateRecorder {
    type Error = MpcError;

    fn apply(&mut self, entry: MpcEntry) -> Result<(), Self::Error> {
        if self.fail_apply {
            return Err(MpcError::BadLength);
        }
        self.applied.push(entry);
        Ok(())
    }

    fn dump(&mut self, offset: usize, entry_type: u8) -> Result<(), Self::Error> {
        self.dumps.push((offset, entry_type));
        Ok(())
    }
}

#[test]
fn late_walk_applies_entries_in_order_and_stops_after_dump() {
    let table = MpcTable::parse(include_bytes!("fixtures/q35-mpc.bin")).unwrap();
    let expected = table.entries().collect::<Result<Vec<_>, _>>().unwrap();
    let mut recorder = LateRecorder::new();
    assert_eq!(
        walk_late_mpc(&table, &mut recorder).unwrap(),
        LateMpcOutcome::Complete
    );
    assert_eq!(recorder.applied, expected);
    assert!(recorder.dumps.is_empty());

    let mut unknown = include_bytes!("fixtures/q35-mpc.bin").to_vec();
    unknown[MPC_HEADER_LEN + 20] = 0xff;
    let length = unknown.len();
    fix_mpc_checksum(&mut unknown, length);
    let table = MpcTable::parse(&unknown).unwrap();
    let mut recorder = LateRecorder::new();
    assert_eq!(
        walk_late_mpc(&table, &mut recorder).unwrap(),
        LateMpcOutcome::Dumped
    );
    assert_eq!(recorder.applied.len(), 1);
    assert_eq!(recorder.dumps, vec![(MPC_HEADER_LEN + 20, 0xff)]);
}

#[test]
fn late_walk_propagates_truncation_and_callback_failure() {
    let mut short = include_bytes!("fixtures/q35-mpc.bin")[..45].to_vec();
    short[4..6].copy_from_slice(&45u16.to_le_bytes());
    let length = short.len();
    fix_mpc_checksum(&mut short, length);
    let table = MpcTable::parse(&short).unwrap();
    let mut recorder = LateRecorder::new();
    assert!(matches!(
        walk_late_mpc(&table, &mut recorder),
        Err(LateMpcError::Parse(MpcError::TruncatedEntry { .. }))
    ));
    assert!(recorder.dumps.is_empty());

    let table = MpcTable::parse(include_bytes!("fixtures/q35-mpc.bin")).unwrap();
    let mut recorder = LateRecorder::new();
    recorder.fail_apply = true;
    assert_eq!(
        walk_late_mpc(&table, &mut recorder),
        Err(LateMpcError::Ops(MpcError::BadLength))
    );
    assert!(recorder.applied.is_empty());
    assert!(recorder.dumps.is_empty());
}
