// SPDX-License-Identifier: GPL-2.0-only
//! Exec security and credential state for the newc initramfs path.
//!
//! `alloc_bprm` zero-initializes `linux_binprm.secureexec`.  The commoncap
//! hook sets it when the exec gains privilege.  Newc archives do not carry
//! security xattrs, so this bounded producer has no file-capability input;
//! file capabilities and the other LSM hooks remain separate obligations.
//!
//! The early init task has no audit context.  Consequently the pinned
//! `audit_log_bprm_fcaps` dummy-context leg returns zero on this path.  A real
//! audit context, unsafe/ptracer transitions, NO_NEW_PRIVS, additional user
//! namespaces, and general VFS exec remain outside this bounded producer.

use super::{
    credential::{self, PreparedCreds, SECBIT_KEEP_CAPS, SECBIT_NOROOT},
    Cred, CredentialError,
};

pub const S_ISUID: u32 = 0o4000;
pub const S_ISGID: u32 = 0o2000;
pub const S_IXGRP: u32 = 0o010;

const EPERM: i32 = 1;

/// The file metadata needed by the newc commoncap exec transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExecFile {
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
}

impl ExecFile {
    pub const fn new(mode: u32, uid: u32, gid: u32) -> Self {
        Self { mode, uid, gid }
    }
}

/// `cap_issubset(set, subset)`: every bit in `set` is also in `subset`.
fn cap_subset(set: u64, subset: u64) -> bool {
    set & !subset == 0
}

/// `cap_ambient_invariant_ok` from include/linux/cred.h.
fn cap_ambient_invariant_ok(cred: &Cred) -> bool {
    cap_subset(cred.cap_ambient, cred.cap_permitted & cred.cap_inheritable)
}

/// Apply `prepare_exec_creds`, `bprm_fill_uid`, and the no-file-capability
/// commoncap transition to an already prepared credential.
///
/// The caller has established executable access, a suid-allowed mount, clear
/// `NO_NEW_PRIVS`, initial-namespace mappings, and no unsafe/ptracer
/// restriction.  Thus the downgrade leg is not taken.  S_ISGID additionally
/// requires S_IXGRP, exactly as in `bprm_fill_uid`.
fn apply_exec_initramfs(
    new: &mut Cred,
    old: &Cred,
    file: ExecFile,
) -> Result<u64, CredentialError> {
    if old.user_ns.id != 0 || new.user_ns.id != 0 {
        return Err(CredentialError::InvalidId);
    }
    if !cap_ambient_invariant_ok(old) {
        return Err(CredentialError::Security(-EPERM));
    }

    // prepare_exec_creds: saved and filesystem IDs initially follow the
    // effective IDs before bprm_fill_uid changes the latter.
    new.suid = new.euid;
    new.fsuid = new.euid;
    new.sgid = new.egid;
    new.fsgid = new.egid;

    // bprm_fill_uid for the bounded nop-idmap, suid-allowed newc mount.
    // Both IDs must have mappings; otherwise it returns without applying
    // either set-ID transition.  u32::MAX is invalid in the initial namespace.
    if file.uid != u32::MAX && file.gid != u32::MAX {
        if file.mode & S_ISUID != 0 {
            new.euid = file.uid;
        }
        if file.mode & (S_ISGID | S_IXGRP) == (S_ISGID | S_IXGRP) {
            new.egid = file.gid;
        }
    }

    // get_file_caps clears the proposed permitted set before looking for
    // file capabilities.  Newc has no security xattrs, so effective=false and
    // has_fcap=false remain; handle_privileged_root may subsequently restore
    // the privileged-root set from the old bounding/inheritable sets.
    new.cap_permitted = 0;
    let root_uid = 0;
    let root_privileged = old.securebits & SECBIT_NOROOT == 0;
    let mut effective = false;
    if root_privileged {
        if new.euid == root_uid || new.uid == root_uid {
            new.cap_permitted = old.cap_bset | old.cap_inheritable;
        }
        if new.euid == root_uid {
            effective = true;
        }
    }

    // This is commoncap's pre-downgrade id_changed predicate.  The bounded
    // caller has bprm->unsafe == 0 and a ptracer-capable current task, so the
    // conditional downgrade below cannot be entered.
    let id_changed = new.euid != old.euid || !old.in_group(new.egid);

    new.suid = new.euid;
    new.fsuid = new.euid;
    new.sgid = new.egid;
    new.fsgid = new.egid;

    // File capabilities or a set-ID change cancels ambient capabilities.
    if id_changed {
        new.cap_ambient = 0;
    }

    // With no file capabilities the file-derived permitted/inheritable terms
    // are empty.  handle_privileged_root may have supplied the root set;
    // cap_combine then adds the (possibly cleared) ambient set.
    new.cap_permitted |= new.cap_ambient;

    // pE' = (fE ? pP' : pA').  handle_privileged_root supplies fE for a
    // privileged-root transition; otherwise the newc file has fE=false.
    if effective {
        new.caps = new.cap_permitted;
    } else {
        new.caps = new.cap_ambient;
    }
    if !cap_ambient_invariant_ok(new) {
        return Err(CredentialError::Security(-EPERM));
    }

    // The early init task has no audit context, so this call is the pinned
    // dummy-context no-op.  A real audit-context producer remains open.
    new.securebits &= !SECBIT_KEEP_CAPS;
    if !cap_ambient_invariant_ok(new) {
        return Err(CredentialError::Security(-EPERM));
    }

    // cap_bprm_creds_from_file's final secureexec predicate.  In particular,
    // this is computed from old and the proposed new credential, before the
    // prepared credential is committed.
    let capability_gain =
        new.uid != root_uid && (effective || !cap_subset(new.cap_permitted, new.cap_ambient));
    let secure = id_changed || new.euid != old.uid || new.egid != old.gid || capability_gain;
    Ok(u64::from(secure))
}

