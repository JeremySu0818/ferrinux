// SPDX-License-Identifier: GPL-2.0-only
#![no_std]
//! Intel Multiprocessor Specification floating-pointer and configuration-table
//! parsing, mirroring `arch/x86/kernel/mpparse.c` and
//! `arch/x86/include/asm/mpspec_def.h` at the pinned Linux revision.
//!
//! The parser is deliberately allocation-free.  A [`MpcTable`] borrows the
//! caller's stable physical-memory slice.  The strict entry iterator never
//! reads past the declared table extent; a separate C-mapped mode can read a
//! complete final entry only within the caller-supplied mapped bytes, matching
//! the pinned mapped over-read without exceeding that slice.

/// The 16-byte `mpf_intel` floating pointer.
pub const MPF_LEN: usize = 16;
/// The fixed `mpc_table` header, before configuration entries.
pub const MPC_HEADER_LEN: usize = 44;
/// Largest configuration entry (`struct mpc_cpu`), used to bound a mapped
/// final-entry read.
pub const MPC_MAX_ENTRY_LEN: usize = 20;

/// The 8-bit sum used by `mpf_checksum` and the MPC checksum.
pub fn checksum(bytes: &[u8]) -> u8 {
    let mut sum = 0u8;
    for byte in bytes {
        sum = sum.wrapping_add(*byte);
    }
    sum
}

/// Maximum input row for the pinned `print_hex_dump` format.
pub const HEX_DUMP_ROW_SIZE: usize = 16;
const HEX_DUMP_HEX_AREA: usize = 49;
const HEX_DUMP_LINE_CAP: usize = 65;

/// One allocation-free `hex_dump_to_buffer` row (rowsize 16, groupsize 1,
/// ASCII enabled).  The hex area is padded to 49 columns before the ASCII
/// bytes, exactly as in `lib/hexdump.c`.
pub struct HexDumpLine {
    bytes: [u8; HEX_DUMP_LINE_CAP],
    len: usize,
}

impl HexDumpLine {
    /// Format one row.  Inputs larger than the row size are rejected rather
    /// than silently truncated; an empty row produces an empty line, matching
    /// the zero-length `hex_dump_to_buffer` case.
    pub fn new(row: &[u8]) -> Option<Self> {
        if row.len() > HEX_DUMP_ROW_SIZE {
            return None;
        }
        let mut line = HexDumpLine {
            bytes: [0; HEX_DUMP_LINE_CAP],
            len: 0,
        };
        if row.is_empty() {
            return Some(line);
        }
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for &byte in row {
            line.push(HEX[(byte >> 4) as usize]);
            line.push(HEX[(byte & 0xf) as usize]);
            line.push(b' ');
        }
        line.len -= 1; // no trailing separator
        while line.len < HEX_DUMP_HEX_AREA {
            line.push(b' ');
        }
        for &byte in row {
            line.push(if (0x20..=0x7e).contains(&byte) {
                byte
            } else {
                b'.'
            });
        }
        Some(line)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    fn push(&mut self, byte: u8) {
        self.bytes[self.len] = byte;
        self.len += 1;
    }
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

/// Errors from the floating-pointer predicate.  The order is the same as
/// `smp_scan_config`: signature, paragraph length, checksum, specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpfError {
    Truncated,
    BadSignature,
    BadLength,
    BadChecksum,
    BadSpecification,
}

/// A validated `struct mpf_intel` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MpfIntel {
    pub physptr: u32,
    pub length: u8,
    pub specification: u8,
    pub feature1: u8,
    pub feature2: u8,
    pub feature3: u8,
    pub feature4: u8,
    pub feature5: u8,
}

impl MpfIntel {
    /// Parse the 16-byte floating pointer.  Bytes beyond the structure are
    /// ignored, just as the C scanner reads a structure at the current address.
    pub fn parse(bytes: &[u8]) -> Result<Self, MpfError> {
        if bytes.len() < MPF_LEN {
            return Err(MpfError::Truncated);
        }
        if &bytes[..4] != b"_MP_" {
            return Err(MpfError::BadSignature);
        }
        if bytes[8] != 1 {
            return Err(MpfError::BadLength);
        }
        if checksum(&bytes[..MPF_LEN]) != 0 {
            return Err(MpfError::BadChecksum);
        }
        if bytes[9] != 1 && bytes[9] != 4 {
            return Err(MpfError::BadSpecification);
        }
        Ok(Self {
            physptr: read_u32(bytes, 4),
            length: bytes[8],
            specification: bytes[9],
            feature1: bytes[11],
            feature2: bytes[12],
            feature3: bytes[13],
            feature4: bytes[14],
            feature5: bytes[15],
        })
    }
}

