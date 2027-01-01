// SPDX-License-Identifier: GPL-2.0-only

use e820::{
    e820_device_region, e820_type_to_iomem_type, e820_type_to_iores_desc, E820Type, E820_TYPE_ACPI,
    E820_TYPE_NVS, E820_TYPE_PMEM, E820_TYPE_PRAM, E820_TYPE_RAM, E820_TYPE_RESERVED,
    E820_TYPE_SOFT_RESERVED, E820_TYPE_UNUSABLE,
};
use resource::{
    IORESOURCE_MEM, IORESOURCE_SYSTEM_RAM, IORES_DESC_ACPI_NV_STORAGE, IORES_DESC_ACPI_TABLES,
    IORES_DESC_NONE, IORES_DESC_PERSISTENT_MEMORY, IORES_DESC_PERSISTENT_MEMORY_LEGACY,
    IORES_DESC_RESERVED, IORES_DESC_SOFT_RESERVED,
};

#[test]
fn e820_resource_type_and_description_mappings_match_the_pin() {
    let cases: [(E820Type, u64, u64); 9] = [
        (E820_TYPE_RAM, IORESOURCE_SYSTEM_RAM, IORES_DESC_NONE),
        (E820_TYPE_ACPI, IORESOURCE_MEM, IORES_DESC_ACPI_TABLES),
        (E820_TYPE_NVS, IORESOURCE_MEM, IORES_DESC_ACPI_NV_STORAGE),
        (E820_TYPE_UNUSABLE, IORESOURCE_MEM, IORES_DESC_NONE),
        (
            E820_TYPE_PRAM,
            IORESOURCE_MEM,
            IORES_DESC_PERSISTENT_MEMORY_LEGACY,
        ),
        (E820_TYPE_PMEM, IORESOURCE_MEM, IORES_DESC_PERSISTENT_MEMORY),
        (E820_TYPE_RESERVED, IORESOURCE_MEM, IORES_DESC_RESERVED),
        (
            E820_TYPE_SOFT_RESERVED,
            IORESOURCE_MEM,
            IORES_DESC_SOFT_RESERVED,
        ),
        (0x1234, IORESOURCE_MEM, IORES_DESC_NONE),
    ];
    for (kind, flags, desc) in cases {
        assert_eq!(e820_type_to_iomem_type(kind), flags);
        assert_eq!(e820_type_to_iores_desc(kind), desc);
    }
}

#[test]
fn e820_device_region_defers_only_special_regions_at_or_above_1mib() {
    for kind in [
        E820_TYPE_RAM,
        E820_TYPE_ACPI,
        E820_TYPE_NVS,
        E820_TYPE_UNUSABLE,
    ] {
        assert!(!e820_device_region(kind, 0));
        assert!(!e820_device_region(kind, 1024 * 1024));
        assert!(!e820_device_region(kind, u64::MAX));
    }
    for kind in [
        E820_TYPE_RESERVED,
        E820_TYPE_SOFT_RESERVED,
        E820_TYPE_PRAM,
        E820_TYPE_PMEM,
    ] {
        assert!(!e820_device_region(kind, 0));
        assert!(!e820_device_region(kind, 1024 * 1024 - 1));
        assert!(e820_device_region(kind, 1024 * 1024));
        assert!(e820_device_region(kind, u64::MAX));
    }
}
