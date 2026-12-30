//! `_PDC` handshake (drivers/acpi/processor_pdc.c,
//! pinned v7.3.9): the 12-byte capability buffer,
//! `acpi_processor_alloc_pdc`, `acpi_processor_eval_pdc`,
//! `acpi_processor_set_pdc`.
//!
//! The x86 vendor gate and raw CPUID capability-bit computation are provided
//! here; the caller supplies processed feature words and idle state.
//! Recorded absences: full `boot_cpu_data` filtering/forced caps, Xen
//! sanitization, the `acpi_evaluate_object` AML dispatch (the caller supplies
//! the eval leg), and `acpi_early_processor_set_pdc`'s namespace walk.

/// `ACPI_PDC_REVISION_ID` (acpi/processor.h).
pub const ACPI_PDC_REVISION_ID: u32 = 0x1;

/// The 12-byte `_PDC` input buffer (three u32 words).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdcBuffer {
    pub words: [u32; 3],
}

impl PdcBuffer {
    /// `acpi_set_pdc_bits()` (processor_pdc.c:18-26):
    /// revision, count=1, then the arch capability bits.
    pub fn acpi_set_pdc_bits(arch_bits: u32) -> PdcBuffer {
        PdcBuffer {
            words: [ACPI_PDC_REVISION_ID, 1, arch_bits],
        }
    }
}

/// x86 `arch_has_acpi_pdc`: only Intel and Centaur vendors are eligible.
pub fn arch_has_acpi_pdc(vendor: &[u8; 12]) -> bool {
    vendor == b"GenuineIntel" || vendor == b"CentaurHauls"
}

/// x86 `arch_acpi_set_proc_cap_bits`, with the idle override supplied by the
/// caller.  The bit assignments mirror `proc_cap_intel.h` and `asm/acpi.h`.
pub fn arch_pdc_bits(ecx1: u32, edx1: u32, hwp_eax: u32, idle_nomwait: bool) -> u32 {
    const P_FFH: u32 = 0x0001;
    const C_C1_HALT: u32 = 0x0002;
    const T_FFH: u32 = 0x0004;
    const SMP_C1PT: u32 = 0x0008;
    const SMP_C2C3: u32 = 0x0010;
    const SMP_P_SWCOORD: u32 = 0x0020;
    const SMP_T_SWCOORD: u32 = 0x0080;
    const C_C1_FFH: u32 = 0x0100;
    const C_C2C3_FFH: u32 = 0x0200;
    const SMP_P_HWCOORD: u32 = 0x0800;
    const COLLAB_PROC_PERF: u32 = 0x1000;

    let mut cap = SMP_C2C3 | SMP_C1PT | C_C1_HALT | C_C1_FFH | C_C2C3_FFH | SMP_T_SWCOORD;
    if ecx1 & (1 << 7) != 0 {
        cap |= SMP_C1PT | C_C1_HALT | SMP_P_SWCOORD | SMP_P_HWCOORD | P_FFH;
    }
    if edx1 & (1 << 22) != 0 {
        cap |= T_FFH;
    }
    if hwp_eax & (1 << 7) != 0 {
        cap |= COLLAB_PROC_PERF;
    }
    if ecx1 & (1 << 3) == 0 || idle_nomwait {
        cap &= !(C_C1_FFH | C_C2C3_FFH);
    }
    cap
}

/// `struct acpi_object_list` for the single BUFFER
/// object `acpi_processor_alloc_pdc()` builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdcObjectList {
    pub buffer: PdcBuffer,
}

/// `acpi_processor_alloc_pdc()` (processor_pdc.c:28-63):
/// allocate the one-element list wrapping the BUFFER.
pub fn acpi_processor_alloc_pdc(arch_bits: u32) -> Option<PdcObjectList> {
    Some(PdcObjectList {
        buffer: PdcBuffer::acpi_set_pdc_bits(arch_bits),
    })
}

/// `acpi_processor_eval_pdc()` (processor_pdc.c:71-82):
/// evaluate `_PDC` on `handle` with the list; returns
/// the eval result (false = failure, legacy fallback).
pub fn acpi_processor_eval_pdc(
    handle_present: bool,
    pdc_in: &PdcObjectList,
    eval: &mut dyn FnMut(&[u32]) -> bool,
) -> bool {
    if !handle_present {
        return false;
    }
    eval(&pdc_in.buffer.words)
}

/// `acpi_processor_set_pdc()` (processor_pdc.c:84-102):
/// gated on `arch_has_acpi_pdc()`; builds the list and
/// evaluates `_PDC`.
pub fn acpi_processor_set_pdc(
    handle_present: bool,
    arch_has_pdc: bool,
    arch_bits: u32,
    eval: &mut dyn FnMut(&[u32]) -> bool,
) -> bool {
    if !arch_has_pdc {
        return false;
    }
    let Some(obj_list) = acpi_processor_alloc_pdc(arch_bits) else {
        return false;
    };
    acpi_processor_eval_pdc(handle_present, &obj_list, eval)
}