/// Errors from MPC validation or its bounded entry walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpcError {
    Truncated,
    BadSignature,
    BadLength,
    BadChecksum,
    BadSpecification,
    NullLapic,
    UnknownEntry {
        offset: usize,
        entry_type: u8,
    },
    TruncatedEntry {
        offset: usize,
        needed: usize,
        remaining: usize,
    },
}

/// One processor entry (`struct mpc_cpu`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessorEntry {
    pub apic_id: u8,
    pub apic_version: u8,
    pub flags: u8,
    pub cpu_feature: u32,
    pub feature_flag: u32,
}

/// One bus entry (`struct mpc_bus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BusEntry {
    pub bus_id: u8,
    pub bus_type: [u8; 6],
}

/// One I/O APIC entry (`struct mpc_ioapic`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IoApicEntry {
    pub apic_id: u8,
    pub apic_version: u8,
    pub flags: u8,
    pub address: u32,
}

/// One interrupt-source entry (`struct mpc_intsrc`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntSrcEntry {
    pub irq_type: u8,
    pub irq_flags: u16,
    pub src_bus: u8,
    pub src_bus_irq: u8,
    pub dst_apic: u8,
    pub dst_irq: u8,
}

/// One local-interrupt-source entry (`struct mpc_lintsrc`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LintSrcEntry {
    pub irq_type: u8,
    pub irq_flags: u16,
    pub src_bus: u8,
    pub src_bus_irq: u8,
    pub dst_apic: u8,
    pub dst_lint: u8,
}

/// A configuration entry with its upstream type and decoded fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpcEntry {
    Processor(ProcessorEntry),
    Bus(BusEntry),
    IoApic(IoApicEntry),
    IntSrc(IntSrcEntry),
    LintSrc(LintSrcEntry),
}

/// A validated `struct mpc_table` and its declared extent.
#[derive(Clone, Copy, Debug)]
pub struct MpcTable<'a> {
    bytes: &'a [u8],
    declared_length: usize,
    c_mapped: bool,
}

impl<'a> MpcTable<'a> {
    /// Validate `smp_check_mpc` and retain exactly the declared table bytes.
    ///
    /// The C code assumes a mapped, well-formed table.  This safe boundary
    /// reports a short or inconsistent extent rather than performing an
    /// out-of-bounds read; callers must preserve the corresponding error.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, MpcError> {
        if bytes.len() < 4 {
            return Err(MpcError::Truncated);
        }
        if &bytes[..4] != b"PCMP" {
            return Err(MpcError::BadSignature);
        }
        if bytes.len() < 6 {
            return Err(MpcError::Truncated);
        }
        let length = read_u16(bytes, 4) as usize;
        if length < MPC_HEADER_LEN {
            return Err(MpcError::BadLength);
        }
        if length > bytes.len() {
            return Err(MpcError::Truncated);
        }
        if checksum(&bytes[..length]) != 0 {
            return Err(MpcError::BadChecksum);
        }
        if bytes[6] != 1 && bytes[6] != 4 {
            return Err(MpcError::BadSpecification);
        }
        if read_u32(bytes, 36) == 0 {
            return Err(MpcError::NullLapic);
        }
        Ok(Self {
            bytes: &bytes[..length],
            declared_length: length,
            c_mapped: false,
        })
    }

    /// Parse a table whose fixed header is present in the mapped physical
    /// extent even when the declared length is shorter than that header.
    ///
    /// Linux reads the fixed `mpc_table` fields after mapping the declared
    /// size.  The caller supplies at least `MPC_HEADER_LEN` initialized bytes
    /// so those reads remain in bounds; the declared length still controls
    /// checksum coverage and the entry walk.  Longer declared extents are
    /// rejected when they exceed the supplied mapped bytes.
    pub fn parse_mapped(bytes: &'a [u8]) -> Result<Self, MpcError> {
        Self::parse_mapped_impl(bytes, false)
    }

    /// Parse a table with the pinned C mapped-entry behavior.
    ///
    /// The declared length controls checksum coverage and the loop condition,
    /// but a known entry is decoded from the complete caller-supplied mapped
    /// bytes even when its end crosses that declared length.  The slice must
    /// contain every byte needed by the final entry; otherwise the iterator
    /// reports `TruncatedEntry` instead of reading out of bounds.
    pub fn parse_c_mapped(bytes: &'a [u8]) -> Result<Self, MpcError> {
        Self::parse_mapped_impl(bytes, true)
    }

    fn parse_mapped_impl(bytes: &'a [u8], c_mapped: bool) -> Result<Self, MpcError> {
        if bytes.len() < MPC_HEADER_LEN {
            return Err(MpcError::Truncated);
        }
        if &bytes[..4] != b"PCMP" {
            return Err(MpcError::BadSignature);
        }
        let length = read_u16(bytes, 4) as usize;
        if length > bytes.len() {
            return Err(MpcError::Truncated);
        }
        if checksum(&bytes[..length]) != 0 {
            return Err(MpcError::BadChecksum);
        }
        if bytes[6] != 1 && bytes[6] != 4 {
            return Err(MpcError::BadSpecification);
        }
        if read_u32(bytes, 36) == 0 {
            return Err(MpcError::NullLapic);
        }
        Ok(Self {
            bytes,
            declared_length: length,
            c_mapped,
        })
    }

    /// The declared table length, including the fixed header.
    pub fn len(&self) -> usize {
        self.declared_length
    }

    pub fn is_empty(&self) -> bool {
        self.declared_length == 0
    }

    pub fn specification(&self) -> u8 {
        self.bytes[6]
    }

    pub fn oem(&self) -> &[u8] {
        &self.bytes[8..16]
    }

    pub fn product_id(&self) -> &[u8] {
        &self.bytes[16..28]
    }

    pub fn lapic(&self) -> u32 {
        read_u32(self.bytes, 36)
    }

    /// Iterate configuration entries in their original order.
    ///
    /// Unknown types terminate the walk through `smp_dump_mptable`.  Strict
    /// entries extending beyond the declared extent are errors; C-mapped
    /// entries may cross that extent only within the supplied mapped slice.
    pub fn entries(&self) -> MpcEntries<'a> {
        MpcEntries {
            bytes: self.bytes,
            offset: MPC_HEADER_LEN,
            end: self.declared_length,
            c_mapped: self.c_mapped,
            done: false,
        }
    }

    /// Preflight whether the strict entry walk would truncate an entry.
    ///
    /// This only decodes the iterator and invokes no architecture callbacks.
    /// An unknown entry stops the walk and is not a truncation fallback trigger.
    pub fn has_truncated_entry(&self) -> bool {
        self.entries()
            .any(|entry| matches!(entry, Err(MpcError::TruncatedEntry { .. })))
    }
}

