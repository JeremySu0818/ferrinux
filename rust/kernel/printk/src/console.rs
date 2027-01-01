// SPDX-License-Identifier: GPL-2.0-only
//! F.11b — the console registry (`kernel/printk/printk.c` console
//! subset + `kernel/printk/console_cmdline.h`).
//!
//! Mirrors, leg by leg (design `docs/design/f11b-console-lifecycle.md`
//! §2, every line verified against the pinned v7.3.9):
//! - `console_cmdline[]` / `preferred_console` /
//!   `console_set_on_cmdline` (printk.c:365-370, struct
//!   kernel/printk/console_cmdline.h:4-15);
//! - `set_user_specified` (:2547-2559) and
//!   `__add_preferred_console` (:2561-2608);
//! - `console_setup` (:2626-2690, `__setup("console=")`);
//! - `try_enable_preferred_console` (:3908-3949),
//!   `try_enable_default_console` (:3952-3966), `console_call_setup`
//!   (:3888-3900);
//! - `register_console` (:4066-4232) — the registration scan, the
//!   bootcon gates, the preferred-console enable chain, the
//!   CON_ENABLED/CON_CONSDEV transitions, the hlist insertion rules
//!   and the `con_printk` "enabled" event (internal.h:17-21);
//! - the CON_* flag bits (`include/linux/console.h:185-195`).
//!
//! Model notes (recorded deviations, design §3):
//! - C keys the already-registered scan on pointer identity
//!   (:4075-4078); this registry stores values and keys identity on
//!   `name` — the fixture family registers exactly one console per
//!   name, a second *distinct* console under a registered name is
//!   out of model (fail loud), and a same-name+index re-registration
//!   reproduces C's already-registered WARN leg as
//!   `ConsoleErr::AlreadyRegistered` (payload sentinel — a WARN must
//!   never pass silently here).
//! - The `struct console` function-pointer fields (write/setup/exit/
//!   match/device/...) are presence flags here; the payload's caller
//!   provides the setup/match dispatch closures (`RegHooks`), the
//!   same payload-shim pattern as the F.11a `F11_PNP_BUS` shims.
//!   `nbcon_alloc`/`nbcon_seq_force`/`nbcon_free` are reduced to the
//!   success transition + the `seq` state (the nbcon buffers and
//!   printer threads are recorded unmodeled);
//!   `console_sysfs_notify`, `printk_kthreads_check_locked`, SRCU
//!   and the console locks are recorded absent (single boot thread).
//! - `options`/`brl_options` char-pointers become inline byte arrays
//!   (fixed capacity, no allocation). The braille legs are
//!   fixture-dead (defconfig: no CONFIG_A11Y_BRAILLE_CONSOLE →
//!   `braille_set_options`/`_braille_register_console` are stubs).
//! - `get_init_console_seq`: the fixture reaches the
//!   `CON_PRINTBUFFER && !bootcon_registered` leg ⇒ `init_seq =
//!   syslog_seq`; `syslog_seq` is boot-pinned 0 (no userspace reader
//!   at this era) and carried here as `syslog_seq` state.

/// `MAX_CMDLINECONSOLES` (printk.c:365).
pub const MAX_CMDLINECONSOLES: usize = 8;
/// `console_cmdline.name[16]` / `console.name[16]`
/// (console_cmdline.h:6, console.h `struct console` :339).
pub const CONSOLE_NAME_SIZE: usize = 16;
/// `console_cmdline.devname[32]` (console_cmdline.h:8).
pub const CONSOLE_DEVNAME_SIZE: usize = 32;
/// Fixed registry capacity (the C hlist is a linked list; the
/// fixture registers ONE console; capacity exhaustion is fail-loud).
pub const MAX_CONSOLES: usize = 4;
/// `options` inline capacity (fixed-capacity reduction).
pub const CONSOLE_OPT_SIZE: usize = 32;

// CON_* bits — `enum cons_flags` (include/linux/console.h:185-195).
pub const CON_PRINTBUFFER: u32 = 1 << 0;
pub const CON_CONSDEV: u32 = 1 << 1;
pub const CON_ENABLED: u32 = 1 << 2;
pub const CON_BOOT: u32 = 1 << 3;
pub const CON_ANYTIME: u32 = 1 << 4;
pub const CON_BRL: u32 = 1 << 5;
pub const CON_EXTENDED: u32 = 1 << 6;
pub const CON_SUSPENDED: u32 = 1 << 7;
pub const CON_NBCON: u32 = 1 << 8;
pub const CON_NBCON_ATOMIC_UNSAFE: u32 = 1 << 9;

