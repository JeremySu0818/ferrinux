//! Socket capability checks over the shared task credential model.
//!
//! Only the initial user namespace has a producer in this bounded model.
//! Other namespaces fail closed rather than acquiring an unmodeled privilege.

pub use task::{
    capable, ns_capable, CAP_FULL_SET, CAP_LAST_CAP, CAP_SETGID, CAP_SETUID, CAP_VALID_MASK,
};

pub const CAP_NET_ADMIN: u32 = 12;
pub const CAP_NET_RAW: u32 = 13;
pub const CAP_SYS_ADMIN: u32 = 21;
