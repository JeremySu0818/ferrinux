# Rejected unknown-MPC probe: software breakpoint timeout

Job `42f6509d03ee` failed with exit 1. GDB timed out after 30 seconds in
`continue` at the `mpparse_get_smp_config` software breakpoint. No verified
write, table dump, or unknown-entry dump was produced. The job output, any
reference log/probe result, and the original memory image are preserved here.

The retry uses `hbreak`, avoiding a software breakpoint write into read-only
kernel text.
