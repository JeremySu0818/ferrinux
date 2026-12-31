# First real-mode setup producer attempt — superseded

Image `cae381cfd633e57554e17a605550f61088a4200590a376913b86fa5e180b13b7`
added the real-mode scanner and BIOS output. Its quiet/parser probes were useful,
but static review found that the scanner did not preserve the pinned routine's
callee-saved registers or 32-bit call/return ABI. The image and logs are retained
as an attempt; do not use them for the corrected source.
