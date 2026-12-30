//! x86 CPU identity and `x86_capability` production for the pinned
//! x86-64 Linux configuration.
//!
//! This crate deliberately separates CPUID collection from device-model
//! formatting.  A caller supplies the architectural CPUID/MSR/PCI operations;
//! the operations here reproduce `common.c`, `scattered.c`, `cpuid-deps.c`
//! and the AMD initialization paths which change the capability array.
//! No QEMU identity or final MODALIAS string is embedded in the producer.

#![no_std]

mod features;

pub use features::{
    bug, feature, word, CAPABILITY_WORDS, MAX_CPU_FEATURES, MAX_FEATURE_BITS, NBUGINTS, NCAPINTS,
};

/// Error returned by an architectural MSR operation.  The producer maps it
/// to the specific required-read/write failure instead of hiding it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlatformError;

/// Architectural operations needed by identification.  CPUID itself cannot
/// fail.  MSR/PCI errors are kept distinct so a required read or write is
/// never converted into a fabricated capability value.
pub trait Platform {
    fn cpuid(&self, leaf: u32, subleaf: u32) -> [u32; 4];
    fn read_msr(&self, msr: u32) -> Result<u64, PlatformError>;
    fn write_msr(&self, msr: u32, value: u64) -> Result<(), PlatformError>;
    fn read_pci_config(&self, bus: u8, slot: u8, func: u8, reg: u8) -> u32;

    /// `rdmsrq_safe`: failure is an optional platform result, not a required
    /// identification failure.  Implementors with a safe instruction sequence
    /// should override this; the default preserves the error as `None`.
    fn read_msr_safe(&self, msr: u32) -> Option<u64> {
        self.read_msr(msr).ok()
    }

