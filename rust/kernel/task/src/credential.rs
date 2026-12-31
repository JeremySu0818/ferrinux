// SPDX-License-Identifier: GPL-2.0-only
//! User/ucount ownership and prepared-credential transitions.
//!
//! `Cred` remains a copied value.  Ownership of the referenced user and
//! ucount objects is explicit in `Task` and `PreparedCreds`; registry entries
//! use fallible dynamic storage and are removed only after their final owner
//! releases them.  This keeps copied credential snapshots from
//! accidentally becoming owners while preserving prepare/commit/abort
//! failure atomicity.

use super::{
    credential_error, current_task_mut, Cred, CredentialError, Task, UserNamespace, CAP_SETUID,
};
use alloc::vec::Vec;
use rcu::slot::{Guard, Slot};

pub const LSM_SETID_ID: u32 = 1;
pub const LSM_SETID_RE: u32 = 2;
pub const LSM_SETID_RES: u32 = 4;
pub const LSM_SETID_FS: u32 = 8;
pub const PF_NPROC_EXCEEDED: u32 = 0x0000_1000;
pub const SECBIT_NOROOT: u32 = 1 << 0;
pub const SECBIT_NO_SETUID_FIXUP: u32 = 1 << 2;
pub const SECBIT_KEEP_CAPS: u32 = 1 << 4;
pub const UCOUNT_RLIMIT_NPROC: usize = 0;
pub const UCOUNT_COUNTS: usize = 11;
pub const UCOUNT_RLIMIT_COUNTS: usize = 4;

const INVALID_HANDLE: u64 = 0;
const EINVAL: i32 = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UcountType {
    UserNamespaces,
    PidNamespaces,
    UtsNamespaces,
    IpcNamespaces,
    NetNamespaces,
    MntNamespaces,
    CgroupNamespaces,
    TimeNamespaces,
    InotifyInstances,
    InotifyWatches,
    BinfmtMiscInterpreters,
}

