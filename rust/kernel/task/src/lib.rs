// SPDX-License-Identifier: GPL-2.0-only
//! M-B.31 (the `task` row) — the first task_struct slice: the
//! per-task RCU reader state of include/linux/sched.h:951-954
//! (PREEMPT_RCU=y: `int rcu_read_lock_nesting`, `union rcu_special
//! rcu_read_unlock_special` — THIS pin's 4-u8 + u32 union of
//! sched.h:790-798, NOT the older five-bitfield generation —
//! `struct list_head rcu_node_entry`, `struct rcu_node
//! *rcu_blocked_node`) plus task identity (`pid`) and the
//! current-task model the corpus switches. Design
//! `docs/design/task-rcu-state.md`.
//!
//! The frozen READER FUNCTIONS live in `rcu::reader` (where the pin
//! puts them — kernel/rcu/tree_plugin.h); this crate owns the
//! STORAGE and the `current` slot, and implements the
//! `rcu::reader::RcuTaskState` and `rcu::gp::RcuBlockedTask`
//! contracts (M-B.32, `docs/design/rcu-reader-block.md` — the
//! blocked-node link legs; the one-way `task -> rcu` edge: rcu
//! names only its own traits — no cycle).
//!
//! M-B.32 LIVE-ened this slice's block legs: `rcu_note_context_switch`
//! sets `blocked`/`rcu_blocked_node` and list-adds `rcu_node_entry`
//! into the machine's blkd_tasks (the `RcuBlockedTask` entry
//! contract — the static pool's addresses are the links), and
//! `rcu_read_unlock_special`'s family clears them. The explicit
//! `G_TASK_CPU` map carries modeled scheduler CPU identity; real
//! migration/context-switch ordering and the remaining task_struct fields
//! are still tracked obligations.
//!
//! The global pool + current slot mirror the oracle harness's
//! `g_task_pool[]`/`g_cur_task` (tools/oracle/rcu/oracle_main.c):
//! a single-threaded host model, the same recorded UnsafeCell
//! global discipline as the rcu/xarray crates.  The payload's separately
//! published init slot joins that current/RCU model only at its explicit boot
//! creation transition; the idle roster and its PID metadata stay unchanged.

#![no_std]
#![allow(non_snake_case)]

extern crate alloc;

use alloc::boxed::Box;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use list::ListHead;
use rcu::reader;
use rcu::slot::{Guard, Slot};

pub mod credential;
pub mod exec;
pub mod io_bitmap;
pub mod posix_timer;
pub mod signal;

/// The harness geometry (the C oracle's NUM_TASKS): the corpus
/// `B <n>` boot takes 1..=NUM_TASKS.
pub const NUM_TASKS: usize = 4;

/// `TASK_COMM_LEN` from the pinned task ABI.  The userspace init identity
/// keeps the complete array, including its terminating NUL and zero padding.
pub const TASK_COMM_LEN: usize = 16;

/// A bounded user-namespace identity.  The initial namespace is the only
/// namespace producer currently connected to credential and socket checks;
/// additional namespace creation and mapping transitions remain obligations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserNamespace {
    pub id: u32,
    pub parent: Option<u32>,
}

impl UserNamespace {
    pub const fn initial() -> Self {
        Self {
            id: 0,
            parent: None,
        }
    }
}

/// SELinux credential security blob from the pinned configuration.
/// `SECINITSID_KERNEL` is 1; the remaining creation SIDs start at zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CredSecurity {
    pub osid: u32,
    pub sid: u32,
    pub exec_sid: u32,
    pub create_sid: u32,
    pub keycreate_sid: u32,
    pub sockcreate_sid: u32,
}

impl CredSecurity {
    pub const fn kernel() -> Self {
        Self {
            osid: 1,
            sid: 1,
            exec_sid: 0,
            create_sid: 0,
            keycreate_sid: 0,
            sockcreate_sid: 0,
        }
    }
}

/// `struct cred` value model (include/linux/cred.h): real/effective/saved and
/// filesystem IDs, capabilities, supplementary groups, and user namespace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cred {
    pub uid: u32,
    pub euid: u32,
    pub suid: u32,
    pub fsuid: u32,
    pub gid: u32,
    pub egid: u32,
    pub sgid: u32,
    pub fsgid: u32,
    /// Effective capability bitmask (`CAP_*` numbers as bits).
    pub caps: u64,
    /// Permitted capability bitmask used when effective capabilities are
    /// restored after an effective-UID transition.
    pub cap_permitted: u64,
    /// Capabilities inherited by children and combined with the bounding set
    /// for privileged-root exec transitions.
    pub cap_inheritable: u64,
    /// Capability bounding set used by `handle_privileged_root`.
    pub cap_bset: u64,
    /// Ambient capability bitmask; cleared on a root-to-nonroot UID drop.
    pub cap_ambient: u64,
    /// Current user-namespace identity (initial namespace at boot).
    pub user_ns: UserNamespace,
    /// SELinux security blob copied by `security_prepare_creds`.
    pub security: CredSecurity,
    /// Securebits mask; zero is `SECUREBITS_DEFAULT`.
    pub securebits: u32,
    pub groups: [u32; 16],
    pub ngroups: usize,
}

impl Cred {
    pub const fn new(uid: u32, gid: u32) -> Self {
        Self {
            uid,
            euid: uid,
            suid: uid,
            fsuid: uid,
            gid,
            egid: gid,
            sgid: gid,
            fsgid: gid,
            caps: 0,
            cap_permitted: 0,
            cap_inheritable: 0,
            cap_bset: 0,
            cap_ambient: 0,
            user_ns: UserNamespace::initial(),
            security: CredSecurity::kernel(),
            securebits: 0,
            groups: [0; 16],
            ngroups: 0,
        }
    }

    /// The boot init credential: root IDs and every valid capability bit in
    /// the initial user namespace.
    pub const fn root() -> Self {
        Self {
            uid: 0,
            euid: 0,
            suid: 0,
            fsuid: 0,
            gid: 0,
            egid: 0,
            sgid: 0,
            fsgid: 0,
            caps: CAP_FULL_SET,
            cap_permitted: CAP_FULL_SET,
            cap_inheritable: 0,
            cap_bset: CAP_FULL_SET,
            cap_ambient: 0,
            user_ns: UserNamespace::initial(),
            security: CredSecurity::kernel(),
            securebits: 0,
            groups: [0; 16],
            ngroups: 0,
        }
    }

    pub fn with_cap(mut self, cap: u32) -> Self {
        self.caps |= 1u64 << cap;
        self.cap_permitted |= 1u64 << cap;
        self
    }

    pub fn has_cap(&self, cap: u32) -> bool {
        self.caps & (1u64 << cap) != 0
    }

    /// `vfsgid_in_group_p()` (nop idmap): fsgid or a supplementary group.
    pub fn in_group(&self, gid: u32) -> bool {
        self.fsgid == gid || self.groups[..self.ngroups].contains(&gid)
    }
}

pub const CAP_SETGID: u32 = 6;
pub const CAP_SETUID: u32 = 7;
pub const CAP_SYS_RAWIO: u32 = 17;
pub const CAP_SYS_BOOT: u32 = 22;
pub const CAP_SYS_RESOURCE: u32 = 24;
/// `CAP_WAKE_ALARM` (include/uapi/linux/capability.h).
pub const CAP_WAKE_ALARM: u32 = 35;
pub const CAP_LAST_CAP: u32 = 40;
const CAP_CHOWN: u32 = 0;
const CAP_DAC_OVERRIDE: u32 = 1;
const CAP_DAC_READ_SEARCH: u32 = 2;
const CAP_FOWNER: u32 = 3;
const CAP_FSETID: u32 = 4;
const CAP_LINUX_IMMUTABLE: u32 = 9;
const CAP_MKNOD: u32 = 27;
const CAP_MAC_OVERRIDE: u32 = 32;
/// `CAP_FS_MASK` from include/linux/capability.h.
pub const CAP_FS_MASK: u64 = (1u64 << CAP_CHOWN)
    | (1u64 << CAP_DAC_OVERRIDE)
    | (1u64 << CAP_DAC_READ_SEARCH)
    | (1u64 << CAP_FOWNER)
    | (1u64 << CAP_FSETID)
    | (1u64 << CAP_MKNOD)
    | (1u64 << CAP_MAC_OVERRIDE);
/// `CAP_FS_SET`, including `CAP_LINUX_IMMUTABLE`.
pub const CAP_FS_SET: u64 = CAP_FS_MASK | (1u64 << CAP_LINUX_IMMUTABLE);
/// `CAP_VALID_MASK`/`CAP_FULL_SET` from include/linux/capability.h.
pub const CAP_VALID_MASK: u64 = (1u64 << (CAP_LAST_CAP + 1)) - 1;
pub const CAP_FULL_SET: u64 = CAP_VALID_MASK;

