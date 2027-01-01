// SPDX-License-Identifier: GPL-2.0-only

use acpi_parse::devices::{DeviceSet, PhysicalNodeError, MAX_PHYSICAL_NODES};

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
fn physical_node_capacity_is_explicit() {
    let mut set = DeviceSet::new();
    for index in 0..MAX_PHYSICAL_NODES {
        let name = [index as u8];
        assert!(set.physical_nodes.bind(&name, index as u32).is_ok());
    }
    assert_eq!(
        set.physical_nodes.bind(b"overflow", u32::MAX),
        Err(PhysicalNodeError::Capacity)
    );
    assert_eq!(set.physical_nodes.unbind(&[0], 0), Ok(0));
    assert!(set.physical_nodes.bind(b"replacement", 1000).is_ok());
}