/// Out-of-model / capacity conditions. None of these may pass
/// silently (functional-first): every one is a payload fail-loud
/// sentinel or a host-cell negative leg.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConsoleErr {
    /// `console_cmdline` full (C -E2BIG, :2595-2596) — capacity.
    TooManyConsoles,
    /// `console=` target was empty or `null` (the ttynull leg
    /// :2641-2645) — ttynull is not modeled.
    TtynullNotModeled,
    /// a malformed or empty `DEVNAME:0.0` style console argument.
    DevnameNotModeled,
    /// a devname matching argument violates the pinned non-null or
    /// nonnegative-index preconditions.
    InvalidDevname,
    /// a devname exceeds the fixed registry representation.  The C
    /// object has a bounded `devname` array too; do not silently change
    /// the match identity by truncating it here.
    DevnameTooLong,
    /// braille console prefix (`:brl,...`) — CONFIG_A11Y_BRAILLE is
    /// off, the prefix is fixture-dead.
    BrailleNotModeled,
    /// A second, distinct console registering under an already
    /// registered name (deviation note above).
    DuplicateNameNotModeled,
    /// C's `WARN(con == newcon, "console '%s%d' already
    /// registered")` (:4075-4078) — a WARN: the payload must never
    /// pass it silently.
    AlreadyRegistered,
    /// A match hook could not continue because its input represented a
    /// pinned invalid/NULL dereference rather than an ordinary -ENODEV.
    /// The payload converts this to its fail-loud halt.
    MatchFault,
    /// A bootcon registering after a real console (the "Too late to
    /// register bootconsole" leg :4088-4092) — fixture-absent.
    LateBootconsoleNotModeled,
    /// `register_console` completed with no preferred-console match
    /// (C: the console is silently NOT registered, :4140-4145). Two
    /// legitimate golden occurrences: a fixture drift for the
    /// console= target itself (the f6 ttyS0 leg must always match),
    /// and the EXPECTED silent no-op of `register_console(&vt_console_driver)`
    /// (vt.c:3911) on a `console=ttyS0` family (name "tty" never
    /// matches the "ttyS" cmdline entry —
    /// try_enable_preferred_console returns -ENOENT, printk.c:3947).
    NoMatch,
    /// `preferred_console >= 0` yet `try_enable_*` matched nothing
    /// for the only console of the fixture family — the golden
    /// family always matches (a non-match requires sentinel review).
    UnpreferredNotModeled,
    /// `try_enable_default_console` reached (the
    /// `preferred_console < 0` leg :4116-4121): fixture has
    /// `console=ttyS0`, so the default-enable era is out of model.
    DefaultEnableNotModeled,
    /// registry capacity (deviation note).
    OutOfSpace,
    /// `console_cmdline.name` longer than `CONSOLE_NAME_SIZE - 1`
    /// (C `strscpy` truncation :2599-2602 — truncation would change
    /// match outcomes: fail loud instead).
    NameTooLong,
    /// console options longer than the inline capacity.
    OptionsTooLong,
}

/// `struct console_cmdline` (console_cmdline.h:4-15). `name`/`devname`
/// are inline fixed arrays (len = the string length, 0 = empty slot;
/// `devname_len == 0` ≙ `devname[0] == '\0'`).
#[derive(Clone, Copy)]
pub struct ConsoleCmdline {
    pub name: [u8; CONSOLE_NAME_SIZE],
    pub name_len: usize,
    pub devname: [u8; CONSOLE_DEVNAME_SIZE],
    pub devname_len: usize,
    /// `c->index` — the decoded trailing decimal (`-1` only for the
    /// devname form, which is out of model here).
    pub index: i32,
    /// `c->options` ≙ presence + bytes (the C char* reduction).
    /// `options_present` is separate from `options_len`: C distinguishes
    /// a NULL options pointer from a present pointer to an empty string.
    pub options: [u8; CONSOLE_OPT_SIZE],
    pub options_len: usize,
    pub options_present: bool,
    pub user_specified: bool,
}

impl ConsoleCmdline {
    pub const fn empty() -> Self {
        ConsoleCmdline {
            name: [0; CONSOLE_NAME_SIZE],
            name_len: 0,
            devname: [0; CONSOLE_DEVNAME_SIZE],
            devname_len: 0,
            index: 0,
            options: [0; CONSOLE_OPT_SIZE],
            options_len: 0,
            options_present: false,
            user_specified: false,
        }
    }
    pub fn name_str(&self) -> &[u8] {
        &self.name[..self.name_len]
    }
    pub fn devname_str(&self) -> &[u8] {
        &self.devname[..self.devname_len]
    }
    pub fn options_opt(&self) -> Option<&[u8]> {
        if self.options_present {
            Some(&self.options[..self.options_len])
        } else {
            None
        }
    }
}