/// Initial-namespace capability check shared by task and socket consumers.
pub fn ns_capable(cred: &Cred, ns: UserNamespace, cap: u32) -> bool {
    if cap > CAP_LAST_CAP || ns.id != 0 || cred.user_ns.id != 0 {
        return false;
    }
    cred.has_cap(cap)
}

/// `capable` checks the initial user namespace.
pub fn capable(cred: &Cred, cap: u32) -> bool {
    ns_capable(cred, UserNamespace::initial(), cap)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialError {
    InvalidId,
    InvalidHandle,
    PermissionDenied,
    NotCreated,
    Busy,
    OutOfMemory,
    Again,
    Security(i32),
}

fn credential_error(error: InitTaskError) -> CredentialError {
    match error {
        InitTaskError::NotCreated => CredentialError::NotCreated,
        InitTaskError::Busy | InitTaskError::AlreadyCreated => CredentialError::Busy,
        InitTaskError::OutOfMemory => CredentialError::OutOfMemory,
    }
}

/// `__sys_setuid` for the initial namespace, with copy-then-commit ownership.
pub fn set_current_uid(uid: u32) -> Result<(), CredentialError> {
    if !init_published() {
        return Err(CredentialError::NotCreated);
    }
    let old = current_cred().map_err(credential_error)?;
    if uid == u32::MAX || old.user_ns.id != 0 {
        return Err(CredentialError::InvalidId);
    }
    let mut prepared = credential::prepare_creds()?;
    let old = *prepared.cred();
    if ns_capable(&old, old.user_ns, CAP_SETUID) {
        prepared.cred_mut().suid = uid;
        prepared.cred_mut().uid = uid;
        if uid != old.uid {
            prepared.set_user()?;
        }
    } else if uid != old.uid && uid != old.suid {
        return Err(CredentialError::PermissionDenied);
    }
    prepared.cred_mut().fsuid = uid;
    prepared.cred_mut().euid = uid;
    let rc = credential::security_task_fix_setuid(
        None,
        prepared.cred_mut(),
        &old,
        credential::LSM_SETID_ID,
    );
    if rc < 0 {
        return Err(CredentialError::Security(rc));
    }
    prepared.set_cred_ucounts()?;
    prepared.update_nproc_flag()?;
    prepared.commit()
}

/// `uid_valid(make_kuid(initial_namespace, id))` for the bounded namespace.
fn valid_initial_uid(uid: u32) -> bool {
    uid != u32::MAX
}

/// Validate a `setresuid` request and decide whether it needs a commit.
/// The no-op check deliberately precedes the capability check, as in Linux.
fn resuid_commit_needed(
    old: &Cred,
    ruid: u32,
    euid: u32,
    suid: u32,
) -> Result<bool, CredentialError> {
    if old.user_ns.id != 0
        || (ruid != u32::MAX && !valid_initial_uid(ruid))
        || (euid != u32::MAX && !valid_initial_uid(euid))
        || (suid != u32::MAX && !valid_initial_uid(suid))
    {
        return Err(CredentialError::InvalidId);
    }
    if (ruid == u32::MAX || ruid == old.uid)
        && (euid == u32::MAX || (euid == old.euid && euid == old.fsuid))
        && (suid == u32::MAX || suid == old.suid)
    {
        return Ok(false);
    }
    let ruid_new = ruid != u32::MAX && ruid != old.uid && ruid != old.euid && ruid != old.suid;
    let euid_new = euid != u32::MAX && euid != old.uid && euid != old.euid && euid != old.suid;
    let suid_new = suid != u32::MAX && suid != old.uid && suid != old.euid && suid != old.suid;
    if (ruid_new || euid_new || suid_new) && !ns_capable(old, old.user_ns, CAP_SETUID) {
        return Err(CredentialError::PermissionDenied);
    }
    Ok(true)
}

/// `__sys_setresuid` for the initial namespace.  The decision is repeated on
/// the guarded credential so a changed task cannot commit a stale plan.
pub fn set_current_resuid(ruid: u32, euid: u32, suid: u32) -> Result<(), CredentialError> {
    let old = current_cred().map_err(credential_error)?;
    if !resuid_commit_needed(&old, ruid, euid, suid)? {
        return Ok(());
    }
    let mut prepared = credential::prepare_creds()?;
    let old = *prepared.cred();
    if !resuid_commit_needed(&old, ruid, euid, suid)? {
        return Ok(());
    }
    if ruid != u32::MAX {
        prepared.cred_mut().uid = ruid;
        if ruid != old.uid {
            prepared.set_user()?;
        }
    }
    if euid != u32::MAX {
        prepared.cred_mut().euid = euid;
    }
    if suid != u32::MAX {
        prepared.cred_mut().suid = suid;
    }
    prepared.cred_mut().fsuid = prepared.cred().euid;
    let rc = credential::security_task_fix_setuid(
        None,
        prepared.cred_mut(),
        &old,
        credential::LSM_SETID_RES,
    );
    if rc < 0 {
        return Err(CredentialError::Security(rc));
    }
    prepared.set_cred_ucounts()?;
    prepared.update_nproc_flag()?;
    prepared.commit()
}

/// `__sys_setgid` with the analogous saved-ID and commit rules.
pub fn set_current_gid(gid: u32) -> Result<(), CredentialError> {
    if !init_published() {
        return Err(CredentialError::NotCreated);
    }
    let mut task = current_task_mut().map_err(credential_error)?;
    let old = task.cred;
    if gid == u32::MAX || old.user_ns.id != 0 {
        return Err(CredentialError::InvalidId);
    }
    let mut new = old;
    if ns_capable(&old, old.user_ns, CAP_SETGID) {
        new.gid = gid;
        new.egid = gid;
        new.sgid = gid;
        new.fsgid = gid;
    } else if gid != old.gid && gid != old.sgid {
        return Err(CredentialError::PermissionDenied);
    } else {
        new.egid = gid;
        new.fsgid = gid;
    }
    credential::publish_current_cred(&mut task, new)?;
    Ok(())
}

/// `gid_valid(make_kgid(initial_namespace, gid))` for the bounded namespace.
fn valid_initial_gid(gid: u32) -> bool {
    gid != u32::MAX
}

/// Validate a `setresgid` request and decide whether it needs a commit.
fn resgid_commit_needed(
    old: &Cred,
    rgid: u32,
    egid: u32,
    sgid: u32,
) -> Result<bool, CredentialError> {
    if old.user_ns.id != 0
        || (rgid != u32::MAX && !valid_initial_gid(rgid))
        || (egid != u32::MAX && !valid_initial_gid(egid))
        || (sgid != u32::MAX && !valid_initial_gid(sgid))
    {
        return Err(CredentialError::InvalidId);
    }
    if (rgid == u32::MAX || rgid == old.gid)
        && (egid == u32::MAX || (egid == old.egid && egid == old.fsgid))
        && (sgid == u32::MAX || sgid == old.sgid)
    {
        return Ok(false);
    }
    let rgid_new = rgid != u32::MAX && rgid != old.gid && rgid != old.egid && rgid != old.sgid;
    let egid_new = egid != u32::MAX && egid != old.gid && egid != old.egid && egid != old.sgid;
    let sgid_new = sgid != u32::MAX && sgid != old.gid && sgid != old.egid && sgid != old.sgid;
    if (rgid_new || egid_new || sgid_new) && !ns_capable(old, old.user_ns, CAP_SETGID) {
        return Err(CredentialError::PermissionDenied);
    }
    Ok(true)
}

/// `__sys_setresgid` for the initial namespace.  GID transitions do not invoke
/// the UID capability fixup; LSM/audit behavior remains a separate gate.
pub fn set_current_resgid(rgid: u32, egid: u32, sgid: u32) -> Result<(), CredentialError> {
    let old = current_cred().map_err(credential_error)?;
    if !resgid_commit_needed(&old, rgid, egid, sgid)? {
        return Ok(());
    }
    let mut task = current_task_mut().map_err(credential_error)?;
    let old = task.cred;
    if !resgid_commit_needed(&old, rgid, egid, sgid)? {
        return Ok(());
    }
    let mut new = old;
    if rgid != u32::MAX {
        new.gid = rgid;
    }
    if egid != u32::MAX {
        new.egid = egid;
    }
    if sgid != u32::MAX {
        new.sgid = sgid;
    }
    new.fsgid = new.egid;
    credential::publish_current_cred(&mut task, new)?;
    Ok(())
}

/// Apply the `LSM_SETID_FS` commoncap rule for a filesystem UID transition.
fn fix_setfsuid_capabilities(new: &mut Cred, old: &Cred) {
    credential::cap_emulate_setfsuid(new, old);
}

/// Decide whether `setfsuid` needs to publish a new filesystem UID.  Invalid,
/// unchanged, and unpermitted requests all return the old ID without a commit.
fn fsuid_commit_needed(old: &Cred, uid: u32) -> bool {
    if old.user_ns.id != 0 || uid == u32::MAX || uid == old.fsuid {
        return false;
    }
    uid == old.uid || uid == old.euid || uid == old.suid || ns_capable(old, old.user_ns, CAP_SETUID)
}

/// `__sys_setfsuid`: return the previous filesystem UID on every path.
pub fn set_current_fsuid(uid: u32) -> Result<u32, CredentialError> {
    let old = current_cred().map_err(credential_error)?;
    if !fsuid_commit_needed(&old, uid) {
        return Ok(old.fsuid);
    }
    let mut task = current_task_mut().map_err(credential_error)?;
    let old = task.cred;
    if !fsuid_commit_needed(&old, uid) {
        return Ok(old.fsuid);
    }
    let mut new = old;
    new.fsuid = uid;
    fix_setfsuid_capabilities(&mut new, &old);
    credential::publish_current_cred(&mut task, new)?;
    Ok(old.fsuid)
}

/// Decide whether `setfsgid` needs to publish a new filesystem GID.
fn fsgid_commit_needed(old: &Cred, gid: u32) -> bool {
    if old.user_ns.id != 0 || gid == u32::MAX || gid == old.fsgid {
        return false;
    }
    gid == old.gid || gid == old.egid || gid == old.sgid || ns_capable(old, old.user_ns, CAP_SETGID)
}

/// `__sys_setfsgid`: return the previous filesystem GID on every path.
pub fn set_current_fsgid(gid: u32) -> Result<u32, CredentialError> {
    let old = current_cred().map_err(credential_error)?;
    if !fsgid_commit_needed(&old, gid) {
        return Ok(old.fsgid);
    }
    let mut task = current_task_mut().map_err(credential_error)?;
    let old = task.cred;
    if !fsgid_commit_needed(&old, gid) {
        return Ok(old.fsgid);
    }
    let mut new = old;
    new.fsgid = gid;
    credential::publish_current_cred(&mut task, new)?;
    Ok(old.fsgid)
}

/// Validate the two `setregid` arguments and their independent permission
/// rules.  The real GID may select the real or effective GID; the effective GID
/// may additionally select the saved GID, unless the caller is capable.
fn regid_permitted(old: &Cred, rgid: u32, egid: u32) -> Result<(), CredentialError> {
    if old.user_ns.id != 0 {
        return Err(CredentialError::InvalidId);
    }
    if (rgid != u32::MAX && !valid_initial_gid(rgid))
        || (egid != u32::MAX && !valid_initial_gid(egid))
    {
        return Err(CredentialError::InvalidId);
    }
    if rgid != u32::MAX
        && rgid != old.gid
        && rgid != old.egid
        && !ns_capable(old, old.user_ns, CAP_SETGID)
    {
        return Err(CredentialError::PermissionDenied);
    }
    if egid != u32::MAX
        && egid != old.gid
        && egid != old.egid
        && egid != old.sgid
        && !ns_capable(old, old.user_ns, CAP_SETGID)
    {
        return Err(CredentialError::PermissionDenied);
    }
    Ok(())
}

/// `__sys_setregid` with the pinned BSD-style real/effective/saved GID rules.
/// The decision is repeated on the guarded credential before publication.
pub fn set_current_regid(rgid: u32, egid: u32) -> Result<(), CredentialError> {
    let old = current_cred().map_err(credential_error)?;
    regid_permitted(&old, rgid, egid)?;
    let mut task = current_task_mut().map_err(credential_error)?;
    let old = task.cred;
    regid_permitted(&old, rgid, egid)?;
    let mut new = old;
    if rgid != u32::MAX {
        new.gid = rgid;
    }
    if egid != u32::MAX {
        new.egid = egid;
    }
    if rgid != u32::MAX || (egid != u32::MAX && egid != old.gid) {
        new.sgid = new.egid;
    }
    new.fsgid = new.egid;
    credential::publish_current_cred(&mut task, new)?;
    Ok(())
}

/// A snapshot of the userspace task identity used by syscall consumers.
/// This is deliberately separate from the RCU oracle pool's `pid = id`
/// metadata: those values describe harness slots, not a PID namespace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskIdentity {
    pub pid: i32,
    pub comm: [u8; TASK_COMM_LEN],
    pub cred: Cred,
}