impl UcountType {
    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UcountRlimitType {
    NProc,
    MsgQueue,
    SigPending,
    MemLock,
}

impl UcountRlimitType {
    const fn index(self) -> usize {
        self as usize
    }
}

const fn identity_handle(ns: UserNamespace, uid: u32) -> u64 {
    ((ns.id as u64) << 32) | (uid as u64 + 1)
}

fn cred_handle(cred: &Cred) -> u64 {
    identity_handle(cred.user_ns, cred.uid)
}

fn decode_handle(handle: u64) -> Result<(UserNamespace, u32), CredentialError> {
    if handle == INVALID_HANDLE || handle >> 32 != 0 {
        return Err(CredentialError::InvalidHandle);
    }
    let uid = (handle as u32).wrapping_sub(1);
    if uid == u32::MAX {
        return Err(CredentialError::InvalidHandle);
    }
    Ok((UserNamespace::initial(), uid))
}

struct UserEntry {
    handle: u64,
    refs: usize,
}

struct UcountEntry {
    handle: u64,
    refs: usize,
    ucount: [i64; UCOUNT_COUNTS],
    rlimit: [i64; UCOUNT_RLIMIT_COUNTS],
}

impl UcountEntry {
    const fn new(handle: u64) -> Self {
        let mut entry = Self {
            handle,
            refs: 0,
            ucount: [0; UCOUNT_COUNTS],
            rlimit: [0; UCOUNT_RLIMIT_COUNTS],
        };
        // user_namespace_sysctl_init accounts for the initial task once.
        if handle == identity_handle(UserNamespace::initial(), 0) {
            entry.rlimit[UcountRlimitType::NProc.index()] = 1;
        }
        entry
    }
}

static USERS: Slot<Vec<UserEntry>> = Slot::new(Vec::new());
static UCOUNTS: Slot<Vec<UcountEntry>> = Slot::new(Vec::new());

fn lock_users() -> Guard<Vec<UserEntry>> {
    loop {
        if let Some(guard) = USERS.try_borrow() {
            return guard;
        }
        core::hint::spin_loop();
    }
}

fn lock_ucounts() -> Guard<Vec<UcountEntry>> {
    loop {
        if let Some(guard) = UCOUNTS.try_borrow() {
            return guard;
        }
        core::hint::spin_loop();
    }
}

static ROOT_USER: Slot<UserEntry> = Slot::new(UserEntry { handle: 1, refs: 0 });
static ROOT_UCOUNTS: Slot<UcountEntry> = Slot::new(UcountEntry::new(1));

fn lock_root_user() -> Guard<UserEntry> {
    loop {
        if let Some(guard) = ROOT_USER.try_borrow() {
            return guard;
        }
        core::hint::spin_loop();
    }
}

fn lock_root_ucounts() -> Guard<UcountEntry> {
    loop {
        if let Some(guard) = ROOT_UCOUNTS.try_borrow() {
            return guard;
        }
        core::hint::spin_loop();
    }
}

fn is_initial_handle(handle: u64) -> bool {
    handle == identity_handle(UserNamespace::initial(), 0)
}

fn retain_user_handle(handle: u64) -> Result<(), CredentialError> {
    let (_ns, _uid) = decode_handle(handle)?;
    if is_initial_handle(handle) {
        let mut entry = lock_root_user();
        entry.refs = entry
            .refs
            .checked_add(1)
            .ok_or(CredentialError::OutOfMemory)?;
        return Ok(());
    }
    let mut registry = lock_users();
    if let Some(entry) = registry.iter_mut().find(|entry| entry.handle == handle) {
        entry.refs = entry
            .refs
            .checked_add(1)
            .ok_or(CredentialError::OutOfMemory)?;
        return Ok(());
    }
    registry
        .try_reserve(1)
        .map_err(|_| CredentialError::OutOfMemory)?;
    registry.push(UserEntry { handle, refs: 1 });
    Ok(())
}

fn release_user_handle(handle: u64) {
    if handle == INVALID_HANDLE {
        return;
    }
    if is_initial_handle(handle) {
        let mut entry = lock_root_user();
        assert!(entry.refs > 0, "user handle released too many times");
        entry.refs -= 1;
        return;
    }
    let mut registry = lock_users();
    let index = registry
        .iter()
        .position(|entry| entry.handle == handle)
        .expect("user handle released without an owner");
    let entry = &mut registry[index];
    assert!(entry.refs > 0, "user handle released too many times");
    entry.refs -= 1;
    if entry.refs == 0 {
        registry.remove(index);
    }
}

fn retain_ucounts_handle(handle: u64) -> Result<(), CredentialError> {
    let (_ns, _uid) = decode_handle(handle)?;
    if is_initial_handle(handle) {
        let mut entry = lock_root_ucounts();
        entry.refs = entry
            .refs
            .checked_add(1)
            .ok_or(CredentialError::OutOfMemory)?;
        return Ok(());
    }
    let mut registry = lock_ucounts();
    if let Some(entry) = registry.iter_mut().find(|entry| entry.handle == handle) {
        entry.refs = entry
            .refs
            .checked_add(1)
            .ok_or(CredentialError::OutOfMemory)?;
        return Ok(());
    }
    registry
        .try_reserve(1)
        .map_err(|_| CredentialError::OutOfMemory)?;
    let mut entry = UcountEntry::new(handle);
    entry.refs = 1;
    registry.push(entry);
    Ok(())
}

fn release_ucounts_handle(handle: u64) {
    if handle == INVALID_HANDLE {
        return;
    }
    if is_initial_handle(handle) {
        let mut entry = lock_root_ucounts();
        assert!(entry.refs > 0, "ucount handle released too many times");
        entry.refs -= 1;
        return;
    }
    let mut registry = lock_ucounts();
    let index = registry
        .iter()
        .position(|entry| entry.handle == handle)
        .expect("ucount handle released without an owner");
    let entry = &mut registry[index];
    assert!(entry.refs > 0, "ucount handle released too many times");
    entry.refs -= 1;
    if entry.refs == 0 {
        registry.remove(index);
    }
}

fn retain_pair(user: u64, ucounts: u64) -> Result<(), CredentialError> {
    retain_user_handle(user)?;
    if let Err(error) = retain_ucounts_handle(ucounts) {
        release_user_handle(user);
        return Err(error);
    }
    Ok(())
}

fn release_pair(user: u64, ucounts: u64) {
    release_ucounts_handle(ucounts);
    release_user_handle(user);
}

/// `alloc_uid` and `alloc_ucounts` report allocation failure as `EAGAIN` in
/// their respective callers.  Preparation itself retains that distinction by
/// returning `OutOfMemory` to its syscall caller.
fn again_on_allocation_failure(error: CredentialError) -> CredentialError {
    match error {
        CredentialError::OutOfMemory => CredentialError::Again,
        other => other,
    }
}

pub fn inc_rlimit_ucounts(handle: u64, kind: UcountRlimitType, value: i64) {
    if is_initial_handle(handle) {
        let mut entry = lock_root_ucounts();
        let slot = &mut entry.rlimit[kind.index()];
        *slot = slot.wrapping_add(value);
        assert!(*slot >= 0, "negative ucount rlimit");
        return;
    }
    let mut registry = lock_ucounts();
    let entry = registry
        .iter_mut()
        .find(|entry| entry.handle == handle)
        .expect("rlimit update without a ucount owner");
    let slot = &mut entry.rlimit[kind.index()];
    *slot = slot.wrapping_add(value);
    assert!(*slot >= 0, "negative ucount rlimit");
}

pub fn dec_rlimit_ucounts(handle: u64, kind: UcountRlimitType, value: i64) {
    if is_initial_handle(handle) {
        let mut entry = lock_root_ucounts();
        let slot = &mut entry.rlimit[kind.index()];
        *slot = slot.wrapping_sub(value);
        assert!(*slot >= 0, "negative ucount rlimit");
        return;
    }
    let mut registry = lock_ucounts();
    let entry = registry
        .iter_mut()
        .find(|entry| entry.handle == handle)
        .expect("rlimit update without a ucount owner");
    let slot = &mut entry.rlimit[kind.index()];
    *slot = slot.wrapping_sub(value);
    assert!(*slot >= 0, "negative ucount rlimit");
}

fn is_rlimit_overlimit(handle: u64, kind: UcountRlimitType, maximum: u64) -> bool {
    if is_initial_handle(handle) {
        let entry = lock_root_ucounts();
        let maximum = maximum.min(i64::MAX as u64) as i64;
        return entry.rlimit[kind.index()] < 0 || entry.rlimit[kind.index()] > maximum;
    }
    let registry = lock_ucounts();
    let entry = registry
        .iter()
        .find(|entry| entry.handle == handle)
        .expect("rlimit check without a ucount owner");
    let maximum = maximum.min(i64::MAX as u64) as i64;
    entry.rlimit[kind.index()] < 0 || entry.rlimit[kind.index()] > maximum
}

/// Increment one ucount type with the pinned limit check.  The registry
/// owner must already hold the object; namespace creation and the remaining
/// namespace-limit producers stay separate obligations.
pub fn inc_ucount(handle: u64, kind: UcountType) -> Result<(), CredentialError> {
    if is_initial_handle(handle) {
        let mut entry = lock_root_ucounts();
        let slot = &mut entry.ucount[kind.index()];
        if *slot == i64::MAX {
            return Err(CredentialError::Again);
        }
        *slot += 1;
        return Ok(());
    }
    let mut registry = lock_ucounts();
    let entry = registry
        .iter_mut()
        .find(|entry| entry.handle == handle)
        .ok_or(CredentialError::InvalidHandle)?;
    let slot = &mut entry.ucount[kind.index()];
    if *slot == i64::MAX {
        return Err(CredentialError::Again);
    }
    *slot += 1;
    Ok(())
}

pub fn dec_ucount(handle: u64, kind: UcountType) {
    if is_initial_handle(handle) {
        let mut entry = lock_root_ucounts();
        let slot = &mut entry.ucount[kind.index()];
        assert!(*slot > 0, "ucount decremented below zero");
        *slot -= 1;
        return;
    }
    let mut registry = lock_ucounts();
    let entry = registry
        .iter_mut()
        .find(|entry| entry.handle == handle)
        .expect("ucount decrement without an owner");
    let slot = &mut entry.ucount[kind.index()];
    assert!(*slot > 0, "ucount decremented below zero");
    *slot -= 1;
}

pub fn ucount_value(handle: u64, kind: UcountType) -> Option<i64> {
    if is_initial_handle(handle) {
        return Some(lock_root_ucounts().ucount[kind.index()]);
    }
    lock_ucounts()
        .iter()
        .find(|entry| entry.handle == handle)
        .map(|entry| entry.ucount[kind.index()])
}

/// Install a copied credential while transferring registry ownership.
/// New handles are retained before old handles are released, so allocation
/// failure leaves the task's previous credential untouched.
pub(crate) fn publish_current_cred(task: &mut Task, new: Cred) -> Result<(), CredentialError> {
    let new_user = cred_handle(&new);
    let new_ucounts = new_user;
    if new_user == INVALID_HANDLE || new_ucounts == INVALID_HANDLE {
        return Err(CredentialError::InvalidId);
    }
    let old_user = task.user_handle;
    let old_ucounts = task.ucount_handle;
    if old_user == INVALID_HANDLE || old_ucounts == INVALID_HANDLE {
        return Err(CredentialError::NotCreated);
    }
    let retain_user = old_user != new_user;
    let retain_ucounts = old_ucounts != new_ucounts;
    if retain_user {
        retain_user_handle(new_user)?;
    }
    if retain_ucounts {
        if let Err(error) = retain_ucounts_handle(new_ucounts) {
            if retain_user {
                release_user_handle(new_user);
            }
            return Err(error);
        }
    }
    commit_handles(task, new, new_user, new_ucounts);
    Ok(())
}

/// Commit already-retained handles.  The prepared owner transfers them to the
/// task; no additional retain is needed on this path.
fn commit_handles(task: &mut Task, new: Cred, new_user: u64, new_ucounts: u64) {
    let old_user = task.user_handle;
    let old_ucounts = task.ucount_handle;
    if old_user != new_user || task.cred.user_ns != new.user_ns {
        if new_ucounts != INVALID_HANDLE {
            inc_rlimit_ucounts(new_ucounts, UcountRlimitType::NProc, 1);
        }
        if old_ucounts != INVALID_HANDLE {
            dec_rlimit_ucounts(old_ucounts, UcountRlimitType::NProc, 1);
        }
    }
    if old_ucounts != new_ucounts && old_ucounts != INVALID_HANDLE {
        release_ucounts_handle(old_ucounts);
    }
    if old_user != new_user && old_user != INVALID_HANDLE {
        release_user_handle(old_user);
    }
    task.cred = new;
    task.user_handle = new_user;
    task.ucount_handle = new_ucounts;
}

pub(crate) fn initialize_task_cred(task: &mut Task) -> Result<(), CredentialError> {
    let cred = Cred::root();
    let handle = cred_handle(&cred);
    retain_pair(handle, handle)?;
    task.cred = cred;
    task.user_handle = handle;
    task.ucount_handle = handle;
    Ok(())
}

pub(crate) fn reset_registries() {
    *lock_root_user() = UserEntry { handle: 1, refs: 0 };
    *lock_root_ucounts() = UcountEntry::new(1);
    *lock_users() = Vec::new();
    *lock_ucounts() = Vec::new();
}

pub type CredPrepareHook<'a> = Option<&'a mut dyn FnMut(&mut Cred, &Cred) -> i32>;
pub type TaskFixSetuidHook<'a> = Option<&'a mut dyn FnMut(&mut Cred, &Cred, u32) -> i32>;

/// SELinux's `cred_prepare` copies the complete security blob.  An optional
/// hook supplies the remaining LSM prepare transition and its error result.
pub fn security_prepare_creds(hook: CredPrepareHook, new: &mut Cred, old: &Cred) -> i32 {
    new.security = old.security;
    match hook {
        Some(hook) => hook(new, old),
        None => 0,
    }
}

pub(crate) fn cap_emulate_setxuid(new: &mut Cred, old: &Cred) {
    let root = 0;
    if (old.uid == root || old.euid == root || old.suid == root)
        && new.uid != root
        && new.euid != root
        && new.suid != root
    {
        if old.securebits & SECBIT_KEEP_CAPS == 0 {
            new.cap_permitted = 0;
            new.caps = 0;
        }
        new.cap_ambient = 0;
    }
    if old.euid == root && new.euid != root {
        new.caps = 0;
    }
    if old.euid != root && new.euid == root {
        new.caps = new.cap_permitted;
    }
}

pub(crate) fn cap_emulate_setfsuid(new: &mut Cred, old: &Cred) {
    if old.securebits & SECBIT_NO_SETUID_FIXUP != 0 {
        return;
    }
    if old.fsuid == 0 && new.fsuid != 0 {
        new.caps &= !super::CAP_FS_SET;
    }
    if old.fsuid != 0 && new.fsuid == 0 {
        new.caps |= new.cap_permitted & super::CAP_FS_SET;
    }
}

/// `security_task_fix_setuid`: commoncap runs first, followed by an optional
/// external LSM hook.  A denial leaves the prepared object for abort cleanup.
pub fn security_task_fix_setuid(
    hook: TaskFixSetuidHook,
    new: &mut Cred,
    old: &Cred,
    flags: u32,
) -> i32 {
    match flags {
        LSM_SETID_RE | LSM_SETID_ID | LSM_SETID_RES => {
            if old.securebits & SECBIT_NO_SETUID_FIXUP == 0 {
                cap_emulate_setxuid(new, old);
            }
        }
        LSM_SETID_FS => cap_emulate_setfsuid(new, old),
        _ => return -EINVAL,
    }
    match hook {
        Some(hook) => hook(new, old, flags),
        None => 0,
    }
}

/// A prepared credential and its owned user/ucount references.
pub struct PreparedCreds {
    cred: Cred,
    expected: Cred,
    user_handle: u64,
    ucount_handle: u64,
    expected_user_handle: u64,
    expected_ucount_handle: u64,
    active: bool,
}

impl PreparedCreds {
    pub fn cred(&self) -> &Cred {
        &self.cred
    }

