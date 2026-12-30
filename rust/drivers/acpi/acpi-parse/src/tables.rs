//! Table root discovery + root-table walk (tbxfroot.c / tbutils.c mirror).
//!
//! The payload runs with physical identity mapping, so this module is
//! written against pure slices + a caller-supplied address reader,
//! keeping it host-testable against the captured fixtures.

use super::{checksum_ok, le32, le64, AcpiErr, AcpiResult};

/// Signatures accepted by `acpi_table_upgrade`'s initrd scanner
/// (`drivers/acpi/tables.c:table_sigs`).  RSDP and FACS are deliberately
/// absent; the other root-table signatures are accepted for override.
pub const INITRD_TABLE_SIGS: &[[u8; 4]] = &[
    *b"BERT", *b"BGRT", *b"CPEP", *b"ECDT", *b"EINJ", *b"ERST", *b"HEST", *b"APIC", *b"MSCT",
    *b"SBST", *b"SLIT", *b"SRAT", *b"ASF!", *b"BOOT", *b"DBGP", *b"DMAR", *b"HPET", *b"IBFT",
    *b"IVRS", *b"MCFG", *b"MCHI", *b"SLIC", *b"SPCR", *b"SPMI", *b"TCPA", *b"UEFI", *b"WAET",
    *b"WDAT", *b"WDDT", *b"WDRT", *b"DSDT", *b"FACP", *b"PSDT", *b"RSDT", *b"XSDT", *b"SSDT",
    *b"IORT", *b"NFIT", *b"HMAT", *b"PPTT", *b"NHLT", *b"AEST", *b"CEDT", *b"AGDI", *b"NBFT",
    *b"SWFT", *b"MPAM",
];

/// Whether a four-byte table signature is in the pinned upgrade list.
pub fn is_initrd_table_signature(signature: &[u8]) -> bool {
    signature.len() == 4
        && INITRD_TABLE_SIGS
            .iter()
            .any(|sig| sig.as_slice() == signature)
}

const ACPI_HEADER_SIZE: usize = 36;

/// Walk the copied initrd table blob in archive order.  RSDT/XSDT are
/// root tables and are deliberately excluded from `acpi_table_initrd_scan`;
/// every other table is reported with its original blob index.  A short
/// trailing fragment is ignored like the C loop's `offset + header <= size`
/// condition, while a declared length outside the blob is an error.
pub fn walk_initrd_tables<F>(blob: &[u8], mut visit: F) -> AcpiResult<()>
where
    F: FnMut(usize, &[u8]),
{
    let mut offset = 0usize;
    let mut index = 0usize;
    while blob.len() - offset >= ACPI_HEADER_SIZE {
        let header = &blob[offset..offset + ACPI_HEADER_SIZE];
        let length = le32(header, 4)? as usize;
        if length < ACPI_HEADER_SIZE || length > blob.len() - offset {
            return Err(AcpiErr::TableTruncated);
        }
        let table = &blob[offset..offset + length];
        if table[..4] != *b"RSDT" && table[..4] != *b"XSDT" {
            visit(index, table);
        }
        offset += length;
        index += 1;
    }
    Ok(())
}

/// Result of the pinned initrd override decision for one copied table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InitrdOverrideDecision {
    IdentityMismatch,
    AlreadyInstalled,
    RevisionNotNewer,
    Select,
}

/// Apply `acpi_table_initrd_override`'s identity and revision rules to one
/// table header.  The identity comparison happens before `test_and_set_bit`;
/// once the identities match, the installed bit is set even when the revision
/// is equal or older and the override is rejected.  The later initrd scan must
/// therefore not install that rejected table.
pub fn initrd_override_decision(
    existing: &[u8],
    replacement: &[u8],
    installed: &mut bool,
) -> AcpiResult<InitrdOverrideDecision> {
    if existing.len() < ACPI_HEADER_SIZE || replacement.len() < ACPI_HEADER_SIZE {
        return Err(AcpiErr::TableTruncated);
    }
    if replacement[..4] != existing[..4]
        || replacement[10..16] != existing[10..16]
        || replacement[16..24] != existing[16..24]
    {
        return Ok(InitrdOverrideDecision::IdentityMismatch);
    }

    let was_installed = *installed;
    *installed = true;
    if was_installed {
        return Ok(InitrdOverrideDecision::AlreadyInstalled);
    }

    let existing_revision = le32(existing, 24)?;
    let replacement_revision = le32(replacement, 24)?;
    if existing_revision >= replacement_revision {
        Ok(InitrdOverrideDecision::RevisionNotNewer)
    } else {
        Ok(InitrdOverrideDecision::Select)
    }
}

