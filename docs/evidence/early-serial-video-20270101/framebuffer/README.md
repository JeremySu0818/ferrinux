# Framebuffer capture method and observations

The captures use a QEMU monitor Unix socket with `-S`, `cont`, a wait for the
serial extract-kernel line, `stop`, and quoted `pmemsave` commands for the
4000-byte VGA text buffer and 64 bytes of boot_params. The setup block is
loaded at `0x10000`; the zeropage address is computed from each setup ELF's
`boot_params`/`zp_boot_params` symbol rather than hard-coded across layouts.

- `pre-fix/`: before the setup mode fix, the candidate had mode 0 and a blank
  framebuffer while the reference had SeaBIOS/setup and compressed text.
- `setup-fix/`: after preserving the queried mode in `%bp`, the candidate has
  the SeaBIOS banner and setup row and live mode 3 / 80x25 geometry.
- `combined/`: after the compressed video leg, candidate rows 0 through 10
  match the reference through `early console in extract_kernel`, including
  `No EFI environment detected.` on row 9 and the extract line on row 10.
  Reference rows 11 and later are later decompression producers and are not
  included in the bounded comparison.
- `pre-guard/`: the pre-guard image `e0dd9d7c21fca73bf92786b0d9b5bde10ed8a92f8c812f8313a7d17534a25a09`
  reproduced the same row-prefix match with `capture_framebuffer.py`; its
  `summary.json` records `rows_through_extract_match=true`.
- `final2/`: the guarded final2 image `39f717afdfe3a22d78fb5acf54a61b7a6553216752d76cf46552fe204e262f07`
  reproduces the same row-prefix match; its `summary.json` records
  `rows_through_extract_match=true`. Serial logs are stored as `.serial.gz`.

The monitor can stop after the reference has advanced beyond the extract line;
therefore only the row prefix through that line is used for parity claims.
The raw `.vga.bin`, `.zp.bin`, and `.serial.gz` files are retained for independent
inspection (serial logs are stored as `.serial.gz` to preserve their raw CRLF
bytes). `../capture_framebuffer.py` reproduces the capture method.
