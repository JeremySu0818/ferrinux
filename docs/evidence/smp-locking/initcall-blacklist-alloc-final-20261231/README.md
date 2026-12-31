# Initcall-blacklist allocation milestone (final)

Base Ferrinux revision: `d9d524e0cd1b1d33035cda94d8c2b7154ac0daea`.
Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Final candidate image: `29137e8ca0e4c369caea70522fb78da0994bf95611f92aa55c3bd60365ad4de0`.

## Bounded operation

The payload replaces the fixed eight-entry `initcall_blacklist` array with the
pinned per-token operation from `init/main.c:1232-1256`:

- `BlacklistEntry` is a 24-byte C-layout node (16-byte `list_head` plus an
  eight-byte string pointer) on x86-64;
- the post-echo parse runs once before `setup_log_buf`, and both initcall
  walkers share the persistent circular list;
- every comma token, including an empty token, receives a zeroed node and a
  separate NUL-terminated string through the live memblock producer with
  64-byte alignment;
- a node is linked only after both allocations and the string copy succeed;
  a string-allocation failure leaves the current zeroed node reserved but
  unlinked, while earlier linked entries remain owned by the list;
- lookup walks the list and compares C bytes directly, rejecting embedded
  NULs in the Rust function-name input rather than reading past a terminator.

The implementation and regressions are in `rust/kernel/init/src/lib.rs`,
`rust/kernel/init/tests/initcall_tests.rs`, and
`rust/arch/x86/kernel/kernel-x86-64/src/main.rs`.

## Build and workspace gates

- Final build job `5084167086c9` and `xtask verify` pass on the immutable
  image above. See `build/` for the build record, raw log, staged Rust diff
  hash, image hash, and verification log.
- Final workspace job `1fb507664a1e`: **2,534 passed**, zero failed, zero
  ignored, across 412 result groups. The original `workspace.log.gz` embeds
  the exact staged Rust diff; its receipt, snapshot, and Git blob digest match
  the index.
- Final Q35 matrix job `a8e187bf245d`: **20/20 DIFF-PASS**. `flag256`
  required one documented PIT retry (attempt 2); all other boots passed on
  attempt 1. Raw comparisons, both attempts, metadata, and logs are under
  `matrix/`.
- Focused initcall tests: 12 passed in debug and 12 passed in release.
  Formatting and touched-crate Clippy checks pass; the payload retains its
  pre-existing warnings.

## Producer and consumer evidence

The earlier intentional-kill reference trace `074ade907ef3` (retained under
`../initcall-blacklist-alloc-20261231/attempts/reference-alloc-trace/`) shows
sixteen allocations for eight 100-byte tokens: alternating `0x18`-byte nodes
and `0x65`-byte strings, all aligned to `0x40`, followed by reverse head
insertion (`h` through `a`). The corresponding Rust trace `ad28562672d1`
confirms eight list insertions and a persistent parsed list. The final-image
intentional-kill witness `57c4ee07cc09` (under `producer-gdb/`) independently
confirms the same eight insertions on image `29137e8c…`. These diagnostics are
retained as producer witnesses, not passing boot claims.

The final equal-length matched/control pair in `consumer-pair/` uses
`hpet_late_init` versus fourteen `x` characters. Both sides allocate one node
and one string, holding command-line and token geometry constant:

- Reference jobs `05d86aaf3ef5` (matched) and `898211350451` (control).
- Final candidate jobs `95b1788b7d81` (matched) and `6b73f4d776a0` (control).
- Matched boots emit zero `hpet: 3 channels` and zero `hpet0:` lines on both
  sides; control boots emit one `hpet: 3 channels` line and two `hpet0:` lines
  on both sides.
- `RC=0`, `BADRC=-22`, and `NULLRC=-14` match. Each side's NPROC value is
  unchanged between its matched and control boots (reference 7881, final
  candidate 8029).

This is a bounded **DIFF-PASS for named-initcall consumption**, not a claim of
full kernel or allocator parity.

## Open boundaries and retained attempts

- The original cross-image NPROC probe remains **DIFF-FAIL**: reference 7881
  versus Rust 8029. The small, long, 42-token, and mixed-token attempts are
  retained under `../initcall-blacklist-alloc-20261231/`; they do not establish
  general reservation parity and are not used to synthesize a value or
  reservation.
- A 64-empty-token candidate probe (`46517eb6b367`, retained under
  `../initcall-blacklist-alloc-20261231/capacity-64/`) failed loudly with
  `initcall_blacklist: Failed to allocate 0x1 bytes` when the existing fixed
  `RegionList` capacity was exhausted. Dynamic memblock region growth and the
  full valid-input domain remain open; this is not a reference differential or
  a weakened gate.
- Allocation failure was induced only through that model-capacity path. The
  final intentional-kill witness `d3e1854d982c` (under `failure-gdb/`) shows
  55 earlier nodes still linked, a full 128-region array, and the newly
  allocated `0x18`-byte node zeroed but unlinked when the one-byte string
  allocation fails. This confirms the Rust failure ordering, not reference
  parity. Full failure-state parity, other command-line consumers, general
  NPROC geometry, VT8237 RESUME_EARLY, and the previously recorded VFS/SMP
  gates remain open.
