# Tooling errors retained with the initrd-scan evidence

These are not kernel failures and are not counted as differential passes.

- The first revision archive accidentally used an older halt-only `/init`.
  Both kernels reached `HALT-INIT: ready` and then timed out because that init
  does not request the shutdown marker.  The raw logs and metadata are
  `halt-init-reference.log` and `halt-init-rust.log`; the valid shutdown-init
  archive was rebuilt before the reported differential.
- The first `compare_boot.py` invocation omitted the harness's `.log.meta`
  suffix.  It stopped with a usage error before comparing either log.  The
  reports are `standard-compare-missing-meta.txt` and
  `revision-compare-missing-meta.txt`; the successful reports used explicit
  metadata paths.
- The custom override fixture has three online CPUs after its APIC override.
  `check_rcu_window.py` reaches an `UnboundLocalError` for `dev_re` on that
  fixture shape.  `standard-rcu-tooling-error.txt` and
  `revision-rcu-tooling-error.txt` retain the tracebacks.  These are checker
  exceptions, not kernel failures and not RCU acceptance evidence.  The normal
  four-CPU matrix is the applicable RCU-window gate.
- A generic `compare_boot.py` comparison of the flag retries against the
  no-flag golden reports the intentional `ferrinux.meminfo` append/cmdline
  difference.  Those reports are retained in `retry/` as not-applicable
  condition checks; the specialized flag checkers are the applicable gate.
