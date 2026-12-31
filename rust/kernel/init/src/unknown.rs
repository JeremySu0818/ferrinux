// SPDX-License-Identifier: GPL-2.0-only
//! Boot-option argv/envp collection and unknown-option formatting.
//!
//! The arrays and limits mirror `init/main.c`: `argv_init` starts with
//! `"init"`, `envp_init` starts with `"HOME=/"` and `"TERM=linux"`, and
//! `CONFIG_INIT_ENV_ARG_LIMIT` is 32 in the pinned configuration. The module
//! does not allocate; the payload supplies the memblock buffer used for the
//! final unknown-options string.
//!
//! `InitOption` keeps the parsed name and value separate.  Its logical byte
//! representation is the string after `repair_env_string`: `name=value` for a
//! valued option and `name` for a bare option.  This lets the collector retain
//! slices of the immutable Rust command-line buffer without reproducing C's
//! destructive writes.  The payload still owns the command-line storage for
//! the entire boot.

use crate::known::{SetupParam, PARAMS, SETUPS};

pub const MAX_INIT_ARGS: usize = 32;
pub const MAX_INIT_ENVS: usize = 32;
const ARGV_LEN: usize = MAX_INIT_ARGS + 2;
const ENVP_LEN: usize = MAX_INIT_ENVS + 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormatError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InitOption<'a> {
    pub param: &'a [u8],
    pub value: Option<&'a [u8]>,
}

impl<'a> InitOption<'a> {
    pub const fn new(param: &'a [u8], value: Option<&'a [u8]>) -> Self {
        Self { param, value }
    }