impl TaskIdentity {
    /// The NUL-terminated comm view used by `%s` formatting.
    pub fn comm_bytes(&self) -> &[u8] {
        let len = self
            .comm
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(TASK_COMM_LEN);
        &self.comm[..len]
    }
}

/// Fail-loud states for the bounded init-task publisher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitTaskError {
    AlreadyCreated,
    NotCreated,
    Busy,
    OutOfMemory,
}

/// `union rcu_special` (sched.h:790-798, this pin's form): the
/// four-u8 flag view `b` over the word view `s` of the SAME u32.
/// Mirroring the older five-bitfield generation would map the byte
/// views wrong — docs/design/task-rcu-state.md §4 P3 is the gate.
#[repr(C)]
#[derive(Clone, Copy)]
pub union RcuSpecial {
    /// `b` — the anonymous struct of flags.
    pub b: RcuSpecialBits,
    /// `s` — the whole word (the `__rcu_read_unlock` READ_ONCE).
    pub s: u32,
}

/// The anonymous `b` struct of `union rcu_special`
/// (sched.h:791-796).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RcuSpecialBits {
    /// `blocked` — the task blocked within the read-side section
    /// (the G-2 block path's setter; never set at this phase).
    pub blocked: u8,
    /// `need_qs` — report a quiescent state (the STRICT leg's
    /// setter is compile-out; G-2/G-3 territory).
    pub need_qs: u8,
    /// `exp_hint` — ":793 Hint for performance."
    pub exp_hint: u8,
    /// `need_mb` — ":794 Readers need smp_mb()."
    pub need_mb: u8,
}

/// The three CPU clock classes sampled by POSIX CPU timers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuClockClass {
    Prof,
    Virt,
    Sched,
}