    pub fn cred_mut(&mut self) -> &mut Cred {
        &mut self.cred
    }

    pub fn user_handle(&self) -> u64 {
        self.user_handle
    }

    pub fn ucount_handle(&self) -> u64 {
        self.ucount_handle
    }

    /// `set_user`: allocate/reuse the user object for the new real UID and
    /// replace the prepared owner only after the new retain succeeds.
    pub fn set_user(&mut self) -> Result<(), CredentialError> {
        let new_handle = cred_handle(&self.cred);
        if new_handle == INVALID_HANDLE {
            return Err(CredentialError::InvalidId);
        }
        if new_handle == self.user_handle {
            return Ok(());
        }
        retain_user_handle(new_handle).map_err(again_on_allocation_failure)?;
        release_user_handle(self.user_handle);
        self.user_handle = new_handle;
        Ok(())
    }

    /// `set_cred_ucounts`: apply the namespace/UID optimization and replace
    /// the prepared ucount owner with the corresponding dynamic object.
    pub fn set_cred_ucounts(&mut self) -> Result<(), CredentialError> {
        let new_handle = cred_handle(&self.cred);
        if new_handle == INVALID_HANDLE {
            return Err(CredentialError::InvalidId);
        }
        if new_handle == self.ucount_handle {
            return Ok(());
        }
        retain_ucounts_handle(new_handle).map_err(again_on_allocation_failure)?;
        release_ucounts_handle(self.ucount_handle);
        self.ucount_handle = new_handle;
        Ok(())
    }

