# Credential transition reference probe — 2026-12-31

Status: reference-only prerequisite evidence for the next credential unit; no
Rust setuid/setgid implementation or parity is claimed yet.

The probe drops the init UID/EUID to 1000, attempts to return to 0, and then
checks priority/debug behavior as the unprivileged task.  The pinned reference
reports:

- `SETUID=0`, `UID_AFTER=1000`, `EUID_AFTER=1000`;
- `SETUID_BACK=-1` (`EPERM`);
- unprivileged priority 7 returns `-1` (`EPERM`) and leaves priority 0;
- unprivileged debug enable returns `-13` (`EACCES`), while clear returns 0.

`reference.log.gz` and `reference.log.meta.gz` preserve the raw QEMU 11.1.4
result. `probe.rs`, `probe-initramfs.cpio.gz`, and `compare.py` preserve the
reproduction inputs. The next implementation must provide a real per-task
credential transition and failure-preserving retry, not a test-only global
credential switch.
