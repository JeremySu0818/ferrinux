# Command-line allocation derivation

The pinned reference configuration has both `CONFIG_BOOT_CONFIG` and
`CONFIG_CMDLINE_BOOL` unset. Therefore `extra_command_line` and `extra_init_args`
are null and the saved/static copies contain the loader command line plus its
terminating NUL.

The test command line `console=ttyS0 panic=-1 nokaslr` is 30 bytes, so each
allocation is 31 bytes (`0x1f`). The pinned allocation trace contains two
`OR_PANIC size=0x1f align=0x40` calls from `start_kernel`, corresponding to
`setup_command_line` at `init/main.c:640` and `:644`.

The required operation order is:

1. allocate and zero the saved buffer and install its pointer;
2. allocate and zero the static buffer and install its pointer;
3. copy both buffers only after both allocations succeed;
4. publish the ready state after the copies.

A second-allocation failure consequently leaves the first allocation reserved
and zeroed, with no ready publication. The saved buffer is consumed by the
command-line echo; the static buffer is consumed by initcall-blacklist parsing.
Other direct zeropage readers remain separate migration work and are not claimed
as converted by this unit.
