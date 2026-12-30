use pci::irq::*;
use pci::probe::{PciObjects, PCIDEV_ZERO};

fn table() -> Vec<u8> {
    let mut v = vec![0u8; PIRQ_HEADER_LEN + PIRQ_SLOT_LEN];
    v[..4].copy_from_slice(b"$PIR");
    v[4..6].copy_from_slice(&0x0100u16.to_le_bytes());
    let size = v.len() as u16;
    v[6..8].copy_from_slice(&size.to_le_bytes());
    v[8] = 0;
    v[9] = 0x08;
    v[10..12].copy_from_slice(&0x0004u16.to_le_bytes());
    v[12..14].copy_from_slice(&0x8086u16.to_le_bytes());
    v[14..16].copy_from_slice(&0x7000u16.to_le_bytes());
    let off = PIRQ_HEADER_LEN;
    v[off] = 0;
    v[off + 1] = 0x08;
    for pin in 0..4 {
        v[off + 2 + pin * 3] = (pin + 1) as u8;
        let bitmap = (0x0010u16 << pin).to_le_bytes();
        v[off + 3 + pin * 3..off + 5 + pin * 3].copy_from_slice(&bitmap);
    }
    v[off + 14] = 1;
    let sum = v.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    v[PIRQ_HEADER_LEN - 1] = 0u8.wrapping_sub(sum);
    v
}

#[test]
fn pirq_parse_validates_and_decodes_slots() {
    let bytes = table();
    let t = PirqTable::parse(&bytes).expect("valid table");
    assert_eq!(t.rtr_bus(), 0);
    assert_eq!(t.rtr_devfn(), 0x08);
    assert_eq!(t.exclusive_irqs(), 4);
    assert_eq!(t.rtr_vendor(), 0x8086);
    assert_eq!(t.rtr_device(), 0x7000);
    assert_eq!(t.slot_count(), 1);
    let slot = t.slot(0).unwrap();
    assert_eq!((slot.bus, slot.devfn, slot.slot), (0, 0x08, 1));
    assert_eq!(slot.links, [1, 2, 3, 4]);
    assert_eq!(slot.bitmaps, [0x10, 0x20, 0x40, 0x80]);
    assert!(t.slot(1).is_none());

    let mut bad = bytes.clone();
    bad[PIRQ_HEADER_LEN - 1] ^= 1;
    assert!(PirqTable::parse(&bad).is_none());
    let mut bad = bytes.clone();
    bad[5] = 0;
    assert!(PirqTable::parse(&bad).is_none());
    let mut bad = bytes;
    bad[..4].copy_from_slice(b"NOPE");
    assert!(PirqTable::parse(&bad).is_none());
}

#[test]
fn router_selection_uses_live_device_order() {
    let bytes = table();
    let t = PirqTable::parse(&bytes).unwrap();
    let mut o = PciObjects::NEW;
    o.ndev = 1;
    o.dev_order[0] = 0;
    o.devs[0] = pci::probe::PciDevRec {
        used: true,
        devfn: 0x08,
        vendor: 0x8086,
        device: 0x7000,
        ..PCIDEV_ZERO
    };
    let router = select_router(&o, &t).expect("PIIX router");
    assert_eq!(router.slot, 0);
    assert_eq!(router.name, b"PIIX/ICH");
    assert_eq!((router.vendor, router.device), (0x8086, 0x7000));

    let mut fallback_bytes = bytes.clone();
    fallback_bytes[12..14].copy_from_slice(&0u16.to_le_bytes());
    fallback_bytes[PIRQ_HEADER_LEN - 1] = 0;
    let sum = fallback_bytes
        .iter()
        .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    fallback_bytes[PIRQ_HEADER_LEN - 1] = 0u8.wrapping_sub(sum);
    let fallback = PirqTable::parse(&fallback_bytes).unwrap();
    o.devs[0].device = 0xffff;
    assert!(select_router(&o, &fallback).is_none());
}

fn two_routers() -> PciObjects {
    let mut o = PciObjects::NEW;
    o.ndev = 2;
    for i in 0..2 {
        o.dev_order[i] = i;
        o.devs[i] = pci::probe::PciDevRec {
            used: true,
            devfn: 8 * i as u8,
            vendor: 0x8086,
            device: 0x7110,
            ..PCIDEV_ZERO
        };
    }
    o
}

#[test]
fn explicit_router_never_falls_back_to_another_slot() {
    let mut o = two_routers();
    let mut bytes = table();
    bytes[14..16].copy_from_slice(&0xffffu16.to_le_bytes());
    let sum = bytes.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    bytes[31] = bytes[31].wrapping_sub(sum);
    let t = PirqTable::parse(&bytes).unwrap();
    assert_eq!(select_router(&o, &t).unwrap().slot, 1);
    o.devs[1].devfn = 16;
    assert!(select_router(&o, &t).is_none());
}

#[test]
fn intel_440gx_excludes_the_piix_router() {
    let mut o = two_routers();
    let bytes = table();
    let t = PirqTable::parse(&bytes).unwrap();
    for id in [0x71a0, 0x71a2] {
        o.devs[0].device = id;
        assert!(select_router(&o, &t).is_none());
    }
    o.devs[0].vendor = 0x1234;
    assert_eq!(select_router(&o, &t).unwrap().slot, 1);
}
