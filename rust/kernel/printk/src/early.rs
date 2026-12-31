// SPDX-License-Identifier: GPL-2.0-only
//! Early `console_loglevel` and `ignore_loglevel` option handling.
//!
//! The pinned `do_early_param` handlers are `quiet_kernel`, `debug_kernel`,
//! `loglevel`, and `ignore_loglevel_setup`.  This module keeps their state
//! transitions and numeric-prefix rules separate from the payload's record
//! builders.  The payload uses [`scan`] for the early state pass and
//! [`scan_token`] at the C early-option site for ordered diagnostics.

use crate::{LogConsoleCfg, CONSOLE_LOGLEVEL_DEBUG, CONSOLE_LOGLEVEL_QUIET};
use cmdline::{parameq, NextArg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EarlyEvent {
    /// `loglevel` could not parse a value; the previous state is retained.
    MalformedLoglevel,
    /// `ignore_loglevel_setup` completed and emitted its informational record.
    IgnoreLoglevel,
}

/// Parse the numeric-prefix form used by `get_option` for `loglevel`.
///
/// The result is the C `int` value after the unsigned conversion and optional
/// negation.  On x86-64 the final conversion keeps the low 32 bits, including
/// the overflow and negative-overflow cases.  A missing digit is malformed;
/// trailing comma/hyphen text is accepted just as it is by `get_option`.
pub fn parse_get_option(input: &[u8]) -> Option<i32> {
    if input.is_empty() {
        return None;
    }
    let (negative, start) = if input[0] == b'-' {
        (true, 1)
    } else {
        (false, 0)
    };
    let (magnitude, _) = parse_unsigned_base0(&input[start..])?;
    let value = if negative {
        0u64.wrapping_sub(magnitude)
    } else {
        magnitude
    };
    Some(value as i32)
}

fn digit(byte: u8) -> Option<u32> {
    match byte {
        b'0'..=b'9' => Some(u32::from(byte - b'0')),
        b'a'..=b'f' => Some(u32::from(byte - b'a') + 10),
        b'A'..=b'F' => Some(u32::from(byte - b'A') + 10),
        _ => None,
    }
}

/// `simple_strtoull(..., base=0)` for the bounded command-line input.  The
/// returned byte count is the end-pointer delta; the value uses C's unsigned
/// overflow result (`ULLONG_MAX`).
fn parse_unsigned_base0(input: &[u8]) -> Option<(u64, usize)> {
    if input.is_empty() {
        return None;
    }
    let (base, prefix) = if input[0] == b'0' {
        if input.len() > 2
            && matches!(input[1], b'x' | b'X')
            && digit(input[2]).is_some_and(|value| value < 16)
        {
            (16u64, 2usize)
        } else {
            (8u64, 0usize)
        }
    } else {
        (10u64, 0usize)
    };
    let mut value = 0u64;
    let mut at = prefix;
    let mut digits = 0usize;
    while at < input.len() {
        let Some(digit) = digit(input[at]) else {
            break;
        };
        if digit as u64 >= base {
            break;
        }
        value = value
            .checked_mul(base)
            .and_then(|current| current.checked_add(u64::from(digit)))
            .unwrap_or(u64::MAX);
        digits += 1;
        at += 1;
    }
    if digits == 0 {
        None
    } else {
        Some((value, at))
    }
}

/// Apply one early option to `cfg`, returning the diagnostic event to emit at
/// the C early-option site.  Other early options are left to their handlers.
pub fn scan_token(
    param: &[u8],
    value: Option<&[u8]>,
    cfg: &mut LogConsoleCfg,
) -> Option<EarlyEvent> {
    if parameq(param, b"quiet") {
        cfg.console_loglevel = CONSOLE_LOGLEVEL_QUIET;
        return None;
    }
    if parameq(param, b"debug") {
        cfg.console_loglevel = CONSOLE_LOGLEVEL_DEBUG;
        return None;
    }
    if parameq(param, b"loglevel") {
        if let Some(value) = value.and_then(parse_get_option) {
            cfg.console_loglevel = value;
            return None;
        }
        return Some(EarlyEvent::MalformedLoglevel);
    }
    if parameq(param, b"ignore_loglevel") {
        cfg.ignore_loglevel = true;
        return Some(EarlyEvent::IgnoreLoglevel);
    }
    None
}

/// Scan an early command line in order, updating `cfg` and reporting events
/// with the state snapshot at each event.  A bare `--` ends this early pass.
pub fn scan(
    cmdline: &[u8],
    cfg: &mut LogConsoleCfg,
    mut on_event: impl FnMut(EarlyEvent, &LogConsoleCfg),
) {
    let mut args = NextArg::new(cmdline);
    while let Some(arg) = args.next_arg() {
        let param = args.param(&arg);
        let value = args.value(&arg);
        if value.is_none() && param == b"--" {
            break;
        }
        if let Some(event) = scan_token(param, value, cfg) {
            on_event(event, cfg);
        }
    }
}
