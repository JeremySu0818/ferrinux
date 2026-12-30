# Rejected unknown-MPC probe: HPET stop was still late

Job `d79b201f2a7a` exited 0 and verified the modified table, but `dump_seen`
remained false. The raw reference log shows the original IO-APIC registration
before the monitor stopped the VM; stopping at the HPET line did not precede
the late walk closely enough. Job output, reference log, probe result, and
before/after memory images are preserved here.

The next probe stops at the initial `Linux version` line, after SeaBIOS has
created the MPC table but long before the late MPS walk.
