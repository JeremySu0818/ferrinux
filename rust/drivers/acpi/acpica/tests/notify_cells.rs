//! Host cells for ACPICA's Notify handler-list selection (`evmisc.c`).

use acpi_acpica::evmisc::{notify_handler_present, ACPI_MAX_SYS_NOTIFY};

#[test]
fn notify_requires_a_handler_on_the_selected_list() {
    assert!(!notify_handler_present(3, false, false, false));
    assert!(notify_handler_present(3, true, false, false));
    assert!(!notify_handler_present(0x80, true, false, false));
    assert!(notify_handler_present(0x80, false, true, false));
    assert!(notify_handler_present(3, false, false, true));
    assert!(notify_handler_present(0x80, false, false, true));
}

#[test]
fn notify_system_device_boundary_is_not_rounded() {
    assert!(notify_handler_present(
        ACPI_MAX_SYS_NOTIFY,
        true,
        false,
        false
    ));
    assert!(!notify_handler_present(
        ACPI_MAX_SYS_NOTIFY + 1,
        true,
        false,
        false
    ));
    assert!(notify_handler_present(
        ACPI_MAX_SYS_NOTIFY + 1,
        false,
        true,
        false
    ));
}
