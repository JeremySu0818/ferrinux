# Second real-mode setup producer attempt — superseded

Image `d83afb7aa374a00485eff7f15032374148ef53cf008a492c0c91f9a3c8ea6700`
passed debug/release workspace jobs (2,628 tests each) and targeted quiet/parser
probes. It still lacked the pinned callee-saved-register and `calll`/`retl` ABI
correction identified in `../debug-early-console-final-20270101/review-hold.md`.
The raw workspace logs are preserved here; final verification must be rerun after
that correction.
