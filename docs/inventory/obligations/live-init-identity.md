# Userspace init identity

Status: bounded task-identity increment implemented and verified; no general
scheduler, PID-namespace, credential, or timeout parity is claimed.

The pinned `rest_init` path creates init first so it receives PID 1, and
`begin_new_exec` calls `__set_task_comm(me, kbasename(filename), true)` after a
successful exec.  The Rust payload already parses and enters the real `/init`
ELF, but had no userspace task object for that identity.

The candidate keeps the RCU oracle pool unchanged and adds a separate init-task
slot with `TASK_COMM_LEN = 16`, PID 1, `INIT_TASK_COMM = "swapper"`, and exact
`__set_task_comm` truncation/zero padding.  `run_init` calls the exec transition
only after ELF parsing, segment copying, and initial-stack construction succeed.
The actual initramfs filename supplies the basename; it is not a hard-coded log
string.

Focused host regressions cover creation, duplicate creation, exec before
creation, reboot invalidation, basename/NUL handling, and 15-byte truncation.
The first snapshot launch failed before compilation because it omitted the root
xtask workspace; its raw evidence is in
`docs/evidence/task-init-identity-20261231/`.

The reviewed guard issue is addressed in the working candidate: creation and
exec drop the init-slot guard before publication/return, and
`current_userspace_identity` returns `Result<TaskIdentity, InitTaskError>` so a
busy slot is distinct from `NotCreated`.  The preserved build predates this
fix; a new input identity and affected verification are required before closure.

The candidate now also publishes the init slot as `task::current()` after
creation, includes it in RCU task walks via `task_count()`, and gives it an
explicit CPU mapping.  `nr_tasks()` retains the idle/oracle roster meaning for
CPU-hotplug and oracle callers.  Focused current/RCU regressions and the
dependent RCU/SLUB/driver-base suites pass, and the integrated payload passed
`xtask verify` plus a pinned-QEMU boot.  The integrated full workspace passed
2,411 tests with zero failures or ignored cases.  The identity is not yet used
by the timeout consumer.  General scheduler, PID-namespace, credential, and
timeout/rate-limit boundaries remain open.
