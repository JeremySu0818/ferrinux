# NX enablement and W+X mapping parity

## Source-derived mismatch

Pinned `arch/x86/kernel/head_64.S:378-401` enables `EFER.NXE` when CPUID
reports NX and marks early identity PMDs accordingly. `mark_rodata_ro`
(`arch/x86/mm/init_64.c:1359-1387`) then makes the kernel image read-only and
applies NX from `text_end` through `_brk_end`. The payload previously excluded
the whole image from NX and never set `EFER.NXE`, leaving writable executable
identity-map entries and reporting 1,297 W+X pages.

The distinguishing input is a writable data/BSS page after `text_end`: the
reference has NX set, while the old payload has RW set and NX clear. The first
divergent transition is the leaf/PMD flag write; the downstream observations are
the W+X count and whether later data and `/init` accesses survive.

## Discriminating experiments

All probes used disposable QEMU VMs and the pinned QEMU 11.1.4 binary.

| candidate | image SHA-256 (prefix) | observed result |
|---|---|---|
| pre-fix payload | `4e0a81d6…` | completed boot; `FAILED, 1297 W+X pages found` |
| remove NX exclusion only | `408d99c9…` | no completion marker; boot failed near the read-only transition |
| add conditional EFER.NXE at payload `entry64` | `4ad24c95…` | completed boot; `FAILED, 509 W+X pages found` |
| also NX uncovered huge PMDs | `ea530e4a…` | completed boot; `passed, no W+X pages found` |
| production candidate | `0b92ee2f…` | `xtask verify` passed; completed boot with zero W+X pages |

The first probe shows that simply enabling NX leaves is not sufficient. The
second shows that EFER.NXE is required on the actual compressed-handoff path.
The third isolates the remaining uncovered huge identity-map entries. Raw
runner and serial logs for every row are preserved as gzip files.

The PD dump at `run_init` showed 509 uncovered huge PMDs and three already split
kernel-image PMDs. `nx_remaining_huge_pages` changes only present huge entries;
non-present and non-leaf entries are unchanged. `run_init` subsequently installs
its explicit executable user mappings for PD1 and PD127. Other PMDs already lack
the user mapping required by the existing loader and are not silently claimed as
supported by this change.

## Verification boundary

- Workspace job `8d9952b0bd39` passed **2,181 tests with zero failures or ignored
  cases**. The raw log and exact three-file staged snapshot were inspected, and
  `nx_remaining_huge_pages_marks_only_present_huge_entries` is present and `ok`.
- `arch-x86-mm` debug and release tests, formatting, and host/target Clippy passed.
  Payload target Clippy has the same 27 warnings as the pre-W+X control; host
  payload Clippy retains the existing `no_std` unwinding limitation.
- The final compressed image `0b92ee2fa85826bf199deb1c552f27c6bb01f11be0dc339d468e0df79ba0d793`
  passed `xtask verify` and a complete boot with zero W+X pages.
- The uncompressed candidate and the pre-W+X uncompressed control both stop at
  the same pre-existing `f15 tables rsdp-bootparam out of model 0x0` sentinel.
  That layout limitation remains open and is not attributed to this change.
- Final boot matrix job `dbf0a7aaea47` passed **20/20 DIFF-PASS**, with all eight
  boots complete on attempt 1, panic-free, zero W+X pages, and matching image
  metadata. Final remove/reinsert probes on the same image also matched the
  reference: possible `0x7`, present `0x7 -> 0x5 -> 0x7`, online `0x7 -> 0x5`.
  General AML, scheduler/IRQ interleaving, `maxcpus>4`, registry/descriptor
  lifetime, duplicate `-acpitable`, and the permanent payload XArray producer
  remain open.