/// Parse the signed, base-0 integer accepted by Linux `kstrtoint`.
///
/// The command-line handler returns `-EINVAL` for either malformed input or
/// overflow, so both cases use `AmlBadParameter` here.  Radix detection is
/// performed after an optional sign, one trailing newline is accepted, and
/// the final value must fit in the signed 32-bit `int` used by the caller.
pub fn parse_kstrtoint(input: &[u8]) -> AcpiResult<i32> {
    let (negative, mut s) = match input.first() {
        Some(b'-') => (true, &input[1..]),
        Some(b'+') => (false, &input[1..]),
        _ => (false, input),
    };
    if s.is_empty() {
        return Err(AcpiErr::AmlBadParameter);
    }

    let (radix, prefix) = if s[0] == b'0' {
        if s.len() > 2 && (s[1] == b'x' || s[1] == b'X') && s[2].is_ascii_hexdigit() {
            (16u32, 2usize)
        } else {
            (8u32, 0usize)
        }
    } else {
        (10u32, 0usize)
    };
    s = &s[prefix..];

    let mut value = 0u64;
    let mut digits = 0usize;
    let mut index = 0usize;
    while index < s.len() {
        let digit = match s[index] {
            b'0'..=b'9' => u32::from(s[index] - b'0'),
            b'a'..=b'f' => u32::from(s[index] - b'a') + 10,
            b'A'..=b'F' => u32::from(s[index] - b'A') + 10,
            _ => break,
        };
        if digit >= radix {
            break;
        }
        value = value
            .checked_mul(u64::from(radix))
            .and_then(|v| v.checked_add(u64::from(digit)))
            .ok_or(AcpiErr::AmlBadParameter)?;
        digits += 1;
        index += 1;
    }
    if digits == 0 {
        return Err(AcpiErr::AmlBadParameter);
    }
    if index < s.len() && s[index] == b'\n' {
        index += 1;
    }
    if index != s.len() {
        return Err(AcpiErr::AmlBadParameter);
    }

    let limit = if negative {
        2_147_483_648u64
    } else {
        2_147_483_647u64
    };
    if value > limit {
        return Err(AcpiErr::AmlBadParameter);
    }
    if negative {
        if value == 2_147_483_648 {
            Ok(i32::MIN)
        } else {
            Ok(-(value as i32))
        }
    } else {
        Ok(value as i32)
    }
}

/// Select the Nth matching table using ACPICA's `++j < instance` rule.
/// Instance zero and one both select the first match; instance two selects
/// the second, and so on.  The returned index is the input iterator index.
pub fn table_instance_index<I>(tables: I, signature: &[u8; 4], instance: u32) -> Option<usize>
where
    I: IntoIterator,
    I::Item: AsRef<[u8]>,
{
    let wanted = instance.max(1) as usize;
    let mut seen = 0usize;
    for (index, candidate) in tables.into_iter().enumerate() {
        if candidate.as_ref() == signature {
            seen += 1;
            if seen == wanted {
                return Some(index);
            }
        }
    }
    None
}

/// RSDP signature "RSD PTR " (aclocal.h ACP_SIG_STRING_LENGTH=8).
const RSDP_SIG: &[u8; 8] = b"RSD PTR ";

/// tbxfroot.c::acpi_tb_scan_memory_for_rsdp — 16-byte stride search
/// over the given windows (`ACPI_RSDP_SCAN_STEP`); every 16-byte
/// candidate runs `acpi_tb_validate_rsdp` (signature AND checksums)
/// and failures keep searching. `windows` is a list of
/// (bytes, base_address) pairs (EBDA then 0xE0000 window, in order).
pub fn scan_rsdp<'a>(windows: &[(&'a [u8], usize)]) -> AcpiResult<(&'a [u8], usize)> {
    for (mem, base) in windows {
        let mut off = 0usize;
        // for (mem_rover = start; mem_rover < end; rover += 16) —
        // candidates whose validation view would exceed the mapping
        // cannot validate (bounded here; real windows always contain
        // the 36-byte RSDP well inside).
        while off + 20 <= mem.len() {
            if validate_rsdp(&mem[off..]).is_ok() {
                return Ok((&mem[off..], *base + off));
            }
            off += 16;
        }
    }
    // "A valid RSDP was not found" (AE_NOT_FOUND).
    Err(AcpiErr::NoRsdp)
}

