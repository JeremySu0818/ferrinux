# x86 capability producer and CPU MODALIAS — 2026-12-30

Status: **partial, committed as `b453117e`**. The active `smp` obligation
remains `recheck`. This is not a claim of complete x86, SMP, userspace-netlink,
or system-wide MODALIAS parity.

## Implemented contract

The new `rust/arch/x86/kernel/cpuid` crate collects the pinned 22 capability
words plus two bug words. It handles direct and scattered CPUID leaves,
speculation implications, dependency clearing, forced set/clear masks, AMD
family-0x0f initialization, topology XTOPOLOGY, and SMP common-mask reduction.
Other vendor/family `c_init` paths return `Unsupported` instead of producing an
uncanonicalized bitmap. The payload attaches the resulting record before CPU
`device_add`, and the real ACPI `processor` driver supplies `DRIVER=processor`
on BIND.

The explicit-subleaf CPUID adapter is required even for subleaf zero: leaf
`0x0b` is subleaf-sensitive. The first live comparison caught the missing
XTOPOLOGY bit when the ECX-undefined helper was used; the corrected image has
all 64 reference feature indices.

## Verification

- Build job `2f45ad88ac03` exited 0. `build-final3.log` and
  `build-final3-record.json` record image
  `81eb4fac51542dc081633b4c0c24c82734b6f248cfd108be280474115dda2806`;
  `image-final3.sha256` independently repeats the image, payload, and stub
  hashes. `verify-final3.log` is the successful `xtask verify` output.
- `RUN-final.log`: exit 0, **2,286 passed**, no failed or ignored tests.
  Its header records the pinned reference and staged Rust inputs.
- `matrix-final3/`: final Q35 matrix job `7a43df6fd1d3` passed **20/20**, with
  one attempt per boot, eight completion markers, and matching image metadata.
- `uevent/final3/rust-boot.log`: the exact image booted the small freestanding
  init; QEMU exit 99 and `CPU-PROBE: done` are present. The earlier large glibc
  probe exceeded the payload's 65,536-byte initramfs limit and is not evidence.
- `uevent/final3/gdb.log` and `callback-0.bin` through `callback-5.bin` capture
  the real production `cpu_uevent` environments at return: three ADDs followed
  by three BINDs. `uevent/final3/comparison.txt` verifies every MODALIAS value
  against the reference, including the trailing newline before NUL, and verifies
  `DRIVER=processor` on every BIND.
- `uevent/final3/reference.log` is the pinned-kernel CPUID/MODALIAS probe used as
  the independent oracle. The reference pin is
  `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The older `RUN.log`, `workspace.log`, `build.log`, and `image.sha256` files in
this directory are retained as superseded candidate history, not final proof.

## Remaining gates

Other vendor/family `c_init` paths, heterogeneous AP-specific CPUID observation,
auxiliary and multi-ID ACPI/OF MODALIAS, general userspace sysfs and netlink
socket syscalls, listener lifecycle, allocation-failure injection, full
RCU/IRQ/online interleaving, early timing, type-2, and the other SMP gates remain
open. The gdb callback observation verifies the production uevent caller; it
does not close the general userspace sysfs/netlink delivery obligation.
