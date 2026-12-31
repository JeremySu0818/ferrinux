//! Firmware-loader search over the initramfs cpio —
//! `drivers/base/firmware_loader/main.c:489`
//! (`fw_get_filesystem_firmware`) + `init/initramfs.c`
//! (newc archive parsing), pinned v7.3.9.
//!
//! The boot-era filesystem is the decompressed initramfs:
//! `populate_rootfs` unpacks it, and `kernel_read_file_from_path_initns`
//! reads from the initramfs rootfs. This crate models that
//! filesystem as the parsed newc file table of the gunzipped
//! initrd, and performs the real `fw_path` candidate walk:
//! on a miss it returns `-ENOENT` (the `-2` the
//! `Direct firmware load ... failed` print reports), on a
//! hit it returns the file bytes. Compression legs
//! (`.zst`/`.xz`) are absent: `CONFIG_FW_LOADER_COMPRESS`
//! is not set in the reference build.

#![no_std]

/// `-ENOENT` (errno.h).
pub const ENOENT: i32 = -2;
/// `-ENAMETOOLONG` (errno.h).
pub const ENAMETOOLONG: i32 = -36;
/// `-EINVAL` (errno.h).
pub const EINVAL: i32 = -22;
/// `-ENOMEM` (errno.h).
pub const ENOMEM: i32 = -12;
/// `-ENOSPC` (errno.h).
pub const ENOSPC: i32 = -28;

/// `UTS_RELEASE` for the pinned baseline (the
/// `/lib/firmware/updates/<release>` candidate).
pub const UTS_RELEASE: &[u8] = b"7.3.9";

/// Maximum retained decompressed initramfs size (the
/// fixture archive is 4 KiB; a larger initrd is fail-loud
/// at the populate_rootfs seam rather than silently
/// truncated).
pub const INITRAMFS_MAX: usize = 65536;

/// Maximum file-table entries retained.
pub const FW_TABLE_MAX: usize = 256;

/// One newc regular-file entry: `name` (leading `./`
/// stripped, e.g. `lib/firmware/...`), `offset`/`len`
/// into the decompressed archive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FwFile {
    pub name: [u8; 128],
    pub name_len: usize,
    pub offset: usize,
    pub len: usize,
}

impl FwFile {
    pub const fn empty() -> Self {
        FwFile {
            name: [0; 128],
            name_len: 0,
            offset: 0,
            len: 0,
        }
    }
}

/// The parsed initramfs file table.
#[derive(Clone, Debug)]
pub struct FwTable {
    pub files: [Option<FwFile>; FW_TABLE_MAX],
    pub n_files: usize,
    /// Set when a CRC-mismatched regular file was retained before the error.
    pub checksum_error: bool,
    /// Decompressed archive length, retained for partial-extraction consumers.
    pub archive_len: usize,
}

impl FwTable {
    pub const fn new() -> Self {
        FwTable {
            files: [const { None }; FW_TABLE_MAX],
            n_files: 0,
            checksum_error: false,
            archive_len: 0,
        }
    }

    pub fn find(&self, name: &[u8]) -> Option<&FwFile> {
        self.files[..self.n_files]
            .iter()
            .flatten()
            .find(|f| &f.name[..f.name_len] == name)
    }
}

impl Default for FwTable {
    fn default() -> Self {
        Self::new()
    }
}

fn hex_field_n(data: &[u8], off: usize, width: usize) -> Result<u32, i32> {
    let mut v: u32 = 0;
    for i in 0..width {
        let c = *data.get(off + i).ok_or(EINVAL)?;
        let d = match c {
            b'0'..=b'9' => (c - b'0') as u32,
            b'a'..=b'f' => (c - b'a') as u32 + 10,
            b'A'..=b'F' => (c - b'A') as u32 + 10,
            _ => return Err(EINVAL),
        };
        v = (v << 4) | d;
    }
    Ok(v)
}

fn hex_field(data: &[u8], off: usize) -> Result<u32, i32> {
    hex_field_n(data, off, 8)
}

