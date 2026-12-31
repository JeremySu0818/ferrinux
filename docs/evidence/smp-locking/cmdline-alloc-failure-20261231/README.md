# Saved/static command-line allocation-failure witnesses

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Candidate image: `0e1dc6694e5d815fc9460332a8c8951b791c561d21d91d922dc07b8c77784589`.

These are intentional-kill GDB state witnesses, not passing boot or serial-log
differentials. Each probe uses the same initramfs and append
`console=ttyS0 panic=-1 nokaslr`; input hashes are in `input.sha256`.

## First allocation failure

- Candidate job `9f1aa68d2800`: `saved=0`, `saved_len=0`, `static=0`,
  `static_len=0`, `ready=0`.
- Reference job `fec368d31378`: `saved=0`, `saved_len=0`, `static=0`.

No buffer pointer or ready state is published.

## Second allocation failure

- Candidate job `fe07686b1b9e`: `saved=0x7ffd6240`, `saved_len=31`,
  `static=0`, `static_len=0`, `ready=0`.
- Reference job `495c9eb0aee1`: `saved=0xffff88807ffd5a40`,
  `saved_len=0`, `static=0`.

The saved allocation remains installed while the static allocation and ready
publication are absent. The reference's saved-length field is not yet updated at
this failure point; the candidate's length is 31, matching its allocation.

The scripts inject the candidate reservation result at the two real call sites
and the reference allocation limit at the two real `__memblock_alloc_or_panic`
call sites. The QEMU jobs were killed at the failure producer before serial
diagnostics flushed, so these records establish publication/ownership ordering,
not matching diagnostic text. Other direct zeropage consumers, exact NPROC and
reservation geometry, VT8237 RESUME_EARLY, and general VFS/SMP gates remain open.
