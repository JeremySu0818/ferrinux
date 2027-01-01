# Multi-level census counterexample and corrected direction

- `before.rs` calls the staged `count_matching_preorder` implementation and
  constructs 100 deterministic trees with two levels of nested resources.
  `before.log` records the seed-0 failure: the helper returns `Some(30)` while
  `walk_mem_res` visits 20 resources (`probe_exit=101`). This invalidates the
  first implementation and its debug/release/image receipts for closure.
- `before-detailed.log` shows the mechanism on three top-level branches: the
  helper skips children of nonmatching nodes and descends into matching nodes.
  The implementation passed `!matches` as `next_resource`'s `skip_children`
  argument; the argument must be `matches`.
- `after.rs` uses the corrected argument in the same deterministic probe.
  `after.log` records `100 deterministic multi-level trees matched`.
- `after-detailed.log` shows the corrected helper's matching nodes in the same
  order as the actual `walk_mem_res` results.

The production correction is a one-argument change in
`rust/kernel/resource/src/walk.rs`. The isolated corrected crate passes all 12
walk tests, including `matching_preorder_handles_nested_matching_ancestors`.
With the old inverted argument, that regression fails with `Some(3)` versus
`Some(2)`; see `inverted-host-regression.log` and `host-walk-tests.rs`. This
prevents a count coincidence from hiding the boolean error. The corrected
production helper also passes the same 100-tree probe (`after-production.log`),
and the isolated full resource suite passes (`corrected-host-suite.log`). The
corrected release-profile walk target also passes 12/12
(`corrected-walk-release.log`). The already-running image `031165…` is
record-only; fresh workspace gates and a new payload are required before any
boot claim.