/// The acting task's identity + RCU reader state — the
/// task_struct subset this row pins (sched.h:951-954 field block,
/// declaration order, plus the corpus-observed identity).
pub struct Task {
    /// `rcu_read_lock_nesting` (sched.h:951): the read-side depth —
    /// a plain int under the pin's READ_ONCE/WRITE_ONCE accessors.
    pub rcu_read_lock_nesting: i32,
    /// `rcu_read_unlock_special` (sched.h:952).
    pub rcu_read_unlock_special: RcuSpecial,
    /// `rcu_node_entry` (sched.h:953): the blkd_tasks link —
    /// INIT_LIST_HEAD'd at boot, list-added/del-init'd by the
    /// M-B.32 block path through the `rcu::gp::RcuBlockedTask`
    /// entry contract (the static pool's addresses ARE the links).
    pub rcu_node_entry: ListHead,
    /// `rcu_blocked_node` (sched.h:954): the rcu_node the task is
    /// queued on — modeled as the node SLOT INDEX (the C's
    /// `&rcu_state.node[0]` = `Some(0)`, the R record's `n0`
    /// column; NULL = None), per the trait's recorded pointer
    /// model: the harness node lives in a movable harness machine,
    /// raw addresses there are meaningless to the corpus.
    pub rcu_blocked_node: Option<usize>,
    /// `rcu_tasks_holdout` (sched.h:959, CONFIG_TASKS_RCU=y): the
    /// RCU-tasks flavor env field — NEVER SET in this environment
    /// (the flavor never starts a GP here: a separate subsystem,
    /// tracked obligation), read by the rcupdate.h:183-era holdout
    /// macros the M-B.32 legs run faithfully.
    pub rcu_tasks_holdout: u8,
    /// `pid` — the identity the corpus roster observes for idle slots, or
    /// PID 1 for the separately published userspace init slot (the full
    /// task_struct carries much more; tracked by the row's later slices).
    pub pid: i32,
    /// `pids[PIDTYPE_PGID]` (`kernel/fork.c:2538`): init inherits `init_struct_pid`
    /// (0) from `init_task` until `setpgid()`/`setsid()`.
    pub pgid: i32,
    /// `pids[PIDTYPE_SID]` (`kernel/fork.c:2539`): init inherits `init_struct_pid`
    /// (0) from `init_task` until `setsid()`.
    pub sid: i32,
    /// `comm[TASK_COMM_LEN]`: the executable name, including NUL and zero
    /// padding.  The RCU oracle does not read it; the userspace init publisher
    /// and syscall consumers do.
    pub comm: [u8; TASK_COMM_LEN],
    /// Owned user/ucount registry handles for the current credential.
    /// Zero means that no owner has been published yet.
    pub(crate) user_handle: u64,
    pub(crate) ucount_handle: u64,
    /// Per-thread emulated I/O privilege level (`thread.iopl_emul`).
    pub(crate) iopl_emul: u32,
    /// Owned I/O permission bitmap, allocated lazily by `ioperm`.
    pub(crate) io_bitmap: Option<Box<io_bitmap::IoBitmap>>,
    /// Bounded signal and group-exit state for the current task.
    pub(crate) signal: signal::SignalState,
    /// Dynamically owned POSIX CPU timer records for this task.
    pub(crate) posix_timers: posix_timer::PosixTimerStore,
    /// Task flags, including `PF_NPROC_EXCEEDED` when that producer exists.
    pub(crate) flags: u32,
    /// `RLIMIT_NPROC` current value for `flag_nproc_exceeded`; `None` means
    /// that the boot producer has not supplied a value yet.
    pub(crate) rlimit_nproc: Option<u64>,
    /// `RLIMIT_NPROC` maximum, kept separately for `do_prlimit` permission
    /// checks and for native get/set pairs.
    pub(crate) rlimit_nproc_max: Option<u64>,
    /// Current task credentials, including saved and filesystem IDs.
    pub cred: Cred,
    /// Raw tick-accounted user-mode CPU time in nanoseconds.
    pub(crate) utime: u64,
    /// Raw tick-accounted kernel-mode CPU time in nanoseconds.
    pub(crate) stime: u64,
    /// Total scheduler runtime in nanoseconds.
    pub(crate) sum_exec_runtime: u64,
    /// Start of the current unaccounted execution interval.
    pub(crate) exec_start: u64,
    /// Whether this task currently occupies a CPU.
    pub(crate) on_cpu: bool,
    /// Whether the current interval is user mode rather than kernel mode.
    pub(crate) user_mode: bool,
    /// Whether the init task has a live CPU-time accounting producer.
    pub(crate) cpu_accounting_active: bool,
    /// Absolute deadline for the current CPU-time nanosleep timer.
    pub(crate) nanosleep_deadline: u64,
    /// CPU clock class sampled by the current nanosleep timer.
    pub(crate) nanosleep_clock: CpuClockClass,
    /// Whether a CPU-time nanosleep timer is armed.
    pub(crate) nanosleep_active: bool,
    /// Whether tick sampling has fired the current nanosleep timer.
    pub(crate) nanosleep_fired: bool,
}

impl Task {
    /// The cold state (the C's bss-zeroed pool slot before boot's
    /// INIT_LIST_HEAD pass; `boot_task_pool` runs the init at the
    /// FINAL address, so the self-links stay valid).
    pub const fn new() -> Self {
        Task {
            rcu_read_lock_nesting: 0,
            rcu_read_unlock_special: RcuSpecial { s: 0 },
            rcu_node_entry: ListHead::new(),
            rcu_blocked_node: None,
            rcu_tasks_holdout: 0,
            pid: 0,
            pgid: 0,
            sid: 0,
            comm: [0; TASK_COMM_LEN],
            user_handle: 0,
            ucount_handle: 0,
            iopl_emul: 0,
            io_bitmap: None,
            signal: signal::SignalState::new(false),
            posix_timers: posix_timer::PosixTimerStore::new(),
            flags: 0,
            rlimit_nproc: None,
            rlimit_nproc_max: None,
            // Only the separately published init task receives init_cred.
            // Other task slots fail closed until a real credential producer exists.
            cred: Cred::new(0, 0),
            utime: 0,
            stime: 0,
            sum_exec_runtime: 0,
            exec_start: 0,
            on_cpu: false,
            user_mode: false,
            cpu_accounting_active: false,
            nanosleep_deadline: 0,
            nanosleep_clock: CpuClockClass::Prof,
            nanosleep_active: false,
            nanosleep_fired: false,
        }
    }

    /// Start CPU-time accounting for the published init task. The timestamp
    /// is the live monotonic scheduler-clock sample at task creation.
    pub fn init_cpu_accounting(&mut self, now: u64) {
        self.utime = 0;
        self.stime = 0;
        self.sum_exec_runtime = 0;
        self.exec_start = now;
        self.on_cpu = true;
        self.user_mode = false;
        self.cpu_accounting_active = true;
        self.nanosleep_deadline = 0;
        self.nanosleep_clock = CpuClockClass::Prof;
        self.nanosleep_active = false;
        self.nanosleep_fired = false;
    }

    /// Commit the current scheduler-runtime interval, then select the next
    /// interval's mode. Raw user/system counters change only on CPU ticks.
    pub fn set_user_mode(&mut self, now: u64, user_mode: bool) {
        self.account_delta(now);
        self.user_mode = user_mode;
    }

    /// Change CPU occupancy without losing the interval being committed.
    pub fn set_on_cpu(&mut self, now: u64, on_cpu: bool) {
        self.account_delta(now);
        if on_cpu {
            self.exec_start = now;
        }
        self.on_cpu = on_cpu;
    }

    /// Sample raw tick-accounted user/system time and continuous scheduler
    /// runtime. Only the latter includes the current uncommitted interval.
    pub fn cpu_times(&self, now: u64) -> Option<(u64, u64, u64)> {
        if !self.cpu_accounting_active {
            return None;
        }
        let delta = if self.on_cpu {
            now.wrapping_sub(self.exec_start)
        } else {
            0
        };
        Some((
            self.utime,
            self.stime,
            self.sum_exec_runtime.wrapping_add(delta),
        ))
    }

    /// Arm a CPU-time nanosleep deadline in the selected clock class.
    pub fn arm_cpu_nanosleep(&mut self, deadline: u64, clock: CpuClockClass) {
        self.nanosleep_deadline = deadline;
        self.nanosleep_clock = clock;
        self.nanosleep_active = true;
        self.nanosleep_fired = false;
    }

    /// Disarm and clear the current CPU-time nanosleep timer.
    pub fn disarm_cpu_nanosleep(&mut self) {
        self.nanosleep_deadline = 0;
        self.nanosleep_clock = CpuClockClass::Prof;
        self.nanosleep_active = false;
        self.nanosleep_fired = false;
    }

    /// Charge one periodic CPU tick. The scheduler-runtime interval is
    /// committed first; raw user/system time changes only for a task that is
    /// actually on a CPU. Return whether an armed nanosleep deadline fired.
    pub fn account_process_tick(&mut self, now: u64, user_tick: bool, cputime: u64) -> bool {
        self.account_delta(now);
        if self.cpu_accounting_active && self.on_cpu {
            if user_tick {
                self.utime = self.utime.wrapping_add(cputime);
            } else {
                self.stime = self.stime.wrapping_add(cputime);
            }
        }
        self.check_cpu_nanosleep(now)
    }

    fn check_cpu_nanosleep(&mut self, now: u64) -> bool {
        if !self.nanosleep_active || self.nanosleep_fired {
            return self.nanosleep_fired;
        }
        let Some((utime, stime, sum_exec_runtime)) = self.cpu_times(now) else {
            return false;
        };
        let sample = match self.nanosleep_clock {
            CpuClockClass::Prof => utime.wrapping_add(stime),
            CpuClockClass::Virt => utime,
            CpuClockClass::Sched => sum_exec_runtime,
        };
        if sample >= self.nanosleep_deadline {
            self.nanosleep_fired = true;
        }
        self.nanosleep_fired
    }

    /// Return the most recent user/kernel mode transition. The IRQ frame is
    /// authoritative for an individual tick; this state remains available to
    /// scheduler consumers at non-IRQ transition boundaries.
    pub fn user_mode(&self) -> bool {
        self.user_mode
    }

    fn account_delta(&mut self, now: u64) {
        if !self.cpu_accounting_active || !self.on_cpu {
            return;
        }
        let delta = now.wrapping_sub(self.exec_start);
        self.exec_start = now;
        self.sum_exec_runtime = self.sum_exec_runtime.wrapping_add(delta);
    }

    pub fn user_handle(&self) -> u64 {
        self.user_handle
    }

    pub fn ucount_handle(&self) -> u64 {
        self.ucount_handle
    }

    pub fn iopl_emul(&self) -> u32 {
        self.iopl_emul
    }

    pub fn set_iopl_emul(&mut self, level: u32) {
        assert!(level <= 3, "invalid IOPL level");
        self.iopl_emul = level;
    }

    pub fn io_bitmap(&self) -> Option<&io_bitmap::IoBitmap> {
        self.io_bitmap.as_deref()
    }

    pub fn io_bitmap_mut(&mut self) -> Option<&mut io_bitmap::IoBitmap> {
        self.io_bitmap.as_deref_mut()
    }

