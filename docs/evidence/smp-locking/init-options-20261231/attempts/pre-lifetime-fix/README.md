# Superseded pre-lifetime-fix candidate

This directory preserves image `97981a4f…`, its build record, the passing
workspace retry, and the 20/20 Q35 matrix. A redundant-static-lifetime Clippy
issue was found after those jobs launched, and `main.rs` was then changed.
The matrix and workspace results are therefore retained as superseded
attempts, not as final proof for the lifetime-fixed source. The final candidate
must be rebuilt and reverified independently.
