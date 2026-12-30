// SPDX-License-Identifier: GPL-2.0-only
//! Host regressions for the pinned default MPS constructors.

use mpparse::{
    construct_default_ioirq_mptable, construct_default_isa_mptable, BootCpuInfo, DefaultMpcEvent,
    DefaultMpcOps, LateMpcOps, MpcEntry,
};

struct MockOps {
    entries: Vec<MpcEntry>,
    events: Vec<DefaultMpcEvent>,
    elcr_reads: Vec<u8>,
    elcr_bits: u16,
    ioapic_id: u8,
}

impl MockOps {
    fn new(elcr_bits: u16) -> Self {
        Self {
            entries: Vec::new(),
            events: Vec::new(),
            elcr_reads: Vec::new(),
            elcr_bits,
            ioapic_id: 2,
        }
    }
}

impl LateMpcOps for MockOps {
    type Error = ();

    fn apply(&mut self, entry: MpcEntry) -> Result<(), Self::Error> {
        self.entries.push(entry);
        Ok(())
    }

    fn dump(&mut self, _offset: usize, _entry_type: u8) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl DefaultMpcOps for MockOps {
    fn apply_default(&mut self, entry: MpcEntry) -> Result<(), Self::Error> {
        self.entries.push(entry);
        Ok(())
    }

    fn ioapic_id(&self, index: usize) -> u8 {
        assert_eq!(index, 0);
        self.ioapic_id
    }

    fn elcr_trigger(&mut self, irq: u8) -> bool {
        self.elcr_reads.push(irq);
        self.elcr_bits & (1u16 << irq) != 0
    }

    fn log(&mut self, event: DefaultMpcEvent) {
        self.events.push(event);
    }
}

fn cpu() -> BootCpuInfo {
    BootCpuInfo {
        family: 0x0f,
        model: 0x6b,
        stepping: 1,
        feature_flag: 0x1234_5678,
    }
}

fn construct(default_type: u8, elcr_bits: u16) -> MockOps {
    let mut ops = MockOps::new(elcr_bits);
    construct_default_isa_mptable(default_type, cpu(), &mut ops).unwrap();
    ops
}

fn intsrc_entries(ops: &MockOps) -> Vec<mpparse::IntSrcEntry> {
    ops.entries
        .iter()
        .filter_map(|entry| match entry {
            MpcEntry::IntSrc(source) => Some(*source),
            _ => None,
        })
        .collect()
}

#[test]
fn default_type_one_uses_live_cpu_and_ordered_isa_entries() {
    let ops = construct(1, 0);
    let expected_feature = (0x0fu32 << 8) | (0x6bu32 << 4) | 1;

    for (index, entry) in ops.entries[..2].iter().enumerate() {
        assert_eq!(
            entry,
            &MpcEntry::Processor(mpparse::ProcessorEntry {
                apic_id: index as u8,
                apic_version: 1,
                flags: 1,
                cpu_feature: expected_feature,
                feature_flag: 0x1234_5678,
            })
        );
    }
    assert!(ops.entries.contains(&MpcEntry::Bus(mpparse::BusEntry {
        bus_id: 0,
        bus_type: *b"ISA   ",
    })));
    assert!(ops
        .entries
        .contains(&MpcEntry::IoApic(mpparse::IoApicEntry {
            apic_id: 2,
            apic_version: 1,
            flags: 1,
            address: 0xfec0_0000,
        })));

    let sources = intsrc_entries(&ops);
    let expected_irqs = [0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    assert_eq!(sources.len(), 16);
    for (source, irq) in sources[..15].iter().zip(expected_irqs) {
        assert_eq!(source.irq_type, 0);
        assert_eq!(source.irq_flags, 0);
        assert_eq!(source.src_bus, 0);
        assert_eq!(source.src_bus_irq, irq);
        assert_eq!(source.dst_apic, 2);
        assert_eq!(source.dst_irq, if irq == 0 { 2 } else { irq });
    }
    assert_eq!(sources[15].irq_type, 3);
    assert_eq!(sources[15].src_bus_irq, 0);
    assert_eq!(sources[15].dst_irq, 0);
    assert_eq!(sources[15].irq_flags, 0);

    let lint: Vec<_> = ops
        .entries
        .iter()
        .filter_map(|entry| match entry {
            MpcEntry::LintSrc(lint) => Some(*lint),
            _ => None,
        })
        .collect();
    assert_eq!(lint.len(), 2);
    assert_eq!(lint[0].irq_type, 3);
    assert_eq!(lint[0].dst_apic, 0xff);
    assert_eq!(lint[0].dst_lint, 0);
    assert_eq!(lint[1].irq_type, 1);
    assert_eq!(lint[1].dst_lint, 1);
    assert!(ops.events.is_empty());
}

#[test]
fn default_type_two_skips_isa_0_2_and_13_and_uses_eisa() {
    let ops = construct(2, 0);
    assert!(ops.entries.contains(&MpcEntry::Bus(mpparse::BusEntry {
        bus_id: 0,
        bus_type: *b"EISA  ",
    })));
    assert!(!ops.entries.iter().any(|entry| matches!(
        entry,
        MpcEntry::Bus(bus) if bus.bus_type == *b"PCI   "
    )));
    let sources = intsrc_entries(&ops);
    let expected_irqs = [1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 15];
    assert_eq!(sources.len(), 14);
    for (source, irq) in sources[..13].iter().zip(expected_irqs) {
        assert_eq!(source.src_bus_irq, irq);
        assert_eq!(source.dst_irq, irq);
    }
    assert_eq!(sources[13].irq_type, 3);
    assert_eq!(sources[13].src_bus_irq, 0);
    assert_eq!(sources[13].dst_irq, 0);
}

#[test]
fn default_type_five_uses_elcr_and_preserves_final_extint_flags() {
    let level_bits = (1u16 << 3) | (1u16 << 15);
    let ops = construct(5, level_bits);
    assert_eq!(
        ops.events,
        [
            DefaultMpcEvent::IsaPciElcrFallback,
            DefaultMpcEvent::UsingElcr,
        ]
    );
    let expected_irqs = [0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    let mut expected_reads = vec![0, 1, 2, 13];
    expected_reads.extend(expected_irqs);
    assert_eq!(ops.elcr_reads, expected_reads);
    assert!(ops.entries.contains(&MpcEntry::Bus(mpparse::BusEntry {
        bus_id: 1,
        bus_type: *b"PCI   ",
    })));
    assert!(ops
        .entries
        .contains(&MpcEntry::IoApic(mpparse::IoApicEntry {
            apic_id: 2,
            apic_version: 0x10,
            flags: 1,
            address: 0xfec0_0000,
        })));

    let sources = intsrc_entries(&ops);
    for (source, irq) in sources[..15].iter().zip(expected_irqs) {
        assert_eq!(source.src_bus_irq, irq);
        assert_eq!(
            source.irq_flags,
            if matches!(irq, 3 | 15) { 0x0d } else { 0 }
        );
    }
    assert_eq!(sources[15].irq_type, 3);
    assert_eq!(sources[15].irq_flags, 0x0d);
}

#[test]
fn invalid_elcr_sanity_short_circuits_and_disables_fallback() {
    let ops = construct(5, 1);
    assert_eq!(ops.elcr_reads, [0]);
    assert_eq!(
        ops.events,
        [
            DefaultMpcEvent::IsaPciElcrFallback,
            DefaultMpcEvent::ElcrInvalid,
        ]
    );
    assert!(intsrc_entries(&ops)
        .iter()
        .all(|source| source.irq_flags == 0));
}

#[test]
fn unknown_default_type_logs_and_falls_through_to_isa() {
    let ops = construct(7, 0);
    assert_eq!(
        ops.events,
        [DefaultMpcEvent::UnknownStandardConfiguration(7)]
    );
    assert!(ops.entries.contains(&MpcEntry::Bus(mpparse::BusEntry {
        bus_id: 0,
        bus_type: *b"ISA   ",
    })));
    assert!(ops.entries.contains(&MpcEntry::Bus(mpparse::BusEntry {
        bus_id: 1,
        bus_type: *b"PCI   ",
    })));
    assert!(ops.elcr_reads.is_empty());
}

#[test]
fn default_irq_reads_zero_initialized_ioapic_slot() {
    let mut ops = MockOps::new(0);
    ops.ioapic_id = 0;
    construct_default_ioirq_mptable(0, &mut ops).unwrap();
    assert!(intsrc_entries(&ops)
        .iter()
        .all(|source| source.dst_apic == 0));
}