    /// Apply `flag_nproc_exceeded` before commit.  The early same-ucount return
    /// is part of the pinned operation: a no-op transition does not need to
    /// read the task's RLIMIT_NPROC producer.
    pub fn update_nproc_flag(&self) -> Result<(), CredentialError> {
        let mut task = current_task_mut().map_err(credential_error)?;
        if self.ucount_handle == task.ucount_handle {
            return Ok(());
        }
        let maximum = task.rlimit_nproc.ok_or(CredentialError::Again)?;
        flag_nproc_exceeded(self, &mut task, maximum);
        Ok(())
    }

    /// `commit_creds`: transfer the prepared handles to the current task.
    /// The expected snapshot and both expected handles are checked again so a
    /// concurrent credential transition cannot be overwritten accidentally.
    pub fn commit(mut self) -> Result<(), CredentialError> {
        let mut task = current_task_mut().map_err(credential_error)?;
        if task.cred != self.expected
            || task.user_handle != self.expected_user_handle
            || task.ucount_handle != self.expected_ucount_handle
        {
            return Err(CredentialError::Busy);
        }
        let new = self.cred;
        let new_user = self.user_handle;
        let new_ucounts = self.ucount_handle;
        commit_handles(&mut task, new, new_user, new_ucounts);
        self.active = false;
        Ok(())
    }
}

impl Drop for PreparedCreds {
    fn drop(&mut self) {
        if self.active {
            release_pair(self.user_handle, self.ucount_handle);
        }
    }
}

/// `prepare_creds` with an optional LSM prepare hook.
pub fn prepare_creds_with_hook(hook: CredPrepareHook) -> Result<PreparedCreds, CredentialError> {
    let (old, expected_user, expected_ucounts, retain_user, retain_ucounts) = {
        let task = current_task_mut().map_err(credential_error)?;
        if task.user_handle == INVALID_HANDLE || task.ucount_handle == INVALID_HANDLE {
            return Err(CredentialError::NotCreated);
        }
        let old = task.cred;
        (
            old,
            task.user_handle,
            task.ucount_handle,
            task.user_handle,
            task.ucount_handle,
        )
    };
    retain_pair(retain_user, retain_ucounts)?;
    let mut new = old;
    let rc = security_prepare_creds(hook, &mut new, &old);
    if rc < 0 {
        release_pair(retain_user, retain_ucounts);
        return Err(CredentialError::Security(rc));
    }
    Ok(PreparedCreds {
        cred: new,
        expected: old,
        user_handle: retain_user,
        ucount_handle: retain_ucounts,
        expected_user_handle: expected_user,
        expected_ucount_handle: expected_ucounts,
        active: true,
    })
}

pub fn prepare_creds() -> Result<PreparedCreds, CredentialError> {
    prepare_creds_with_hook(None)
}

/// `__sys_setreuid` for the initial namespace.  The prepared object is
/// discarded on every error, so permission, LSM, allocation, and commit
/// failures cannot publish a partial credential transition.
pub fn set_current_reuid(ruid: u32, euid: u32) -> Result<(), CredentialError> {
    let old = super::current_cred().map_err(credential_error)?;
    if old.user_ns.id != 0 {
        return Err(CredentialError::InvalidId);
    }
    if (ruid != u32::MAX && !valid_initial_uid(ruid))
        || (euid != u32::MAX && !valid_initial_uid(euid))
    {
        return Err(CredentialError::InvalidId);
    }
    let mut prepared = prepare_creds()?;
    let old = *prepared.cred();
    if old.user_ns.id != 0 {
        return Err(CredentialError::InvalidId);
    }
    if ruid != u32::MAX {
        prepared.cred_mut().uid = ruid;
        if old.uid != ruid && old.euid != ruid && !super::ns_capable(&old, old.user_ns, CAP_SETUID)
        {
            return Err(CredentialError::PermissionDenied);
        }
    }
    if euid != u32::MAX {
        prepared.cred_mut().euid = euid;
        if old.uid != euid
            && old.euid != euid
            && old.suid != euid
            && !super::ns_capable(&old, old.user_ns, CAP_SETUID)
        {
            return Err(CredentialError::PermissionDenied);
        }
    }
    if prepared.cred().uid != old.uid {
        prepared.set_user()?;
    }
    if ruid != u32::MAX || (euid != u32::MAX && euid != old.uid) {
        let euid = prepared.cred().euid;
        prepared.cred_mut().suid = euid;
    }
    let euid = prepared.cred().euid;
    prepared.cred_mut().fsuid = euid;
    let rc = security_task_fix_setuid(None, prepared.cred_mut(), &old, LSM_SETID_RE);
    if rc < 0 {
        return Err(CredentialError::Security(rc));
    }
    prepared.set_cred_ucounts()?;
    prepared.update_nproc_flag()?;
    prepared.commit()
}

fn valid_initial_uid(uid: u32) -> bool {
    uid != u32::MAX
}

/// Inspect registry ownership without exposing mutable registry storage.
pub fn user_refcount(handle: u64) -> Option<usize> {
    if is_initial_handle(handle) {
        return Some(lock_root_user().refs);
    }
    lock_users()
        .iter()
        .find(|entry| entry.handle == handle)
        .map(|entry| entry.refs)
}

pub fn ucount_refcount(handle: u64) -> Option<usize> {
    if is_initial_handle(handle) {
        return Some(lock_root_ucounts().refs);
    }
    lock_ucounts()
        .iter()
        .find(|entry| entry.handle == handle)
        .map(|entry| entry.refs)
}

pub fn ucount_rlimit(handle: u64, kind: UcountRlimitType) -> Option<i64> {
    if is_initial_handle(handle) {
        return Some(lock_root_ucounts().rlimit[kind.index()]);
    }
    lock_ucounts()
        .iter()
        .find(|entry| entry.handle == handle)
        .map(|entry| entry.rlimit[kind.index()])
}

pub fn registry_len() -> (usize, usize) {
    // The initial user and ucount objects are static, just as in the pin.
    (lock_users().len() + 1, lock_ucounts().len() + 1)
}

/// The pinned `flag_nproc_exceeded` operation is kept separate from credential
/// preparation so callers can provide the task's actual RLIMIT_NPROC producer.
pub fn flag_nproc_exceeded(prepared: &PreparedCreds, task: &mut Task, maximum: u64) {
    if prepared.ucount_handle == task.ucount_handle {
        return;
    }
    let over = is_rlimit_overlimit(prepared.ucount_handle, UcountRlimitType::NProc, maximum);
    if over && prepared.user_handle != identity_handle(UserNamespace::initial(), 0) {
        task.flags |= PF_NPROC_EXCEEDED;
    } else {
        task.flags &= !PF_NPROC_EXCEEDED;
    }
}