    pub fn set_io_bitmap(&mut self, bitmap: Box<io_bitmap::IoBitmap>) {
        self.io_bitmap = Some(bitmap);
    }

    pub fn take_io_bitmap(&mut self) -> Option<Box<io_bitmap::IoBitmap>> {
        self.io_bitmap.take()
    }

    /// Queue a forced signal using the current task's global-init identity.
    pub fn force_sig(&mut self, sig: u32) -> Result<signal::SignalQueue, signal::SignalError> {
        self.signal.force_sig(sig, self.pid == 1)
    }

    /// Dequeue a ready signal and apply the bounded default-action rules.
    pub fn get_signal(&mut self) -> signal::SignalDelivery {
        self.signal.get_signal(self.pid == 1, &mut self.flags)
    }

    /// Select the group exit code and enter the bounded do_exit decision.
    pub fn do_group_exit(&mut self, code: i32) -> signal::ExitDecision {
        self.signal
            .do_group_exit(code, self.pid == 1, &mut self.flags)
    }

    /// sys_exit enters do_exit directly. The last thread synchronizes group state.
    pub fn exit_from_user(&mut self, error_code: u64) -> signal::ExitDecision {
        self.signal.do_exit(
            signal::sys_exit_code(error_code),
            self.pid == 1,
            &mut self.flags,
        )
    }

    pub fn signal_state(&self) -> &signal::SignalState {
        &self.signal
    }

    /// Return `(blocked_pending, blocked)` from the current task's real signal
    /// state for the `rt_sigpending` and `rt_sigprocmask` syscall boundary.
    pub fn signal_masks(&self) -> (u64, u64) {
        (self.signal.pending_blocked(), self.signal.blocked())
    }

    /// Apply a user signal-mask operation while retaining the task as owner of
    /// the blocked set and its unblockable-signal rules.
    pub fn sigprocmask(&mut self, how: i32, set: u64) -> Result<(), signal::SignalError> {
        self.signal.sigprocmask(how, set)
    }

    pub fn posix_timers(&self) -> &posix_timer::PosixTimerStore {
        &self.posix_timers
    }

    pub fn posix_timers_mut(&mut self) -> &mut posix_timer::PosixTimerStore {
        &mut self.posix_timers
    }

    pub fn flags(&self) -> u32 {
        self.flags
    }

    pub fn rlimit_nproc(&self) -> Option<u64> {
        self.rlimit_nproc
    }

    pub fn rlimit_nproc_max(&self) -> Option<u64> {
        self.rlimit_nproc_max
    }

    pub fn rlimit_nproc_pair(&self) -> Option<(u64, u64)> {
        Some((self.rlimit_nproc?, self.rlimit_nproc_max?))
    }

    /// Set the boot-producer pair without bypassing the runtime permission
    /// path.  The current and maximum start equal, as in `fork_init`.
    pub fn set_rlimit_nproc(&mut self, value: Option<u64>) {
        self.rlimit_nproc = value;
        self.rlimit_nproc_max = value;
    }

    /// Apply one `do_prlimit` transition for the current task.  Validation and
    /// the maximum-increase capability check happen before either field is
    /// published, so an error leaves the previous pair intact.
    pub fn update_nproc_limit(
        &mut self,
        actor: &Cred,
        current: u64,
        maximum: u64,
    ) -> Result<(), CredentialError> {
        if current > maximum {
            return Err(CredentialError::InvalidId);
        }
        let old_maximum = self.rlimit_nproc_max.ok_or(CredentialError::NotCreated)?;
        if maximum > old_maximum && !capable(actor, CAP_SYS_RESOURCE) {
            return Err(CredentialError::PermissionDenied);
        }
        self.rlimit_nproc = Some(current);
        self.rlimit_nproc_max = Some(maximum);
        Ok(())
    }

    /// `__set_task_comm`: copy at most `TASK_COMM_LEN - 1` bytes from the
    /// first NUL-terminated string, then zero the complete remainder.  The
    /// input is a byte slice so embedded NUL and overlong names have the same
    /// defined behavior as the pinned C string operation.
    pub fn set_comm(&mut self, buf: &[u8]) {
        let len = buf
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(buf.len())
            .min(TASK_COMM_LEN - 1);
        self.comm = [0; TASK_COMM_LEN];
        self.comm[..len].copy_from_slice(&buf[..len]);
    }

    /// Publish a copy rather than retaining a borrow into the global slot.
    pub fn identity(&self) -> TaskIdentity {
        TaskIdentity {
            pid: self.pid,
            comm: self.comm,
            cred: self.cred,
        }
    }

    /// `READ_ONCE(t->rcu_read_unlock_special.s)`.
    pub fn special_s(&self) -> u32 {
        // SAFETY: `s` and `b` are the two views of the same u32
        // (the C union; repr(C), plain data only — any bit pattern
        // is valid, so reading the inactive view is defined for
        // this POD pair on this host (the pin relies on the same
        // union punning).
        unsafe { self.rcu_read_unlock_special.s }
    }

    /// The `b` flag view of the same word (the per-field prints).
    pub fn special_bits(&self) -> RcuSpecialBits {
        // SAFETY: as special_s (the byte views of the u32 — the
        // little-endian layout both dump sides rely on).
        unsafe { self.rcu_read_unlock_special.b }
    }

    /// Whole-word write (the corpus `p` op's env scripting — NO
    /// pinned writer exists at this phase; writing through the `s`
    /// view makes the byte views the pinned values by layout).
    pub fn special_set(&mut self, s: u32) {
        self.rcu_read_unlock_special = RcuSpecial { s };
    }
}

impl Default for Task {
    fn default() -> Self {
        Self::new()
    }
}

impl reader::RcuTaskState for Task {
    fn nesting_get(&self) -> i32 {
        self.rcu_read_lock_nesting
    }

    fn nesting_set(&mut self, v: i32) {
        self.rcu_read_lock_nesting = v;
    }

    fn special_s(&self) -> u32 {
        Task::special_s(self)
    }
}

impl rcu::gp::RcuBlockedTask for Task {
    fn blocked_get(&self) -> u8 {
        self.special_bits().blocked
    }

    /// The C's `t->rcu_read_unlock_special.b.blocked = true`: a
    /// byte-view store — mirrored as the b-view read-modify-write
    /// (the union punning of `special_bits`; writing the `b` view
    /// with the read-back bytes leaves the other three untouched).
    fn blocked_set(&mut self, v: u8) {
        let mut b = self.special_bits();
        b.blocked = v;
        self.rcu_read_unlock_special = RcuSpecial { b };
    }

    fn need_qs_get(&self) -> u8 {
        self.special_bits().need_qs
    }

    fn special_set(&mut self, v: u32) {
        Task::special_set(self, v);
    }

    fn blocked_node(&self) -> Option<usize> {
        self.rcu_blocked_node
    }

    fn blocked_node_set(&mut self, slot: Option<usize>) {
        self.rcu_blocked_node = slot;
    }

    fn holdout_get(&self) -> bool {
        self.rcu_tasks_holdout != 0
    }

    fn holdout_set(&mut self, v: bool) {
        self.rcu_tasks_holdout = v as u8;
    }

    fn entry_addr(&self) -> u64 {
        // The entry's address: the static-pool slot of `self` —
        // `&t->rcu_node_entry` (first field, so == `&entry.next`,
        // the `ListHead::init` self-link value; the pool is a
        // static array: stable addresses).
        core::ptr::addr_of!(self.rcu_node_entry) as u64
    }

    fn entry_next(&self) -> u64 {
        self.rcu_node_entry.next
    }

    fn entry_prev(&self) -> u64 {
        self.rcu_node_entry.prev
    }

    fn entry_set(&mut self, next: u64, prev: u64) {
        self.rcu_node_entry.next = next;
        self.rcu_node_entry.prev = prev;
    }

    fn links(addr: u64) -> (u64, u64) {
        let t = entry_task(addr);
        (t.entry_next(), t.entry_prev())
    }

    fn set_links(addr: u64, next: u64, prev: u64) {
        entry_task(addr).entry_set(next, prev);
    }
}

static G_TASK_POOL: [Slot<Task>; NUM_TASKS] = [const { Slot::new(Task::new()) }; NUM_TASKS];

