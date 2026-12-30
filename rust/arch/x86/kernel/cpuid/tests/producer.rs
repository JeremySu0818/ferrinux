use std::cell::RefCell;
use std::collections::BTreeMap;

use x86_cpuid::{bug, feature as f, format_modalias, produce, reduce_common, *};

// Keep the fixture operations explicit: this is a platform model, not a
// second implementation of the feature transformation under test.
struct MockPlatform {
    leaves: BTreeMap<(u32, u32), [u32; 4]>,
    msr: RefCell<BTreeMap<u32, u64>>,
    pci: u32,
}

impl MockPlatform {
    fn new(leaves: BTreeMap<(u32, u32), [u32; 4]>) -> Self {
        Self {
            leaves,
            msr: RefCell::new(BTreeMap::new()),
            pci: u32::MAX,
        }
    }
}

impl Platform for MockPlatform {
    fn cpuid(&self, leaf: u32, subleaf: u32) -> [u32; 4] {
        self.leaves.get(&(leaf, subleaf)).copied().unwrap_or([0; 4])
    }

    fn read_msr(&self, msr: u32) -> Result<u64, PlatformError> {
        Ok(self.msr.borrow().get(&msr).copied().unwrap_or(0))
    }

    fn write_msr(&self, msr: u32, value: u64) -> Result<(), PlatformError> {
        self.msr.borrow_mut().insert(msr, value);
        Ok(())
    }

    fn read_pci_config(&self, _bus: u8, _slot: u8, _func: u8, _reg: u8) -> u32 {
        self.pci
    }
}

fn put(leaves: &mut BTreeMap<(u32, u32), [u32; 4]>, leaf: u32, subleaf: u32, regs: [u32; 4]) {
    leaves.insert((leaf, subleaf), regs);
}

fn reference_leaves() -> BTreeMap<(u32, u32), [u32; 4]> {
    let mut leaves = BTreeMap::new();
    put(
        &mut leaves,
        0,
        0,
        [0x0d, 0x6874_7541, 0x444d_4163, 0x6974_6e65],
    );
    put(
        &mut leaves,
        1,
        0,
        [0x0006_0fb1, 0x0104_0800, 0x8000_2001, 0x178b_fbfd],
    );
    put(
        &mut leaves,
        0x8000_0000,
        0,
        [0x8000_000a, 0x6874_7541, 0x444d_4163, 0x6974_6e65],
    );
    put(
        &mut leaves,
        0x8000_0001,
        0,
        [0x0006_0fb1, 0, 0x0000_0007, 0x2193_fbfd],
    );
    put(
        &mut leaves,
        0x8000_0008,
        0,
        [0x0000_3028, 0, 0x0000_2003, 0],
    );
    put(&mut leaves, 0x8000_000a, 0, [1, 0x10, 0, 0]);
    // The pinned topology parser accepts subleaf 0 (SMT) and subleaf 1
    // (core), then stops at the empty subleaf 2.
    put(&mut leaves, 0x0b, 0, [0, 1, 0x0000_0100, 0]);
    put(&mut leaves, 0x0b, 1, [2, 4, 0x0000_0201, 0]);
    leaves
}

fn reference_late() -> LateBoot {
    LateBoot {
        spectre_v1_bug: true,
        spectre_v2_bug: true,
        swapgs_bug: false,
        meltdown_bug: false,
        spectre_v1_auto: true,
        spectre_v2_mode: SpectreV2Mode::Retpoline,
        pti_selected: false,
        osxsave_enabled: false,
        xcompacted_enabled: false,
    }
}

const REFERENCE_MODALIAS: &[u8] = b"cpu:type:x86,ven0002fam000Fmod006B:feature:,0000,0002,0003,0004,0005,0006,0007,0008,0009,000B,000C,000D,000E,000F,0010,0011,0013,0017,0018,0019,001A,001C,0020,0022,0023,0024,0025,0026,0027,0028,0029,002B,002C,002D,002E,002F,0030,0031,0034,0037,0038,003D,0064,006E,006F,0070,0074,0075,0076,0079,007A,0080,008D,009F,00C0,00C1,00C2,00C8,00ED,00F3,010F,0165,016C,0282\n";

#[test]
fn reference_leaves_produce_the_reference_modalias() {
    let platform = MockPlatform::new(reference_leaves());
    let info = produce(&platform, &ProducerOptions::unknown(), reference_late()).unwrap();
    assert_eq!(info.vendor, Vendor::Amd);
    assert_eq!((info.family, info.model, info.stepping), (0x0f, 0x6b, 1));
    assert!(info.has(f::XTOPOLOGY));
    assert!(info.has(f::EXTD_APICID)); // FFFFFFFF is the pinned PCI-read result.
    assert!(info.has(f::LFENCE_RDTSC));
    assert_eq!(platform.msr.borrow().get(&0xc001_1029), Some(&2));

    let mut out = [0u8; 4096];
    let n = format_modalias(&info, &mut out).unwrap();
    assert_eq!(&out[..n], REFERENCE_MODALIAS);
    assert_eq!(out[n], 0);
}

