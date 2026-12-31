use task::exec::{secure_exec_initramfs, ExecFile, S_ISGID, S_ISUID, S_IXGRP};
use task::Cred;

const REGULAR: u32 = 0o100000;
const EXEC: u32 = 0o755;

#[test]
fn ordinary_newc_ownership_does_not_set_secureexec() {
    let old = Cred::root();
    let ordinary = ExecFile::new(REGULAR | EXEC, 0, 0);
    assert_eq!(secure_exec_initramfs(&old, ordinary), 0);

    // Different ownership without a set-ID bit does not change the exec IDs.
    let other_owner = ExecFile::new(REGULAR | EXEC, 123, 456);
    assert_eq!(secure_exec_initramfs(&old, other_owner), 0);
}

#[test]
fn setuid_transition_sets_secureexec_only_when_ids_change() {
    let old = Cred::new(100, 100);
    let changed = ExecFile::new(REGULAR | S_ISUID | EXEC, 200, 100);
    assert_eq!(secure_exec_initramfs(&old, changed), 1);

    let same = ExecFile::new(REGULAR | S_ISUID | EXEC, 100, 100);
    assert_eq!(secure_exec_initramfs(&old, same), 0);

    let root = Cred::root();
    let root_same = ExecFile::new(REGULAR | S_ISUID | EXEC, 0, 0);
    assert_eq!(secure_exec_initramfs(&root, root_same), 0);
}

#[test]
fn setgid_uses_real_gid_and_group_membership() {
    let mut old = Cred::new(100, 100);
    old.groups[0] = 200;
    old.ngroups = 1;

    // The resulting real GID changes even when the group is supplementary.
    let changed_group = ExecFile::new(REGULAR | S_ISGID | EXEC, 100, 200);
    assert_eq!(secure_exec_initramfs(&old, changed_group), 1);

    // S_ISGID without the group-execute bit does not change the exec GID.
    let no_group_exec = ExecFile::new(REGULAR | S_ISGID | (EXEC & !S_IXGRP), 100, 200);
    assert_eq!(secure_exec_initramfs(&old, no_group_exec), 0);

    // The same resulting GID is not a privilege transition.
    old.gid = 200;
    old.egid = 200;
    old.fsgid = 200;
    assert_eq!(secure_exec_initramfs(&old, changed_group), 0);

    // A group outside the old membership changes id_changed directly.
    let outside = ExecFile::new(REGULAR | S_ISGID | EXEC, 100, 300);
    assert_eq!(secure_exec_initramfs(&old, outside), 1);
}