/// Bounded iterator over the MPC configuration-entry area.
pub struct MpcEntries<'a> {
    bytes: &'a [u8],
    offset: usize,
    end: usize,
    c_mapped: bool,
    done: bool,
}

impl<'a> Iterator for MpcEntries<'a> {
    type Item = Result<MpcEntry, MpcError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done || self.offset >= self.end {
            return None;
        }
        let offset = self.offset;
        let entry_type = self.bytes[offset];
        let size = match entry_type {
            0 => 20,
            1..=4 => 8,
            _ => {
                self.done = true;
                return Some(Err(MpcError::UnknownEntry { offset, entry_type }));
            }
        };
        let remaining = if self.c_mapped {
            self.bytes.len() - offset
        } else {
            self.end - offset
        };
        if remaining < size {
            self.done = true;
            return Some(Err(MpcError::TruncatedEntry {
                offset,
                needed: size,
                remaining,
            }));
        }
        self.offset += size;
        let p = &self.bytes[offset..offset + size];
        let entry = match entry_type {
            0 => MpcEntry::Processor(ProcessorEntry {
                apic_id: p[1],
                apic_version: p[2],
                flags: p[3],
                cpu_feature: read_u32(p, 4),
                feature_flag: read_u32(p, 8),
            }),
            1 => {
                let mut bus_type = [0u8; 6];
                bus_type.copy_from_slice(&p[2..8]);
                MpcEntry::Bus(BusEntry {
                    bus_id: p[1],
                    bus_type,
                })
            }
            2 => MpcEntry::IoApic(IoApicEntry {
                apic_id: p[1],
                apic_version: p[2],
                flags: p[3],
                address: read_u32(p, 4),
            }),
            3 => MpcEntry::IntSrc(IntSrcEntry {
                irq_type: p[1],
                irq_flags: read_u16(p, 2),
                src_bus: p[4],
                src_bus_irq: p[5],
                dst_apic: p[6],
                dst_irq: p[7],
            }),
            4 => MpcEntry::LintSrc(LintSrcEntry {
                irq_type: p[1],
                irq_flags: read_u16(p, 2),
                src_bus: p[4],
                src_bus_irq: p[5],
                dst_apic: p[6],
                dst_lint: p[7],
            }),
            _ => unreachable!(),
        };
        Some(Ok(entry))
    }
}

