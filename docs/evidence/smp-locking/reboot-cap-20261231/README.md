# Native init reboot capability, magic, width, and command validation

Use bash run.sh with a fresh absolute output directory followed by
reference and candidate from the repository root. The reference is
d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5 defconfig on qemu64 Q35
(pinned QEMU 11.1.4). Job 10c0b936dc01 observed RBT=II000000PPPP
(exit 42, QEMU exit 0) on Linux and an unauthorized unprivileged
shutdown (QEMU exit 99 before printing RBT=) on d40cf5bd. Job
a3a5f19ec60e observed RBT=II000000PPPP (exit 42, QEMU exit 0) on
candidate image 1df5b72d61879e5b6e3409abf779d0d4ddbb9a465ae9e6832b268eb4ae07bdd1.
All runs used identical init ELF
8239f52769bb53b7cbde756e5b1eac46bb05aa3180f59d1568f740684d330727.

As root (CAP_SYS_BOOT held), the probe tests invalid magic (-EINVAL),
an unknown command 0x11111111 (-EINVAL; pre-fix returned -EPERM),
CAD_OFF/CAD_ON across MAGIC2, MAGIC2A, MAGIC2B, and MAGIC2C, and high
32-bit garbage in magic1/magic2/cmd (ignored per int/unsigned int
syscall parameter widths). After dropping privileges via setuid(1000),
the probe tests bad magic, unknown command, CAD_OFF, and POWER_OFF:
Linux returns -EPERM on all four because CAP_SYS_BOOT is checked first
(kernel/reboot.c:746). Pre-fix Ferrinux omitted CAP_SYS_BOOT, misnamed
0x4321fedc as LINUX_REBOOT_CMD_RESTART, and shut down the VM when
called by an unprivileged task.

Added task::CAP_SYS_BOOT = 22 (include/uapi/linux/capability.h:285),
corrected all LINUX_REBOOT_MAGIC* and LINUX_REBOOT_CMD_* constants
(include/uapi/linux/reboot.h:9-36), gated SYS_REBOOT on CAP_SYS_BOOT
via SyscallSink::can_reboot before narrowed 32-bit magic and command
checks, wired CAD_ON/CAD_OFF to INIT_CAD_ENABLED, POWER_OFF to
shutdown, RESTART to f5_emergency_restart, and unknown commands to
-EINVAL.

cargo fmt --check and Clippy (-D warnings) passed on kernel-syscall
and task. Focused debug and release suites passed. Workspace job
23776a336408 passed 2603 tests with 0 failed and 0 ignored. Q35 job
8e1ad2820e1e passed 20/20 with eight exits of 99 and no retries.
PID-namespace reboot, HALT/RESTART2/SW_SUSPEND/KEXEC, notifier chains,
and full ACPI S5 poweroff remain open.
