// SPDX-License-Identifier: GPL-2.0-only

use acpi_parse::aml::{self, Namespace};
use acpi_parse::devices::{
    enumerate_devices, DeviceSet, HidCounters, PhysicalNodeError, MAX_PHYSICAL_NODES,
};
use acpi_parse::exec::RegionOps;
use acpi_parse::AcpiResult;

struct NoopRegs;

impl RegionOps for NoopRegs {
    fn pci_cfg_read(&mut self, _adr: &[u32], _offset: u64, _bits: u8) -> AcpiResult<u64> {
        unreachable!("synthetic AML test has no PCI opregions")
    }

    fn pci_cfg_write(
        &mut self,
        _adr: &[u32],
        _offset: u64,
        _bits: u8,
        _val: u64,
    ) -> AcpiResult<()> {
        unreachable!("synthetic AML test has no PCI opregions")
    }
}

#[test]
fn bind_unbind_reuses_node_ids_and_rejects_conflicts() {
    let mut set = DeviceSet::new();
    let name = b"PNP0A08:00";
    assert_eq!(set.physical_nodes.bind(name, 42), Ok(0));
    assert_eq!(set.physical_nodes.bind(name, 42), Ok(0));
    assert_eq!(set.physical_nodes.count(name), 1);
    assert_eq!(set.physical_nodes.bind(name, 43), Ok(1));
    assert_eq!(
        set.physical_nodes.bind(b"OTHER:00", 42),
        Err(PhysicalNodeError::CompanionConflict)
    );
    assert_eq!(set.physical_nodes.unbind(name, 42), Ok(0));
    assert_eq!(set.physical_nodes.count(name), 1);
    assert_eq!(set.physical_nodes.bind(name, 42), Ok(0));
    assert_eq!(set.physical_nodes.unbind(name, 43), Ok(1));
    assert_eq!(set.physical_nodes.unbind(name, 42), Ok(0));
    assert_eq!(
        set.physical_nodes.unbind(name, 42),
        Err(PhysicalNodeError::NotFound)
    );
}

#[test]
fn physical_node_ids_are_scoped_per_acpi_companion() {
    let mut set = DeviceSet::new();
    // Pinned drivers/acpi/glue.c:266-283 keeps physical_node_list per
    // struct acpi_device, so distinct companions start independently at 0.
    assert_eq!(set.physical_nodes.bind(b"PNP0A08:00", 10), Ok(0));
    assert_eq!(set.physical_nodes.bind(b"PNP0C01:00", 20), Ok(0));
    assert_eq!(set.physical_nodes.bind(b"PNP0A08:00", 11), Ok(1));
    assert_eq!(set.physical_nodes.bind(b"PNP0C01:00", 21), Ok(1));
    assert_eq!(set.physical_nodes.unbind(b"PNP0A08:00", 10), Ok(0));
    // Recycling node_id 0 on PNP0A08:00 must not perturb PNP0C01:00.
    assert_eq!(set.physical_nodes.bind(b"PNP0C01:00", 22), Ok(2));
    assert_eq!(set.physical_nodes.bind(b"PNP0A08:00", 12), Ok(0));
    assert_eq!(set.physical_nodes.count(b"PNP0A08:00"), 2);
    assert_eq!(set.physical_nodes.count(b"PNP0C01:00"), 3);
}

#[test]
fn video_device_enumeration_adds_lnxvideo_hid() {
    // Three devices:
    //   GFX0: video device (_DOD), no _HID -> synthetic LNXVIDEO + LNXVIDEO:00
    //   GFX1: video device (_DOS) with explicit _HID "VGA0000" -> VGA0000:00,
    //         ids = ["VGA0000", "LNXVIDEO"], hid_valid = true
    //   DEV0: non-video control with no _HID -> device:00, ids = [], !backlight
    let aml = [
        // Device(GFX0) { Method(_DOD, 0) {} }
        0x5b, 0x82, 0x0c, b'G', b'F', b'X', b'0', 0x14, 0x06, b'_', b'D', b'O', b'D', 0x00,
        // Device(GFX1) { Name(_HID, "VGA0000") Method(_DOS, 0) {} }
        0x5b, 0x82, 0x1a, b'G', b'F', b'X', b'1', 0x08, b'_', b'H', b'I', b'D', 0x0d, b'V', b'G',
        b'A', b'0', b'0', b'0', b'0', 0x00, 0x14, 0x06, b'_', b'D', b'O', b'S', 0x00,
        // Device(DEV0) {}
        0x5b, 0x82, 0x05, b'D', b'E', b'V', b'0',
    ];
    let mut ns = Namespace::new();
    aml::parse_namespace(&aml, 1, &mut ns).expect("parse synthetic AML");

    let mut regs = NoopRegs;
    let mut counters = HidCounters::new();
    let mut set = DeviceSet::new();
    let n = enumerate_devices(&ns, 1, &mut regs, &mut counters, &mut set).expect("enumerate");
    assert_eq!(n, 3);

    let gfx0 = &set.devs[0];
    assert!(gfx0.backlight);
    assert!(!gfx0.ids.hid_valid);
    assert_eq!(gfx0.ids.n, 1);
    assert_eq!(gfx0.ids.id(0), b"LNXVIDEO");
    assert_eq!(gfx0.ids.hid(), b"LNXVIDEO");
    assert_eq!(gfx0.dev_name_str(), b"LNXVIDEO:00");

    let gfx1 = &set.devs[1];
    assert!(gfx1.backlight);
    assert!(gfx1.ids.hid_valid);
    assert_eq!(gfx1.ids.n, 2);
    assert_eq!(gfx1.ids.id(0), b"VGA0000");
    assert_eq!(gfx1.ids.id(1), b"LNXVIDEO");
    assert_eq!(gfx1.ids.hid(), b"VGA0000");
    assert_eq!(gfx1.dev_name_str(), b"VGA0000:00");

    let dev0 = &set.devs[2];
    assert!(!dev0.backlight);
    assert!(!dev0.ids.hid_valid);
    assert_eq!(dev0.ids.n, 0);
    assert_eq!(dev0.ids.hid(), b"device");
    assert_eq!(dev0.dev_name_str(), b"device:00");
}

#[test]
fn physical_node_capacity_is_explicit() {
    let mut set = DeviceSet::new();
    for index in 0..MAX_PHYSICAL_NODES {
        let name = [index as u8];
        assert_eq!(set.physical_nodes.bind(&name, index as u32), Ok(0));
    }
    assert_eq!(
        set.physical_nodes.bind(b"overflow", u32::MAX),
        Err(PhysicalNodeError::Capacity)
    );
    assert_eq!(set.physical_nodes.unbind(&[0], 0), Ok(0));
    assert_eq!(set.physical_nodes.bind(b"replacement", 1000), Ok(0));
}
