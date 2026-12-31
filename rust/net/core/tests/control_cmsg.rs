use net_core::netlink::{
    validate_netlink_control, CMSG_HDR_LEN, SCM_CREDENTIALS, SCM_RIGHTS, SOL_SOCKET,
};
use net_core::uevent::{EINVAL, EOPNOTSUPP};

fn push_cmsg(buf: &mut Vec<u8>, len: usize, level: i32, kind: i32, body: &[u8]) {
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(&level.to_le_bytes());
    buf.extend_from_slice(&kind.to_le_bytes());
    buf.extend_from_slice(body);
}

#[test]
fn cmsg_shorter_than_header_is_ignored_like_cmsg_firsthdr() {
    assert_eq!(validate_netlink_control(&[]), Ok(()));
    assert_eq!(validate_netlink_control(&[0u8; 8]), Ok(()));
    assert_eq!(
        validate_netlink_control(&[0xFFu8; CMSG_HDR_LEN - 1]),
        Ok(())
    );
}

#[test]
fn cmsg_ok_rejects_short_and_truncated_lengths() {
    let mut zero_len = Vec::new();
    push_cmsg(&mut zero_len, 0, 0, 0, &[]);
    assert_eq!(validate_netlink_control(&zero_len), Err(EINVAL));

    let mut short_len = Vec::new();
    push_cmsg(&mut short_len, CMSG_HDR_LEN - 1, 0, 0, &[]);
    assert_eq!(validate_netlink_control(&short_len), Err(EINVAL));

    let mut over_len = Vec::new();
    push_cmsg(&mut over_len, CMSG_HDR_LEN + 8, 0, 0, &[]);
    assert_eq!(validate_netlink_control(&over_len), Err(EINVAL));

    let mut wrap_len = Vec::new();
    push_cmsg(&mut wrap_len, usize::MAX, 0, 0, &[]);
    assert_eq!(validate_netlink_control(&wrap_len), Err(EINVAL));
}

#[test]
fn scm_send_sol_socket_and_non_socket_levels_match_linux() {
    let mut rights = Vec::new();
    push_cmsg(
        &mut rights,
        CMSG_HDR_LEN,
        SOL_SOCKET as i32,
        SCM_RIGHTS,
        &[],
    );
    assert_eq!(validate_netlink_control(&rights), Err(EINVAL));

    let mut bad_cred = Vec::new();
    push_cmsg(
        &mut bad_cred,
        CMSG_HDR_LEN + 4,
        SOL_SOCKET as i32,
        SCM_CREDENTIALS,
        &[0u8; 4],
    );
    assert_eq!(validate_netlink_control(&bad_cred), Err(EINVAL));

    let mut valid_cred = Vec::new();
    push_cmsg(
        &mut valid_cred,
        CMSG_HDR_LEN + 12,
        SOL_SOCKET as i32,
        SCM_CREDENTIALS,
        &[0u8; 12],
    );
    assert_eq!(validate_netlink_control(&valid_cred), Err(EOPNOTSUPP));

    let mut unknown_sol = Vec::new();
    push_cmsg(&mut unknown_sol, CMSG_HDR_LEN, SOL_SOCKET as i32, 99, &[]);
    assert_eq!(validate_netlink_control(&unknown_sol), Err(EINVAL));

    // Non-SOL_SOCKET cmsgs are skipped by __scm_send; trailing bytes shorter
    // than sizeof(struct cmsghdr) terminate CMSG_NXTHDR cleanly.
    let mut ignored = Vec::new();
    push_cmsg(&mut ignored, CMSG_HDR_LEN + 1, 0, 0, &[0xAAu8; 8]);
    ignored.extend_from_slice(&[0u8; 8]);
    assert_eq!(validate_netlink_control(&ignored), Ok(()));

    // A malformed second cmsg after a skipped first cmsg still fails EINVAL.
    let mut second_bad = Vec::new();
    push_cmsg(&mut second_bad, CMSG_HDR_LEN, 0, 0, &[]);
    push_cmsg(
        &mut second_bad,
        CMSG_HDR_LEN,
        SOL_SOCKET as i32,
        SCM_RIGHTS,
        &[],
    );
    assert_eq!(validate_netlink_control(&second_bad), Err(EINVAL));
}
