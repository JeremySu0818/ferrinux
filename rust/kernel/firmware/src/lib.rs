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

/// The pinned initramfs errors which have an external-initrd diagnostic.
///
/// These are parser states, not errno values.  Keeping the state separate from
/// `EINVAL` lets the boot caller preserve the already extracted files and emit
/// the same message as `unpack_to_rootfs` instead of collapsing every malformed
/// archive into one panic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitramfsError {
    NoCpioMagic,
    IncorrectCpioMethod,
    DamagedHeader,
    MalformedArchive,
    BrokenPadding,
    BadDataChecksum,
    InvalidMagicAtStart,
    JunkWithinCompressedArchive,
    NotAGzipFile,
    HeaderError,
    ReadError,
    UncompressionError,
}

impl InitramfsError {
    /// The exact string passed to `error()` in `init/initramfs.c`.
    pub const fn message(self) -> &'static [u8] {
        match self {
            Self::NoCpioMagic => b"no cpio magic",
            Self::IncorrectCpioMethod => b"incorrect cpio method used: use -H newc option",
            Self::DamagedHeader => b"damaged header",
            Self::MalformedArchive => b"malformed archive",
            Self::BrokenPadding => b"broken padding",
            Self::BadDataChecksum => b"bad data checksum",
            Self::InvalidMagicAtStart => b"invalid magic at start of compressed archive",
            Self::JunkWithinCompressedArchive => b"junk within compressed archive",
            Self::NotAGzipFile => b"Not a gzip file",
            Self::HeaderError => b"header error",
            Self::ReadError => b"read error",
            Self::UncompressionError => b"uncompression error",
        }
    }
}

/// Location of a name which lacks its terminating NUL.
///
/// The offset and length refer to the unpacked archive.  No name bytes are
/// copied into the table, so the archive remains the owner of the diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InitramfsName {
    pub offset: usize,
    pub len: usize,
    pub symlink: bool,
}

/// A pinned parser failure and its optional name diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InitramfsFailure {
    pub kind: InitramfsError,
    pub name: Option<InitramfsName>,
}

impl InitramfsFailure {
    pub const fn new(kind: InitramfsError) -> Self {
        Self { kind, name: None }
    }
}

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
    /// The first pinned parser error, including any name diagnostic location.
    pub failure: Option<InitramfsFailure>,
}

