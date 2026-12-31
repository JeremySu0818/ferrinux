# mark_rodata_ro Lower-Bound & Pre-Text NX Fix (`mark-rodata-start-20261231`)

## Upstream Contract (Pinned Linux `v7.3.9` @ `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`)

- `arch/x86/mm/init_64.c:1359-1388` (`mark_rodata_ro`):
  - `set_memory_ro(start, (end - start) >> PAGE_SHIFT)` clears `_PAGE_RW` only
    on `[PFN_ALIGN(_text), __end_rodata_hpage_align)`, never on pages below
    `start`.
  - `set_memory_nx(text_end, (all_end - text_end) >> PAGE_SHIFT)` sets
    `_PAGE_NX` on `[PFN_ALIGN(_etext), roundup(_brk_end, PMD_SIZE))`.
- `arch/x86/mm/init.c:590,773` (`init_memory_mapping`) maps direct-map RAM
  outside kernel text (including low memory below `_text`) with `PAGE_KERNEL`
  (`PTE_RW | PTE_NX`).
- `arch/x86/mm/dump_pagetables.c:463` (`debug_checkwx`) asserts zero W+X leaf
  entries across the page tables.

## Defect Fixed

`arch_x86_mm::mark_rodata_ro` (`rust/arch/x86/mm/src/lib.rs:185-190`) checked
only `if phys < protect_end` when clearing `PTE_RW` and only `if phys >= nx_start`
when setting `PTE_NX`. For any non-2MiB-aligned `text_start` (for example the
uncompressed `PAYLOAD_BASE = 0x100000` layout or any unaligned `_text` inside a
split PMD), every direct-map page in `[first << PMD_SHIFT, protect_start)` below
`_text` was erroneously marked read-only and executable (`PTE_RW == 0`,
`PTE_NX == 0`) instead of writable and non-executable (`PTE_RW | PTE_NX`).

The fix requires `phys >= protect_start && phys < protect_end` to clear `PTE_RW`,
sets `PTE_NX` for `(phys < protect_start || phys >= nx_start)` (respecting
`nx_exclude`), and uses `protect_end.saturating_sub(protect_start) >> 10` for
`protect_kb`.

## Verification Evidence

- Base HEAD: `b975b74b49ec425bd0fcb84a6d94c218991ee0f6`
- Red reproduction (`red.log` inside `build-and-unit-logs.tar.gz`):
  `mark_rodata_ro_preserves_rw_nx_below_text_start` failed before the fix at
  `pds[0][0] & PTE_RW` (`left: 0, right: 2`).
- Green crate checks (`clippy.log`, `test-debug.log`, `test-release.log` inside
  `build-and-unit-logs.tar.gz`):
  - `rustfmt --check rust/arch/x86/mm/src/lib.rs rust/arch/x86/mm/tests/mm_cells.rs`
  - `cargo clippy --manifest-path rust/Cargo.toml --locked -p arch-x86-mm --tests -- -D warnings`
  - `cargo test --manifest-path rust/Cargo.toml --locked -p arch-x86-mm`: 14/14 passed (debug & release).
- Build & image verification (`build-c2141e7447c5.json.gz`,
  `dist/build-record-mark-rodata-start-20261231.json`, `build2.log` in tarball):
  - Candidate image SHA-256: `d86afc4adf1152b1ed409c8294a1936b49dbfcca4862c20d802b6160fab18508`
  - Initial failed invocation with `--record` path argument (`build-a3281729e477-failed.json.gz`,
    `build-a3281729e477-failed.log` in tarball) is preserved.
- Workspace exercise (`workspace-41be9369c077.json.gz`, `workspace.log`):
  - 2,612 passed, 0 failed, 0 ignored.
  - Initial failed invocation with `/tmp/` log path (`exercise-9dd7f60ffc37-failed.json.gz`,
    `exercise-9dd7f60ffc37-failed.log` in tarball) is preserved.
- Q35 boot matrix (`matrix-487cb8a4da87.json.gz`, `matrix.tar.gz`,
  `matrix.log.gz`) on pinned QEMU 11.1.4: 20/20 passed on attempt 1 (no retries).

## Remaining Gaps

- General CPA (`change_page_attr_set_clr`), large-page splitting/merging across
  arbitrary virtual ranges, `set_ftrace_ops_ro`, and `CONFIG_CPA_DEBUG` remain open.
