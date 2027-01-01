# Devname candidate build and first live result — 2027-01-01

Job `4967c454d0c0` exited `0` on live HEAD `fff6ee82…`.  The raw build log,
xtask record, verified image metadata, and exact staged Rust/tools/tests patch
are preserved here.

- Image: `6f8cecebc27885b209904840d7c6c7340d5478658a27059d9e1f7b4cb3914d3c`.
- `xtask verify` passed; see `verify.log`.
- Staged patch SHA256: `63569a735ce0af53cf47233b843ed01b78729618ac3a3cb307f5c246cc983c95`.
- No unstaged Rust/tools/tests edits remained at the build launch; all Rust file
  mtimes precede the job start.

The first candidate Q35 probe with `console=00:03:0.0 panic=-1` did **not** pass.
It reached `B-F11B-PM: console setup on a port with a bound device` in
`serial8250_port.rs:1019` and timed out.  The raw log and metadata are retained
as `rust-failed.log*`.  This is a failed differential, not evidence of closure.
The next change implements the pinned per-device runtime-PM transition through
the real console-setup caller; the full matrix remains pending.  Build job
`bd7526f35540` is the PM-aware candidate.  Staged review also identified that
duplicate-entry option handling must be rechecked before the next candidate:
new options are ignored on duplicates and only validated for a new insertion.
