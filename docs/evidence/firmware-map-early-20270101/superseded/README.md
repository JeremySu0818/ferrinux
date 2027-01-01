# Superseded firmware-map workspace attempts

`workspace.log.gz` was an early gate whose header omitted the newly added
`firmware-memmap` crate inputs. It is not proof for the unit.

`workspace-final.log.gz` passed 2712 tests but predates the final Clippy fixes.
It is retained only as an attempt record.

The authoritative snapshot is `../workspace-final2.log.gz`, whose header includes
all eight staged Rust inputs, including the new crate, and which passed 2712
tests with exit 0. The release log and live registry evidence are in the parent
directory.
