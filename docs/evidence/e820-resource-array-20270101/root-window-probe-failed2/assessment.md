# Partial reference census probe 34efd53c6334

- Exit status: 1; QEMU exited 0 during cleanup. The probe reached `pnpacpi_init` and printed the resource trees and `physical_node_count=1`, but GDB failed while converting the root pointer for the final Python status line.
- `gdb.log` contains the partial census, including `PCI Bus 0000:00` resources and their parent/sibling/child links. It is retained as diagnostic evidence only; the job is not a successful verification receipt.
- The failure was a signed GDB pointer conversion in `dump_root_tree.py`, not a kernel failure. The next probe casts the root pointer to `unsigned long` before Python conversion and uses a fresh socket/output directory.