// The userspace init task is not an RCU oracle slot.  Keeping it separate
// avoids changing the corpus's CPU-indexed idle identities while giving the
// payload a real task object for PID 1 and exec-time comm publication.
static G_INIT_TASK: Slot<Task> = Slot::new(Task::new());
// 0 = uncreated, 1 = creation claimed, 2 = published.  The creating state
// prevents a concurrent exec reader from observing a half-initialized task.
static G_INIT_STATE: AtomicU8 = AtomicU8::new(0);
/// Publication gate for the separate CPU-time producer. It lets early timer
/// ticks fail closed without borrowing a task slot that is still being booted.
static CPU_ACCOUNTING_ACTIVE: AtomicBool = AtomicBool::new(false);
static INIT_NPROC_RLIMIT: AtomicU64 = AtomicU64::new(0);
static INIT_NPROC_RLIMIT_SET: AtomicBool = AtomicBool::new(false);

/// Supply the boot-time RLIMIT_NPROC producer before publishing init.
pub fn set_init_nproc_rlimit(value: u64) {
    INIT_NPROC_RLIMIT.store(value, Ordering::Release);
    INIT_NPROC_RLIMIT_SET.store(true, Ordering::Release);
}

const INIT_UNCREATED: u8 = 0;
const INIT_CREATING: u8 = 1;
const INIT_PUBLISHED: u8 = 2;

static G_CUR: AtomicUsize = AtomicUsize::new(0);
static G_NR_TASKS: AtomicUsize = AtomicUsize::new(0);
/// The execution CPU used by an installed architecture current-task backend.
/// With no backend this remains the BSP default and the legacy task map is
/// authoritative, preserving the host-model behavior.
static G_EXEC_CPU: AtomicUsize = AtomicUsize::new(0);

/// Architecture-provided per-CPU current-task access. `get` receives the
/// execution CPU and returns the stable task-slot identity. Publication is
/// owned by the architecture's setup/context-switch producers, not by generic
/// task metadata transitions. The backend is installed once, before any
/// current-task caller can use it, and its static storage outlives all readers.
pub struct CurrentTaskBackend {
    pub get: fn(usize) -> usize,
}

static CURRENT_TASK_BACKEND: AtomicPtr<CurrentTaskBackend> = AtomicPtr::new(core::ptr::null_mut());

/// Install the architecture's per-CPU current-task provider. This is a
/// one-time boot publication; replacing a live provider would invalidate the
/// identity and ordering assumptions of existing guards and callers.
pub fn install_current_task_backend(backend: &'static CurrentTaskBackend) {
    let ptr = backend as *const CurrentTaskBackend as *mut CurrentTaskBackend;
    assert!(
        CURRENT_TASK_BACKEND
            .compare_exchange(
                core::ptr::null_mut(),
                ptr,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok(),
        "current-task backend already installed"
    );
}

fn current_task_backend() -> Option<&'static CurrentTaskBackend> {
    let ptr = CURRENT_TASK_BACKEND.load(Ordering::Acquire);
    if ptr.is_null() {
        return None;
    }
    // SAFETY: installation accepts only a shared static reference and publishes
    // that exact address with a release store. The pointee is immutable for the
    // entire process lifetime; no mutable reference is created here.
    Some(unsafe { &*ptr })
}

/// The modeled execution CPU for each task. This is scheduler metadata,
/// not an additional task_struct field; the default is the BSP for every
/// existing corpus and BSP caller.
static G_TASK_CPU: [AtomicUsize; NUM_TASKS] = [const { AtomicUsize::new(0) }; NUM_TASKS];
static G_INIT_CPU: AtomicUsize = AtomicUsize::new(0);

fn init_published() -> bool {
    G_INIT_STATE.load(Ordering::Acquire) == INIT_PUBLISHED
}

fn valid_task_id(id: usize) -> bool {
    id < nr_tasks().max(1) || (id == NUM_TASKS && init_published())
}

/// Total task slots visible to RCU walks.  `nr_tasks()` remains the idle/oracle
/// roster size; the published userspace init slot is an additional reader at
/// `NUM_TASKS` (so active IDs are `0..nr_tasks().max(1)` plus `NUM_TASKS`).
pub fn task_count() -> usize {
    nr_tasks().max(1) + usize::from(init_published())
}

fn active_task_ids(idle_count: usize, include_init: bool) -> impl Iterator<Item = usize> {
    (0..idle_count).chain(include_init.then_some(NUM_TASKS))
}

fn cpu_slot(id: usize) -> &'static AtomicUsize {
    if id == NUM_TASKS {
        &G_INIT_CPU
    } else {
        &G_TASK_CPU[id]
    }
}

fn entry_task(addr: u64) -> Guard<Task> {
    for slot in G_TASK_POOL.iter().chain(core::iter::once(&G_INIT_TASK)) {
        // SAFETY: the static Task is initialized and in bounds. Compute
        // only the field address, never borrow the acting task in a scan.
        let entry = unsafe { &raw const (*slot.as_ptr()).rcu_node_entry };
        if entry as u64 == addr {
            return slot.borrow();
        }
    }
    panic!("blkd_tasks link 0x{addr:x} resolves outside the task pool");
}

pub fn task_mut(id: usize) -> Guard<Task> {
    if id == NUM_TASKS && init_published() {
        G_INIT_TASK.borrow()
    } else {
        G_TASK_POOL[id].borrow()
    }
}

/// Return the stable address of a task slot for an architecture per-CPU
/// pointer. The pointer is an identity handle only: dereferencing it requires
/// the same slot guard used by `task_mut`/`try_current`.
pub fn task_ptr(id: usize) -> *mut Task {
    if id == NUM_TASKS {
        assert!(init_published(), "userspace init task is not published");
        G_INIT_TASK.as_ptr()
    } else {
        assert!(id < NUM_TASKS, "task id out of range");
        G_TASK_POOL[id].as_ptr()
    }
}

/// Resolve a stable task-slot address without dereferencing it. This lets an
/// architecture current-task reader validate a per-CPU pointer while all actual
/// task accesses remain serialized by the existing slot guards.
pub fn id_from_task_ptr(ptr: *const Task) -> Option<usize> {
    let address = ptr as usize;
    for (id, slot) in G_TASK_POOL.iter().enumerate() {
        if slot.as_ptr() as usize == address {
            return Some(id);
        }
    }
    if G_INIT_TASK.as_ptr() as usize == address {
        return Some(NUM_TASKS);
    }
    None
}

pub fn cur_id() -> usize {
    if let Some(backend) = current_task_backend() {
        return (backend.get)(G_EXEC_CPU.load(Ordering::Acquire));
    }
    G_CUR.load(Ordering::Acquire)
}
pub fn nr_tasks() -> usize {
    G_NR_TASKS.load(Ordering::Acquire)
}

pub fn boot_task_pool(n: usize) {
    assert!((1..=NUM_TASKS).contains(&n), "task count out of range");
    credential::reset_registries();
    INIT_NPROC_RLIMIT_SET.store(false, Ordering::Release);
    INIT_NPROC_RLIMIT.store(0, Ordering::Release);
    // A new boot invalidates the separate userspace identity as well. Publish
    // both invalid states before reusing storage, so no reader can retain a
    // stale init snapshot or CPU-time producer across a pool reboot.
    CPU_ACCOUNTING_ACTIVE.store(false, Ordering::Release);
    G_INIT_STATE.store(INIT_UNCREATED, Ordering::Release);
    G_INIT_CPU.store(0, Ordering::Release);
    {
        let mut init = G_INIT_TASK.borrow();
        *init = Task::new();
    }
    for (i, cell) in G_TASK_POOL.iter().enumerate() {
        G_TASK_CPU[i].store(0, Ordering::Release);
        let mut t = cell.borrow();
        *t = Task::new();
        if i < n {
            t.rcu_node_entry.init();
            t.pid = i as i32;
        }
    }
    G_NR_TASKS.store(n, Ordering::Release);
    G_EXEC_CPU.store(0, Ordering::Release);
    set_current(0);
}