#[test]
fn raw_collection_preserves_reserved_bits_and_level_gates() {
    let platform = MockPlatform::new(reference_leaves());
    let info = collect_raw(&platform).unwrap();
    assert_eq!(info.capability[0], 0x178b_fbfd);
    assert_eq!(info.capability[1], 0x2193_fbfd);
    assert_eq!(info.capability[4], 0x8000_2001);
    assert_eq!(info.capability[6], 7);
    assert_eq!(info.capability[19], 0); // extended max is 0x8000000a
    assert_eq!(info.capability[20], 0);
    assert!(info.has(f::SYSFAST32));
    assert!(!info.has(f::XTOPOLOGY));
}

#[test]
fn dependency_clear_is_transitive_and_forced_set_wins() {
    let mut info = CpuInfo::new();
    for feature in [f::FPU, f::FXSR, f::XSAVE, f::AVX, f::AVX2, f::XSAVEOPT] {
        info.set(feature).unwrap();
    }
    clear_cpu_cap(&mut info, f::XSAVE).unwrap();
    assert!(!info.has(f::XSAVE));
    assert!(!info.has(f::AVX));
    assert!(!info.has(f::AVX2));
    assert!(!info.has(f::XSAVEOPT));
    assert!(info.has(f::FXSR));

    let mut forced = ForcedCaps::new();
    forced.clear(f::XSAVE).unwrap();
    forced.force(f::AVX).unwrap();
    forced.apply(&mut info);
    assert!(!info.has(f::XSAVE));
    assert!(info.has(f::AVX));
    assert!(!info.has(f::AVX2));
}

#[test]
fn speculation_implications_and_amd_ssbd_clear_virt_ssbd() {
    let mut leaves = BTreeMap::new();
    put(
        &mut leaves,
        0,
        0,
        [7, 0x6874_7541, 0x444d_4163, 0x6974_6e65],
    );
    put(&mut leaves, 1, 0, [0, 0, 0, 0]);
    // leaf 7 EDX: SPEC_CTRL, INTEL_STIBP and SPEC_CTRL_SSBD.
    put(
        &mut leaves,
        7,
        0,
        [0, 0, 0, (1 << 26) | (1 << 27) | (1 << 31)],
    );
    put(&mut leaves, 0x8000_0000, 0, [0x8000_0008, 0, 0, 0]);
    put(&mut leaves, 0x8000_0001, 0, [0, 0, 0, 0]);
    // leaf 0x80000008 EBX: AMD_SSBD and VIRT_SSBD.
    put(
        &mut leaves,
        0x8000_0008,
        0,
        [0, (1 << 24) | (1 << 25), 0, 0],
    );
    let platform = MockPlatform::new(leaves);
    let info = collect_raw(&platform).unwrap();
    assert!(info.has(f::IBRS));
    assert!(info.has(f::IBPB));
    assert!(info.has(f::STIBP));
    assert!(info.has(f::MSR_SPEC_CTRL));
    assert!(info.has(f::SSBD));
    assert!(!info.has(f::VIRT_SSBD));
}

#[test]
fn vendor_identity_and_smp_common_mask_are_distinct() {
    let mut boot = CpuInfo::new();
    boot.vendor = Vendor::Amd;
    boot.family = 0x0f;
    boot.model = 0x6b;
    boot.set(f::FPU).unwrap();
    boot.set(f::AVX).unwrap();
    boot.set(bug::SPECTRE_V1).unwrap();
    let mut secondary = boot;
    secondary.clear(f::AVX).unwrap();
    secondary.set(bug::DIV0).unwrap();
    reduce_common(&mut boot, &mut secondary);
    assert!(boot.has(f::FPU));
    assert!(!boot.has(f::AVX));
    assert!(secondary.has(bug::SPECTRE_V1));
    assert!(secondary.has(bug::DIV0));
}

#[test]
fn unsupported_vendor_c_init_is_explicit() {
    let mut leaves = reference_leaves();
    put(
        &mut leaves,
        0,
        0,
        [0x0d, 0x756e_6547, 0x6c65_746e, 0x4965_6e69],
    );
    let platform = MockPlatform::new(leaves);
    assert!(matches!(
        produce(&platform, &ProducerOptions::unknown(), reference_late()),
        Err(CapabilityError::Unsupported("vendor/family c_init"))
    ));
}

#[test]
fn topology_does_not_impose_an_artificial_subleaf_cap() {
    let mut leaves = reference_leaves();
    for subleaf in 0..65 {
        put(&mut leaves, 0x0b, subleaf, [1, 1, 0x0000_0100, 0]);
    }
    put(&mut leaves, 0x0b, 65, [0, 0, 0, 0]);
    let platform = MockPlatform::new(leaves);
    let info = produce(&platform, &ProducerOptions::unknown(), reference_late()).unwrap();
    assert!(info.has(f::XTOPOLOGY));
}

#[test]
fn formatter_uses_uppercase_indices_and_trailing_newline() {
    let mut info = CpuInfo::new();
    info.vendor = Vendor::Amd;
    info.family = 0x0f;
    info.model = 0x6b;
    info.set(0).unwrap();
    info.set(0x002a).unwrap();
    info.set(MAX_CPU_FEATURES as u32 - 1).unwrap();
    let mut out = [0u8; 128];
    let n = format_modalias(&info, &mut out).unwrap();
    assert_eq!(
        &out[..n],
        b"cpu:type:x86,ven0002fam000Fmod006B:feature:,0000,002A,02BF\n"
    );
}