/// Compute the proposed credential and `bprm->secureexec` for a newc file.
///
/// This is the pure form of the bounded transition, useful for callers that
/// need to inspect both results without publishing them.
pub fn exec_initramfs(old: &Cred, file: ExecFile) -> Result<(Cred, u64), CredentialError> {
    let mut new = *old;
    let secure = apply_exec_initramfs(&mut new, old, file)?;
    Ok((new, secure))
}

/// Compute `bprm->secureexec` for a newc file with no security xattrs.
pub fn secure_exec_initramfs(old: &Cred, file: ExecFile) -> Result<u64, CredentialError> {
    exec_initramfs(old, file).map(|(_, secure)| secure)
}

/// A prepared exec credential and the secure flag captured before commit.
pub struct PreparedExec {
    prepared: PreparedCreds,
    secure: u64,
}

impl PreparedExec {
    pub fn cred(&self) -> &Cred {
        self.prepared.cred()
    }

    pub fn secure(&self) -> u64 {
        self.secure
    }

    /// `set_cred_ucounts` followed by the guarded `commit_creds` transition.
    /// Every error consumes and drops the prepared owner, leaving the current
    /// task's old credential and handles untouched.  A stale `Busy` result is
    /// never converted into success.
    pub fn commit(mut self) -> Result<(), CredentialError> {
        self.prepared.set_cred_ucounts()?;
        self.prepared.commit()
    }
}

/// Prepare the bounded newc exec credential transition without publishing it.
pub fn prepare_exec_initramfs(file: ExecFile) -> Result<PreparedExec, CredentialError> {
    let mut prepared = credential::prepare_creds().map_err(|error| match error {
        // prepare_bprm_creds collapses every prepare_exec_creds failure to
        // -ENOMEM, including an LSM prepare-hook denial.
        CredentialError::Security(_) => CredentialError::OutOfMemory,
        other => other,
    })?;
    let old = *prepared.cred();
    let secure = apply_exec_initramfs(prepared.cred_mut(), &old, file)?;
    Ok(PreparedExec { prepared, secure })
}
