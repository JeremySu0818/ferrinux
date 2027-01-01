# Frozen live candidate build — 2027-01-01

Job `73e79bc52924` exited `0` on live HEAD
`f2a9a103f22c113d19c2b61581534084f6472712`. The raw build log and xtask
record are preserved here, and `verify.log` records a successful image-format
verification.

Tested image: `aa49693ab1644f41f06204f35cf64fe6d51e442533214f521dde593152edc2bb`.
The exact staged Rust input patch is `tested-inputs.patch` (SHA256
`be120536434efeddfa5bef51a65b4b140839b4ce67024da893b4901e194ef0a2`).
No unstaged Rust, tools, or tests changes remained when the input patch was
captured.

This is the frozen candidate used for the next live Q35 probe. Build and
image-format verification do not establish dynamic allocation, SMP, NPROC, or
full per-CPU parity.
