# Rejected unknown-MPC probe: hardware breakpoint timeout

Job `daeef066618e` failed with exit 1. GDB timed out after 30 seconds in
`continue` at the `mpparse_get_smp_config` hardware breakpoint. No verified
write, table dump, or unknown-entry dump was produced. Raw output, any
reference log/probe result, and the original memory image are preserved here.

A read-only `nokaslr` diagnostic will establish the actual runtime PC and
physical-mode access before any further injection attempt.
