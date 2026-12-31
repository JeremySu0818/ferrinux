//! Socket capability checks over the shared `fs_core::permission::Cred`.
//!
//! Only the initial user namespace has a producer in this bounded model.
//! Other namespaces fail closed rather than acquiring an unmodeled privilege.

use fs_core::permission::{Cred, UserNamespace};

pub const CAP_NET_ADMIN: u32 = 12;
pub const CAP_NET_RAW: u32 = 13;
pub const CAP_LAST_CAP: u32 = 40;

/// `ns_capable` for the initial-namespace subset.  A non-initial namespace or
/// a non-initial credential is not silently granted a mapping or capability.
pub fn ns_capable(cred: &Cred, ns: UserNamespace, cap: u32) -> bool {
    if cap > CAP_LAST_CAP || ns.id != 0 || cred.user_ns.id != 0 {
        return false;
    }
    cred.has_cap(cap)
}

/// `capable` checks the initial user namespace, as in the pinned
/// `kernel/capability.c`; it is distinct from a socket's namespace check.
pub fn capable(cred: &Cred, cap: u32) -> bool {
    ns_capable(cred, UserNamespace::initial(), cap)
}