    /// `wrmsrq_safe`: optional writes report failure to the caller rather
    /// than being hidden by the producer.
    fn write_msr_safe(&self, msr: u32, value: u64) -> Result<(), PlatformError> {
        self.write_msr(msr, value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityError {
    FeatureOutOfRange(u32),
    MsrRead(u32),
    MsrWrite(u32),
    MissingPlatformFact(&'static str),
    Unsupported(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vendor {
    Intel = 0,
    Cyrix = 1,
    Amd = 2,
    Umc = 3,
    Centaur = 5,
    Transmeta = 7,
    Nsc = 8,
    Hygon = 9,
    Zhaoxin = 10,
    Vortex = 11,
    Unknown = 0xff,
}

impl Vendor {
    pub const fn id(self) -> u8 {
        self as u8
    }

    /// Match the vendor strings in the linker-ordered `cpu_devs` table.
    /// The register order is EBX, EDX, ECX, each little-endian.
    pub fn from_vendor_id(id: &[u8; 12]) -> Self {
        match id {
            b"GenuineIntel" => Self::Intel,
            b"CyrixInstead" => Self::Cyrix,
            b"AuthenticAMD" => Self::Amd,
            b"UMC UMC UMC " => Self::Umc,
            b"CentaurHauls" => Self::Centaur,
            b"GenuineTMx86" | b"TransmetaCPU" => Self::Transmeta,
            b"Geode by NSC" => Self::Nsc,
            b"HygonGenuine" => Self::Hygon,
            b"  Shanghai  " => Self::Zhaoxin,
            b"Vortex86 SoC" => Self::Vortex,
            _ => Self::Unknown,
        }
    }
}

/// The modeled `cpuinfo_x86` fields which affect capability production and
/// MODALIAS.  The first 22 words are capabilities; the final two are bug
/// words and are intentionally not formatted as CPU features.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuInfo {
    pub vendor: Vendor,
    pub family: u8,
    pub model: u8,
    pub stepping: u8,
    pub cpuid_level: i32,
    pub extended_cpuid_level: u32,
    pub x86_power: u32,
    pub microcode: u32,
    pub microcode_known: bool,
    pub capability: [u32; CAPABILITY_WORDS],
}

impl CpuInfo {
    pub const fn new() -> Self {
        Self {
            vendor: Vendor::Unknown,
            family: 4,
            model: 0,
            stepping: 0,
            cpuid_level: -1,
            extended_cpuid_level: 0,
            x86_power: 0,
            microcode: 0,
            microcode_known: false,
            capability: [0; CAPABILITY_WORDS],
        }
    }

    pub fn has(&self, feature: u32) -> bool {
        let feature = feature as usize;
        feature < MAX_FEATURE_BITS && self.capability[feature / 32] & (1u32 << (feature % 32)) != 0
    }

    pub fn set(&mut self, feature: u32) -> Result<(), CapabilityError> {
        set_bit(&mut self.capability, feature)
    }

    pub fn clear(&mut self, feature: u32) -> Result<(), CapabilityError> {
        clear_bit(&mut self.capability, feature)
    }
}

impl Default for CpuInfo {
    fn default() -> Self {
        Self::new()
    }
}

fn set_bit(words: &mut [u32; CAPABILITY_WORDS], feature: u32) -> Result<(), CapabilityError> {
    let index = feature as usize;
    if index >= MAX_FEATURE_BITS {
        return Err(CapabilityError::FeatureOutOfRange(feature));
    }
    words[index / 32] |= 1u32 << (index % 32);
    Ok(())
}

fn clear_bit(words: &mut [u32; CAPABILITY_WORDS], feature: u32) -> Result<(), CapabilityError> {
    let index = feature as usize;
    if index >= MAX_FEATURE_BITS {
        return Err(CapabilityError::FeatureOutOfRange(feature));
    }
    words[index / 32] &= !(1u32 << (index % 32));
    Ok(())
}

fn mask_has(words: &[u32; CAPABILITY_WORDS], feature: u32) -> bool {
    let index = feature as usize;
    index < MAX_FEATURE_BITS && words[index / 32] & (1u32 << (index % 32)) != 0
}

/// Global `cpu_caps_set`/`cpu_caps_cleared` masks.  Forced set is applied
/// after forced clear in `apply_forced_caps`, including when both name the
/// same feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForcedCaps {
    pub set: [u32; CAPABILITY_WORDS],
    pub cleared: [u32; CAPABILITY_WORDS],
}

impl ForcedCaps {
    pub const fn new() -> Self {
        Self {
            set: [0; CAPABILITY_WORDS],
            cleared: [0; CAPABILITY_WORDS],
        }
    }

    pub fn force(&mut self, feature: u32) -> Result<(), CapabilityError> {
        set_bit(&mut self.set, feature)
    }

    pub fn clear(&mut self, feature: u32) -> Result<(), CapabilityError> {
        let mut disable = [0u32; CAPABILITY_WORDS];
        dependency_closure(&mut disable, feature)?;
        for (i, value) in disable.iter().enumerate() {
            self.cleared[i] |= *value;
        }
        Ok(())
    }

    pub fn apply(&self, info: &mut CpuInfo) {
        for i in 0..CAPABILITY_WORDS {
            info.capability[i] = (info.capability[i] & !self.cleared[i]) | self.set[i];
        }
    }
}

impl Default for ForcedCaps {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
struct Dependency {
    feature: u32,
    depends: u32,
}

use feature as f;

/// `cpuid_deps[]` from the pinned `cpuid-deps.c`, in table order.  The
/// transitive loop is intentional: clearing XSAVE also removes AVX-dependent
/// features and then their dependents.
static DEPENDENCIES: &[Dependency] = &[
    Dependency {
        feature: f::FXSR,
        depends: f::FPU,
    },
    Dependency {
        feature: f::XSAVEOPT,
        depends: f::XSAVE,
    },
    Dependency {
        feature: f::XSAVEC,
        depends: f::XSAVE,
    },
    Dependency {
        feature: f::XSAVES,
        depends: f::XSAVE,
    },
    Dependency {
        feature: f::AVX,
        depends: f::XSAVE,
    },
    Dependency {
        feature: f::PKU,
        depends: f::XSAVE,
    },
    Dependency {
        feature: f::MPX,
        depends: f::XSAVE,
    },
    Dependency {
        feature: f::XGETBV1,
        depends: f::XSAVE,
    },
    Dependency {
        feature: f::APX,
        depends: f::XSAVE,
    },
    Dependency {
        feature: f::CMOV,
        depends: f::FXSR,
    },
    Dependency {
        feature: f::MMX,
        depends: f::FXSR,
    },
    Dependency {
        feature: f::MMXEXT,
        depends: f::MMX,
    },
    Dependency {
        feature: f::FXSR_OPT,
        depends: f::FXSR,
    },
    Dependency {
        feature: f::XSAVE,
        depends: f::FXSR,
    },
    Dependency {
        feature: f::XMM,
        depends: f::FXSR,
    },
    Dependency {
        feature: f::XMM2,
        depends: f::XMM,
    },
    Dependency {
        feature: f::XMM3,
        depends: f::XMM2,
    },
    Dependency {
        feature: f::XMM4_1,
        depends: f::XMM2,
    },
    Dependency {
        feature: f::XMM4_2,
        depends: f::XMM2,
    },
    Dependency {
        feature: f::XMM3,
        depends: f::XMM2,
    },
    Dependency {
        feature: f::PCLMULQDQ,
        depends: f::XMM2,
    },
    Dependency {
        feature: f::SSSE3,
        depends: f::XMM2,
    },
    Dependency {
        feature: f::F16C,
        depends: f::XMM2,
    },
    Dependency {
        feature: f::AES,
        depends: f::XMM2,
    },
    Dependency {
        feature: f::SHA_NI,
        depends: f::XMM2,
    },
    Dependency {
        feature: f::GFNI,
        depends: f::XMM2,
    },
    Dependency {
        feature: f::AVX_VNNI,
        depends: f::AVX,
    },
    Dependency {
        feature: f::FMA,
        depends: f::AVX,
    },
    Dependency {
        feature: f::VAES,
        depends: f::AVX,
    },
    Dependency {
        feature: f::VPCLMULQDQ,
        depends: f::AVX,
    },
    Dependency {
        feature: f::AVX2,
        depends: f::AVX,
    },
    Dependency {
        feature: f::AVX512F,
        depends: f::AVX,
    },
    Dependency {
        feature: f::AVX512IFMA,
        depends: f::AVX512F,
    },
    Dependency {
        feature: f::AVX512PF,
        depends: f::AVX512F,
    },
    Dependency {
        feature: f::AVX512ER,
        depends: f::AVX512F,
    },
    Dependency {
        feature: f::AVX512CD,
        depends: f::AVX512F,
    },
    Dependency {
        feature: f::AVX512DQ,
        depends: f::AVX512F,
    },
    Dependency {
        feature: f::AVX512BW,
        depends: f::AVX512F,
    },
    Dependency {
        feature: f::AVX512VL,
        depends: f::AVX512F,
    },
    Dependency {
        feature: f::AVX512VBMI,
        depends: f::AVX512F,
    },
    Dependency {
        feature: f::AVX512_VBMI2,
        depends: f::AVX512VL,
    },
    Dependency {
        feature: f::AVX512_VNNI,
        depends: f::AVX512VL,
    },
    Dependency {
        feature: f::AVX512_BITALG,
        depends: f::AVX512VL,
    },
    Dependency {
        feature: f::AVX512_4VNNIW,
        depends: f::AVX512F,
    },
    Dependency {
        feature: f::AVX512_4FMAPS,
        depends: f::AVX512F,
    },
    Dependency {
        feature: f::AVX512_VPOPCNTDQ,
        depends: f::AVX512F,
    },
    Dependency {
        feature: f::AVX512_VP2INTERSECT,
        depends: f::AVX512VL,
    },
    Dependency {
        feature: f::CQM_OCCUP_LLC,
        depends: f::CQM_LLC,
    },
    Dependency {
        feature: f::CQM_MBM_TOTAL,
        depends: f::CQM_LLC,
    },
    Dependency {
        feature: f::CQM_MBM_LOCAL,
        depends: f::CQM_LLC,
    },
    Dependency {
        feature: f::BMEC,
        depends: f::CQM_MBM_TOTAL,
    },
    Dependency {
        feature: f::BMEC,
        depends: f::CQM_MBM_LOCAL,
    },
    Dependency {
        feature: f::SDCIAE,
        depends: f::CAT_L3,
    },
    Dependency {
        feature: f::AVX512_BF16,
        depends: f::AVX512VL,
    },
    Dependency {
        feature: f::AVX512_FP16,
        depends: f::AVX512BW,
    },
    Dependency {
        feature: f::ENQCMD,
        depends: f::XSAVES,
    },
    Dependency {
        feature: f::PER_THREAD_MBA,
        depends: f::MBA,
    },
    Dependency {
        feature: f::SGX_LC,
        depends: f::SGX,
    },
    Dependency {
        feature: f::SGX1,
        depends: f::SGX,
    },
    Dependency {
        feature: f::SGX2,
        depends: f::SGX1,
    },
    Dependency {
        feature: f::SGX_EUPDATESVN,
        depends: f::SGX1,
    },
    Dependency {
        feature: f::SGX_EDECCSSA,
        depends: f::SGX1,
    },
    Dependency {
        feature: f::XFD,
        depends: f::XSAVES,
    },
    Dependency {
        feature: f::XFD,
        depends: f::XGETBV1,
    },
    Dependency {
        feature: f::AMX_TILE,
        depends: f::XFD,
    },
    Dependency {
        feature: f::AMX_FP16,
        depends: f::AMX_TILE,
    },
    Dependency {
        feature: f::AMX_BF16,
        depends: f::AMX_TILE,
    },
    Dependency {
        feature: f::AMX_INT8,
        depends: f::AMX_TILE,
    },
    Dependency {
        feature: f::SHSTK,
        depends: f::XSAVES,
    },
    Dependency {
        feature: f::FRED,
        depends: f::LKGS,
    },
    Dependency {
        feature: f::SPEC_CTRL_SSBD,
        depends: f::SPEC_CTRL,
    },
    Dependency {
        feature: f::LASS,
        depends: f::SMAP,
    },
    Dependency {
        feature: f::INVLPGB,
        depends: f::PCID,
    },
];

/// Build the transitive disable set used by both `clear_cpu_cap` and
/// `setup_clear_cpu_cap`.
fn dependency_closure(
    disable: &mut [u32; CAPABILITY_WORDS],
    feature: u32,
) -> Result<(), CapabilityError> {
    set_bit(disable, feature)?;
    loop {
        let mut changed = false;
        for dep in DEPENDENCIES {
            if mask_has(disable, dep.depends) && !mask_has(disable, dep.feature) {
                set_bit(disable, dep.feature)?;
                changed = true;
            }
        }
        if !changed {
            return Ok(());
        }
    }
}

/// `clear_cpu_cap(c, feature)`: clear the feature and its transitive
/// dependents in this CPU's array, without changing global forced masks.
pub fn clear_cpu_cap(info: &mut CpuInfo, feature: u32) -> Result<(), CapabilityError> {
    let mut disable = [0u32; CAPABILITY_WORDS];
    dependency_closure(&mut disable, feature)?;
    for (i, value) in disable.iter().enumerate() {
        info.capability[i] &= !*value;
    }
    Ok(())
}

/// Return unmet dependency pairs without changing the array.  This is the
/// data needed by `check_cpufeature_deps`' warning path; warning rendering
/// remains a caller/logging concern.
pub fn unmet_dependencies(
    info: &CpuInfo,
    out: &mut [(u32, u32)],
) -> Result<usize, CapabilityError> {
    let mut n = 0usize;
    for dep in DEPENDENCIES {
        if info.has(dep.feature) && !info.has(dep.depends) {
            if n == out.len() {
                return Err(CapabilityError::Unsupported("dependency warning capacity"));
            }
            out[n] = (dep.feature, dep.depends);
            n += 1;
        }
    }
    Ok(n)
}

#[derive(Clone, Copy)]
enum Register {
    Eax,
    Ebx,
    Ecx,
    Edx,
}

#[derive(Clone, Copy)]
struct ScatteredBit {
    feature: u32,
    reg: Register,
    bit: u8,
    level: u32,
    subleaf: u32,
}

macro_rules! scattered {
    ($feature:ident, $reg:ident, $bit:expr, $level:expr, $subleaf:expr) => {
        ScatteredBit {
            feature: f::$feature,
            reg: Register::$reg,
            bit: $bit,
            level: $level,
            subleaf: $subleaf,
        }
    };
}

/// `cpuid_bits[]` from `scattered.c`, including its level/subleaf gates.
static SCATTERED: &[ScatteredBit] = &[
    scattered!(APERFMPERF, Ecx, 0, 0x0000_0006, 0),
    scattered!(EPB, Ecx, 3, 0x0000_0006, 0),
    scattered!(INTEL_PPIN, Ebx, 0, 0x0000_0007, 1),
    scattered!(MSR_IMM, Ecx, 5, 0x0000_0007, 1),
    scattered!(APX, Edx, 21, 0x0000_0007, 1),
    scattered!(RRSBA_CTRL, Edx, 2, 0x0000_0007, 2),
    scattered!(BHI_CTRL, Edx, 4, 0x0000_0007, 2),
    scattered!(CQM_LLC, Edx, 1, 0x0000_000f, 0),
    scattered!(CQM_OCCUP_LLC, Edx, 0, 0x0000_000f, 1),
    scattered!(CQM_MBM_TOTAL, Edx, 1, 0x0000_000f, 1),
    scattered!(CQM_MBM_LOCAL, Edx, 2, 0x0000_000f, 1),
    scattered!(CAT_L3, Ebx, 1, 0x0000_0010, 0),
    scattered!(CAT_L2, Ebx, 2, 0x0000_0010, 0),
    scattered!(MBA, Ebx, 3, 0x0000_0010, 0),
    scattered!(CDP_L3, Ecx, 2, 0x0000_0010, 1),
    scattered!(CDP_L2, Ecx, 2, 0x0000_0010, 2),
    scattered!(PER_THREAD_MBA, Ecx, 0, 0x0000_0010, 3),
    scattered!(SGX1, Eax, 0, 0x0000_0012, 0),
    scattered!(SGX2, Eax, 1, 0x0000_0012, 0),
    scattered!(SGX_EUPDATESVN, Eax, 10, 0x0000_0012, 0),
    scattered!(SGX_EDECCSSA, Eax, 11, 0x0000_0012, 0),
    scattered!(OVERFLOW_RECOV, Ebx, 0, 0x8000_0007, 0),
    scattered!(SUCCOR, Ebx, 1, 0x8000_0007, 0),
    scattered!(SMCA, Ebx, 3, 0x8000_0007, 0),
    scattered!(HW_PSTATE, Edx, 7, 0x8000_0007, 0),
    scattered!(CPB, Edx, 9, 0x8000_0007, 0),
    scattered!(PROC_FEEDBACK, Edx, 11, 0x8000_0007, 0),
    scattered!(AMD_FAST_CPPC, Edx, 15, 0x8000_0007, 0),
    scattered!(CPPC_PERF_PRIO, Edx, 16, 0x8000_0007, 0),
    scattered!(MBA, Ebx, 6, 0x8000_0008, 0),
    scattered!(X2AVIC_EXT, Ecx, 6, 0x8000_000a, 0),
    scattered!(COHERENCY_SFW_NO, Ebx, 31, 0x8000_001f, 0),
    scattered!(SMBA, Ebx, 2, 0x8000_0020, 0),
    scattered!(BMEC, Ebx, 3, 0x8000_0020, 0),
    scattered!(ABMC, Ebx, 5, 0x8000_0020, 0),
    scattered!(SDCIAE, Ebx, 6, 0x8000_0020, 0),
    scattered!(AMD_WORKLOAD_CLASS, Eax, 22, 0x8000_0021, 0),
    scattered!(TSA_SQ_NO, Ecx, 1, 0x8000_0021, 0),
    scattered!(TSA_L1_NO, Ecx, 2, 0x8000_0021, 0),
    scattered!(TSA_FILL_NO, Ecx, 7, 0x8000_0021, 0),
    scattered!(BTB_CTX_ISOLATION, Ecx, 8, 0x8000_0021, 0),
    scattered!(PERFMON_V2, Eax, 0, 0x8000_0022, 0),
    scattered!(AMD_LBR_V2, Eax, 1, 0x8000_0022, 0),
    scattered!(AMD_LBR_PMC_FREEZE, Eax, 2, 0x8000_0022, 0),
    scattered!(AMD_HTR_CORES, Eax, 30, 0x8000_0026, 0),
];

fn detect_identity<P: Platform>(platform: &P, info: &mut CpuInfo) {
    let l0 = platform.cpuid(0, 0);
    info.cpuid_level = l0[0] as i32;
    let mut vendor = [0u8; 12];
    vendor[0..4].copy_from_slice(&l0[1].to_le_bytes());
    vendor[4..8].copy_from_slice(&l0[3].to_le_bytes());
    vendor[8..12].copy_from_slice(&l0[2].to_le_bytes());
    info.vendor = Vendor::from_vendor_id(&vendor);
    info.family = 4;
    info.model = 0;
    info.stepping = 0;
    if info.cpuid_level >= 1 {
        let sig = platform.cpuid(1, 0)[0];
        let base_family = (sig >> 8) & 0xf;
        info.family = if base_family == 0xf {
            (base_family + ((sig >> 20) & 0xff)) as u8
        } else {
            base_family as u8
        };
        let base_model = (sig >> 4) & 0xf;
        info.model = if info.family >= 6 {
            (base_model | (((sig >> 16) & 0xf) << 4)) as u8
        } else {
            base_model as u8
        };
        info.stepping = (sig & 0xf) as u8;
    }
}

fn init_speculation_control(info: &mut CpuInfo) -> Result<(), CapabilityError> {
    if info.has(f::SPEC_CTRL) {
        info.set(f::IBRS)?;
        info.set(f::IBPB)?;
        info.set(f::MSR_SPEC_CTRL)?;
    }
    if info.has(f::INTEL_STIBP) {
        info.set(f::STIBP)?;
    }
    if info.has(f::SPEC_CTRL_SSBD) || info.has(f::VIRT_SSBD) {
        info.set(f::SSBD)?;
    }
    if info.has(f::AMD_IBRS) {
        info.set(f::IBRS)?;
        info.set(f::MSR_SPEC_CTRL)?;
    }
    if info.has(f::AMD_IBPB) {
        info.set(f::IBPB)?;
    }
    if info.has(f::AMD_STIBP) {
        info.set(f::STIBP)?;
        info.set(f::MSR_SPEC_CTRL)?;
    }
    if info.has(f::AMD_SSBD) {
        info.set(f::SSBD)?;
        info.set(f::MSR_SPEC_CTRL)?;
        clear_cpu_cap(info, f::VIRT_SSBD)?;
    }
    Ok(())
}

fn init_scattered<P: Platform>(platform: &P, info: &mut CpuInfo) -> Result<(), CapabilityError> {
    for bit in SCATTERED {
        let max_level = platform.cpuid(bit.level & 0xffff_0000, 0)[0];
        if max_level < bit.level || max_level > (bit.level | 0xffff) {
            continue;
        }
        let regs = platform.cpuid(bit.level, bit.subleaf);
        let value = match bit.reg {
            Register::Eax => regs[0],
            Register::Ebx => regs[1],
            Register::Ecx => regs[2],
            Register::Edx => regs[3],
        };
        if value & (1u32 << bit.bit) != 0 {
            info.set(bit.feature)?;
        }
    }
    Ok(())
}

/// `get_cpu_cap`: collect whole raw registers into their pinned words, then
/// add scattered/speculation features and the x86-64 SYSFAST32 implication.
fn get_cpu_cap<P: Platform>(
    platform: &P,
    info: &mut CpuInfo,
    forced: &ForcedCaps,
) -> Result<(), CapabilityError> {
    if info.cpuid_level >= 1 {
        let regs = platform.cpuid(1, 0);
        info.capability[word::CPUID_1_ECX] = regs[2];
        info.capability[word::CPUID_1_EDX] = regs[3];
    }
    if info.cpuid_level >= 6 {
        info.capability[word::CPUID_6_EAX] = platform.cpuid(6, 0)[0];
    }
    if info.cpuid_level >= 7 {
        let regs = platform.cpuid(7, 0);
        info.capability[word::CPUID_7_0_EBX] = regs[1];
        info.capability[word::CPUID_7_ECX] = regs[2];
        info.capability[word::CPUID_7_EDX] = regs[3];
        if regs[0] >= 1 {
            info.capability[word::CPUID_7_1_EAX] = platform.cpuid(7, 1)[0];
        }
    }
    if info.cpuid_level >= 0x0d {
        info.capability[word::CPUID_D_1_EAX] = platform.cpuid(0x0d, 1)[0];
    }

    let extended = platform.cpuid(0x8000_0000, 0)[0];
    info.extended_cpuid_level = if extended & 0xffff_0000 == 0x8000_0000 {
        extended
    } else {
        0
    };
    if info.extended_cpuid_level >= 0x8000_0001 {
        let regs = platform.cpuid(0x8000_0001, 0);
        info.capability[word::CPUID_8000_0001_ECX] = regs[2];
        info.capability[word::CPUID_8000_0001_EDX] = regs[3];
    }
    if info.extended_cpuid_level >= 0x8000_0007 {
        info.x86_power = platform.cpuid(0x8000_0007, 0)[3];
    }
    if info.extended_cpuid_level >= 0x8000_0008 {
        info.capability[word::CPUID_8000_0008_EBX] = platform.cpuid(0x8000_0008, 0)[1];
    }
    if info.extended_cpuid_level >= 0x8000_000a {
        info.capability[word::CPUID_8000_000A_EDX] = platform.cpuid(0x8000_000a, 0)[3];
    }
    if info.extended_cpuid_level >= 0x8000_001f {
        info.capability[word::CPUID_8000_001F_EAX] = platform.cpuid(0x8000_001f, 0)[0];
    }
    if info.extended_cpuid_level >= 0x8000_0021 {
        info.capability[word::CPUID_8000_0021_EAX] = platform.cpuid(0x8000_0021, 0)[0];
    }

    init_scattered(platform, info)?;
    init_speculation_control(info)?;
    // This crate is the x86-64 payload mirror, so CONFIG_X86_64 is true.
    info.set(f::SYSFAST32)?;
    forced.apply(info);
    Ok(())
}

/// Collect identity and raw/scattered capabilities without vendor or late
/// boot canonicalization.  This is useful for low-level regressions; the
/// production entry point is `produce` below.
pub fn collect_raw<P: Platform>(platform: &P) -> Result<CpuInfo, CapabilityError> {
    let mut info = CpuInfo::new();
    detect_identity(platform, &mut info);
    get_cpu_cap(platform, &mut info, &ForcedCaps::new())?;
    Ok(info)
}

fn filter_cpuid_features(info: &mut CpuInfo) -> Result<(), CapabilityError> {
    if info.has(f::MWAIT) && info.cpuid_level < 5 {
        clear_cpu_cap(info, f::MWAIT)?;
    }
    if info.has(f::DCA) && info.cpuid_level < 9 {
        clear_cpu_cap(info, f::DCA)?;
    }
    if info.has(f::XSAVE) && info.cpuid_level < 0x0d {
        clear_cpu_cap(info, f::XSAVE)?;
    }
    Ok(())
}

/// Optional platform facts needed only by AMD paths which inspect microcode,
/// memory-encryption state, SNP probing, or LS_CFG.  Unknown facts are not
/// silently treated as false: the corresponding path returns an error.
#[derive(Clone, Copy, Debug)]
pub struct ProducerOptions {
    pub sme_me_mask: u64,
    pub sme_me_mask_known: bool,
    pub microcode: u32,
    pub microcode_known: bool,
    pub snp_probe: bool,
    pub snp_probe_known: bool,
    pub ls_cfg_read_ok: bool,
}

impl ProducerOptions {
    pub const fn unknown() -> Self {
        Self {
            sme_me_mask: 0,
            sme_me_mask_known: false,
            microcode: 0,
            microcode_known: false,
            snp_probe: false,
            snp_probe_known: false,
            ls_cfg_read_ok: false,
        }
    }
}

impl Default for ProducerOptions {
    fn default() -> Self {
        Self::unknown()
    }
}

fn force(info: &mut CpuInfo, forced: &mut ForcedCaps, feature: u32) -> Result<(), CapabilityError> {
    info.set(feature)?;
    forced.force(feature)
}

fn setup_clear(
    info: &mut CpuInfo,
    forced: &mut ForcedCaps,
    feature: u32,
) -> Result<(), CapabilityError> {
    clear_cpu_cap(info, feature)?;
    forced.clear(feature)
}

fn amd_early<P: Platform>(
    platform: &P,
    options: &ProducerOptions,
    info: &mut CpuInfo,
    forced: &mut ForcedCaps,
) -> Result<(), CapabilityError> {
    if info.vendor != Vendor::Amd {
        return Ok(());
    }
    if info.family >= 0xf {
        info.set(f::K8)?;
    }
    if !options.microcode_known {
        if let Some(value) = platform.read_msr_safe(0x8b) {
            info.microcode = value as u32;
            info.microcode_known = true;
        }
    } else {
        info.microcode = options.microcode;
        info.microcode_known = true;
    }
    if info.x86_power & (1 << 8) != 0 {
        info.set(f::CONSTANT_TSC)?;
        info.set(f::NONSTOP_TSC)?;
    }
    if info.x86_power & (1 << 12) != 0 {
        info.set(f::ACC_POWER)?;
    }
    if info.x86_power & (1 << 14) != 0 {
        info.set(f::RAPL)?;
    }
    // CONFIG_X86_64=y.
    info.set(f::SYSCALL32)?;
    if info.has(f::APIC) {
        if info.family > 0x16 {
            info.set(f::EXTD_APICID)?;
        } else if info.family >= 0xf {
            let value = platform.read_pci_config(0, 24, 0, 0x68);
            if (value >> 17) & 3 == 3 {
                info.set(f::EXTD_APICID)?;
            }
        }
    }
    info.set(f::VMMCALL)?;

    if info.has(f::SME) || info.has(f::SEV) {
        if !options.sme_me_mask_known {
            return Err(CapabilityError::MissingPlatformFact("sme_me_mask"));
        }
        let syscfg = platform
            .read_msr(0xc001_0010)
            .map_err(|_| CapabilityError::MsrRead(0xc001_0010))?;
        if syscfg & (1u64 << 23) == 0 {
            setup_clear(info, forced, f::SME)?;
            setup_clear(info, forced, f::SEV)?;
            setup_clear(info, forced, f::SEV_ES)?;
            setup_clear(info, forced, f::SEV_SNP)?;
        } else {
            if options.sme_me_mask == 0 {
                setup_clear(info, forced, f::SME)?;
            }
            let hwcr = platform
                .read_msr(0xc001_0015)
                .map_err(|_| CapabilityError::MsrRead(0xc001_0015))?;
            if hwcr & 1 == 0 {
                setup_clear(info, forced, f::SEV)?;
                setup_clear(info, forced, f::SEV_ES)?;
                setup_clear(info, forced, f::SEV_SNP)?;
            }
        }
    }
    Ok(())
}

fn amd_bsp<P: Platform>(
    _platform: &P,
    options: &ProducerOptions,
    info: &mut CpuInfo,
    forced: &mut ForcedCaps,
) -> Result<(), CapabilityError> {
    if info.vendor != Vendor::Amd {
        return Ok(());
    }
    // The high-level producer currently admits only AMD family 0x0f;
    // family-specific Zen and LS_CFG branches are deliberately not reached.
    if info.has(f::SEV_SNP) {
        let mitigated = !info.has(f::HYPERVISOR)
            && (info.has(f::ZEN3) || info.has(f::ZEN4) || info.has(f::RMPREAD));
        if mitigated {
            if !options.snp_probe_known {
                return Err(CapabilityError::MissingPlatformFact("snp_probe"));
            }
            if !options.snp_probe {
                setup_clear(info, forced, f::SEV_SNP)?;
            }
        } else {
            setup_clear(info, forced, f::SEV_SNP)?;
        }
    }

    // tsa_init for the admitted K8 path: hypervisors are excluded, and the
    // non-Zen5 branch forces the three TSA immunity capabilities.
    if !info.has(f::HYPERVISOR) && !info.has(f::ZEN5) {
        force(info, forced, f::TSA_SQ_NO)?;
        force(info, forced, f::TSA_L1_NO)?;
        force(info, forced, f::TSA_FILL_NO)?;
    }
    if info.has(f::GP_ON_USER_CPUID) {
        force(info, forced, f::CPUID_FAULT)?;
    }
    Ok(())
}

fn amd_init<P: Platform>(
    platform: &P,
    info: &mut CpuInfo,
    forced: &mut ForcedCaps,
) -> Result<(), CapabilityError> {
    if info.vendor != Vendor::Amd {
        return Ok(());
    }
    if info.family >= 0x10 {
        info.set(f::REP_GOOD)?;
    }
    if info.has(f::FSRM) {
        info.set(f::FSRS)?;
    }
    if info.family < 6 {
        clear_cpu_cap(info, f::MCE)?;
    }

    if info.family == 0x0f {
        let level = platform.cpuid(1, 0)[0];
        if (0x0f48..0x0f50).contains(&level) || level >= 0x0f58 {
            info.set(f::REP_GOOD)?;
        }
        if info.model < 0x14 && info.has(f::LAHF_LM) && !info.has(f::HYPERVISOR) {
            clear_cpu_cap(info, f::LAHF_LM)?;
            let msr = 0xc001_100d;
            if let Some(value) = platform.read_msr_safe(msr) {
                // The pinned safe write result is intentionally ignored.
                let _ = platform.write_msr_safe(msr, value & !(1u64 << 32));
            }
        }
        info.set(bug::SWAPGS_FENCE)?;
        if info.model > 0x41 || (info.model == 0x41 && info.stepping >= 2) {
            force(info, forced, bug::AMD_E400)?;
        }
    }
    if info.family >= 6 && !info.has(f::XSAVEERPTR) {
        info.set(bug::FXSAVE_LEAK)?;
    }

    if info.has(f::SVM) {
        let vm_cr = platform
            .read_msr(0xc001_0114)
            .map_err(|_| CapabilityError::MsrRead(0xc001_0114))?;
        if vm_cr & 0x10 != 0 {
            clear_cpu_cap(info, f::SVM)?;
        }
    }
    if !info.has(f::LFENCE_RDTSC) && info.has(f::XMM2) {
        let msr = 0xc001_1029;
        let value = platform
            .read_msr(msr)
            .map_err(|_| CapabilityError::MsrRead(msr))?;
        platform
            .write_msr(msr, value | (1u64 << 1))
            .map_err(|_| CapabilityError::MsrWrite(msr))?;
        info.set(f::LFENCE_RDTSC)?;
    }
    if info.family > 0x11 {
        info.set(f::ARAT)?;
    }
    if !info.has(f::THREE_DNOWPREFETCH) && (info.has(f::THREE_DNOW) || info.has(f::LM)) {
        info.set(f::THREE_DNOWPREFETCH)?;
    }
    if !info.has(f::XENPV) {
        info.set(bug::SYSRET_SS_ATTRS)?;
    }
    if info.has(f::IRPERF) {
        let msr = 0xc001_0015;
        let value = platform
            .read_msr(msr)
            .map_err(|_| CapabilityError::MsrRead(msr))?;
        platform
            .write_msr(msr, value | (1u64 << 30))
            .map_err(|_| CapabilityError::MsrWrite(msr))?;
    }
    if !info.has(f::NULL_SEL_CLR_BASE) {
        // Family 0x0f does not take the Zen2/ Zen4 behavior probe.
        info.set(bug::NULL_SEG)?;
    }
    if info.has(f::TCE) {
        let msr = 0xc000_0080;
        let value = platform
            .read_msr(msr)
            .map_err(|_| CapabilityError::MsrRead(msr))?;
        platform
            .write_msr(msr, value | (1u64 << 15))
            .map_err(|_| CapabilityError::MsrWrite(msr))?;
    }
    clear_cpu_cap(info, f::APIC_MSRS_FENCE)?;
    Ok(())
}

/// Parse the extended topology leaves and set XTOPOLOGY exactly when at
/// least one subleaf has a nonzero processor count and valid type.
fn init_topology<P: Platform>(platform: &P, info: &mut CpuInfo) -> Result<(), CapabilityError> {
    for (leaf, available) in [
        (0x1f, info.cpuid_level >= 0x1f),
        (0x8000_0026, info.extended_cpuid_level >= 0x8000_0026),
        (0x0b, info.cpuid_level >= 0x0b),
    ] {
        if !available {
            continue;
        }
        let mut subleaf = 0u32;
        let mut parsed = false;
        loop {
            let regs = platform.cpuid(leaf, subleaf);
            let processors = regs[1] & 0xffff;
            let kind = (regs[2] >> 8) & 0xff;
            if processors == 0 || kind == 0 {
                break;
            }
            parsed = true;
            subleaf = subleaf
                .checked_add(1)
                .ok_or(CapabilityError::Unsupported("topology subleaf overflow"))?;
        }
        if parsed {
            info.set(f::XTOPOLOGY)?;
            return Ok(());
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpectreV2Mode {
    None,
    Retpoline,
    Lfence,
    Ibrs,
    Eibrs,
    EibrsLfence,
    EibrsRetpoline,
}

/// Validated late-boot state which is not inferable from CPUID alone.  The
/// payload's existing mitigation window computes these values and supplies
/// them here; no final feature mask is accepted from the caller.
#[derive(Clone, Copy, Debug)]
pub struct LateBoot {
    pub spectre_v1_bug: bool,
    pub spectre_v2_bug: bool,
    pub swapgs_bug: bool,
    pub meltdown_bug: bool,
    pub spectre_v1_auto: bool,
    pub spectre_v2_mode: SpectreV2Mode,
    pub pti_selected: bool,
    pub osxsave_enabled: bool,
    pub xcompacted_enabled: bool,
}

impl LateBoot {
    pub const fn none() -> Self {
        Self {
            spectre_v1_bug: false,
            spectre_v2_bug: false,
            swapgs_bug: false,
            meltdown_bug: false,
            spectre_v1_auto: false,
            spectre_v2_mode: SpectreV2Mode::None,
            pti_selected: false,
            osxsave_enabled: false,
            xcompacted_enabled: false,
        }
    }
}

impl Default for LateBoot {
    fn default() -> Self {
        Self::none()
    }
}

fn apply_late_boot(
    info: &mut CpuInfo,
    forced: &mut ForcedCaps,
    late: LateBoot,
) -> Result<(), CapabilityError> {
    if late.pti_selected {
        force(info, forced, f::PTI)?;
    }
    if late.osxsave_enabled {
        force(info, forced, f::OSXSAVE)?;
    }
    if late.xcompacted_enabled {
        force(info, forced, f::XCOMPACTED)?;
    }

    if late.spectre_v1_bug && late.spectre_v1_auto {
        let smap_works = info.has(f::SMAP) && !late.meltdown_bug;
        if info.has(f::FSGSBASE) || !smap_works {
            if late.swapgs_bug && !late.pti_selected {
                force(info, forced, f::FENCE_SWAPGS_USER)?;
            }
            force(info, forced, f::FENCE_SWAPGS_KERNEL)?;
        }
    }

    if late.spectre_v2_bug {
        match late.spectre_v2_mode {
            SpectreV2Mode::None => {}
            SpectreV2Mode::Eibrs => {}
            SpectreV2Mode::Ibrs => force(info, forced, f::KERNEL_IBRS)?,
            SpectreV2Mode::Lfence | SpectreV2Mode::EibrsLfence => {
                force(info, forced, f::RETPOLINE_LFENCE)?;
                force(info, forced, f::RETPOLINE)?;
            }
            SpectreV2Mode::Retpoline | SpectreV2Mode::EibrsRetpoline => {
                force(info, forced, f::RETPOLINE)?;
            }
        }
        if matches!(
            late.spectre_v2_mode,
            SpectreV2Mode::Retpoline | SpectreV2Mode::Lfence | SpectreV2Mode::Ibrs
        ) {
            force(info, forced, f::RSB_CTXSW)?;
            force(info, forced, f::RSB_VMEXIT)?;
        }
    }
    Ok(())
}

/// Produce a boot CPU's canonical capability array.  The sequence follows
/// early identification, the final vendor/generic pass, and the late feature
/// changes supplied by the already validated boot windows.
pub fn produce<P: Platform>(
    platform: &P,
    options: &ProducerOptions,
    late: LateBoot,
) -> Result<CpuInfo, CapabilityError> {
    let mut forced = ForcedCaps::new();
    produce_with_forced(platform, options, late, &mut forced)
}

/// Variant for a secondary CPU identification pass.  Forced masks are
/// shared with the boot pass just as in Linux; the caller must provide the
/// boot pass's final masks and must not reuse this entry point concurrently.
pub fn produce_with_forced<P: Platform>(
    platform: &P,
    options: &ProducerOptions,
    late: LateBoot,
    forced: &mut ForcedCaps,
) -> Result<CpuInfo, CapabilityError> {
    let mut info = CpuInfo::new();
    detect_identity(platform, &mut info);
    if info.vendor != Vendor::Amd || info.family != 0x0f {
        // The generic raw collector above is vendor-independent, but the
        // vendor/family c_init canonicalization for other CPUs is not
        // silently replaced by the verified AMD K8 path or by an
        // uncanonicalized bitmap.  Those paths remain explicit obligations.
        return Err(CapabilityError::Unsupported("vendor/family c_init"));
    }
    get_cpu_cap(platform, &mut info, forced)?;

    // early_identify_cpu's forced capabilities and AMD early/BSP hooks.
    force(&mut info, forced, f::CPUID)?;
    amd_early(platform, options, &mut info, forced)?;
    filter_cpuid_features(&mut info)?;
    amd_bsp(platform, options, &mut info, forced)?;
    force(&mut info, forced, f::ALWAYS)?;
    // The family whitelist used by cpu_set_bug_bits for AMD 0x0f--0x12 and
    // the generic AMD row.  Other vendors retain their raw bug words here;
    // their vulnerability-specific late policy is an explicit open input.
    if info.vendor == Vendor::Amd {
        info.set(bug::SPECTRE_V1)?;
        info.set(bug::SPECTRE_V2)?;
        info.set(bug::SPECTRE_V2_USER)?;
    }
    // detect_nopl is a forced capability on x86-64.
    force(&mut info, forced, f::NOPL)?;

    // identify_cpu's final get_cpu_cap and generic/vendor canonicalization.
    get_cpu_cap(platform, &mut info, forced)?;
    init_topology(platform, &mut info)?;
    forced.apply(&mut info);
    info.set(f::APIC_MSRS_FENCE)?;
    amd_init(platform, &mut info, forced)?;
    filter_cpuid_features(&mut info)?;
    forced.apply(&mut info);
    apply_late_boot(&mut info, forced, late)?;
    forced.apply(&mut info);
    Ok(info)
}

/// SMP `boot_cpu_data` reduction: capability words are ANDed, while bug
/// words are replicated from the accumulated boot record to the secondary.
pub fn reduce_common(boot: &mut CpuInfo, secondary: &mut CpuInfo) {
    for i in 0..NCAPINTS {
        boot.capability[i] &= secondary.capability[i];
    }
    for i in NCAPINTS..CAPABILITY_WORDS {
        secondary.capability[i] |= boot.capability[i];
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatError {
    Overflow,
}

fn put_bytes(out: &mut [u8], len: &mut usize, bytes: &[u8]) -> Result<(), FormatError> {
    if bytes.len() > out.len().saturating_sub(*len) {
        return Err(FormatError::Overflow);
    }
    out[*len..*len + bytes.len()].copy_from_slice(bytes);
    *len += bytes.len();
    Ok(())
}

fn put_hex(out: &mut [u8], len: &mut usize, value: u32, width: usize) -> Result<(), FormatError> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    if width > out.len().saturating_sub(*len) {
        return Err(FormatError::Overflow);
    }
    for shift in (0..width).rev() {
        let digit = ((value >> (shift * 4)) & 0xf) as usize;
        out[*len] = HEX[digit];
        *len += 1;
    }
    Ok(())
}

/// `print_cpu_modalias` formatting, including its trailing newline.  The
/// output buffer is normally 4096 bytes; all 704 possible feature indices
/// fit with the pinned prefix.
pub fn format_modalias(info: &CpuInfo, out: &mut [u8]) -> Result<usize, FormatError> {
    let mut len = 0usize;
    put_bytes(out, &mut len, b"cpu:type:x86,ven")?;
    put_hex(out, &mut len, info.vendor.id() as u32, 4)?;
    put_bytes(out, &mut len, b"fam")?;
    put_hex(out, &mut len, info.family as u32, 4)?;
    put_bytes(out, &mut len, b"mod")?;
    put_hex(out, &mut len, info.model as u32, 4)?;
    put_bytes(out, &mut len, b":feature:")?;
    for index in 0..MAX_CPU_FEATURES {
        if info.capability[index / 32] & (1u32 << (index % 32)) == 0 {
            continue;
        }
        // Linux reserves room for ",XXXX\n" including its C NUL before
        // every emission.  Keep that boundary check explicit.
        if len + 7 >= out.len() {
            return Err(FormatError::Overflow);
        }
        put_bytes(out, &mut len, b",")?;
        put_hex(out, &mut len, index as u32, 4)?;
    }
    put_bytes(out, &mut len, b"\n")?;
    Ok(len)
}
