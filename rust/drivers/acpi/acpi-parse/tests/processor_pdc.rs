//! _PDC handshake host cells (processor_pdc.c).

use acpi_parse::processor_pdc::*;

#[test]
fn pdc_buffer_layout() {
    let buf = PdcBuffer::acpi_set_pdc_bits(0x0000_0001);
    assert_eq!(buf.words, [ACPI_PDC_REVISION_ID, 1, 0x0000_0001]);
    assert_eq!(ACPI_PDC_REVISION_ID, 0x1);
    let list = acpi_processor_alloc_pdc(0x8000).expect("alloc");
    assert_eq!(list.buffer.words, [0x1, 1, 0x8000]);
}

#[test]
fn set_pdc_gates_and_evals() {
    // No arch PDC support: no eval.
    let mut called = false;
    assert!(!acpi_processor_set_pdc(true, false, 0, &mut |_| {
        called = true;
        true
    }));
    assert!(!called);
    // Supported: eval receives the built buffer.
    let mut seen: Option<[u32; 3]> = None;
    assert!(acpi_processor_set_pdc(true, true, 0x42, &mut |w| {
        seen = Some(w.try_into().unwrap());
        true
    }));
    assert_eq!(seen, Some([0x1, 1, 0x42]));
    // Missing handle: eval not called.
    let mut called = false;
    assert!(!acpi_processor_set_pdc(false, true, 0, &mut |_| {
        called = true;
        true
    }));
    assert!(!called);
    // Eval failure propagates.
    assert!(!acpi_processor_set_pdc(true, true, 0, &mut |_| false));
}

#[test]
fn vendor_gate_and_cap_bits_match_x86() {
    assert!(arch_has_acpi_pdc(b"GenuineIntel"));
    assert!(arch_has_acpi_pdc(b"CentaurHauls"));
    assert!(!arch_has_acpi_pdc(b"  Shanghai  "));
    assert!(!arch_has_acpi_pdc(b"AuthenticAMD"));

    // MWAIT supported: C_C1_FFH/C_C2C3_FFH remain; without MWAIT they clear.
    assert_eq!(arch_pdc_bits(1 << 3, 0, 0, false), 0x039a);
    assert_eq!(arch_pdc_bits(0, 0, 0, false), 0x009a);
    let est = arch_pdc_bits((1 << 7) | (1 << 3), 0, 0, false);
    assert_eq!(est, 0x039a | 0x0008 | 0x0002 | 0x0020 | 0x0800 | 0x0001);
    assert_ne!(arch_pdc_bits(1 << 3, 1 << 22, 0, false) & 0x0004, 0);
    assert_ne!(arch_pdc_bits(1 << 3, 0, 1 << 7, false) & 0x1000, 0);
    assert_eq!(arch_pdc_bits(1 << 3, 0, 0, true) & 0x0300, 0);
    assert_eq!(arch_pdc_bits(1 << 3, 0, 0, false) & 0x0300, 0x0300);
}