/// Create the bounded userspace init task after the boot pool exists.  PID 1
/// is required by the pinned `rest_init`/`alloc_pid` path; this is not a general
/// PID-namespace allocator.  The creation claim and publication state make a
/// failed borrow retryable without exposing a half-initialized task.  Successful
/// publication also selects this slot as `current()` for the boot init task.
pub fn create_init_task() -> Result<TaskIdentity, InitTaskError> {
    if nr_tasks() == 0 {
        return Err(InitTaskError::NotCreated);
    }
    if G_INIT_STATE
        .compare_exchange(
            INIT_UNCREATED,
            INIT_CREATING,
            Ordering::AcqRel,
            Ordering::Acquire,
        )
        .is_err()
    {
        return Err(InitTaskError::AlreadyCreated);
    }
    let mut task = match G_INIT_TASK.try_borrow() {
        Some(task) => task,
        None => {
            G_INIT_STATE.store(INIT_UNCREATED, Ordering::Release);
            return Err(InitTaskError::Busy);
        }
    };
    *task = Task::new();
    task.signal = signal::SignalState::new(true);
    let initial_nproc = if INIT_NPROC_RLIMIT_SET.load(Ordering::Acquire) {
        Some(INIT_NPROC_RLIMIT.load(Ordering::Acquire))
    } else {
        None
    };
    task.rlimit_nproc = initial_nproc;
    task.rlimit_nproc_max = initial_nproc;
    // init/init_task.c: the initial task alone starts with init_cred.  The
    // registry retains its user/ucount objects before publication.
    if credential::initialize_task_cred(&mut task).is_err() {
        *task = Task::new();
        G_INIT_STATE.store(INIT_UNCREATED, Ordering::Release);
        return Err(InitTaskError::OutOfMemory);
    }
    task.rcu_node_entry.init();
    task.pid = 1;
    // INIT_TASK_COMM from include/linux/init_task.h.
    task.set_comm(b"swapper");
    let identity = task.identity();
    drop(task);
    G_INIT_STATE.store(INIT_PUBLISHED, Ordering::Release);
    // The boot creator performs the initial current-task transition. Later
    // scheduler migration/context-switch operations remain separate gates;
    // the architecture publishes its per-CPU pointer at the corresponding
    // init transition rather than hiding that write in this metadata helper.
    set_current(NUM_TASKS);
    Ok(identity)
}

/// Complete the exec-time `__set_task_comm(me, kbasename(filename), true)`
/// transition for the already-created init task.  The filename is truncated at
/// its first NUL before `kbasename` finds the last slash, just as in C.
pub fn exec_init_task(filename: &[u8]) -> Result<TaskIdentity, InitTaskError> {
    if G_INIT_STATE.load(Ordering::Acquire) != INIT_PUBLISHED {
        return Err(InitTaskError::NotCreated);
    }
    let mut task = G_INIT_TASK.try_borrow().ok_or(InitTaskError::Busy)?;
    let c_len = filename
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(filename.len());
    let filename = &filename[..c_len];
    let basename = filename
        .rsplit(|&byte| byte == b'/')
        .next()
        .unwrap_or(filename);
    task.set_comm(basename);
    let identity = task.identity();
    drop(task);
    Ok(identity)
}

/// Borrow the current task without hiding contention or invalid identity.
/// The returned guard owns the slot until the caller finishes its transition.
pub fn try_current() -> Result<Guard<Task>, InitTaskError> {
    let id = cur_id();
    if id == NUM_TASKS && init_published() {
        return G_INIT_TASK.try_borrow().ok_or(InitTaskError::Busy);
    }
    G_TASK_POOL
        .get(id)
        .ok_or(InitTaskError::NotCreated)?
        .try_borrow()
        .ok_or(InitTaskError::Busy)
}

/// Mutable current-task access for credential transitions.  The guard keeps
/// the task alive and serialized through commit or abort.
pub fn current_task_mut() -> Result<Guard<Task>, InitTaskError> {
    try_current()
}

/// Whether the live task CPU-time producer has been published.
pub fn cpu_accounting_active() -> bool {
    CPU_ACCOUNTING_ACTIVE.load(Ordering::Acquire)
}

/// Initialize CPU-time accounting for the published init task. Publication is
/// last, so early timer ticks cannot observe a half-initialized producer.
pub fn init_current_cpu_accounting(now: u64) -> Result<(), InitTaskError> {
    CPU_ACCOUNTING_ACTIVE.store(false, Ordering::Release);
    current_task_mut()?.init_cpu_accounting(now);
    CPU_ACCOUNTING_ACTIVE.store(true, Ordering::Release);
    Ok(())
}

/// Account a transition from kernel mode to user mode.
pub fn enter_user_cpu_mode(now: u64) -> Result<(), InitTaskError> {
    if cpu_accounting_active() {
        current_task_mut()?.set_user_mode(now, true);
    }
    Ok(())
}

/// Account entry into the kernel syscall path.
pub fn account_syscall_entry(now: u64) -> Result<(), InitTaskError> {
    if cpu_accounting_active() {
        current_task_mut()?.set_user_mode(now, false);
    }
    Ok(())
}

/// Account return from the kernel syscall path to user mode.
pub fn account_syscall_exit(now: u64) -> Result<(), InitTaskError> {
    if cpu_accounting_active() {
        current_task_mut()?.set_user_mode(now, true);
    }
    Ok(())
}

/// Mark the current task descheduled when it enters a sleeping wait. The
/// timestamp commits the kernel interval before the wall-clock wait begins.
pub fn account_current_sleep_enter(now: u64) -> Result<(), InitTaskError> {
    if cpu_accounting_active() {
        current_task_mut()?.set_on_cpu(now, false);
    }
    Ok(())
}

/// Mark the current task running again after a sleeping wait. The next
/// interval starts at this timestamp; time spent waiting is not task CPU time.
pub fn account_current_sleep_exit(now: u64) -> Result<(), InitTaskError> {
    if cpu_accounting_active() {
        current_task_mut()?.set_on_cpu(now, true);
    }
    Ok(())
}

/// Arm the current task's CPU-time nanosleep timer after the producer is live.
pub fn arm_current_cpu_nanosleep(deadline: u64, clock: CpuClockClass) -> Result<(), InitTaskError> {
    if !cpu_accounting_active() {
        return Err(InitTaskError::NotCreated);
    }
    current_task_mut()?.arm_cpu_nanosleep(deadline, clock);
    Ok(())
}

/// Disarm the current task's CPU-time nanosleep timer during syscall cleanup.
pub fn disarm_current_cpu_nanosleep() -> Result<(), InitTaskError> {
    if cpu_accounting_active() {
        current_task_mut()?.disarm_cpu_nanosleep();
    }
    Ok(())
}

/// Charge the current task for one periodic tick, using the interrupted
/// mode and the tick duration supplied by the tick layer. The boolean result
/// reports whether an armed CPU-time nanosleep deadline fired. Before
/// publication the tick is outside the producer domain and needs no borrow.
pub fn account_current_process_tick(
    now: u64,
    user_tick: bool,
    cputime: u64,
) -> Result<bool, InitTaskError> {
    if !cpu_accounting_active() {
        return Ok(false);
    }
    Ok(current_task_mut()?.account_process_tick(now, user_tick, cputime))
}

/// Sample the current task's user, system, and total CPU times. `None` means
/// that no live accounting producer has been published.
pub fn current_cpu_times(now: u64) -> Result<Option<(u64, u64, u64)>, InitTaskError> {
    if !cpu_accounting_active() {
        return Ok(None);
    }
    Ok(current_task_mut()?.cpu_times(now))
}

/// Snapshot the current task's credentials.
pub fn current_cred() -> Result<Cred, InitTaskError> {
    if !init_published() {
        return Err(InitTaskError::NotCreated);
    }
    let task = try_current()?;
    if task.user_handle == 0 || task.ucount_handle == 0 {
        return Err(InitTaskError::NotCreated);
    }
    Ok(task.cred)
}

/// Snapshot the current userspace init identity for syscall consumers.  After
/// creation, `current()` selects this same init slot; before creation the RCU
/// oracle retains its idle-task current slot.  A busy slot is reported
/// explicitly rather than being confused with an uncreated task.
pub fn current_userspace_identity() -> Result<TaskIdentity, InitTaskError> {
    if !init_published() {
        return Err(InitTaskError::NotCreated);
    }
    let task = G_INIT_TASK.try_borrow().ok_or(InitTaskError::Busy)?;
    let identity = task.identity();
    drop(task);
    Ok(identity)
}

pub fn set_current(id: usize) {
    assert!(valid_task_id(id), "task id out of range");
    let cpu = cpu_slot(id).load(Ordering::Acquire);
    // This is the host/scheduler metadata transition. Architecture per-CPU
    // current_task publication remains with the x86 setup/context-switch
    // producers; it is not an implicit side effect of selecting a task here.
    G_EXEC_CPU.store(cpu, Ordering::Release);
    G_CUR.store(id, Ordering::Release);
}

/// Return the modeled execution CPU for a task. The mapping is explicit
/// scheduler state; it does not alter the pinned RCU task fields.
pub fn task_cpu(id: usize) -> usize {
    assert!(valid_task_id(id), "task id out of range");
    cpu_slot(id).load(Ordering::Acquire)
}

fn validate_cpu_mapping(id: usize, cpu: usize) {
    assert!(valid_task_id(id), "task id out of range");
    assert!(cpu < rcu::gp::RCU_MODEL_CPUS, "RCU CPU out of range");
    let task = task_mut(id);
    if task.rcu_read_lock_nesting > 0 {
        assert_eq!(
            cpu_slot(id).load(Ordering::Acquire),
            cpu,
            "active task CPU migration requires a context switch"
        );
    }
}

