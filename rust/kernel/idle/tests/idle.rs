// SPDX-License-Identifier: GPL-2.0-only

use kernel_idle::{
    disabled_by_idle_boot_param, parse_idle_override, IdleAction, IdleError, IdleState, IDLE_HALT,
    IDLE_NOMWAIT, IDLE_NO_OVERRIDE, IDLE_POLL,
};

#[test]
fn pinned_values_and_exact_parser() {
    assert_eq!(
        [IDLE_NO_OVERRIDE, IDLE_HALT, IDLE_NOMWAIT, IDLE_POLL],
        [0, 1, 2, 3]
    );
    assert_eq!(parse_idle_override(Some(b"poll")), Ok(IDLE_POLL));
    assert_eq!(parse_idle_override(Some(b"halt")), Ok(IDLE_HALT));
    assert_eq!(parse_idle_override(Some(b"nomwait")), Ok(IDLE_NOMWAIT));
    let invalid: [Option<&[u8]>; 4] = [
        None,
        Some(&b""[..]),
        Some(&b"Poll"[..]),
        Some(&b"unknown"[..]),
    ];
    for invalid in invalid {
        assert_eq!(parse_idle_override(invalid), Err(IdleError::Invalid));
    }
}

#[test]
fn state_updates_in_order_and_preserves_errors() {
    let mut state = IdleState::new();
    assert_eq!(state.apply(Some(b"poll")), Ok(IdleAction::Poll));
    assert_eq!(state.boot_option_idle_override, IDLE_POLL);
    assert_eq!(state.cpu_idle_force_poll, 1);
    assert_eq!(state.apply(Some(b"poll")), Ok(IdleAction::Poll));
    assert_eq!(state.cpu_idle_force_poll, 2);
    assert_eq!(state.apply(Some(b"nomwait")), Ok(IdleAction::None));
    assert_eq!(state.boot_option_idle_override, IDLE_NOMWAIT);
    assert_eq!(state.cpu_idle_force_poll, 2);
    assert_eq!(state.apply(Some(b"halt")), Ok(IdleAction::None));
    assert_eq!(state.boot_option_idle_override, IDLE_HALT);

    let before = state;
    assert!(state.apply(None).is_err());
    assert_eq!(state, before);
    assert!(state.apply(Some(b"bad")).is_err());
    assert_eq!(state, before);

    state.cpu_idle_force_poll = i32::MAX;
    let before = state;
    assert_eq!(state.apply(Some(b"poll")), Err(IdleError::PollOverflow));
    assert_eq!(state, before);
}

#[test]
fn acpi_idle_disable_predicate_uses_poll_or_halt_only() {
    assert!(!disabled_by_idle_boot_param(IDLE_NO_OVERRIDE));
    assert!(disabled_by_idle_boot_param(IDLE_HALT));
    assert!(!disabled_by_idle_boot_param(IDLE_NOMWAIT));
    assert!(disabled_by_idle_boot_param(IDLE_POLL));

    let mut state = IdleState::new();
    state.apply(Some(b"nomwait")).unwrap();
    assert!(!state.disables_acpi_idle());
    state.apply(Some(b"halt")).unwrap();
    assert!(state.disables_acpi_idle());
}