/// Parse a newc (`070701` or CRC `070702`) cpio archive into the regular
/// file table (`init/initramfs.c` do_start/do_header
/// semantics: 110-byte header, hex fields, name NUL-
/// terminated and 4-byte aligned, data 4-byte aligned).
/// Directories, symlinks, and device nodes are skipped
/// (only regular files are firmware candidates). CRC archives verify each
/// regular file's data checksum before publication. A malformed archive is
/// `-EINVAL`; a table overflow is `-ENOSPC`.
pub fn parse_cpio_newc(data: &[u8], table: &mut FwTable) -> Result<usize, i32> {
    let mut pos = 0usize;
    let mut count = 0usize;
    table.checksum_error = false;
    table.archive_len = data.len();
    loop {
        if pos + 110 > data.len() {
            return Err(EINVAL);
        }
        let crc_present = match &data[pos..pos + 6] {
            b"070701" => false,
            b"070702" => true,
            _ => return Err(EINVAL),
        };
        let mode = hex_field(data, pos + 14)?;
        let filesize = hex_field(data, pos + 54)? as usize;
        let namesize = hex_field(data, pos + 94)? as usize;
        let expected_csum = if crc_present {
            hex_field(data, pos + 102)?
        } else {
            0
        };
        let name_start = pos + 110;
        let name_end = name_start + namesize;
        if name_end > data.len() || namesize == 0 || data[name_end - 1] != 0 {
            return Err(EINVAL);
        }
        let raw_name = &data[name_start..name_end - 1];
        let data_start = name_end + ((4 - (name_end % 4)) % 4);
        let data_end = data_start + filesize;
        if data_end > data.len() {
            return Err(EINVAL);
        }
        // Strip the leading "./" the archiver emits.
        let name = if raw_name.starts_with(b"./") {
            &raw_name[2..]
        } else {
            raw_name
        };
        if name == b"TRAILER!!!" {
            return Ok(count);
        }
        if mode & 0o170000 == 0o100000 {
            // Regular file.
            if name.len() > 128 {
                return Err(ENAMETOOLONG);
            }
            if table.n_files >= FW_TABLE_MAX {
                return Err(ENOSPC);
            }
            let mut f = FwFile::empty();
            f.name[..name.len()].copy_from_slice(name);
            f.name_len = name.len();
            f.offset = data_start;
            f.len = filesize;
            table.files[table.n_files] = Some(f);
            table.n_files += 1;
            count += 1;
            if crc_present {
                let actual_csum = data[data_start..data_end]
                    .iter()
                    .fold(0u32, |sum, &byte| sum.wrapping_add(byte as u32));
                if actual_csum != expected_csum {
                    // The pinned writer has already retained this file when it
                    // detects the bad checksum.  Preserve that partial state for
                    // the caller's ordered error handling.
                    table.checksum_error = true;
                    return Err(EINVAL);
                }
            }
        }
        pos = data_end + ((4 - (data_end % 4)) % 4);
    }
}

/// One regular-file result from the early newc directory walk.
///
/// `name` is relative to the requested directory (which includes its
/// trailing slash), and `next_offset` is relative to the input slice.  The
/// slices borrow the archive; the caller advances the input by
/// `next_offset` when it wants the following directory entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpioData<'a> {
    pub name: &'a [u8],
    pub data: &'a [u8],
    pub next_offset: usize,
}

/// `find_cpio_data` (lib/earlycpio.c): find the next regular file below
/// `path` in an uncompressed newc archive.  A malformed header, an
/// out-of-bounds entry, or a missing entry ends the walk, as in the early
/// boot scanner.  The returned offset is the start of the following entry,
/// not the matching file's data offset.
pub fn find_cpio_data<'a>(
    path: &[u8],
    data: &'a [u8],
    next_offset: &mut usize,
) -> Option<CpioData<'a>> {
    const HEADER_LEN: usize = 110;
    const FIELD_OFFSETS: [usize; 13] = [6, 14, 22, 30, 38, 46, 54, 62, 70, 78, 86, 94, 102];

    let mut pos = 0usize;
    while pos < data.len() {
        // Early cpio skips zero-filled alignment bytes four at a time.
        if data[pos] == 0 {
            pos = match pos.checked_add(4) {
                Some(next) if next <= data.len() => next,
                _ => return None,
            };
            continue;
        }
        if pos
            .checked_add(HEADER_LEN)
            .is_none_or(|end| end > data.len())
        {
            return None;
        }

        let magic = match hex_field_n(data, pos, 6) {
            Ok(value) => value,
            Err(_) => return None,
        };
        let mut fields = [0u32; 13];
        for (i, off) in FIELD_OFFSETS.iter().enumerate() {
            fields[i] = match hex_field(data, pos + off) {
                Ok(value) => value,
                Err(_) => return None,
            };
        }
        if magic != 0x070701 && magic != 0x070702 {
            return None;
        }
        let mode = fields[1];
        let file_size = fields[6] as usize;
        let name_size = fields[11] as usize;
        if name_size == 0 {
            return None;
        }

        let name_start = pos.checked_add(HEADER_LEN)?;
        let name_end = match name_start.checked_add(name_size) {
            Some(value) if value <= data.len() => value,
            _ => return None,
        };
        // A newc name is NUL-terminated within namesize.  Refuse a
        // malformed unterminated name rather than reading into file data.
        if data[name_end - 1] != 0 {
            return None;
        }
        let data_start = {
            let value = name_end.checked_add(3)?;
            value & !3
        };
        let data_end_unaligned = data_start.checked_add(file_size)?;
        let data_end = match data_end_unaligned.checked_add(3) {
            Some(value) if value & !3 <= data.len() => value & !3,
            _ => return None,
        };
        if data_start > data_end_unaligned || data_end_unaligned > data_end {
            return None;
        }

        if mode & 0o170000 == 0o100000
            && name_size > path.len()
            && data[name_start..name_start + path.len()] == *path
        {
            let relative_name_start = name_start + path.len();
            let relative_name_end = name_end - 1;
            *next_offset = data_end;
            return Some(CpioData {
                name: &data[relative_name_start..relative_name_end],
                data: &data[data_start..data_end_unaligned],
                next_offset: data_end,
            });
        }
        pos = data_end;
    }
    None
}

