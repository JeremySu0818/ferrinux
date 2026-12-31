use task::credential::{SECBIT_KEEP_CAPS, SECBIT_NOROOT};
use task::exec::{exec_initramfs, secure_exec_initramfs, ExecFile, S_ISGID, S_ISUID, S_IXGRP};
use task::{Cred, CredentialError, CAP_FULL_SET};

const REGULAR: u32 = 0o100000;
const EXEC: u32 = 0o755;

#[test]
fn ordinary_newc_ownership_does_not_set_secureexec() {
    let old = Cred::root();
    let ordinary = ExecFile::new(REGULAR | EXEC, 0, 0);
    assert_eq!(secure_exec_initramfs(&old, ordinary), Ok(0));

    // Different ownership without a set-ID bit does not change the exec IDs.
    let other_owner = ExecFile::new(REGULAR | EXEC, 123, 456);
    assert_eq!(secure_exec_initramfs(&old, other_owner), Ok(0));
}

#[test]
fn setuid_transition_sets_secureexec_only_when_ids_change() {
    let old = Cred::new(100, 100);
    let changed = ExecFile::new(REGULAR | S_ISUID | EXEC, 200, 100);
    assert_eq!(secure_exec_initramfs(&old, changed), Ok(1));

    let same = ExecFile::new(REGULAR | S_ISUID | EXEC, 100, 100);
    assert_eq!(secure_exec_initramfs(&old, same), Ok(0));

    let root = Cred::root();
    let root_same = ExecFile::new(REGULAR | S_ISUID | EXEC, 0, 0);
    assert_eq!(secure_exec_initramfs(&root, root_same), Ok(0));
}

#[test]
fn setgid_uses_real_gid_and_group_membership() {
    let mut old = Cred::new(100, 100);
    old.groups[0] = 200;
    old.ngroups = 1;

    // The resulting real GID changes even when the group is supplementary.
    let changed_group = ExecFile::new(REGULAR | S_ISGID | EXEC, 100, 200);
    assert_eq!(secure_exec_initramfs(&old, changed_group), Ok(1));

    // S_ISGID without the group-execute bit does not change the exec GID.
    let no_group_exec = ExecFile::new(REGULAR | S_ISGID | (EXEC & !S_IXGRP), 100, 200);
    assert_eq!(secure_exec_initramfs(&old, no_group_exec), Ok(0));

    // The same resulting GID is not a privilege transition.
    old.gid = 200;
    old.egid = 200;
    old.fsgid = 200;
    assert_eq!(secure_exec_initramfs(&old, changed_group), Ok(0));

    // A group outside the old membership changes id_changed directly.
    let outside = ExecFile::new(REGULAR | S_ISGID | EXEC, 100, 300);
    assert_eq!(secure_exec_initramfs(&old, outside), Ok(1));
}

#[test]
fn no_file_caps_clear_permitted_before_privileged_root_restores_it() {
    let mut old = Cred::new(1000, 1000);
    old.caps = CAP_FULL_SET;
    old.cap_permitted = CAP_FULL_SET;
    old.cap_bset = CAP_FULL_SET;

    let ordinary = ExecFile::new(REGULAR | EXEC, 1000, 1000);
    let (new, secure) = exec_initramfs(&old, ordinary).unwrap();
    assert_eq!(new.cap_permitted, 0);
    assert_eq!(new.caps, 0);
    assert_eq!(secure, 0);

    let setuid_root = ExecFile::new(REGULAR | S_ISUID | EXEC, 0, 1000);
    let (new, secure) = exec_initramfs(&old, setuid_root).unwrap();
    assert_eq!(new.cap_permitted, CAP_FULL_SET);
    assert_eq!(new.caps, CAP_FULL_SET);
    assert_eq!(secure, 1);
}

#[test]
fn noroot_and_keep_caps_follow_the_exec_securebits_rules() {
    let mut old = Cred::root();
    old.securebits = SECBIT_NOROOT | SECBIT_KEEP_CAPS;
    old.cap_bset = 0;

    let (new, secure) = exec_initramfs(&old, ExecFile::new(REGULAR | EXEC, 0, 0)).unwrap();
    assert_eq!(new.cap_permitted, 0);
    assert_eq!(new.caps, 0);
    assert_eq!(new.securebits & SECBIT_KEEP_CAPS, 0);
    assert_eq!(secure, 0);
}

#[test]
fn invalid_ambient_invariant_is_not_hidden() {
    let mut old = Cred::root();
    old.cap_inheritable = 0;
    old.cap_ambient = 1;
    assert_eq!(
        secure_exec_initramfs(&old, ExecFile::new(REGULAR | EXEC, 0, 0)),
        Err(CredentialError::Security(-1))
    );
}

#[test]
fn unmapped_file_ids_suppress_both_setid_transitions() {
    let old = Cred::root();
    let file = ExecFile::new(REGULAR | S_ISUID | S_ISGID | EXEC, u32::MAX, 1000);
    let (new, secure) = exec_initramfs(&old, file).unwrap();
    assert_eq!((new.uid, new.euid, new.gid, new.egid), (0, 0, 0, 0));
    assert_eq!(secure, 0);
}