/// The state fields of `struct console` (include/linux/console.h
/// :338+). The fn-ptr fields become presence flags; the payload's
/// `RegHooks` dispatch on identity (module note).
#[derive(Clone, Copy)]
pub struct Console {
    pub name: &'static [u8],
    /// `.index` — `-1` until bound by the preferred-console match
    /// (:3930-3931) or `try_enable_default_console` (:3954).
    pub index: i32,
    pub flags: u32,
    pub cflag: u32,
    pub ispeed: u32,
    pub ospeed: u32,
    /// `con->seq` / (nbcon) `nbcon_seq` — the model keeps one field
    /// (set at `init_seq` time, :4165-4173).
    pub seq: u64,
    pub dropped: u32,
    /// `con->device` presence (the `try_enable_default_console`
    /// CON_CONSDEV leg :3963-3964; C tests the non-NULL fn).
    pub has_device: bool,
    /// `con->setup` presence (`console_call_setup` :3893-3894).
    pub has_setup: bool,
    /// `con->match` presence (:3920-3922).
    pub has_match: bool,
}

impl Console {
    pub const fn new(name: &'static [u8], index: i32, flags: u32) -> Self {
        Console {
            name,
            index,
            flags,
            cflag: 0,
            ispeed: 0,
            ospeed: 0,
            seq: 0,
            dropped: 0,
            has_device: true,
            has_setup: true,
            has_match: true,
        }
    }
}

/// The registry globals (module note: the C hlist is stored
/// registration-ordered, head at index 0; the CON_CONSDEV
/// head-transfer rules of :4183-4199 keep `list[0]` the CONSDEV).
#[derive(Clone, Copy)]
pub struct ConsoleRegistry {
    pub list: [Console; MAX_CONSOLES],
    pub n: usize,
    pub cmdline: [ConsoleCmdline; MAX_CMDLINECONSOLES],
    pub n_cmdline: usize,
    /// `preferred_console` (printk.c:369) — `-1` until set.
    pub preferred_console: i32,
    /// `console_set_on_cmdline` (:370).
    pub console_set_on_cmdline: bool,
    /// `have_nbcon_console` / `have_legacy_console` /
    /// `have_boot_console` (:4167-4176).
    pub have_nbcon_console: bool,
    pub have_legacy_console: bool,
    pub have_boot_console: bool,
    /// `syslog_seq` (pinned 0 at this era — see module note).
    pub syslog_seq: u64,
    /// The ring's next sequence at console registration. This is supplied
    /// by the payload's real printk ring for the bootconsole handoff leg
    /// (`prb_next_seq`), never inferred from the console name.
    pub next_seq: u64,
    /// Command-line entry which enabled the currently registered real
    /// console, if any. This is registration metadata for independent
    /// state verification; it is not used to make a match decision.
    pub matched_cmdline: Option<usize>,
}

impl ConsoleRegistry {
    pub const fn new() -> Self {
        ConsoleRegistry {
            // SAFETY of the zero Console: `name: b""` is a valid
            // placeholder; only entries `[..n]` are ever read.
            list: [Console {
                name: b"",
                index: 0,
                flags: 0,
                cflag: 0,
                ispeed: 0,
                ospeed: 0,
                seq: 0,
                dropped: 0,
                has_device: false,
                has_setup: false,
                has_match: false,
            }; MAX_CONSOLES],
            n: 0,
            cmdline: [ConsoleCmdline::empty(); MAX_CMDLINECONSOLES],
            n_cmdline: 0,
            preferred_console: -1,
            console_set_on_cmdline: false,
            have_nbcon_console: false,
            have_legacy_console: false,
            have_boot_console: false,
            syslog_seq: 0,
            next_seq: 0,
            matched_cmdline: None,
        }
    }
}

impl Default for ConsoleRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// The `newcon->match(newcon, c->name, c->index, c->options)` result
/// reduced to the outcomes the core logic distinguishes (:3920-3922):
/// nonzero (`-ENODEV` for `univ8250_console_match` on a plain `ttyS`
/// name, 8250_core.c:493-494) ⇒ fall back to default matching; zero ⇒
/// the match configured the console. `Fault` is the separate pinned
/// invalid-input path and is never collapsed into default matching.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MatchOutcome {
    /// `match(...) != 0` (fixture: always for name `ttyS`).
    NotMatched,
    /// `match(...) == 0` — default matching skipped; the console is
    /// considered configured by the match itself.
    Handled,
    /// The pinned match path cannot continue (for example a NULL
    /// options dereference). This is not an ordinary non-match.
    Fault,
}

