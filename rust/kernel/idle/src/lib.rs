// SPDX-License-Identifier: GPL-2.0-only
//! Idle boot-override state shared by the x86 early parser and ACPI
//! processor consumers.
//!
//! The numeric values are the pinned `enum idle_boot_override` in
//! `arch/x86/include/asm/processor.h`: NO_OVERRIDE=0, HALT=1, NOMWAIT=2,
//! POLL=3.  `IdleState` also owns the scheduler's `cpu_idle_force_poll`
//! counter, because every valid `idle=poll` early parameter increments it.
//! Actual idle-routine selection and scheduler execution are separate work;
//! this crate does not claim them.

#![no_std]

pub const IDLE_NO_OVERRIDE: u8 = 0;
pub const IDLE_HALT: u8 = 1;
pub const IDLE_NOMWAIT: u8 = 2;
pub const IDLE_POLL: u8 = 3;

/// The observable action of one successful early `idle=` parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleAction {
    None,
    Poll,
}

/// Errors are distinct so a malformed option cannot hide counter overflow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleError {
    Invalid,
    PollOverflow,
}

/// `boot_option_idle_override` plus `cpu_idle_force_poll`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleState {
    pub boot_option_idle_override: u8,
    pub cpu_idle_force_poll: i32,
}

impl IdleState {
    pub const fn new() -> Self {
        Self {
            boot_option_idle_override: IDLE_NO_OVERRIDE,
            cpu_idle_force_poll: 0,
        }
    }

    /// Apply one early `idle=` value.  `None` represents a bare `idle`
    /// token (C passes NULL), while `Some(b"")` represents `idle=`.
    /// Invalid values and an unrepresentable poll-counter increment leave
    /// both fields unchanged.  The pinned command-line bound makes the
    /// latter unreachable; the checked operation keeps the safe API total.
    pub fn apply(&mut self, value: Option<&[u8]>) -> Result<IdleAction, IdleError> {
        let next_override = parse_idle_override(value)?;
        let next_poll = if next_override == IDLE_POLL {
            Some(
                self.cpu_idle_force_poll
                    .checked_add(1)
                    .ok_or(IdleError::PollOverflow)?,
            )
        } else {
            None
        };

        self.boot_option_idle_override = next_override;
        if let Some(next_poll) = next_poll {
            self.cpu_idle_force_poll = next_poll;
            Ok(IdleAction::Poll)
        } else {
            Ok(IdleAction::None)
        }
    }

    /// `disabled_by_idle_boot_param()` from processor_idle.c.
    pub fn disables_acpi_idle(&self) -> bool {
        disabled_by_idle_boot_param(self.boot_option_idle_override)
    }
}

impl Default for IdleState {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse the three exact, case-sensitive values accepted by `idle_setup`.
pub fn parse_idle_override(value: Option<&[u8]>) -> Result<u8, IdleError> {
    let value = value.ok_or(IdleError::Invalid)?;
    if value == b"poll" {
        Ok(IDLE_POLL)
    } else if value == b"halt" {
        Ok(IDLE_HALT)
    } else if value == b"nomwait" {
        Ok(IDLE_NOMWAIT)
    } else {
        Err(IdleError::Invalid)
    }
}

/// `disabled_by_idle_boot_param()` (drivers/acpi/processor_idle.c:69-73).
pub fn disabled_by_idle_boot_param(value: u8) -> bool {
    value == IDLE_POLL || value == IDLE_HALT
}
