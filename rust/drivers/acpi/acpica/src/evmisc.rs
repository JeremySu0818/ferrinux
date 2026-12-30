//! ACPICA notification handler-list admission (`evmisc.c`).
//!
//! `acpi_ev_queue_notify_request` selects the system list for values through
//! `ACPI_MAX_SYS_NOTIFY` and the device list above it.  A notification is
//! ignored only when neither the selected global list nor the selected
//! attached-object list has a handler.  The payload supplies the live handler
//! state; this small pure predicate keeps that list selection independent of
//! the later Linux `acpi_bus_notify` device-admission decision.

/// `ACPI_MAX_SYS_NOTIFY` (`include/acpi/actypes.h`).
pub const ACPI_MAX_SYS_NOTIFY: u32 = 0x7f;

/// Return whether the selected global or attached-object handler list can
/// accept `value`.
///
/// `local_handler` describes the attached object's handler for the selected
/// list, not a handler for both lists.  In particular, a system-only global
/// handler does not make a device notification eligible, and vice versa.
pub fn notify_handler_present(
    value: u32,
    global_system_handler: bool,
    global_device_handler: bool,
    local_handler: bool,
) -> bool {
    if value <= ACPI_MAX_SYS_NOTIFY {
        global_system_handler || local_handler
    } else {
        global_device_handler || local_handler
    }
}
