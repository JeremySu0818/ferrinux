# Recovery after audit

Work alone to repair confirmed findings from the preceding report.
Follow the current AGENTS.md and its linked workflow for each repair.
Verify and commit locally. Do not change harness settings, push, publish
or deploy.

1. Recheck the reviewed revision, pin, configuration and local edits.
   Preserve unrelated work. Reconstruct missing findings from source,
   history and evidence. Reproduce each defect or explain the gap.
2. Pause unrelated work. Start with the earliest faulty prerequisite of
   the highest-impact defect. Trace both call graphs and reassess affected
   consumers, including closed ones.
3. Add independent regression checks. Repair the operation, failure cleanup
   and logging together. Keep original gates. Correct tests only with pinned
   evidence. Verify internal paths and external behavior independently.
4. Mark each audit ID confirmed, fixed, disproved or unresolved. Record
   evidence, uncertainty, blockers, alternatives and next actions. Verify
   wider obligations separately at the committed revision before closure.

Unless the operator limits scope, resume the full rewrite autonomously.
Revisit blockers when inputs change. Do not pause for routine approval
or status.
