// SPDX-License-Identifier: GPL-2.0-only
use kernel_syscall::*;

struct Sink;

impl SyscallSink for Sink {
    fn write(&mut self, _fd: u64, _buf: *const u8, _count: usize) -> i64 {
        0
    }

    fn getrlimit(&mut self, resource: u32) -> Result<[u64; 2], i64> {
        if resource == RLIMIT_NPROC {
            Ok([123, 456])
        } else {
            Err(-(ENOSYS as i64))
        }
    }

    fn setrlimit(&mut self, resource: u32, _new: *const u8) -> i64 {
        if resource >= RLIM_NLIMITS {
            -(EINVAL as i64)
        } else if resource == RLIMIT_NPROC {
            0
        } else {
            -(ENOSYS as i64)
        }
    }

    fn prlimit64(&mut self, pid: i32, resource: u32, _new: *const u8, _old: *mut u8) -> i64 {
        prlimit64_validate_target(pid, 1, resource).map_or_else(|err| err, |()| 0)
    }

    fn shutdown(&mut self) -> ! {
        panic!("shutdown requested")
    }

    fn iopl(&mut self, level: u64, iopl_out: &mut u32) -> i64 {
        *iopl_out = level as u32;
        0
    }

    fn exit(&mut self, _code: u64) -> ! {
        panic!("exit requested")
    }
}

fn dispatch_get(resource: u32, output: &mut [u8; 16], fault: bool) -> i64 {
    let mut sink = Sink;
    let mut iopl_out = u32::MAX;
    dispatch_with_fallible_user_write(
        SYS_GETRLIMIT,
        [resource as u64, output.as_mut_ptr() as u64, 0, 0, 0, 0],
        &mut sink,
        &mut |ptr, bytes| {
            if fault {
                return -(EFAULT as i64);
            }
            // SAFETY: the test supplies a 16-byte output buffer and the
            // dispatcher supplies exactly that many bytes.
            unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len()) };
            0
        },
        &mut iopl_out,
    )
}

#[test]
fn nproc_limit_is_written_as_two_native_u64_fields() {
    let mut output = [0u8; 16];
    assert_eq!(dispatch_get(RLIMIT_NPROC, &mut output, false), 0);
    assert_eq!(u64::from_le_bytes(output[..8].try_into().unwrap()), 123);
    assert_eq!(u64::from_le_bytes(output[8..].try_into().unwrap()), 456);
}

#[test]
fn invalid_and_unimplemented_resources_do_not_write() {
    let mut output = [0xa5u8; 16];
    assert_eq!(
        dispatch_get(RLIM_NLIMITS, &mut output, false),
        -(EINVAL as i64)
    );
    assert_eq!(output, [0xa5u8; 16]);
    assert_eq!(dispatch_get(0, &mut output, false), -(ENOSYS as i64));
    assert_eq!(output, [0xa5u8; 16]);
}

#[test]
fn user_copy_fault_is_returned() {
    let mut output = [0u8; 16];
    assert_eq!(
        dispatch_get(RLIMIT_NPROC, &mut output, true),
        -(EFAULT as i64)
    );
}

#[test]
fn mutation_syscalls_route_resource_and_pid_checks() {
    let mut output = [0u8; 16];
    let mut old = [0u8; 16];
    let mut sink = Sink;
    let mut iopl_out = u32::MAX;
    assert_eq!(
        dispatch(
            SYS_SETRLIMIT,
            [RLIMIT_NPROC as u64, output.as_mut_ptr() as u64, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        0
    );
    assert_eq!(
        dispatch(
            SYS_SETRLIMIT,
            [RLIM_NLIMITS as u64, output.as_mut_ptr() as u64, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -(EINVAL as i64)
    );
    assert_eq!(
        dispatch(
            SYS_PRLIMIT64,
            [
                0,
                RLIMIT_NPROC as u64,
                output.as_mut_ptr() as u64,
                old.as_mut_ptr() as u64,
                0,
                0
            ],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        0
    );
    assert_eq!(
        dispatch(
            SYS_PRLIMIT64,
            [
                2,
                RLIMIT_NPROC as u64,
                output.as_mut_ptr() as u64,
                old.as_mut_ptr() as u64,
                0,
                0
            ],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -(ESRCH as i64)
    );
}

#[test]
fn prlimit64_checks_pid_before_resource() {
    let mut sink = Sink;
    let mut iopl_out = u32::MAX;
    // SYSCALL_DEFINE4(prlimit64) (kernel/sys.c:1753-1782): find_task_by_vpid
    // (-ESRCH) precedes do_prlimit's resource >= RLIM_NLIMITS (-EINVAL) and
    // per-resource dispatch.
    assert_eq!(
        dispatch(
            SYS_PRLIMIT64,
            [99_999, 999, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -(ESRCH as i64)
    );
    assert_eq!(
        dispatch(
            SYS_PRLIMIT64,
            [u64::from((-1i32) as u32), 999, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -(ESRCH as i64)
    );
    assert_eq!(
        dispatch(
            SYS_PRLIMIT64,
            [99_999, 7, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -(ESRCH as i64)
    );
    // Neighboring controls: valid pid still validates resource.
    assert_eq!(
        dispatch(
            SYS_PRLIMIT64,
            [0, 999, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -(EINVAL as i64)
    );
    assert_eq!(
        dispatch(
            SYS_PRLIMIT64,
            [1, 999, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -(EINVAL as i64)
    );
    assert_eq!(
        dispatch(
            SYS_PRLIMIT64,
            [0, 7, 0, 0, 0, 0],
            &mut sink,
            &mut |_, _| {},
            &mut iopl_out,
        ),
        -(ENOSYS as i64)
    );
}