/// Set a task's modeled execution CPU after validating both identifiers.
/// CPU migration and hotplug transitions remain separate obligations.
pub fn set_task_cpu(id: usize, cpu: usize) {
    validate_cpu_mapping(id, cpu);
    cpu_slot(id).store(cpu, Ordering::Release);
}

/// Switch the current task and its execution CPU with validated inputs.
/// An active task cannot change CPU without the scheduler context-switch
/// operation; that operation remains a separate SMP obligation.
pub fn set_current_on_cpu(id: usize, cpu: usize) {
    validate_cpu_mapping(id, cpu);
    // Resolve the destination CPU before updating the shadow selector so the
    // backend reads the same execution CPU. The architecture's actual
    // current_task write remains a separate producer obligation.
    cpu_slot(id).store(cpu, Ordering::Release);
    set_current(id);
}

pub fn current_cpu() -> usize {
    if current_task_backend().is_some() {
        G_EXEC_CPU.load(Ordering::Acquire)
    } else {
        task_cpu(cur_id())
    }
}

pub fn current() -> Guard<Task> {
    task_mut(cur_id())
}

pub fn rcu_read_lock() {
    reader::rcu_read_lock(&mut *current());
}

/// Unlock on the current task's modeled CPU (BSP by default).
pub fn rcu_read_unlock() {
    rcu_read_unlock_on_cpu(current_cpu())
}

/// Unlock the current task's outermost RCU read-side critical section in
/// an explicit caller CPU context.
pub fn rcu_read_unlock_on_cpu(cpu: usize) {
    reader::rcu_read_unlock_on_cpu(&mut *current(), cpu)
}

/// Poll without implicitly scheduling remote quiescent states. The default
/// task CPU map is BSP; explicit SMP callers use [`poll_grace_period_on_cpu`].
/// Preemption transfers each live reader to blkd_tasks before the GP thread
/// runs. Preserve the snapshot while blocked so retries cannot move the goal.
/// No callback runs under these borrows.
pub fn poll_grace_period(wait: &mut Option<u64>) -> bool {
    poll_grace_period_impl(wait, 0, 0, false).expect("RCU BSP is offline")
}

fn require_rcu_cpu(rdp: &rcu::RcuDataCell, cpu: usize) {
    assert!(
        rdp.beenonline
            && rdp.grpmask == (1u64 << cpu)
            && rdp.mynode_is_root
            && rdp.cblist.is_enabled(),
        "RCU CPU {cpu} is not initialized"
    );
}

/// # Safety
/// The caller must hold the stable, serialized per-CPU bank guard for all
/// handles used by the nested polling operations.
unsafe fn poll_split(
    gp: &mut rcu::gp::Machine,
    cpus: &[rcu::RcuDataCell],
    caller_cpu: usize,
    gp_cpu: usize,
    target: u64,
) -> bool {
    if caller_cpu == gp_cpu {
        // SAFETY: the caller's bank guard satisfies the handle contract.
        gp.poll_normal(unsafe { cpus[caller_cpu].handle() }, target)
    } else if caller_cpu < gp_cpu {
        let (left, right) = cpus.split_at(gp_cpu);
        // SAFETY: the two cells are distinct and both remain under the bank
        // guard for the duration of the split poll.
        gp.poll_normal_split(
            unsafe { left[caller_cpu].handle() },
            unsafe { right[0].handle() },
            target,
        )
    } else {
        let (left, right) = cpus.split_at(caller_cpu);
        // SAFETY: the two cells are distinct and both remain under the bank
        // guard for the duration of the split poll.
        gp.poll_normal_split(
            unsafe { right[0].handle() },
            unsafe { left[gp_cpu].handle() },
            target,
        )
    }
}

/// Poll with distinct caller and GP-thread CPU contexts. The caller's
/// slot is used for `start_poll_synchronize_rcu_common`; the GP thread's
/// slot is used for `rcu_gp_init` and `rcu_gp_cleanup`. Each active reader
/// is context-switched on its own modeled CPU, with all such CPUs validated
/// before the first mutation. The default [`poll_grace_period`] wrapper does
/// not implicitly schedule remote QS.
pub fn poll_grace_period_on_cpu(wait: &mut Option<u64>, caller_cpu: usize, gp_cpu: usize) -> bool {
    try_poll_grace_period_on_cpu(wait, caller_cpu, gp_cpu).expect("RCU CPU unavailable")
}

/// A caller with a separate CPU lifecycle must be able to retry after
/// rcutree_report_cpu_starting. Report the missing CPU without advancing
/// the GP, moving readers or implicitly bringing any CPU online.
pub fn try_poll_grace_period_on_cpu(
    wait: &mut Option<u64>,
    caller_cpu: usize,
    gp_cpu: usize,
) -> Result<bool, usize> {
    poll_grace_period_impl(wait, caller_cpu, gp_cpu, true)
}

fn poll_grace_period_impl(
    wait: &mut Option<u64>,
    caller_cpu: usize,
    gp_cpu: usize,
    schedule_remote: bool,
) -> Result<bool, usize> {
    // Independent host allocators can poll concurrently. Serialize only
    // the GP thread step, never the wait for a reader to exit.
    static DRIVER: Slot<()> = Slot::new(());
    let _driver = loop {
        if let Some(guard) = DRIVER.try_borrow() {
            break guard;
        }
        core::hint::spin_loop();
    };
    for cpu in [caller_cpu, gp_cpu] {
        if cpu >= rcu::gp::RCU_MODEL_CPUS {
            return Err(cpu);
        }
    }
    let Some((mut gp, cpus)) = rcu::gp::try_poll_state() else {
        return Ok(false);
    };
    if gp.state.ncpus == 0 && caller_cpu == 0 && gp_cpu == 0 {
        // SAFETY: the shared bank guard keeps the BSP cell alive and serialized.
        gp.boot_bsp(unsafe { cpus[0].handle() });
    }
    let online = gp.node.qsmaskinitnext;
    for cpu in [caller_cpu, gp_cpu] {
        if online & (1u64 << cpu) == 0 {
            return Err(cpu);
        }
    }
    for cpu in 0..rcu::gp::RCU_MODEL_CPUS {
        if online & (1u64 << cpu) != 0 {
            require_rcu_cpu(&cpus[cpu], cpu);
        }
    }
    // Validate every active reader's own CPU before the first context
    // switch can mutate the blocked list or a per-CPU QS slot.  The idle
    // roster occupies 0..nr_tasks().max(1) while the published userspace init
    // slot lives at NUM_TASKS, so walk active task IDs rather than 0..task_count().
    let idle_count = nr_tasks().max(1);
    let include_init = init_published();
    for i in active_task_ids(idle_count, include_init) {
        let cpu = task_cpu(i);
        let t = task_mut(i);
        if t.rcu_read_lock_nesting > 0 && online & (1u64 << cpu) == 0 {
            return Err(cpu);
        }
    }
    let target = *wait.get_or_insert_with(|| rcu::rcu_seq_snap(gp.state.gp_seq));
    for i in active_task_ids(idle_count, include_init) {
        let context_cpu = task_cpu(i);
        let mut t = task_mut(i);
        if t.rcu_read_lock_nesting > 0 && t.rcu_blocked_node.is_none() {
            if t.rcu_node_entry.next == 0 {
                t.rcu_node_entry.init();
            }
            // SAFETY: the shared bank guard covers this context-switch handle.
            gp.note_context_switch(&mut *t, unsafe { cpus[context_cpu].handle() }, true);
        }
    }
    let mut completed = unsafe { poll_split(&mut gp, &*cpus, caller_cpu, gp_cpu, target) };
    if schedule_remote && !completed && !gp.preempt_blocked_readers_cgp() {
        // A pending GP still owes quiescent states from the other online
        // CPUs. Run each in its own context; the GP thread's own QS was
        // already emitted by gp_init. Blocked readers remain gated by
        // note_context_switch and are not hidden by this schedule.
        for cpu in 0..rcu::gp::RCU_MODEL_CPUS {
            if cpu != gp_cpu && online & (1u64 << cpu) != 0 {
                // The first event arms a newly started GP; the second
                // reports the CPU's quiescent state for that GP.
                // SAFETY: the shared bank guard covers each per-CPU QS handle.
                gp.quiesce_cpu(unsafe { cpus[cpu].handle() });
                // SAFETY: the shared bank guard covers each per-CPU QS handle.
                gp.quiesce_cpu(unsafe { cpus[cpu].handle() });
            }
        }
        // Give the GP thread one bounded opportunity to finish after the
        // other CPUs report. A blocked reader or an unfinished CPU still
        // returns RcuGracePending rather than spinning or hiding the wait.
        completed = unsafe { poll_split(&mut gp, &*cpus, caller_cpu, gp_cpu, target) };
    }
    if completed {
        *wait = None;
    }
    Ok(completed)
}