/// The result of walking the late MPC configuration area.  `Dumped`
/// means an unknown entry was reported and the walk stopped at that entry,
/// matching `smp_read_mpc`'s dump-and-terminate transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LateMpcOutcome {
    Complete,
    Dumped,
}

/// A late-walk failure, keeping malformed input separate from an
/// architecture callback's own error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LateMpcError<E> {
    Parse(MpcError),
    Ops(E),
}

/// Callbacks for the late MPC walk.  Implementations own the architecture
/// state transitions; the walker only supplies decoded entries and the
/// unknown-entry location.
pub trait LateMpcOps {
    type Error;

    fn apply(&mut self, entry: MpcEntry) -> Result<(), Self::Error>;
    fn dump(&mut self, offset: usize, entry_type: u8) -> Result<(), Self::Error>;
}

/// Walk late MPC entries in their original order.  Unknown entries invoke
/// `dump` and stop without applying later entries; truncated extents remain
/// explicit errors rather than being read out of bounds.
pub fn walk_late_mpc<O: LateMpcOps + ?Sized>(
    table: &MpcTable<'_>,
    ops: &mut O,
) -> Result<LateMpcOutcome, LateMpcError<O::Error>> {
    for entry in table.entries() {
        match entry {
            Ok(entry) => ops.apply(entry).map_err(LateMpcError::Ops)?,
            Err(MpcError::UnknownEntry { offset, entry_type }) => {
                ops.dump(offset, entry_type).map_err(LateMpcError::Ops)?;
                return Ok(LateMpcOutcome::Dumped);
            }
            Err(error) => return Err(LateMpcError::Parse(error)),
        }
    }
    Ok(LateMpcOutcome::Complete)
}

/// The boot CPU fields consumed by `construct_default_ISA_mptable`.
///
/// Linux stores family, model and stepping in `__u8` fields.  The caller
/// performs the CPUID decode and the conversion to those field widths; the
/// feature flag is the live `CPUID.1:EDX` capability word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootCpuInfo {
    pub family: u8,
    pub model: u8,
    pub stepping: u8,
    pub feature_flag: u32,
}

impl BootCpuInfo {
    /// `boot_cpu_data.x86 << 8 | boot_cpu_data.x86_model << 4 |
    /// boot_cpu_data.x86_stepping`, including the C integer-promotion and
    /// bitwise-OR semantics for every possible `__u8` field value.
    pub fn cpu_feature(self) -> u32 {
        (u32::from(self.family) << 8) | (u32::from(self.model) << 4) | u32::from(self.stepping)
    }
}

/// Ordered diagnostics emitted while constructing a default MPS table.
/// Hardware operations and table registration remain callbacks; this enum
/// only identifies the pinned log site and its severity to the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultMpcEvent {
    UnknownStandardConfiguration(u8),
    IsaPciElcrFallback,
    ElcrInvalid,
    UsingElcr,
}

/// Architecture operations needed by the default MPS constructors.
///
/// `apply_default` is deliberately separate from [`LateMpcOps::apply`]: the
/// default constructor calls `MP_processor_info` directly, while an explicit
/// MPC walk skips processor entries when `acpi_lapic` is set.  `ioapic_id`
/// reads the same zero-initialized static `ioapics[]` slot as
/// `mpc_ioapic_id(0)`, even when no IO-APIC has been registered.
pub trait DefaultMpcOps: LateMpcOps {
    fn apply_default(&mut self, entry: MpcEntry) -> Result<(), Self::Error>;
    fn ioapic_id(&self, index: usize) -> u8;
    fn elcr_trigger(&mut self, irq: u8) -> bool;
    fn log(&mut self, event: DefaultMpcEvent);
}