impl FwTable {
    pub const fn new() -> Self {
        FwTable {
            files: [const { None }; FW_TABLE_MAX],
            n_files: 0,
            checksum_error: false,
            archive_len: 0,
            failure: None,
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum CpioBoundary {
    Raw,
    Compressed,
}

/// The two-byte formats recognized by `lib/decompress.c`.  They are not
/// silently treated as an unknown newc header: the current boot model does not
/// implement those decompressors and must remain fail-loud for them.
fn has_compression_magic(data: &[u8]) -> bool {
    data.len() >= 2
        && matches!(
            (data[0], data[1]),
            (0x1f, 0x8b)
                | (0x1f, 0x9e)
                | (0x42, 0x5a)
                | (0x5d, 0x00)
                | (0xfd, 0x37)
                | (0x89, 0x4c)
                | (0x02, 0x21)
                | (0x28, 0xb5)
        )
}

fn fail(table: &mut FwTable, kind: InitramfsError) -> i32 {
    table.failure = Some(InitramfsFailure::new(kind));
    table.checksum_error = kind == InitramfsError::BadDataChecksum;
    EINVAL
}

fn fail_name(table: &mut FwTable, name: InitramfsName) -> i32 {
    table.failure = Some(InitramfsFailure {
        kind: InitramfsError::MalformedArchive,
        name: Some(name),
    });
    table.checksum_error = false;
    EINVAL
}

fn decompressor_failure(error: decompress_gz::GzError) -> InitramfsError {
    use decompress_gz::{GzError, InflateError};
    match error {
        GzError::NotAGzipFile => InitramfsError::NotAGzipFile,
        GzError::HeaderError => InitramfsError::HeaderError,
        GzError::Inflate(InflateError::InputExhausted) => InitramfsError::ReadError,
        GzError::Inflate(_) => InitramfsError::UncompressionError,
    }
}

fn file_index(table: &FwTable, name: &[u8]) -> Option<usize> {
    table.files[..table.n_files].iter().position(|entry| {
        entry
            .as_ref()
            .is_some_and(|file| &file.name[..file.name_len] == name)
    })
}

/// Remove a stale regular-file candidate when a later non-regular entry takes
/// the same path. Hardlink identity is outside this bounded nlink == 1 path.
fn remove_file(table: &mut FwTable, name: &[u8]) {
    if let Some(index) = file_index(table, name) {
        for i in index..table.n_files - 1 {
            table.files[i] = table.files[i + 1];
        }
        table.files[table.n_files - 1] = None;
        table.n_files -= 1;
    }
}

/// Publish one regular file, replacing an existing same-name entry just as
/// the pinned O_TRUNC open does. A replacement does not consume a new slot.
fn store_file(table: &mut FwTable, file: FwFile) -> Result<(), i32> {
    if let Some(index) = file_index(table, &file.name[..file.name_len]) {
        table.files[index] = Some(file);
        return Ok(());
    }
    if table.n_files >= FW_TABLE_MAX {
        return Err(ENOSPC);
    }
    table.files[table.n_files] = Some(file);
    table.n_files += 1;
    Ok(())
}

fn parse_cpio_newc_with_boundary(
    data: &[u8],
    table: &mut FwTable,
    boundary: CpioBoundary,
) -> Result<usize, i32> {
    let mut pos = 0usize;
    let mut count = 0usize;
    table.checksum_error = false;
    table.failure = None;
    table.archive_len = data.len();
    loop {
        // The outer unpack loop consumes zero padding between entries.  EOF
        // after a complete entry is successful even without TRAILER!!!.
        while pos < data.len() && data[pos] == 0 {
            pos += 1;
        }
        if pos >= data.len() {
            return Ok(count);
        }
        // do_reset diagnoses a nonzero header left unaligned after consuming
        // zero padding.  EOF itself is allowed to end at any byte count.
        if pos & 3 != 0 {
            return Err(fail(table, InitramfsError::BrokenPadding));
        }
        if data[pos] != b'0' {
            // A raw outer loop tries another decompressor at a non-newc
            // boundary.  Inside an already decompressed stream the same byte
            // is instead "junk within compressed archive" (flush_buffer).
            if has_compression_magic(&data[pos..]) {
                return Err(EINVAL);
            }
            let kind = match boundary {
                CpioBoundary::Raw => InitramfsError::InvalidMagicAtStart,
                CpioBoundary::Compressed => InitramfsError::JunkWithinCompressedArchive,
            };
            return Err(fail(table, kind));
        }
        let header_end = match pos.checked_add(110) {
            Some(end) if end <= data.len() => end,
            _ => return Err(EINVAL),
        };
        let crc_present = match &data[pos..pos + 6] {
            b"070701" => false,
            b"070702" => true,
            b"070707" => {
                return Err(fail(table, InitramfsError::IncorrectCpioMethod));
            }
            _ => return Err(fail(table, InitramfsError::NoCpioMagic)),
        };

        // parse_header runs hex2bin over all 13 fields, including fields not
        // needed by the firmware table.  Validate every field before using any
        // of them so a damaged header cannot be partially accepted.
        let mut fields = [0u32; 13];
        for (i, field) in fields.iter_mut().enumerate() {
            *field = match hex_field(data, pos + 6 + i * 8) {
                Ok(value) => value,
                Err(_) => return Err(fail(table, InitramfsError::DamagedHeader)),
            };
        }
        let mode = fields[1];
        let nlink = fields[4];
        let filesize = fields[6] as usize;
        let namesize = fields[11] as usize;
        let expected_csum = if crc_present { fields[12] } else { 0 };
        if namesize == 0 || namesize > 4096 {
            // PATH_MAX/name_len handling is outside this bounded parser
            // milestone; do not turn it into a fabricated diagnostic.
            return Err(EINVAL);
        }
        let name_start = header_end;
        let name_end = match name_start.checked_add(namesize) {
            Some(end) if end <= data.len() => end,
            _ => return Err(EINVAL),
        };
        if data[name_end - 1] != 0 {
            return Err(fail_name(
                table,
                InitramfsName {
                    offset: name_start,
                    len: namesize,
                    symlink: mode & 0o170000 == 0o120000,
                },
            ));
        }
        let data_start = match name_end.checked_add(3) {
            Some(value) => value & !3,
            None => return Err(EINVAL),
        };
        let data_end_unaligned = match data_start.checked_add(filesize) {
            Some(value) => value,
            None => return Err(EINVAL),
        };
        let data_end = match data_end_unaligned.checked_add(3) {
            Some(value) => value & !3,
            None => return Err(EINVAL),
        };
        if data_start < name_end
            || data_end_unaligned < data_start
            || data_end < data_end_unaligned
            || data_end_unaligned > data.len()
        {
            return Err(EINVAL);
        }
        let raw_name = &data[name_start..name_end - 1];
        // Strip the leading "./" the archiver emits.
        let name = if raw_name.starts_with(b"./") {
            &raw_name[2..]
        } else {
            raw_name
        };
        // do_name recognizes only the unprefixed trailer. It then returns to
        // the outer unpack loop, so trailing bytes are not invisible.
        if raw_name == b"TRAILER!!!" {
            pos = data_end;
            continue;
        }
        if mode & 0o170000 == 0o100000 {
            // Regular file.
            if name.len() > 128 {
                return Err(ENAMETOOLONG);
            }
            let mut f = FwFile::empty();
            f.name[..name.len()].copy_from_slice(name);
            f.name_len = name.len();
            f.offset = data_start;
            f.len = filesize;
            if nlink == 1 {
                store_file(table, f)?;
            } else {
                // Hardlink identity is not modeled in this milestone. Keep
                // the previous bounded path explicit rather than claiming
                // replacement semantics for hardlinked entries.
                if table.n_files >= FW_TABLE_MAX {
                    return Err(ENOSPC);
                }
                table.files[table.n_files] = Some(f);
                table.n_files += 1;
            }
            count += 1;
            if crc_present {
                let actual_csum = data[data_start..data_end_unaligned]
                    .iter()
                    .fold(0u32, |sum, &byte| sum.wrapping_add(byte as u32));
                if actual_csum != expected_csum {
                    // The pinned writer has already retained this file when it
                    // detects the bad checksum.  Preserve that partial state for
                    // the caller's ordered error handling.
                    return Err(fail(table, InitramfsError::BadDataChecksum));
                }
            }
        } else if nlink == 1 {
            // A later non-regular object removes a stale regular candidate
            // at the same path. Hardlink type transitions remain open.
            remove_file(table, name);
        }
        pos = data_end;
    }
}

/// Parse a newc (`070701` or CRC `070702`) cpio archive into the regular
/// file table (`init/initramfs.c` do_start/do_header semantics: 110-byte
/// header, hex fields, name NUL-terminated and 4-byte aligned, data 4-byte
/// aligned). Directories, symlinks, and device nodes are skipped (only regular
/// files are firmware candidates). CRC archives verify each regular file's
/// data checksum while retaining the already written partial file on mismatch.
/// Clean EOF after a complete entry is accepted. Pinned parser failures are
/// retained in `table.failure`; malformed
/// input returns `-EINVAL`, and a table overflow returns `-ENOSPC`.
pub fn parse_cpio_newc(data: &[u8], table: &mut FwTable) -> Result<usize, i32> {
    parse_cpio_newc_with_boundary(data, table, CpioBoundary::Raw)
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
    table.checksum_error = false;
    table.failure = None;
    table.archive_len = 0;
    let (n, decompress_result) = decompress_gz::gzip::gunzip_to_partial(src, dst);
    let parse_result = parse_cpio_newc_with_boundary(&dst[..n], table, CpioBoundary::Compressed);
    match decompress_result {
        Ok(()) => {
            parse_result?;
            Ok(n)
        }
        Err(error) => {
            let parse_errno = match parse_result {
                Ok(_) => 0,
                Err(errno) => errno,
            };
            if parse_errno != 0 && parse_errno != EINVAL {
                return Err(parse_errno);
            }
            if table.failure.is_none() {
                table.failure = Some(InitramfsFailure::new(decompressor_failure(error)));
                table.checksum_error = false;
            }
            Err(EINVAL)
        }
    }
}

/// Unpack either a gzip or an uncompressed newc initramfs into `dst` and
/// parse its regular-file table.  The ACPI initrd override scanner consumes
/// the uncompressed archive directly, so the boot path must accept both
/// forms rather than treating every initrd as gzip. Other recognized
/// compression formats and decompressor failures remain fail-loud until their
/// real producers are implemented.
pub fn unpack_initramfs(src: &[u8], dst: &mut [u8], table: &mut FwTable) -> Result<usize, i32> {
    table.checksum_error = false;
    table.failure = None;
    table.archive_len = 0;
    if src.starts_with(&[0x1f, 0x8b]) {
        return unpack_initramfs_gz(src, dst, table);
    }
    if has_compression_magic(src) {
        // The pinned configuration has other decompressors, but this crate
        // does not.  Keep that unsupported path fail-loud rather than
        // misreporting it as an unknown newc magic.
        return Err(EINVAL);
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
