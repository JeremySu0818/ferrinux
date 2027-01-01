# Console command-line capacity — 2027-01-01

## Implementation

The payload now ignores only `ConsoleErr::TooManyConsoles` at the
`console_setup` caller. This mirrors `console_setup` in pinned
`kernel/printk/printk.c`: it ignores `__add_preferred_console`’s `-E2BIG`
return when all eight command-line slots are occupied. Other registry,
identity, and unsupported-input errors remain fail-loud; the fixed registered
console-list capacity and its `OutOfSpace` path remain separate open work.

Candidate image: `a17cfc0b5b41d844a5a3230b47ebfd9ca1aecdb6aeaa489fe6ceacadbe59bccc`.
The final Rust/tools/tests input SHA256 is
`86b90580c2f6045950fb0b4b1b8ab02f3f6d0f59542e91dabb6821254136c2cd`.

## Differential evidence

The pre-fix Rust boot timed out before kernel output, while the pinned
reference completed with `ttyS0` enabled. The overflow command line contains
nine unique `ttyS` entries followed by a duplicate `ttyS0`, exercising the
capacity return and subsequent duplicate/preferred-console update.

After the fix:

- The overflow-plus-duplicate case completes and matches the reference’s
  early protocol and selected records (`ttyS0` enable, UART identity,
  netconsole, and init markers).
- The eight-unique-entry control also matches.
- The nine-unique-entry no-duplicate control also matches.
- `compare_boot.py` reports `DIFF-PASS` for all three matching reference/Rust
  pairs; `reports/selected-records.txt` records the selected-record equality.

Raw before/after logs, metadata, all control logs, and comparison reports are
preserved here.

Debug job `22d1398cd659` passed **2,664 tests**, with zero failures and zero
ignores; its raw log has the same input SHA256. Clippy’s diagnostic multiset
matches the committed-HEAD baseline, and formatting reports only the same five
pre-existing hunks. Release job `a514b52d0c93` also passed **2,664 tests**, with zero failures and
zero ignores and the same input SHA256. Q35 job `ba181a11f766` exited `0` with **20/20 DIFF-PASS** checks and every boot
on attempt 1; its raw evidence is in `final-matrix/`.
