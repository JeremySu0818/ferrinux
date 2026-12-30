# Additional declared MPC extents — 2026-12-30

Status: partial unit committed as `f657ad36`.  No general malformed-MPC or
physical-map parity claim.

The temporary probe changes only the declared MPC length and repairs the
checksum over that extent.  Each run uses a fresh disposable QEMU process and
preserves its raw log, injection metadata, and table images under the numbered
directories.  `tools/` contains the probe scripts.

| Declared length | Pinned reference | Pre-fix Rust | Candidate Rust |
| --- | --- | --- | --- |
| 40 (separate control) | orderly shutdown | verified earlier | orderly shutdown; sequence match |
| 43 | orderly shutdown | orderly shutdown | orderly shutdown; sequence match |
| 44 | orderly shutdown | orderly shutdown | orderly shutdown; sequence match |
| 45 | orderly shutdown | `f16 mpc-extent out of model 0x2d` | orderly shutdown; sequence match |
| 46 | orderly shutdown | not run | orderly shutdown; sequence match |
| 64 | orderly shutdown | not run | orderly shutdown; sequence match |
| 65 | orderly shutdown | `f16 mpc-extent out of model 0x41` | orderly shutdown; sequence match |

The 45-byte reference reads the complete first processor entry from initialized
bytes beyond the declared extent, then takes the no-explicit-IRQ fallback.  The
65-byte reference likewise reads the following complete entry.  This follows
the pinned `smp_read_mpc` loop: it tests `count < mpc->length` but advances by
the complete entry size without checking that the entry fits the declared
length.

The candidate retains strict parsing and normal callbacks when declared entries
fit.  A side-effect-free preflight detects a truncated known entry; only then
does the live helper map `declared_length + MPC_MAX_ENTRY_LEN` bytes and use
`parse_c_mapped`.  The preflight invokes no architecture callbacks.  Unknown
entries retain the existing dump path, and insufficient mapped slices still
return `TruncatedEntry` rather than reading out of bounds.  The late dump
callback receives the declared slice, not the larger mapping.  See
`implementation-notes.md` for the ownership and bounds invariants.

Final build job `ef2e4b44cfd3` produced image
`2aa7e4f93cc7b8f51f66d4af9800982827b549ebcf495ee511056bf5553267c4` and passed
`xtask verify`.  MPS host tests pass 10 tests in debug and release; target
Clippy for `mpparse` and the kernel matches the prior warning baseline.  The
40-byte control and all six extent comparisons report `SEQUENCE_MATCH True`;
the normal control also shuts down.  Fresh workspace job `35d5fddea457` passed
2,246 tests and matrix job `56ce9e17e48c` passed 20/20.  The earlier truncated
matrix capture and independent complete boot are preserved in `matrix-failed/`.
The Q35 page-boundary relocation in `page-boundary/` also matches 20 selected
observations and shuts down cleanly.  Non-Q35 mappings and other physical
extents remain open; no general malformed-MPC or physical-map parity claim is
made.
