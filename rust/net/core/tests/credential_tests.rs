// SPDX-License-Identifier: GPL-2.0-only
use fs_core::permission::{Cred, UserNamespace};
use net_core::credential::*;

#[test]
fn initial_root_and_unprivileged_credentials_are_distinct() {
    let root = Cred::root();
    assert!(capable(&root, CAP_NET_ADMIN));
    assert!(capable(&root, CAP_NET_RAW));
    assert!(ns_capable(&root, UserNamespace::initial(), CAP_NET_ADMIN));

    let user = Cred::new(1000, 1000);
    assert!(!capable(&user, CAP_NET_ADMIN));
    assert!(!capable(&user, CAP_NET_RAW));
    assert!(!ns_capable(&user, UserNamespace::initial(), CAP_NET_ADMIN));
}

#[test]
fn unmodeled_namespaces_and_capabilities_fail_closed() {
    let root = Cred::root();
    let other = UserNamespace {
        id: 1,
        parent: Some(0),
    };
    assert!(!ns_capable(&root, other, CAP_NET_ADMIN));
    assert!(!capable(&root, CAP_LAST_CAP + 1));
}
