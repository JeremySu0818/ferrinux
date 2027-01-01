// SPDX-License-Identifier: GPL-2.0-only

use e820::{
    firmware_type_name, E820_TYPE_ACPI, E820_TYPE_NVS, E820_TYPE_PMEM, E820_TYPE_PRAM,
    E820_TYPE_RAM, E820_TYPE_RESERVED, E820_TYPE_SOFT_RESERVED, E820_TYPE_UNUSABLE,
};

#[test]
fn firmware_type_names_include_the_c_nul_and_unknown_fallback() {
    let cases = [
        (E820_TYPE_RAM, c"System RAM".to_bytes_with_nul()),
        (E820_TYPE_ACPI, c"ACPI Tables".to_bytes_with_nul()),
        (
            E820_TYPE_NVS,
            c"ACPI Non-volatile Storage".to_bytes_with_nul(),
        ),
        (E820_TYPE_UNUSABLE, c"Unusable memory".to_bytes_with_nul()),
        (
            E820_TYPE_PRAM,
            c"Persistent Memory (legacy)".to_bytes_with_nul(),
        ),
        (E820_TYPE_PMEM, c"Persistent Memory".to_bytes_with_nul()),
        (E820_TYPE_RESERVED, c"Reserved".to_bytes_with_nul()),
        (
            E820_TYPE_SOFT_RESERVED,
            c"Soft Reserved".to_bytes_with_nul(),
        ),
        (0x1234, c"Unknown E820 type".to_bytes_with_nul()),
    ];
    for (kind, expected) in cases {
        assert_eq!(firmware_type_name(kind), expected);
        assert_eq!(firmware_type_name(kind).last(), Some(&0));
    }
}
