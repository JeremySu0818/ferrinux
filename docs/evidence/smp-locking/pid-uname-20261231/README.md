# Native init getsid, getpgid, and uname ABI validation

Use bash run.sh with a fresh absolute output directory followed by
reference and candidate from the repository root. The reference is
d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5 defconfig on qemu64 Q35
(pinned QEMU 11.1.4). An initial probe with pid=2 (job 7bb2e1a370b3,
preserved in probe-pid2.tar.gz) confirmed Linux PID 2 is kthreadd
(also inheriting session/pgid 0), observing PID=00000S00000SFF0 on
Linux vs PID=111111111111FF0 on cd3e683a. Switching the nonexistent
PID probe to 9999, job 208a57ae5b81 observed PID=0000SS0000SSFF0 on
Linux and PID=111111111111FF0 on cd3e683a. Job 8a4c09073d94 observed
PID=0000SS0000SSFF0 on candidate image
de4fe25df02fa44505ca651012c398d437d262830145cbbeee1fc3b74dd19e7b.
All final runs used identical init ELF
1d3c030bb589d731a172b16e0521316787a4e8522fe5a69a56a9cb46e7d71ff0
and exited 42 with QEMU status 0.

In order the probe calls getsid(0, 1, 0x1_0000_0000, 0x1_0000_0001,
9999, -1), getpgid(0, 1, 0x1_0000_0000, 0x1_0000_0001, 9999, -1), and
uname(0, -1, stack_buf). In Linux (kernel/fork.c:2538-2539), init
inherits init_struct_pid (0) for PIDTYPE_PGID and PIDTYPE_SID from
init_task until setsid()/setpgid(), and do_getpgid/sys_getsid narrow
pid to 32-bit pid_t and return -ESRCH for unknown/negative PIDs
(kernel/sys.c:1194-1257). Pre-fix Ferrinux unconditionally returned 1
for every getsid/getpgid call, and returned -EINVAL instead of -EFAULT
for uname(NULL) in kernel_syscall::dispatch (kernel/sys.c:1361).

Added pgid/sid fields (initialized to 0) on task::Task, routed
SYS_GETSID and SYS_GETPGID through SyscallSink with 32-bit pid_t
narrowing and current-task lookup in InitSyscallSink, changed
SYS_UNAME NULL handling in kernel_syscall to -EFAULT, and removed the
duplicate SYS_UNAME workaround in dispatch_init_syscall.

cargo fmt --check and Clippy (-D warnings) passed on kernel-syscall
and task. Focused debug and release suites passed. Workspace job
ea6b363dd7b1 passed 2603 tests with 0 failed and 0 ignored. Q35 job
7d508e68cae7 passed 20/20 with eight exits of 99 and no retries.
Multi-task PID tables (including kthreadd PID 2), setsid/setpgid,
PID namespaces, and UTS hostname/domainname updates remain open.
