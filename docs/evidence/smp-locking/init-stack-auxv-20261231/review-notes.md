# Independent review notes

## Strongest wrong implementations and controls

- Omitting `arch_align_stack` would pass a simple aligned-top test but fail the
  nonzero-offset case. `initial_stack_applies_arch_alignment_before_aux_strings`
  checks the exact platform boundary with `stack_random_offset = 5`.
- Omitting the terminating NUL from optional filename/platform/base-platform
  lengths made the first full-layout regression fail its alignment assertion.
  `optional_len` now includes the NUL, and the full metadata test checks the
  filename/platform/base-platform/random pointers, argv/envp ordering, and final
  alignment.
- Using the pinned auxv order for the legacy wrapper broke the original tests.
  The implementation now separates legacy ordering from the metadata path;
  `legacy_stack_wrapper_preserves_the_original_subset` checks both orders.
- Hard-coding VDSO, secure-exec, or random bytes would make the filtered
  comparison look complete while hiding missing producers. Those fields remain
  `None`; the comparison explicitly excludes only those three entries and does
  not claim full auxv or randomization parity.

## Evidence limits

The final probe checks 19 producer-backed entries, scalar values, filename and
platform strings, pointer order, and the final alignment gap. It does not test
VDSO contents, secure-exec transitions, CRNG quality, nonzero stack
randomization, general VFS exec, or SMP/RCU/IRQ behavior. The earlier build and
probe are retained as superseded attempts, not as final-image passes.
