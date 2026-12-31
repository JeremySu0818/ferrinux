# Unknown boot-option counterexample

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Branch and owner

Pinned `start_kernel` first runs `parse_args` with `unknown_bootoption`, then
`print_unknown_bootoptions`, then the after-dashes `set_init_arg` pass.  A
`__param` match is handled by `parse_one` before the unknown callback.  The
unknown callback repairs `name=value`, applies bootloader/sysctl/obsolete/dot
filters, and appends bare options to `argv_init` and valued options to `envp_init`.
The Rust mismatch was that `f5_parse_boot_options` handled only a few setup
handlers and had no argv/envp owner or `print_unknown_bootoptions` producer.

The new owner is the boot-lifetime `F5_INIT_OPTIONS` array.  The temporary
unknown-options string has a separate memblock owner: allocation reserves it,
formatting and the notice borrow it, and `memblock_phys_free` releases that exact
extent after the notice.  The initial exec-stack argv/envp consumer remains a
separate open gate.

## Discriminating inputs and predictions

1. `console=ttyS0 panic=-1 nokaslr`: `console` and `panic` are known; bare
   `nokaslr` is unknown argv.  The reference prints only
   `Unknown kernel command line parameters "nokaslr", will be passed to user space.`
   The old candidate reaches the log-buffer line without that notice.  A
   wrong implementation that classifies every unhandled token as unknown would
   additionally print `console=ttyS0` and `panic=-1`.
2. `zz=value.with.dots`: the dot is in the value, not the original parameter
   name.  C therefore collects an envp entry; a whole-repaired-string dot filter
   would incorrectly discard it.
3. `foo=one foo=two`: C's pre-repair `len` makes the second envp insertion replace
   the first `foo=` slot rather than append a second entry.  The final notice
   contains `foo=two`, not both values.
4. `unknown -- after=value`: the first notice contains only `unknown`; the
   after-dashes argument is handled later by `set_init_arg` and is not added
   retroactively to that notice.
5. The argv and envp limits are not interchangeable.  The C oracle confirms
   argv overflow on unknown insertion 33 (with slot 33 populated), envp overflow
   on valued insertion 32 (with slot 33 populated), and immediate overflow return
   for the after-dashes `set_init_arg` handler.

## Reproduction

The same Q35 initramfs, machine, CPU count, and append line were booted with the
pinned reference image `eed554fa…` and old candidate image `0e1dc669…`.
Raw logs and metadata are in `before/`:

- reference line 96 contains the `nokaslr` notice;
- candidate line 96 goes directly to `printk: log buffer data + meta data`.

Both harness runs reached orderly shutdown.  This is a missing-producer
reproduction, not a normalized full-boot differential pass.

`oracle.c` is a test-only transcription of the pinned tokenizer, repair, and
array insertion loops.  It is not linked into either kernel.  It was used to
check the boundary predictions independently of the Rust tests.
