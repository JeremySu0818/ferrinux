// SPDX-License-Identifier: GPL-2.0-only
//! Initrd table-blob walk boundaries and root-table exclusions.

use acpi_parse::{
    tables::{initrd_override_decision, walk_initrd_tables, InitrdOverrideDecision},
    AcpiErr,
};

fn table(signature: &[u8; 4]) -> Vec<u8> {
    let mut table = vec![0u8; 36];
    table[..4].copy_from_slice(signature);
    table[4..8].copy_from_slice(&36u32.to_le_bytes());
    table[8] = 1;
    table[10..16].copy_from_slice(b"BOCHS ");
    table[16..24].copy_from_slice(b"BXPC    ");
    table[24..28].copy_from_slice(&1u32.to_le_bytes());
    let sum = table.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    table[9] = 0u8.wrapping_sub(sum);
    table
}

#[test]
fn walk_skips_roots_and_preserves_blob_indices() {
    let mut blob = Vec::new();
    blob.extend(table(b"RSDT"));
    blob.extend(table(b"XSDT"));
    blob.extend(table(b"SSDT"));
    blob.extend(table(b"FACP"));
    let mut seen = Vec::new();
    walk_initrd_tables(&blob, |index, table| {
        seen.push((index, <[u8; 4]>::try_from(&table[..4]).unwrap()));
    })
    .unwrap();
    assert_eq!(seen, [(2, *b"SSDT"), (3, *b"FACP")]);
}

#[test]
fn walk_ignores_short_trailing_fragment_but_rejects_bad_lengths() {
    let mut blob = table(b"SSDT");
    blob.extend([1, 2, 3, 4]);
    let mut count = 0;
    walk_initrd_tables(&blob, |_, _| count += 1).unwrap();
    assert_eq!(count, 1);

    let mut truncated = table(b"SSDT");
    truncated[4..8].copy_from_slice(&37u32.to_le_bytes());
    assert_eq!(
        walk_initrd_tables(&truncated, |_, _| {}),
        Err(AcpiErr::TableTruncated)
    );

    let mut short = table(b"SSDT");
    short[4..8].copy_from_slice(&35u32.to_le_bytes());
    assert_eq!(
        walk_initrd_tables(&short, |_, _| {}),
        Err(AcpiErr::TableTruncated)
    );
}

#[test]
fn override_consumes_matching_revision_rejection_before_scan() {
    let existing = table(b"FACP");
    for revision in [0u32, 1] {
        let mut candidate = table(b"FACP");
        candidate[24..28].copy_from_slice(&revision.to_le_bytes());
        let mut installed = false;
        assert_eq!(
            initrd_override_decision(&existing, &candidate, &mut installed),
            Ok(InitrdOverrideDecision::RevisionNotNewer)
        );
        assert!(
            installed,
            "revision {} must still consume its bit",
            revision
        );
    }

    let mut newer = table(b"FACP");
    newer[24..28].copy_from_slice(&2u32.to_le_bytes());
    let mut installed = false;
    assert_eq!(
        initrd_override_decision(&existing, &newer, &mut installed),
        Ok(InitrdOverrideDecision::Select)
    );
    assert!(installed);
    assert_eq!(
        initrd_override_decision(&existing, &newer, &mut installed),
        Ok(InitrdOverrideDecision::AlreadyInstalled)
    );

    let mut other = table(b"SSDT");
    let mut installed = false;
    assert_eq!(
        initrd_override_decision(&existing, &other, &mut installed),
        Ok(InitrdOverrideDecision::IdentityMismatch)
    );
    assert!(!installed, "identity mismatch must not consume a bit");
    other[24..28].copy_from_slice(&2u32.to_le_bytes());
    let mut short_installed = false;
    assert_eq!(
        initrd_override_decision(&existing[..35], &other, &mut short_installed),
        Err(AcpiErr::TableTruncated)
    );
    assert!(!short_installed);
}