/// `construct_default_ioirq_mptable` (mpparse.c:255-323).
///
/// The final ExtINT entry intentionally inherits `irqflag` from the last
/// loop iteration, as the C local `intsrc` does.  ELCR sanity checks use
/// short-circuit evaluation and are only performed for default type 5.
pub fn construct_default_ioirq_mptable<O: DefaultMpcOps + ?Sized>(
    default_type: u8,
    ops: &mut O,
) -> Result<(), O::Error> {
    const MP_INT: u8 = 0;
    const MP_EXTINT: u8 = 3;
    const IRQ_DEFAULT: u16 = 0;
    const IRQ_LEVEL_ACTIVE_HIGH: u16 = 0x0c | 0x01;

    let mut intsrc = IntSrcEntry {
        irq_type: MP_INT,
        irq_flags: IRQ_DEFAULT,
        src_bus: 0,
        src_bus_irq: 0,
        dst_apic: ops.ioapic_id(0),
        dst_irq: 0,
    };
    let mut elcr_fallback = false;

    if default_type == 5 {
        ops.log(DefaultMpcEvent::IsaPciElcrFallback);
        // Keep the C || short-circuit order: a set reserved IRQ stops the
        // sanity probe before the remaining ELCR reads.
        if ops.elcr_trigger(0) || ops.elcr_trigger(1) || ops.elcr_trigger(2) || ops.elcr_trigger(13)
        {
            ops.log(DefaultMpcEvent::ElcrInvalid);
        } else {
            ops.log(DefaultMpcEvent::UsingElcr);
            elcr_fallback = true;
        }
    }

    for irq in 0u8..16 {
        // Type 2 leaves IRQ0 and IRQ13 unconnected; every type leaves IRQ2
        // unconnected.  This is the C case-2 fallthrough to default.
        if default_type == 2 && (irq == 0 || irq == 13) {
            continue;
        }
        if irq == 2 {
            continue;
        }

        if elcr_fallback {
            intsrc.irq_flags = if ops.elcr_trigger(irq) {
                IRQ_LEVEL_ACTIVE_HIGH
            } else {
                IRQ_DEFAULT
            };
        }
        intsrc.src_bus_irq = irq;
        intsrc.dst_irq = if irq != 0 { irq } else { 2 };
        ops.apply_default(MpcEntry::IntSrc(intsrc))?;
    }

    intsrc.irq_type = MP_EXTINT;
    intsrc.src_bus_irq = 0;
    intsrc.dst_irq = 0;
    ops.apply_default(MpcEntry::IntSrc(intsrc))?;
    Ok(())
}

/// `construct_ioapic_table` (mpparse.c:326-366), including the unknown-type
/// fallthrough and the optional PCI bus for default types greater than 4.
pub fn construct_ioapic_table<O: DefaultMpcOps + ?Sized>(
    default_type: u8,
    ops: &mut O,
) -> Result<(), O::Error> {
    let bus_type = match default_type {
        1 | 5 => *b"ISA   ",
        2 | 6 | 3 => *b"EISA  ",
        _ => {
            ops.log(DefaultMpcEvent::UnknownStandardConfiguration(default_type));
            *b"ISA   "
        }
    };
    ops.apply_default(MpcEntry::Bus(BusEntry {
        bus_id: 0,
        bus_type,
    }))?;
    if default_type > 4 {
        ops.apply_default(MpcEntry::Bus(BusEntry {
            bus_id: 1,
            bus_type: *b"PCI   ",
        }))?;
    }

    ops.apply_default(MpcEntry::IoApic(IoApicEntry {
        apic_id: 2,
        apic_version: if default_type > 4 { 0x10 } else { 0x01 },
        flags: 0x01,          // MPC_APIC_USABLE
        address: 0xfec0_0000, // IO_APIC_DEFAULT_PHYS_BASE
    }))?;
    construct_default_ioirq_mptable(default_type, ops)
}

/// `construct_default_ISA_mptable` (mpparse.c:371-407).
///
/// Processor registration is direct and ordered before bus/IO-APIC/IRQ
/// construction.  The two local-interrupt entries are emitted after the
/// IO-APIC and ISA IRQ entries, with broadcast destination `0xff`.
pub fn construct_default_isa_mptable<O: DefaultMpcOps + ?Sized>(
    default_type: u8,
    cpu: BootCpuInfo,
    ops: &mut O,
) -> Result<(), O::Error> {
    const CPU_ENABLED: u8 = 1;
    const MP_EXTINT: u8 = 3;
    const MP_NMI: u8 = 1;
    const MP_APIC_ALL: u8 = 0xff;

    for apic_id in 0u8..2 {
        ops.apply_default(MpcEntry::Processor(ProcessorEntry {
            apic_id,
            apic_version: if default_type > 4 { 0x10 } else { 0x01 },
            flags: CPU_ENABLED,
            cpu_feature: cpu.cpu_feature(),
            feature_flag: cpu.feature_flag,
        }))?;
    }

    construct_ioapic_table(default_type, ops)?;

    for (irq_type, dst_lint) in [(MP_EXTINT, 0), (MP_NMI, 1)] {
        ops.apply_default(MpcEntry::LintSrc(LintSrcEntry {
            irq_type,
            irq_flags: 0,
            src_bus: 0,
            src_bus_irq: 0,
            dst_apic: MP_APIC_ALL,
            dst_lint,
        }))?;
    }
    Ok(())
}
