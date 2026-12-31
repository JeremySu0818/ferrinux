# Map-changing buddy-write reachability probe — 2027-01-01

Status: scratch reachability audit only. No production source change remains;
the temporary test and debug instrumentation were reverted.

## Probe and disposition

The proposed fixture tried to force `change_pageblock_range` to fail after a
successful migratetype read by clearing a section usemap during an order-9
large free. The raw logs are retained in this directory (`before*.log`), including
zone-selection and merge-reachability diagnostics. They are failed fixture
attempts, not passing recovery evidence.

The probe established the following source-level boundary:

- `MAX_PAGE_ORDER = 10` and `PAGEBLOCK_ORDER = 9` (`page_alloc/src/free.rs`).
  The merge loop can perform a map-changing `change_pageblock_range` only at
  order 9, immediately before the loop reaches the maximum order.
- `PFN_SECTION_SHIFT = 15`, so a section is 32,768 pages. An order-10 combined
  block is 1,024 pages and is aligned to that boundary. Its two order-9 buddies
  therefore belong to the same section; an order-9 merge cannot put the target
  and buddy in different sections.
- At order 9, `change_pageblock_range` writes one pageblock. If that section's
  usemap is missing, both buddies read migratetype zero, so a nonzero-target /
  zero-buddy cross-type merge is not entered. If the usemap is present, the
  corresponding set operation has no `NoUsage` failure to inject.
- The actual buddy for PFN 32256 at order 9 is PFN 31744, not PFN 32768. The
  initial fixture also used the wrong zone for the high PFNs. Those setup errors
  were corrected in the diagnostic logs, but the alignment argument still rules
  out the proposed cross-section failure.

Consequently, this model does not provide a production-backed counterexample for
a post-read usemap write failure. A future test needs an explicit, reviewed fault
injection point or a concurrency model that changes the usemap between the read
and write; it must not manufacture an invalid memory access or claim that the
current preflight is complete. The later intrusive buddy recovery and SMP
concurrency gates remain open.
