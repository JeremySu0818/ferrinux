# Initcall-blacklist allocation milestone (superseded attempt)

This candidate is retained for history. The final embedded-NUL-safe revision
is recorded under `../initcall-blacklist-alloc-final-20261231/`.

Base Ferrinux revision: `d9d524e0cd1b1d33035cda94d8c2b7154ac0daea`.
Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Candidate image: `cf50ae75129f1598be0bec35d033aee4c4662e6182ce6850009ad13bc22f195d`.

## Bounded operation

The payload previously kept `initcall_blacklist` entries in an eight-element
static array and did not perform the pinned per-entry allocations. It now
mirrors `init/main.c:1232-1256`:

- `BlacklistEntry` has the C x86-64 layout of a 16-byte `list_head` plus an
  eight-byte string pointer (24 bytes total);
- the post-echo parse runs once, before `setup_log_buf`, and both initcall
  walkers share the resulting persistent list;
- every comma token, including an empty token, gets a zeroed 24-byte node and
  a separate NUL-terminated string allocation through the live memblock
  producer with 64-byte alignment;
- the node is linked only after both allocations and the string copy succeed;
  a string-allocation failure leaves the current zeroed node reserved but
  unlinked, while earlier linked entries remain owned by the list;
- lookup walks the circular list and compares C bytes directly, without a
  UTF-8 conversion or a fixed entry-array bound.

The implementation and host regressions are in `rust/kernel/init/src/lib.rs`,
`rust/kernel/init/tests/initcall_tests.rs`, and
`rust/arch/x86/kernel/kernel-x86-64/src/main.rs`.

## Build and workspace gates

- Build job `a93a14acfd41` and `xtask verify` pass on the immutable image
  above. The build record, raw log, staged Rust diff hash, image hash, and
  verification log are under `build/`.
- Workspace job `f6583f556574`: **2,534 passed**, zero failed, zero ignored,
  across 412 result groups. The original `workspace.log.gz` embeds the exact
  staged Rust diff; its receipt and Git blob digest match the index.
- Q35 matrix job `6649ec1bb6d3`: **20/20 DIFF-PASS**. All eight boots reached
  the model on attempt 1, with no retries and no model panic sentinel. Raw
  comparisons, attempts, metadata, and logs are under `matrix/`.
- Focused initcall tests: 12 passed in debug and 12 passed in release.
  Formatting and touched-crate Clippy checks pass; the payload retains its
  pre-existing warnings.

## Producer witnesses

The intentional-kill reference trace `074ade907ef3` (preserved under
`attempts/reference-alloc-trace/`) shows sixteen allocations for eight
100-byte tokens: alternating `0x18`-byte nodes and `0x65`-byte strings, all
with `0x40` alignment and `initcall_blacklist` as the caller. At handler
return, the list contains the tokens in reverse head-insertion order (`h`
through `a`) with the expected links and strings.

The intentional-kill Rust trace `ad28562672d1` (under `candidate-gdb/`) shows
the same parser publishing eight list insertions and a persistent parsed list.
The snapshot diagnostics `18c416728c4c` and `279542ea9744` (under
`snapshot-geometry/`) show the corresponding reserved extents and flags. These
are diagnostics, not passing boot claims.

## External consumer differential

The equal-length pair in `consumer-pair/` uses `hpet_late_init` versus fourteen
`x` characters as the blacklist value. Both sides allocate one node and one
string, so command-line and token geometry are held constant.

- Reference jobs `22664f9f41d2` (matched) and `6347f84dc765` (control).
- Candidate jobs `41feab3b1b36` (matched) and `26269fcd5110` (control).
- Matched boots emit zero `hpet: 3 channels` and zero `hpet0:` lines on both
  sides; control boots emit one `hpet: 3 channels` line and two `hpet0:` lines
  on both sides.
- `RC=0`, `BADRC=-22`, and `NULLRC=-14` match. Each side's NPROC value is
  unchanged between its matched and control boots (reference 7881, candidate
  8029).

This is a bounded **DIFF-PASS for named-initcall consumption**, not a claim of
full kernel or allocator parity.

## Open boundaries and retained attempts

- The original cross-image NPROC probe remains **DIFF-FAIL**: reference 7881
  versus Rust 8029. The small, long, 42-token, and mixed-token probes are
  preserved under `attempts/`, `differential-42/`, `differential-64/`, and
  `differential-mixed/`; they do not establish general reservation parity and
  are not used to synthesize a value or reservation.
- A 64-empty-token candidate probe (`46517eb6b367`, under `capacity-64/`)
  failed loudly with `initcall_blacklist: Failed to allocate 0x1 bytes` when
  the existing fixed `RegionList` capacity was exhausted. Dynamic memblock
  region growth and the full valid-input domain remain open; this is not a
  reference differential or a weakened gate.
- Allocation failure was induced only through that model-capacity path. Full
  failure-state parity, other command-line consumers, general NPROC geometry,
  VT8237 RESUME_EARLY, and the previously recorded VFS/SMP gates remain open.
