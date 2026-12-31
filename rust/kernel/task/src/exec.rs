// SPDX-License-Identifier: GPL-2.0-only
//! Exec security state for the newc initramfs path.
//!
//! `alloc_bprm` zero-initializes `linux_binprm.secureexec`.  The commoncap
//! hook sets it when the exec gains privilege.  Newc archives do not carry
//! security xattrs, so this bounded producer has no file-capability input;
//! file capabilities and the other LSM hooks remain separate obligations.

use crate::Cred;

pub const S_ISUID: u32 = 0o4000;
pub const S_ISGID: u32 = 0o2000;
pub const S_IXGRP: u32 = 0o010;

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

/// Compute `bprm->secureexec` for a newc file with no security xattrs.
///
/// With no file capabilities, a privilege gain can only come from the set-ID
/// transition.  `id_changed` is commoncap's pre-downgrade predicate:
/// `new->euid != old->euid || !in_group_p(new->egid)`.  The final predicate
/// also compares the resulting IDs with the old real UID/GID.  Ownership
/// without S_ISUID/S_ISGID does not itself change either value.  The caller has
/// already established executable access, a suid-allowed mount, clear
/// `NO_NEW_PRIVS`, and initial-namespace mappings; S_ISGID additionally
/// requires S_IXGRP, exactly as in `bprm_fill_uid`.
pub fn secure_exec_initramfs(old: &Cred, file: ExecFile) -> u64 {
    let new_euid = if file.mode & S_ISUID != 0 {
        file.uid
    } else {
        old.euid
    };
    let new_egid = if file.mode & (S_ISGID | S_IXGRP) == (S_ISGID | S_IXGRP) {
        file.gid
    } else {
        old.egid
    };
    let id_changed = new_euid != old.euid || !old.in_group(new_egid);
    u64::from(id_changed || new_euid != old.uid || new_egid != old.gid)
}