/// The per-registration hooks (module note: the fn-ptr reduction).
/// `FnMut`: the C legs mutate driver state — `con_match` can run a
/// full console setup on a match (8250_core.c:505-512), `setup` is
/// the driver's console setup.
pub struct RegHooks<'a> {
    pub con_match: &'a mut dyn FnMut(&mut Console, &ConsoleCmdline) -> MatchOutcome,
    /// `console_call_setup` (:3888-3900) — the callee runs the
    /// console's `.setup` (payload-dispatched; e.g.
    /// `univ8250_console_setup`) and returns its int result.
    pub setup: &'a mut dyn FnMut(&mut Console, Option<&[u8]>) -> i32,
}

/// The `con_printk` event (kernel/printk/internal.h:17-21):
/// `printk(lvl pr_fmt("%s%sconsole [%s%d] " fmt))` — the leading
/// `legacy `/`boot ` presence comes from the flags at EVENT TIME
/// (post-enable: CON_ENABLED set, but the macro prefixes only on
/// NBCON/BOOT — nbcon real consoles print no prefix).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConsoleEvent {
    Enabled { name: &'static [u8], index: i32 },
    BootEnabled { name: &'static [u8], index: i32 },
    BootDisabled { name: &'static [u8], index: i32 },
}

impl ConsoleEvent {
    /// Render the exact line bytes WITHOUT the timestamp prefix (the
    /// payload's `record()` adds `[ 0.205168] `). The `printk: `
    /// prefix is the printk.c `pr_fmt` (same producer file as
    /// `con_printk`).
    pub fn render(&self, w: &mut impl core::fmt::Write) -> core::fmt::Result {
        let (prefix, name, index, suffix) = match self {
            ConsoleEvent::Enabled { name, index } => {
                ("printk: console [", name, index, "] enabled")
            }
            ConsoleEvent::BootEnabled { name, index } => {
                ("printk: legacy bootconsole [", name, index, "] enabled")
            }
            ConsoleEvent::BootDisabled { name, index } => {
                ("printk: legacy bootconsole [", name, index, "] disabled")
            }
        };
        w.write_str(prefix)?;
        for &b in *name {
            // name bytes are ASCII by the console_setup decode.
            w.write_char(b as char)?;
        }
        let mut tmp = [0u8; 12];
        let mut n = tmp.len();
        let neg = *index < 0;
        let mut x = index.unsigned_abs();
        loop {
            n -= 1;
            tmp[n] = b'0' + (x % 10) as u8;
            x /= 10;
            if x == 0 {
                break;
            }
        }
        if neg {
            n -= 1;
            tmp[n] = b'-';
        }
        for &b in &tmp[n..] {
            w.write_char(b as char)?;
        }
        w.write_str(suffix)
    }
}

/// `console_setup` (printk.c:2626-2690) for the fixture decode:
/// no `:` (devname/braille are out of model), optional options after
/// the first `,`, a leading-digit rewrite `console=0` → `ttyS0`
/// (:2659-2661), then the trailing-decimal split (:2674-2685).
pub fn console_setup(
    reg: &mut ConsoleRegistry,
    val: &[u8],
    user_specified: bool,
) -> Result<(), ConsoleErr> {
    if val.is_empty() || val == b"null" {
        // :2640-2645 (`console=""`/`null` ⇒ ttynull).  The pinned
        // configuration has CONFIG_NULL_TTY off: record the preferred
        // entry exactly as C does, but do not invent a ttynull driver or
        // console registration.  The registry's ordinary no-match path
        // therefore leaves the boot without a serial console.
        return add_preferred_console(reg, b"ttynull", 0, None, user_specified);
    }
    if val[0] == b':' {
        // _braille_console_setup prefix leg (A11Y off ⇒ C would
        // return false and continue; a leading ':' is otherwise a
        // fixture-dead shape here).
        return Err(ConsoleErr::BrailleNotModeled);
    }
    let devname_form = val.contains(&b':');
    if devname_form {
        // `strchr(str, ':')` selects the devname form before the options
        // split.  The complete DEVNAME:ctrl.port string is retained in
        // `console_cmdline.devname`; its index remains -1 until a serial
        // device supplies the driver name and line (:2649-2686).
        return console_setup_devname(reg, val, user_specified);
    }

    // Options split (:2663-2666): FIRST ',' of the raw val.
    let (base, options) = match val.iter().position(|&c| c == b',') {
        Some(k) => (&val[..k], Some(&val[k + 1..])),
        None => (val, None),
    };

    // buf: leading-digit rewrite to "ttyS%s" (:2659-2661).
    let mut buf = [0u8; CONSOLE_NAME_SIZE];
    let mut blen = 0usize;
    let rewritten = matches!(base.first(), Some(c) if c.is_ascii_digit());
    let src: &[u8] = if rewritten {
        buf[0] = b't';
        buf[1] = b't';
        buf[2] = b'y';
        buf[3] = b'S';
        blen = 4;
        base
    } else {
        base
    };
    for &c in src {
        if blen >= CONSOLE_NAME_SIZE {
            return Err(ConsoleErr::NameTooLong); // strscpy truncation
        }
        buf[blen] = c;
        blen += 1;
    }

    // Scan for the first digit (:2674-2677: `isdigit(*s) || *s ==
    // ','` — ',' is already split, so only digits here) → idx.
    let mut s = 0usize;
    while s < blen && !buf[s].is_ascii_digit() {
        s += 1;
    }
    if blen == 0 {
        // An empty base has no name to publish. The empty/`null`
        // ttynull forms were handled above; a leading comma is the
        // devname/empty-name shape and remains explicitly out of model.
        return Err(ConsoleErr::TtynullNotModeled);
    }
    let mut idx: i32 = 0;
    let name_end = s; // C's `*s = 0` boundary (:2684) — BEFORE the
                      // digits are consumed.
    while s < blen && buf[s].is_ascii_digit() {
        idx = idx.wrapping_mul(10).wrapping_add((buf[s] - b'0') as i32);
        s += 1;
    }
    // With no digit, simple_strtoul at the terminating NUL (or at
    // the already-split comma) returns zero. In particular,
    // `console=uart,...` is a valid name `uart`, index 0, not an
    // error. The name is the prefix before the first digit.
    let name = &buf[..name_end];

    add_preferred_console(reg, name, idx, options, user_specified)
}

/// Decode the `DEVNAME:ctrl.port` form of `console_setup`.  Unlike the
/// named form, there is no driver name or index yet: the complete string
/// before the first comma is stored in `devname`, and `idx` stays -1.
fn console_setup_devname(
    reg: &mut ConsoleRegistry,
    val: &[u8],
    user_specified: bool,
) -> Result<(), ConsoleErr> {
    let (base, options) = match val.iter().position(|&c| c == b',') {
        Some(k) => (&val[..k], Some(&val[k + 1..])),
        None => (val, None),
    };
    if base.is_empty() {
        return Err(ConsoleErr::DevnameNotModeled);
    }
    if base.len() >= CONSOLE_DEVNAME_SIZE {
        return Err(ConsoleErr::DevnameTooLong);
    }
    add_preferred_console_devname(reg, base, options, user_specified)
}

/// `__add_preferred_console` (printk.c:2561-2608) with `devname =
/// NULL`, `brl_options = NULL` (A11Y off).
pub fn add_preferred_console(
    reg: &mut ConsoleRegistry,
    name: &[u8],
    idx: i32,
    options: Option<&[u8]>,
    user_specified: bool,
) -> Result<(), ConsoleErr> {
    add_preferred_console_inner(reg, Some(name), idx, None, options, user_specified)
}

/// `__add_preferred_console` with `name = NULL` and `idx = -1`, used by
/// the `console=DEVNAME:ctrl.port` parser.
pub fn add_preferred_console_devname(
    reg: &mut ConsoleRegistry,
    devname: &[u8],
    options: Option<&[u8]>,
    user_specified: bool,
) -> Result<(), ConsoleErr> {
    add_preferred_console_inner(reg, None, -1, Some(devname), options, user_specified)
}

/// The common occupied-slot, duplicate, preferred-console and ownership
/// transition for named and devname entries.  Options are validated only
/// when inserting a new slot; a duplicate ignores the new options as in C,
/// and a model-capacity error cannot leave a partial command-line entry.
fn add_preferred_console_inner(
    reg: &mut ConsoleRegistry,
    name: Option<&[u8]>,
    idx: i32,
    devname: Option<&[u8]>,
    options: Option<&[u8]>,
    user_specified: bool,
) -> Result<(), ConsoleErr> {
    if name.is_none() && devname.is_none() {
        return Err(ConsoleErr::InvalidDevname);
    }
    if let Some(n) = name {
        if n.is_empty() || n.len() >= CONSOLE_NAME_SIZE {
            return Err(ConsoleErr::NameTooLong);
        }
        // `if (name && idx < 0) return -EINVAL` (:2577-2579).
        if idx < 0 {
            return Err(ConsoleErr::DevnameNotModeled);
        }
    }
    if let Some(d) = devname {
        if d.is_empty() {
            return Err(ConsoleErr::DevnameNotModeled);
        }
        if d.len() >= CONSOLE_DEVNAME_SIZE {
            return Err(ConsoleErr::DevnameTooLong);
        }
    }
    let mut found: Option<usize> = None;
    for (i, c) in reg.cmdline[..reg.n_cmdline].iter().enumerate() {
        // occupied scan (:2584-2585 walks while name[0]||devname[0])
        if c.name_len == 0 && c.devname_len == 0 {
            break;
        }
        let name_match =
            name.is_some_and(|n| c.name_len > 0 && c.name_str() == n && c.index == idx);
        let devname_match = devname.is_some_and(|d| c.devname_len > 0 && c.devname_str() == d);
        if name_match || devname_match {
            found = Some(i);
            break;
        }
    }
    if let Some(i) = found {
        // :2586-2592 (brl_options NULL ⇒ preferred_console = i).
        reg.preferred_console = i as i32;
        set_user_specified(reg, i, user_specified);
        return Ok(());
    }
    if reg.n_cmdline >= MAX_CMDLINECONSOLES {
        return Err(ConsoleErr::TooManyConsoles); // :2595-2596
    }
    if let Some(o) = options {
        if o.len() > CONSOLE_OPT_SIZE {
            return Err(ConsoleErr::OptionsTooLong);
        }
    }
    let i = reg.n_cmdline;
    let mut slot = ConsoleCmdline::empty();
    if let Some(n) = name {
        slot.name[..n.len()].copy_from_slice(n);
        slot.name_len = n.len();
    }
    if let Some(d) = devname {
        slot.devname[..d.len()].copy_from_slice(d);
        slot.devname_len = d.len();
    }
    slot.index = idx;
    if let Some(o) = options {
        slot.options[..o.len()].copy_from_slice(o);
        slot.options_len = o.len();
        slot.options_present = true;
    }
    reg.cmdline[i] = slot;
    reg.n_cmdline = i + 1;
    reg.preferred_console = i as i32; // :2597-2598 (brl NULL)
    set_user_specified(reg, i, user_specified);
    Ok(())
}

/// The association event callback's owned-input shape.  Keeping the trait
/// object behind a name avoids hiding the event contract in a complex type.
pub type DevnameAssociationCallback<'a> = dyn FnMut(&[u8], &[u8], i32) + 'a;

/// `match_devname_and_update_preferred_console` (printk.c:2729-2750).
/// The callback runs at the pinned `pr_info` site before the name/index
/// stores.  `Ok(false)` is the ordinary `-ENOENT` result, which the serial
/// base caller treats as a successful no-op.
pub fn match_devname_and_update_preferred_console(
    reg: &mut ConsoleRegistry,
    devname: &[u8],
    name: &[u8],
    idx: i32,
    ev: &mut DevnameAssociationCallback<'_>,
) -> Result<bool, ConsoleErr> {
    if devname.is_empty() || name.is_empty() || idx < 0 {
        return Err(ConsoleErr::InvalidDevname);
    }
    for i in 0..reg.n_cmdline {
        let c = &reg.cmdline[i];
        if c.name_len == 0 && c.devname_len == 0 {
            break;
        }
        if c.devname_str() == devname {
            ev(devname, name, idx);
            // strscpy(c->name, name) retains the first 15 bytes and NUL;
            // the association event above uses the original full string.
            let n = name.len().min(CONSOLE_NAME_SIZE - 1);
            reg.cmdline[i].name[..n].copy_from_slice(&name[..n]);
            reg.cmdline[i].name[n] = 0;
            reg.cmdline[i].name_len = n;
            reg.cmdline[i].index = idx;
            return Ok(true);
        }
    }
    Ok(false)
}

/// `set_user_specified` (printk.c:2547-2559).
fn set_user_specified(reg: &mut ConsoleRegistry, i: usize, user_specified: bool) {
    if !user_specified {
        return;
    }
    reg.cmdline[i].user_specified = true;
    reg.console_set_on_cmdline = true;
}

/// `register_console` (printk.c:4066-4232) reduced to the
/// fixture-relevant legs (module note). `newcon` is the console
/// value AFTER the caller's own state (e.g. a prior index bind); on
/// success the enabled console is in `reg.list`, the `Enabled` event
/// was emitted, and `newcon_out` is the enabled copy.
pub fn register_console(
    reg: &mut ConsoleRegistry,
    mut newcon: Console,
    hooks: &mut RegHooks,
    ev: &mut dyn FnMut(ConsoleEvent),
) -> Result<(), ConsoleErr> {
    if newcon.name.len() >= CONSOLE_NAME_SIZE {
        return Err(ConsoleErr::NameTooLong);
    }
    // 1. The registration scan (:4074-4085) + bootcon bookkeeping.
    let mut bootcon_registered = false;
    let mut realcon_registered = false;
    for con in &reg.list[..reg.n] {
        if con.name == newcon.name {
            if con.index == newcon.index {
                // C's pointer identity at this name ⇒ the
                // already-registered WARN (:4075-4078).
                return Err(ConsoleErr::AlreadyRegistered);
            }
            return Err(ConsoleErr::DuplicateNameNotModeled);
        }
        if con.flags & CON_BOOT != 0 {
            bootcon_registered = true;
        } else {
            realcon_registered = true;
        }
    }
    // 2. "Too late to register bootconsole" (:4087-4092).
    if newcon.flags & CON_BOOT != 0 && realcon_registered {
        return Err(ConsoleErr::LateBootconsoleNotModeled);
    }
    // 3. nbcon_alloc (:4094-4101): success transition only (buffers
    //    recorded unmodeled).
    // 4. try_enable_default_console (:4116-4121). The earlycon
    //    bootconsole is the first console with no preferred entry; it
    //    has no setup/device callback and is enabled by this leg. Keep
    //    the pre-existing real-console default gate explicit until that
    //    caller is implemented too.
    if reg.preferred_console < 0 {
        let default_allowed =
            reg.n == 0 || !reg.list[0].has_device || reg.list[0].flags & CON_BOOT != 0;
        if newcon.flags & CON_BOOT == 0 || !default_allowed {
            return Err(ConsoleErr::DefaultEnableNotModeled);
        }
        if newcon.index < 0 {
            newcon.index = 0;
        }
        let err = if newcon.has_setup {
            (hooks.setup)(&mut newcon, None)
        } else {
            0
        };
        if err == 0 {
            reg.matched_cmdline = None;
            newcon.flags |= CON_ENABLED;
            if newcon.has_device {
                newcon.flags |= CON_CONSDEV;
            }
        }
    }
    // 5. try_enable_preferred_console(newcon, true), then false
    //    (:4123-4127): two full passes over the entries,
    //    user-specified first (the C `c->user_specified !=
    //    user_specified` filter, :3918-3919).
    let mut enabled_here = false;
    for want_user in [true, false] {
        let mut done = false;
        for (i, c) in reg.cmdline[..reg.n_cmdline].iter().enumerate() {
            if c.user_specified != want_user {
                continue;
            }
            // :3920-3922: the console's own match. A distinct Fault
            // result is not collapsed into the C -ENODEV fallback:
            // the payload uses it for the pinned NULL-options fault.
            let match_result = if newcon.has_match {
                Some((hooks.con_match)(&mut newcon, c))
            } else {
                None
            };
            if match_result == Some(MatchOutcome::Fault) {
                return Err(ConsoleErr::MatchFault);
            }
            if match_result == Some(MatchOutcome::Handled) {
                reg.matched_cmdline = Some(i);
                newcon.flags |= CON_ENABLED; // :3942
                if i as i32 == reg.preferred_console {
                    newcon.flags |= CON_CONSDEV; // :3943-3944
                }
                enabled_here = true;
                done = true;
                break;
            }
            // != 0 ⇒ default matching (:3924-3931):
            if c.name_str() != newcon.name {
                continue;
            }
            if newcon.index >= 0 && newcon.index != c.index {
                continue;
            }
            if newcon.index < 0 {
                newcon.index = c.index; // :3930-3931
            }
            // _braille_register_console: dead (A11Y off).
            // console_call_setup (:3936-3939): on error the WHOLE
            // try_enable returns err (the console is not registered).
            let err = (hooks.setup)(&mut newcon, c.options_opt());
            if err != 0 {
                return Err(ConsoleErr::NoMatch);
            }
            reg.matched_cmdline = Some(i);
            newcon.flags |= CON_ENABLED;
            if i as i32 == reg.preferred_console {
                newcon.flags |= CON_CONSDEV;
            }
            enabled_here = true;
            done = true;
            break;
        }
        let _ = done;
        if enabled_here {
            break;
        }
    }
    if !enabled_here {
        if newcon.flags & CON_ENABLED != 0 {
            // :4134-4136: self-enabled consoles (netconsole,
            // pstore) are accepted without a cmdline match.
        } else {
            // :4140-4145: err ⇒ nbcon_free + goto unlock — NOT
            // registered, silent in C (the vt_console_driver no-op on a
            // console=ttyS0 family; a diverged match chain for the
            // console= target itself).
            return Err(ConsoleErr::NoMatch);
        }
    }
    // 6. A preferred real console replacing a bootconsole clears
    //    CON_PRINTBUFFER (:4150-4153), so its reader starts at the
    //    ring's next sequence rather than replaying the backlog.
    if bootcon_registered && (newcon.flags & (CON_CONSDEV | CON_BOOT)) == CON_CONSDEV {
        newcon.flags &= !CON_PRINTBUFFER;
    }
    // 7. dropped = 0 (:4159); init_seq (:4160): the
    //    CON_PRINTBUFFER|CON_BOOT leg ⇒ syslog_seq (:3963-3968),
    //    otherwise the payload-supplied prb_next_seq value.
    newcon.dropped = 0;
    let init_seq = if newcon.flags & (CON_PRINTBUFFER | CON_BOOT) != 0 {
        reg.syslog_seq
    } else {
        reg.next_seq
    };
    // 8. nbcon/legacy seq state (:4162-4173).
    if newcon.flags & CON_NBCON != 0 {
        reg.have_nbcon_console = true; // nbcon_seq_force(newcon, init_seq)
    } else {
        reg.have_legacy_console = true;
    }
    newcon.seq = init_seq;
    if newcon.flags & CON_BOOT != 0 {
        reg.have_boot_console = true;
    }
    // 9. device_lock/unlock (:4181-4183, :4207-4208): single-thread
    //    no-op (recorded).
    // 10. The hlist insertion (:4183-4199).
    if reg.n >= MAX_CONSOLES {
        return Err(ConsoleErr::OutOfSpace);
    }
    if reg.n == 0 {
        newcon.flags |= CON_CONSDEV; // :4183-4186 "always set for the head"
        reg.list[0] = newcon;
        reg.n = 1;
    } else if newcon.flags & CON_CONSDEV != 0 {
        // :4188-4192: clear CONSDEV on the old head, insert new head.
        reg.list[..=reg.n].copy_within(0..reg.n, 1);
        reg.list[1].flags &= !CON_CONSDEV;
        reg.list[0] = newcon;
        reg.n += 1;
    } else {
        // :4193-4195: hlist_add_behind(console_list.first) — insert
        // at position 1.
        if reg.n > 1 {
            reg.list[..=reg.n].copy_within(1..reg.n, 2);
        }
        reg.list[1] = newcon;
        reg.n += 1;
    }
    // 11. console_sysfs_notify (:4211): recorded absent.
    // 12. con_printk "enabled" (:4219) — the event. Boot consoles
    //     use the legacy-boot prefix; the real univ8250 console keeps
    //     the existing nbcon spelling.
    if newcon.flags & CON_BOOT != 0 {
        ev(ConsoleEvent::BootEnabled {
            name: newcon.name,
            index: newcon.index,
        });
    } else {
        ev(ConsoleEvent::Enabled {
            name: newcon.name,
            index: newcon.index,
        });
    }
    // 13. bootcon de-registration (:4220-4230). The disabled event is
    //     emitted before removal, while both consoles can still observe
    //     it; the payload defers these events into its real ring.
    if bootcon_registered && (newcon.flags & (CON_CONSDEV | CON_BOOT)) == CON_CONSDEV {
        unregister_boot_consoles(reg, ev);
    }
    Ok(())
}

/// Remove boot consoles after a preferred real console takes over.
/// `unregister_console_locked` emits `disabled` before clearing
/// CON_ENABLED and unlinking the entry (printk.c:4252-4333).
fn unregister_boot_consoles(reg: &mut ConsoleRegistry, ev: &mut dyn FnMut(ConsoleEvent)) {
    while let Some(pos) = reg.list[..reg.n]
        .iter()
        .position(|con| con.flags & CON_BOOT != 0)
    {
        let con = reg.list[pos];
        ev(ConsoleEvent::BootDisabled {
            name: con.name,
            index: con.index,
        });
        reg.list[pos].flags &= !CON_ENABLED;
        if pos + 1 < reg.n {
            reg.list.copy_within(pos + 1..reg.n, pos);
        }
        reg.n -= 1;
        if con.flags & CON_CONSDEV != 0 && reg.n != 0 {
            reg.list[0].flags |= CON_CONSDEV;
        }
        reg.have_boot_console = reg.list[..reg.n]
            .iter()
            .any(|con| con.flags & CON_BOOT != 0);
        reg.have_legacy_console = reg.list[..reg.n]
            .iter()
            .any(|con| con.flags & CON_NBCON == 0);
        reg.have_nbcon_console = reg.list[..reg.n]
            .iter()
            .any(|con| con.flags & CON_NBCON != 0);
    }
}

/// `console_is_registered` (kernel/printk/printk.c:4247+ — the hlist
/// presence test): the registry entry for `name` (registered
/// consoles only).
pub fn console_find<'a>(reg: &'a ConsoleRegistry, name: &[u8]) -> Option<&'a Console> {
    reg.list[..reg.n].iter().find(|c| c.name == name)
}

/// `console_is_registered`'s boolean used by the payload's
/// `uart_console_registered` gate (serial_core's `port->cons &&
/// !console_is_registered` leg): name present AND enabled.
pub fn console_registered_enabled(reg: &ConsoleRegistry, name: &[u8]) -> bool {
    console_find(reg, name).is_some_and(|c| c.flags & CON_ENABLED != 0)
}
