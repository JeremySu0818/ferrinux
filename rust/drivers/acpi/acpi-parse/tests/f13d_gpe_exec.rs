//! F.13d host cells: the GPE-method EXEC posture (`eval_method_gpe`,
//! the `ACPI_IGNORE_RETURN_VALUE` context of evgpe.c:583-596) over
//! the LIVE fixture's `_GPE` methods, including the term-level
//! MethodData-call arm (real ACPICA parses a bare NameString term as
//! a method call — QEMU's `_E02` is `Call(\_SB_.CPUS.CSCN)`). Full
//! PRES-backed execution is in `cpu_hotplug_aml.rs`.

use acpi_parse::aml::{self, Namespace};
use acpi_parse::exec;

fn fixture_ns() -> Namespace<'static> {
    let t: &'static [u8] = Box::leak(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../../tests/fixtures/acpi/dsdt-2048.aml"
        ))
        .to_vec()
        .into_boxed_slice(),
    );
    let mut ns = Namespace::new();
    aml::parse_namespace(&t[36..], t[8], &mut ns).expect("parse");
    ns
}

fn find_method<'n>(
    ns: &'n Namespace<'static>,
    path: &str,
) -> &'n acpi_parse::aml::NsEntry<'static> {
    ns.iter()
        .find(|e| e.path_str() == path && matches!(e.kind, aml::Kind::Method))
        .expect(path)
}

/// `_GPE._E01` — an empty program: the GPE posture returns success
/// (unlike `eval_method_with`, whose `Return` is REQUIRED).
#[test]
fn e01_empty_body_executes_ok() {
    let ns = fixture_ns();
    let m = find_method(&ns, "_GPE._E01");
    let mut regs = exec::NoRegionOps;
    assert!(exec::eval_method_gpe(m, &ns, &mut regs).is_ok());
}

/// `_GPE._E02` still reaches the real CSCN call, but a caller without
/// SystemIO/mutex/notify seams must fail explicitly at the first Acquire.
/// The full PRES-backed execution is covered in `cpu_hotplug_aml.rs`.
#[test]
fn e02_cpu_scan_requires_region_ops() {
    let ns = fixture_ns();
    let m = find_method(&ns, "_GPE._E02");
    let mut regs = exec::NoRegionOps;
    assert_eq!(
        exec::eval_method_gpe(m, &ns, &mut regs).err(),
        Some(acpi_parse::AcpiErr::AmlUnsupportedRegion)
    );
}

/// The rooted MultiName resolution used by the call arm: the path
/// `\_SB_.CPUS.CSCN` must find the method (else the leg above would
/// hit AE_NOT_FOUND, which it provably does NOT).
#[test]
fn cpu_scan_device_exists_in_the_fixture() {
    let ns = fixture_ns();
    find_method(&ns, "_SB_.CPUS.CSCN");
    // 0 arguments, Serialized (flags = 0x08): a zero-arg call is
    // in the interpreter's call set; the gap is the BODY, not the
    // signature.
    let m = find_method(&ns, "_SB_.CPUS.CSCN");
    let (flags, _) = m.method().expect("method");
    assert_eq!(flags & 0x07, 0, "CSCN takes no arguments");
}
