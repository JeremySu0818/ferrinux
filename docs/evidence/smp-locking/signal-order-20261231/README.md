# Forced signal order

Source comparison against d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5.
On e61fae47 plus tests, running cargo test --locked -p task --test signal
in rust/ failed four cases. SIGCONT left pending stops, signal 1 displaced
an unblocked synchronous handler, SIGTERM lacked the group SIGKILL bit
and explicit exit retained SIGNAL_UNKILLABLE. See before.log.gz.
The same command, cargo fmt --check -p task, cargo clippy --locked -p task
--all-targets and cargo test --release --locked -p task passed in after.log.gz.
The job records give commands for workspace (2591 passed) and the x86_64
build and matrix (20 checks passed on image a9ff9ccc85f6, no retries).
The matrix checks boot regressions. The task assertions compare Rust
state and decisions with pinned source predictions, without a live Linux
signal differential. See live-gp-termination.md for remaining gates.
