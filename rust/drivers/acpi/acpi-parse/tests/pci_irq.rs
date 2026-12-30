//! Live `_PIC`/`_PRT` evaluation and nested routing-package decoding.

use acpi_parse::aml::Namespace;
use acpi_parse::exec::{self, ArgVal, RegionOps};
use acpi_parse::pci_irq::{PrtEntries, PrtEntry, PrtSource};
use acpi_parse::{checksum_ok, AcpiErr};

const FIX: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../tests/fixtures/acpi/"
);

struct Regs;

impl RegionOps for Regs {
    fn pci_cfg_read(&mut self, _adrs: &[u32], _reg: u64, _bits: u8) -> Result<u64, AcpiErr> {
        Err(AcpiErr::AmlUnsupportedRegion)
    }
    fn pci_cfg_write(
        &mut self,
        _adrs: &[u32],
        _reg: u64,
        _bits: u8,
        _val: u64,
    ) -> Result<(), AcpiErr> {
        Err(AcpiErr::AmlUnsupportedRegion)
    }
}

fn live_ns() -> Namespace<'static> {
    let bytes = std::fs::read(format!("{FIX}dsdt-2048.aml")).expect("fixture present");
    assert!(checksum_ok(&bytes));
    let rev = bytes[8];
    let body: &'static [u8] = Box::leak(bytes[36..].to_vec().into_boxed_slice());
    let mut ns = Namespace::new();
    acpi_parse::aml::parse_namespace(body, rev, &mut ns).expect("namespace parse");
    ns
}

#[test]
fn pic_model_selects_live_prt_packages() {
    let ns = live_ns();
    let rev = 1;
    let pic = ns.find("_PIC").expect("_PIC");
    let prt = ns.find("_SB_.PCI0._PRT").expect("_PRT");

    for (model, ahci, net) in [(0, b"LNKA", b"LNKG"), (1, b"GSIA", b"GSIG")] {
        let mut regs = Regs;
        let mut args = [ArgVal::Int(model)];
        exec::eval_method_invoke(pic, &mut args, &ns, &mut regs).expect("_PIC evaluation");
        assert_eq!(ns.read_runtime_int("PICF"), Some(model));

        let raw = exec::eval_method_package(prt, &mut [], &ns, &mut regs).expect("_PRT evaluation");
        let mut count = 0;
        for entry in PrtEntries::new(raw, rev).expect("outer package") {
            entry.expect("nested _PRT entry");
            count += 1;
        }
        assert_eq!(count, 128, "all nested entries decode exactly once");

        let ahci_entry = PrtEntries::new(raw, rev)
            .expect("outer package")
            .find(31, 1)
            .expect("AHCI lookup")
            .expect("AHCI _PRT entry");
        assert_eq!(ahci_entry.function, 0xffff);
        assert_eq!(ahci_entry.source_index, 0);
        assert_eq!(ahci_entry.source, PrtSource::LinkName(*ahci));

        let net_entry = PrtEntries::new(raw, rev)
            .expect("outer package")
            .find(16, 3)
            .expect("network lookup")
            .expect("network _PRT entry");
        assert_eq!(net_entry.source, PrtSource::LinkName(*net));
    }
}

#[test]
fn link_source_index_must_be_zero() {
    let entry = |source, source_index| PrtEntry {
        device: 31,
        function: 2,
        pin: 1,
        source,
        source_index,
    };
    assert!(entry(PrtSource::LinkName(*b"LNKA"), 0)
        .validate_link_allocation()
        .is_ok());
    assert!(entry(PrtSource::LinkName(*b"LNKA"), 1)
        .validate_link_allocation()
        .is_err());
    assert!(entry(PrtSource::LinkStr(b"\\_SB_.LNKA"), 1)
        .validate_link_allocation()
        .is_err());
    assert!(entry(PrtSource::Gsi, 24).validate_link_allocation().is_ok());
}

#[test]
fn namespace_integer_store_is_mutable() {
    // Name(FOO, Zero); Method(_TST, 0) { Store(One, FOO); Return(FOO) }
    let aml = [
        0x08, b'F', b'O', b'O', b'_', 0x00, // Name(FOO, Zero)
        0x14, 0x11, b'_', b'T', b'S', b'T', 0x00, // Method(_TST, 0)
        0x70, 0x01, b'F', b'O', b'O', b'_', // Store(One, FOO)
        0xa4, b'F', b'O', b'O', b'_', // Return(FOO)
    ];
    let mut ns = Namespace::new();
    acpi_parse::aml::parse_namespace(&aml, 1, &mut ns).expect("synthetic namespace");
    let method = ns.find("_TST").expect("_TST");
    let mut regs = Regs;
    let mut out = [0u8; 8];
    let value = exec::eval_method_with(method, &mut [], &ns, &mut regs, &mut out)
        .expect("store and return");
    assert!(matches!(value, exec::OutVal::Int(1)));
    assert_eq!(ns.read_runtime_int("FOO_"), Some(1));
}

#[test]
fn prt_pin_u64_max_returns_package_limit_without_overflow() {
    // Package(1) { Package(4) { 0x001f_ffff, u64::MAX, 0, 16 } }
    let raw = [
        0x01, // outer NumElements = 1
        0x12, 0x13, 0x04, // inner PackageOp, PkgLength=19, NumElements=4
        0x0c, 0xff, 0xff, 0x1f, 0x00, // Address = 0x001f_ffff
        0x0e, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, // Pin = u64::MAX
        0x00, // Source = Zero (GSI)
        0x0a, 16, // SourceIndex = 16
    ];
    let mut entries = PrtEntries::new(&raw, 2).expect("outer package");
    assert_eq!(entries.next(), Some(Err(AcpiErr::AmlPackageLimit)));
}
