# Rejected unknown-MPC probe: QEMU loader device

Job `d102d3552910` exited 0 with orderly shutdown, but the `-device loader`
input did not alter the executed MPC table. The raw log still registers the
original IO-APIC[0] and has no `Your mptable is wrong` dump. Therefore this is
not a differential oracle and must not be used to implement expected output.

The job output, raw reference log, and metadata are preserved here. A BIOS-image
or another verified injection method is required.
