# Mixed null/ttyS controls — 2027-01-01

The reference completes both `console=null console=ttyS0 panic=-1` and
`console=ttyS0 console=null panic=-1`.  The earlier candidate rejected both at
`f11b … 1110`, because its supported-entry predicate allowed ttyS/uart/devname
entries but not a `ttynull` entry in a multi-entry command line.  The raw
before-logs and reference logs are preserved here.

The predicate now accepts `ttynull` as a supported entry while still rejecting
unsupported names.  The single-entry no-console behavior is unchanged.  Final
mixed probes and the full Q35 matrix are pending.