/// Decompress a gzip initrd into `dst` and parse its newc
/// file table (`unpack_initramfs`'s gzip leg). Returns the
/// decompressed length.
pub fn unpack_initramfs_gz(src: &[u8], dst: &mut [u8], table: &mut FwTable) -> Result<usize, i32> {
    let n = decompress_gz::gzip::gunzip_to(src, dst).map_err(|_| EINVAL)?;
    parse_cpio_newc(&dst[..n], table)?;
    Ok(n)
}

/// Unpack either a gzip or an uncompressed newc initramfs into `dst` and
/// parse its regular-file table.  The ACPI initrd override scanner consumes
/// the uncompressed archive directly, so the boot path must accept both
/// forms rather than treating every initrd as gzip.
pub fn unpack_initramfs(src: &[u8], dst: &mut [u8], table: &mut FwTable) -> Result<usize, i32> {
    if src.starts_with(&[0x1f, 0x8b, 0x08]) {
        return unpack_initramfs_gz(src, dst, table);
    }
    if src.len() > dst.len() {
        return Err(ENOSPC);
    }
    dst[..src.len()].copy_from_slice(src);
    parse_cpio_newc(&dst[..src.len()], table)?;
    Ok(src.len())
}

/// `fw_get_filesystem_firmware` (main.c:489): walk the
/// `fw_path` candidates for `name` (custom path skipped —
/// unset on the fixture cmdline; then
/// `/lib/firmware/updates/<release>`, `/lib/firmware/updates`,
/// `/lib/firmware/<release>`, `/lib/firmware`) and return
/// the first hit's bytes. `-ENOENT` when no candidate
/// exists (the silent `dev_dbg` leg); `-ENAMETOOLONG` when
/// a candidate path would overflow `PATH_MAX`.
pub fn fw_get_filesystem_firmware<'a>(
    table: &FwTable,
    archive: &'a [u8],
    name: &[u8],
) -> Result<&'a [u8], i32> {
    if name.is_empty() {
        return Err(EINVAL);
    }
    // Reject ".." path components (main.c name_contains_dotdot).
    if name.split(|&c| c == b'/').any(|part| part == b"..") {
        return Err(EINVAL);
    }
    // fw_path order (main.c): updates/<release>, updates,
    // <release>, plain.
    let candidates: [(&[u8], &[u8]); 4] = [
        (b"lib/firmware/updates/", UTS_RELEASE),
        (b"lib/firmware/updates/", b""),
        (b"lib/firmware/", UTS_RELEASE),
        (b"lib/firmware/", b""),
    ];
    for (base, suffix) in candidates {
        let mut path = [0u8; 256];
        let mut n = 0usize;
        for part in [
            base,
            suffix,
            if suffix.is_empty() { b"" } else { b"/" },
            name,
        ] {
            if n + part.len() > path.len() {
                return Err(ENAMETOOLONG);
            }
            path[n..n + part.len()].copy_from_slice(part);
            n += part.len();
        }
        if let Some(f) = table.find(&path[..n]) {
            return Ok(&archive[f.offset..f.offset + f.len]);
        }
    }
    Err(ENOENT)
}

/// `request_firmware` (main.c:827) for the boot era: the
/// direct filesystem search, then the platform fallback
/// (no provider on this fixture) and the sysfs fallback
/// (returns the original error). Returns the file bytes
/// or the `-ENOENT` the `Direct firmware load` print
/// reports.
pub fn request_firmware<'a>(
    table: &FwTable,
    archive: &'a [u8],
    name: &[u8],
) -> Result<&'a [u8], i32> {
    fw_get_filesystem_firmware(table, archive, name)
}
