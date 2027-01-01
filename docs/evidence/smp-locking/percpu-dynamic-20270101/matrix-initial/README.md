# Initial frozen-image Q35 matrix — 2027-01-01

Job `ddbd6a94139a` exited `1`: **19/20 checks passed, one failed**. The tested
image was `aa49693ab1644f41f06204f35cf64fe6d51e442533214f521dde593152edc2bb`;
the matrix initramfs was `702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.

All comparisons passed except `reg4096`. Its only attempt timed out after 180
seconds with just the SeaBIOS/iPXE text and no kernel completion sentinel;
`cmp-reg-4096.txt` is therefore a DIFF-FAIL caused by the missing boot stream,
not a tuning target. The other 19 boots reached their model and all comparisons
passed. Raw attempts, runner receipts, logs, metadata, and comparison reports
are preserved in this directory.

This failed matrix is retained as evidence, not counted as a pass. A final
lint/safety rebuild and fresh matrix are still required.
