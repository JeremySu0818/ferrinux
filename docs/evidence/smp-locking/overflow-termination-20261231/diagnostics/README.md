# Retained diagnostic attempts

These records are not passing gates.

- `launch-error/` preserves job `1239de6008d6`: the command was passed as one
  quoted executable, so the workspace job failed before starting Cargo and
  produced no test log. It was acknowledged after inspecting the record and
  relaunched with separate arguments.
- `table-topology/` preserves the first modified-FADT attempt. QEMU appended a
  second FADT; the reference reached the patched reset path, while the candidate
  stopped at its existing `f15 tables reg-get` topology gate. This attempt was
  replaced by the live-memory GDB control in `../live-fadt/`, which preserves
  table topology and changes only the test VM's reset metadata.
- `superseded-workspace/` retains workspace logs for the pre-index and
  pre-formatting snapshots. They are historical only; `../workspace-final2.log.gz`
  is the authoritative final formatted snapshot.