/// tbxfroot.c::acpi_tb_validate_rsdp: "RSD PTR " signature, byte
/// 0-19 checksum always; revision > 0 additionally validates the
/// full-length extended checksum. Returns the revision.
pub fn validate_rsdp(rsdp: &[u8]) -> AcpiResult<u8> {
    if rsdp.len() < 20 || &rsdp[..8] != RSDP_SIG {
        return Err(AcpiErr::NoRsdp);
    }
    let rev = rsdp[15];
    if !checksum_ok(&rsdp[..20]) {
        return Err(AcpiErr::RsdpChecksum);
    }
    if rev > 0 {
        // acpi_table_rsdp (actbl.h, ACPI_OEM_ID_SIZE=6): length u32
        // at 20, xsdt u64 at 24, extended_checksum at 28.
        let len = le32(rsdp, 20).map_err(|_| AcpiErr::TableTruncated)? as usize;
        if len > rsdp.len() {
            return Err(AcpiErr::TableTruncated);
        }
        if !checksum_ok(&rsdp[..len]) {
            return Err(AcpiErr::RsdpChecksum);
        }
    }
    Ok(rev)
}

/// Parsed RSDP pointers (acpi_table_rsdp).
#[derive(Clone, Copy, Debug)]
pub struct Rsdp {
    pub revision: u8,
    pub rsdt_address: u32,
    pub xsdt_address: u64,
}

/// Extract the RSDT/XSDT addresses after validation.
pub fn rsdp_get(rsdp: &[u8]) -> AcpiResult<Rsdp> {
    let revision = validate_rsdp(rsdp)?;
    let rsdt_address = le32(rsdp, 16).map_err(|_| AcpiErr::TableTruncated)?;
    let mut xsdt_address = 0u64;
    if revision > 0 {
        // Extended checksum above covered len; read the 64-bit XSDT.
        xsdt_address = le64(rsdp, 24).map_err(|_| AcpiErr::TableTruncated)?;
    }
    Ok(Rsdp {
        revision,
        rsdt_address,
        xsdt_address,
    })
}

/// One root-table entry: signature + physical address + declared length
/// (acpi_get_entry_* / acpi_gbl_root_table_list.entries[]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableRef {
    pub sig: [u8; 4],
    pub address: u64,
    pub length: u32,
}

/// tbutils.c::acpi_tb_parse_root_table: walk the RSDT/XSDT entries
/// (stride 4/8 per acpi_get_entry_width), for each entry read the
/// 16-byte acpi_table_header prefix, record sig+length, then run the
/// caller's sink (the baseline verifies checksum + installs).
/// `read_at` fetches a physical window (None = unmapped/absent → the
/// baseline skips the entry with AE_AML_NO_MEMORY-equivalent handling:
/// acpi_tb_parse_root_table: `if (!ACPI_SUCCESS(status)) continue`
/// family for bad entries — here Err is propagated only for
/// malformed roots, skipped entries return from the walk as absent).
pub fn walk_root<'a, F>(root: &'a [u8], is_xsdt: bool, mut read_at: F) -> AcpiResult<VecRef>
where
    F: FnMut(u64) -> Option<&'a [u8]>,
{
    // VecRef kept as a concrete Vec via VecRef::finish(); see below.
    let step = if is_xsdt { 8 } else { 4 };
    let mut out = VecRef::new();
    let mut e = 36usize; // sizeof(acpi_table_header)
    while e + step <= root.len() {
        let addr = if is_xsdt {
            le64(root, e)?
        } else {
            le32(root, e)? as u64
        };
        e += step;
        if addr == 0 {
            continue; // acpi_tb_parse_root_table skips null entries
        }
        let Some(hdr) = read_at(addr) else { continue };
        if hdr.len() < 36 {
            return Err(AcpiErr::TableTruncated);
        }
        let length = le32(hdr, 4)?;
        let mut sig = [0u8; 4];
        sig.copy_from_slice(&hdr[..4]);
        out.push(TableRef {
            sig,
            address: addr,
            length,
        })?;
    }
    Ok(out)
}

/// Small indirection so this module stays alloc-free while the payload
/// and tests collect entries (fixed capacity — root tables are far
/// below this; overflow is a fail-loud AcpiErr).
pub struct VecRef {
    pub entries: [TableRef; 64],
    pub count: usize,
}

impl VecRef {
    fn new() -> Self {
        VecRef {
            // safe: fixed array, only `count` elements ever read
            entries: [TableRef {
                sig: [0; 4],
                address: 0,
                length: 0,
            }; 64],
            count: 0,
        }
    }
    fn push(&mut self, r: TableRef) -> AcpiResult<()> {
        if self.count >= self.entries.len() {
            return Err(AcpiErr::RootEntryRange);
        }
        self.entries[self.count] = r;
        self.count += 1;
        Ok(())
    }
    pub fn find(&self, sig: &[u8; 4]) -> Option<TableRef> {
        self.entries[..self.count]
            .iter()
            .find(|t| &t.sig == sig)
            .copied()
    }
}
