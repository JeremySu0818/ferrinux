# Failed stale Miri job `fb1867c92eb6`

This directory preserves the raw failure artifacts; it is not a passing Miri
result and does not verify the current source snapshot.

## Job and input identity

- Job state: `failed`; job exit: `1`; target return code: `-9` (SIGKILL).
- Command: `env MIRIFLAGS=-Zmiri-ignore-leaks python3 tools/tests/run_miri.py -p mmap -t slab_mm_tests --jobs 1 --log-dir /tmp/opencode/main-directional-miri.vtrfvd/miri`.
- Recorded head: `d68030a01dcc87215d7d50241e2a9d10a82321bd`.
- Recorded snapshot: `f3e65d14413e093e866bc03dfde48cea8b9d0abb3d3754585faf6d8aac7737b7`.
- `matches_index: false`; the job therefore does not match the current staged
  inputs. The exported snapshot directory was removed after execution, so its
  contents cannot be reconstructed from that cache path.
- The target ran for `11110.898343926994` seconds. The runner had waited for
  `13312 MiB` of available memory before building and running it. The logs do
  not record why SIGKILL was delivered; no OOM cause is inferred here.

## Raw test observations

The list log contains 19 expected tests. The JSON `observed_tests` array has
18 entries because it includes a test that started but did not finish. The raw
target log shows:

- 17 tests completed with `ok`.
- `split_right_allocation_failure_preserves_left` started but has no `ok` or
  final test-result line.
- `undersized_record_geometry_is_rejected` was not reached.
- There is no final `test result:` summary and no Miri undefined-behavior
  diagnostic in the retained target log. Integer-to-pointer provenance warnings
  are present; they are not treated as UB reports.
- `results.json` records `passed: 0`, `failed: 0`, and `ignored: 0` for the
  incomplete target, plus the test-set mismatch for the unreached test.

## Preserved raw streams

The compressed files decompress to the original streams. Raw SHA-256 values:

| File | SHA-256 |
| --- | --- |
| `runner.log.gz` | `f7d2dedd6854ec6a21d8791f569416c4d7b30427a1459bb7bdb02cebe066b587` |
| `build.log.gz` | `822bbeaa4823b63ad0de9c23b5b1f3e9a368f61f3e1cea7b7c70c3349c42f0dd` |
| `slab_mm_tests.list.log.gz` | `0a010d12bfd08723bf4245a16acd8be087036fbaee75335b2f3f581988a18480` |
| `slab_mm_tests.log.gz` | `44b199efb6668fa4b986b91066908be87cd2dcb126178e6ffdb2ef52f68e4fcb` |
| `results.json.gz` | `69460058e80709e9de8455b003dd0a5245bc7ac58f04543d7457af1e40d35e52` |
| `summary.txt.gz` | `79c3e48640305461595f827b7e45ef8a8f61f328796ec0b12fca6a9dd6da4f30` |

A fresh Miri snapshot is required after memory admission becomes available.
This failed, stale job must not be used as evidence for the current VMA or
allocator candidate.