    /// Length of `param` or `param=value`, excluding the terminating NUL.
    pub fn len(&self) -> usize {
        self.param.len() + self.value.map(|value| 1 + value.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Return one logical byte, or `None` at the C string terminator.
    fn byte_at(&self, index: usize) -> Option<u8> {
        if index < self.param.len() {
            return Some(self.param[index]);
        }
        let value_index = index - self.param.len();
        let value = self.value?;
        if value_index == 0 {
            Some(b'=')
        } else {
            value.get(value_index - 1).copied()
        }
    }

    /// Logical equality after the same `repair_env_string` operation.
    pub fn eq_logical(&self, other: &Self) -> bool {
        self.len() == other.len()
            && (0..self.len()).all(|index| self.byte_at(index) == other.byte_at(index))
    }

    /// `unknown_bootoption` computes `len = strlen(param)` before repairing
    /// the value separator.  Its envp duplicate test consequently compares
    /// only `name=` (plus any bytes before that separator), not the value.
    fn env_duplicate(&self, existing: &Self) -> bool {
        let compared = self.param.len() + 1;
        (0..compared).all(|index| self.byte_at(index) == existing.byte_at(index))
    }

    /// `strnchr(param, len, '.')` uses the pre-repair name length.  A dot in
    /// the value therefore does not make an option an unused module parameter.
    fn name_contains(&self, needle: u8) -> bool {
        self.param.contains(&needle)
    }

    /// `strstarts` over the repaired string, including its value.
    pub fn starts_with(&self, prefix: &[u8]) -> bool {
        prefix.len() <= self.len()
            && (0..prefix.len()).all(|index| self.byte_at(index) == Some(prefix[index]))
    }

    /// Write the C representation without its terminating NUL.
    pub fn write_to(&self, out: &mut [u8]) -> Result<usize, FormatError> {
        let mut at = 0usize;
        if out.len() < self.len() {
            return Err(FormatError);
        }
        out[..self.param.len()].copy_from_slice(self.param);
        at += self.param.len();
        if let Some(value) = self.value {
            out[at] = b'=';
            at += 1;
            out[at..at + value.len()].copy_from_slice(value);
            at += value.len();
        }
        Ok(at)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanicKind {
    Init,
    Env,
}

impl PanicKind {
    pub const fn name_bytes(self) -> &'static [u8] {
        match self {
            Self::Init => b"init",
            Self::Env => b"env",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanicLater<'a> {
    pub kind: PanicKind,
    pub option: InitOption<'a>,
}

/// The result of the name-level `parse_one`/`unknown_bootoption` decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootOptionClass {
    /// A `__param` or successfully recognized setup/early option.
    Known,
    /// A bootloader identifier or an unused module-style parameter.
    Ignore,
    /// An unknown bare option, appended to `argv_init`.
    Argv,
    /// An unknown valued option, appended to or replacing in `envp_init`.
    Env,
}

pub struct InitOptions<'a> {
    argv: [Option<InitOption<'a>>; ARGV_LEN],
    envp: [Option<InitOption<'a>>; ENVP_LEN],
    panic_later: Option<PanicLater<'a>>,
    ready: bool,
}

impl<'a> InitOptions<'a> {
    pub const fn new() -> Self {
        Self {
            argv: [None; ARGV_LEN],
            envp: [None; ENVP_LEN],
            panic_later: None,
            ready: false,
        }
    }

    /// Install the pinned default entries once. Repeated parser entry is
    /// idempotent, as in the one-time boot parse.
    pub fn init(&mut self) {
        if self.ready {
            return;
        }
        self.argv = [None; ARGV_LEN];
        self.envp = [None; ENVP_LEN];
        self.panic_later = None;
        self.argv[0] = Some(InitOption::new(b"init", None));
        self.envp[0] = Some(InitOption::new(b"HOME", Some(b"/")));
        self.envp[1] = Some(InitOption::new(b"TERM", Some(b"linux")));
        self.ready = true;
    }

    /// `init_setup`/`rdinit_setup` clear only argv entries after argv[0].
    /// In particular, the extra array slot at index `MAX_INIT_ARGS + 1` is not
    /// part of this loop in C.
    pub fn clear_argv(&mut self) {
        for entry in &mut self.argv[1..=MAX_INIT_ARGS] {
            *entry = None;
        }
    }

    /// `unknown_bootoption`'s argv insertion.  The C loop records overflow at
    /// index `MAX_INIT_ARGS` but continues to the first empty slot, so the
    /// overflowing token is still stored in the extra slot.
    fn push_unknown_argv(&mut self, option: InitOption<'a>) -> Result<(), PanicLater<'a>> {
        let mut overflow = false;
        let mut inserted = false;
        let mut i = 0usize;
        while i < self.argv.len() {
            if self.argv[i].is_none() {
                self.argv[i] = Some(option);
                inserted = true;
                break;
            }
            if i == MAX_INIT_ARGS {
                overflow = true;
            }
            i += 1;
        }
        let later = PanicLater {
            kind: PanicKind::Init,
            option,
        };
        if overflow || !inserted {
            self.panic_later = Some(later);
            return Err(later);
        }
        Ok(())
    }

    /// `unknown_bootoption`'s envp insertion, including exact duplicate
    /// replacement and its distinct overflow check after the duplicate test.
    fn push_unknown_env(&mut self, option: InitOption<'a>) -> Result<(), PanicLater<'a>> {
        let mut overflow = false;
        let mut inserted = false;
        let mut i = 0usize;
        while i < self.envp.len() {
            let Some(existing) = self.envp[i] else {
                self.envp[i] = Some(option);
                inserted = true;
                break;
            };
            if option.env_duplicate(&existing) {
                self.envp[i] = Some(option);
                inserted = true;
                break;
            }
            if i == MAX_INIT_ENVS {
                overflow = true;
            }
            i += 1;
        }
        let later = PanicLater {
            kind: PanicKind::Env,
            option,
        };
        if overflow || !inserted {
            self.panic_later = Some(later);
            return Err(later);
        }
        Ok(())
    }

    /// Append an unknown option using `unknown_bootoption`'s array rules.
    /// An existing `panic_later` suppresses all further insertions.
    pub fn push_unknown(
        &mut self,
        env: bool,
        option: InitOption<'a>,
    ) -> Result<(), PanicLater<'a>> {
        if self.panic_later.is_some() {
            return Ok(());
        }
        if env {
            self.push_unknown_env(option)
        } else {
            self.push_unknown_argv(option)
        }
    }

    /// `set_init_arg` for the after-`--` pass.  Unlike unknown argv insertion,
    /// this handler returns immediately when it records overflow and does not
    /// store the overflowing token in the extra slot.
    pub fn push_init_arg(&mut self, option: InitOption<'a>) -> Result<(), PanicLater<'a>> {
        if self.panic_later.is_some() {
            return Ok(());
        }
        let mut i = 0usize;
        while i < self.argv.len() {
            if self.argv[i].is_none() {
                self.argv[i] = Some(option);
                return Ok(());
            }
            if i == MAX_INIT_ARGS {
                let later = PanicLater {
                    kind: PanicKind::Init,
                    option,
                };
                self.panic_later = Some(later);
                return Err(later);
            }
            i += 1;
        }
        // The pinned arrays cannot reach this through the public operations
        // without first setting panic_later.  Keep a fail-loud state instead
        // of reproducing C's out-of-bounds read if that invariant is violated.
        let later = PanicLater {
            kind: PanicKind::Init,
            option,
        };
        self.panic_later = Some(later);
        Err(later)
    }

    pub fn panic_later(&self) -> Option<PanicLater<'a>> {
        self.panic_later
    }

    pub fn argv(&self) -> &[Option<InitOption<'a>>] {
        &self.argv
    }

    pub fn envp(&self) -> &[Option<InitOption<'a>>] {
        &self.envp
    }

    fn has_unknown(&self) -> bool {
        self.argv[1].is_some() || self.envp[2].is_some()
    }

    /// Iterate only up to the first NULL in each C array.  Flattening across a
    /// hole would incorrectly include entries hidden by `init_setup` clearing.
    fn unknown_options(&self) -> impl Iterator<Item = &InitOption<'a>> {
        self.argv[1..]
            .iter()
            .take_while(|entry| entry.is_some())
            .map(|entry| entry.as_ref().unwrap())
            .chain(
                self.envp[2..]
                    .iter()
                    .take_while(|entry| entry.is_some())
                    .map(|entry| entry.as_ref().unwrap()),
            )
    }

    /// Length including the leading spaces and final NUL, or `None` when the
    /// pinned early-return condition applies.
    pub fn unknown_len(&self) -> Option<usize> {
        if self.panic_later.is_some() || !self.has_unknown() {
            return None;
        }
        let mut len = 1usize; // null terminator
        for option in self.unknown_options() {
            len = len.wrapping_add(1);
            len = len.wrapping_add(option.len());
        }
        Some(len)
    }

    /// Format the unknown-options string, including its final NUL. The output
    /// buffer must be exactly `unknown_len()` bytes (or larger).
    pub fn write_unknown(&self, out: &mut [u8]) -> Result<usize, FormatError> {
        let len = self.unknown_len().ok_or(FormatError)?;
        if out.len() < len {
            return Err(FormatError);
        }
        let mut at = 0usize;
        for option in self.unknown_options() {
            if at >= out.len() {
                return Err(FormatError);
            }
            out[at] = b' ';
            at += 1;
            at += option.write_to(&mut out[at..])?;
        }
        if at >= out.len() {
            return Err(FormatError);
        }
        out[at] = 0;
        debug_assert_eq!(at + 1, len);
        Ok(at + 1)
    }
}

impl Default for InitOptions<'_> {
    fn default() -> Self {
        Self::new()
    }
}

fn dash_eq(a: u8, b: u8) -> bool {
    (if a == b'-' { b'_' } else { a }) == (if b == b'-' { b'_' } else { b })
}

fn param_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(&a, &b)| dash_eq(a, b))
}

fn setup_prefix_eq(option: &InitOption<'_>, prefix: &[u8]) -> bool {
    prefix.len() <= option.len()
        && (0..prefix.len()).all(|index| {
            option
                .byte_at(index)
                .is_some_and(|byte| dash_eq(byte, prefix[index]))
        })
}

fn is_sysctl_alias(param: &[u8]) -> bool {
    [
        &b"hardlockup_all_cpu_backtrace"[..],
        &b"hung_task_panic"[..],
        &b"numa_zonelist_order"[..],
        &b"softlockup_all_cpu_backtrace"[..],
    ]
    .contains(&param)
}

fn is_known_param(param: &[u8]) -> bool {
    PARAMS.iter().any(|name| param_eq(param, name))
}

/// Name-level equivalent of `obsolete_checksetup` for the pinned tables.
///
/// Early entries are decided by their delimiter exactly as in C.  A non-early
/// entry is recognized here as a known name; its handler's return value for a
/// malformed value is deliberately not inferred from the name table.  The
/// payload's actual handlers remain responsible for those semantics, and that
/// malformed-value parity is an open obligation.
fn setup_known(option: &InitOption<'_>) -> bool {
    let mut had_early_param = false;
    for SetupParam { text, early } in SETUPS {
        if !setup_prefix_eq(option, text) {
            continue;
        }
        if text == b"nofsgsbase" && (option.param.len() > text.len() || option.value.is_some()) {
            // x86_nofsgsbase_setup rejects every nonempty suffix after the
            // setup name.  The bare name succeeds; `=value` and a suffixed
            // name therefore fall through to unknown_bootoption.
            return false;
        }
        if (text == b"acpi_os_name=" || text == b"acpi_enforce_resources=")
            && option.value.is_some_and(|value| value.is_empty())
        {
            // Both pinned handlers return zero for an empty value and thus
            // fall through to unknown_bootoption.
            return false;
        }
        if *early {
            if matches!(option.byte_at(text.len()), None | Some(b'=')) {
                had_early_param = true;
            }
        } else {
            // A valid pinned setup handler returns nonzero.  Do not turn an
            // unimplemented malformed-value result into a silent unknown
            // option; the handler integration gate remains explicit.
            return true;
        }
    }
    had_early_param
}

/// Classify one token after `next_arg`, before the collector mutates any array.
/// The order mirrors `unknown_bootoption`: alias/known-param handling, repair,
/// bootloader identifiers, obsolete setup handling, then the dot filter.
pub fn classify_boot_option(param: &[u8], value: Option<&[u8]>) -> BootOptionClass {
    if is_sysctl_alias(param) || is_known_param(param) {
        return BootOptionClass::Known;
    }
    let option = InitOption::new(param, value);
    if option.starts_with(b"BOOT_IMAGE=") || option.starts_with(b"kexec") {
        return BootOptionClass::Ignore;
    }
    if setup_known(&option) {
        return BootOptionClass::Known;
    }
    if option.name_contains(b'.') {
        return BootOptionClass::Ignore;
    }
    if value.is_some() {
        BootOptionClass::Env
    } else {
        BootOptionClass::Argv
    }
}
