# Live nosave allocation witness

Candidate image: `09ba408d04fc1c45dc1e12443651c9b47a39c87c3e847c0fe653b34015f64bf3`.
The intentional GDB diagnostic stopped at the NPROC snapshot store (`0x1069208`)
and is not a boot pass. Its raw output is `gdb.log`; the script, job receipt,
and serial log are preserved alongside it.

The dump shows two allocated `nosave_region` nodes in list order:

- node `0x7ffdb640`: start PFN `0`, end PFN `1`;
- node `0x7ffdb600`: start PFN `0x9f`, end PFN `0x100`.

The head points to the first node and its previous pointer to the second, with
the second node's next pointer back to the head. The reserved-kernel total is
`0x2804b50`, `0x40` greater than the prior candidate's `0x2804b10`, matching the
two 32-byte allocations. The NPROC snapshot remains `0x7d779` pages because the
increase does not cross a page boundary.

The first node has a separate 32-byte reserved extent. The second is covered by
an adjacent compatible reserved region, so it need not appear as a separate
region row. This is the expected memblock union representation, not a missing
allocation.
