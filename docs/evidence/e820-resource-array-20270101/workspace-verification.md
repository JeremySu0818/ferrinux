# Workspace verification for E820 resource-array staged inputs

Base and tested Ferrinux HEAD: `672c58d8e406dd95c5234831537cada3e89f4307`.
Pinned reference: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Debug job c7b8429f34b2

- Exit status: 0.
- Command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-o.log.gz`.
- Raw evidence: `workspace-o.log.gz` (SHA-256 `fafd5b3744b155f2f25cacb1f1c3b78dab9249b2b578e3bca09076602db12630`).
- The helper ran `cargo test --workspace --locked` in the debug profile only.
- Inspected 441 `test result` lines: 2735 passed, 0 failed, 0 ignored; no nonzero-failure or nonzero-ignore result.
- The log contains 361 target entries (342 unique targets).
- Its 24-file staged raw snapshot matches the release snapshot and the current index at inspection.

## Release job 85303a975d8e

- Exit status: 0.
- Command: `python3 /tmp/opencode/run_e820_release_workspace.py`, which ran `cargo test --workspace --locked --release` with `CARGO_BUILD_JOBS=24`.
- Raw evidence: `workspace-o-release.log` (SHA-256 `711995834a870e1a4c0a07f5d5758b9e4140165fbbb95c959210a5138d6929c9`).
- The raw log identifies the `release` profile and ends with `Exit 0`.
- Inspected 441 `test result` lines: 2735 passed, 0 failed, 0 ignored; no nonzero-failure or nonzero-ignore result.
- The target set matches debug: 361 entries, 342 unique targets, with no debug-only or release-only target.
- Its 24-file staged raw snapshot matches debug and the current index at inspection.
- `git diff -- rust tools tests` was empty at inspection.

These are two separate profile gates. `context.py --exercise` does not run release tests, so the debug job must not be reported as a debug+release pass. The job logs are preserved as `job-c7b8429f34b2.log` and `job-85303a975d8e.log`.

The payload image and boot matrix are separate verification gates; this workspace result does not establish boot parity or close the root-window/physical-node and NPROC mismatches.

## Previous staged debug job eb39b5777878 (pre-formatting)

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-r-debug.log.gz`.
- Raw evidence: `workspace-r-debug.log.gz` (SHA-256 `7bade2f48a0d8b76ec8f4275278ffb046db13374a811e5c12dbf3ec96a4a713f`).
- Inspected 441 `test result` lines: 2739 passed, 0 failed, 0 ignored; the log identifies the debug profile and ends with `Exit 0`.
- The log's 29-file staged raw snapshot matches the current index, and `git diff -- rust` was empty at inspection.
- Earlier job `0a3bbdecf491` is retained only as a superseded snapshot result: it passed 2738 tests before a post-launch E820 capacity edit. It is not used as verification for the current source.

## Previous staged release job e7263302f05e (pre-formatting)

- Exit status: 0; command: `python3 /tmp/opencode/run_e820_release_workspace_r.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-r-release.log` (SHA-256 `688b663cdf2f1d2e57042065582a2cb8a292a0e84e7f2b10e16c8179c4b0b274`).
- Inspected 441 `test result` lines: 2739 passed, 0 failed, 0 ignored; the log identifies the optimized `release` profile and ends with `Exit 0`.
- Its 29-file staged raw snapshot matches the current index and the debug snapshot. `git diff -- rust` was empty at inspection.
- Normalized target multisets match debug exactly: 441 entries, 422 unique targets, with no target-only difference. The normalized test-result sequence also matches debug.
- Job receipt: `job-e7263302f05e.log` (the launcher recorded an empty receipt because the raw log is the evidence file).

These previous debug and release jobs are separate profile gates for the same pre-formatting 29-file snapshot. Changed-hunk formatting after those jobs makes them historical rather than verification of the final formatted source.

## Previous formatted debug job e7207dc15ced

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-s-debug.log.gz`.
- Raw evidence: `workspace-s-debug.log.gz` (SHA-256 `cdc9787014045392dc15ef7f7a6cf82e54504b1f431f13508186c50bca620342`).
- Inspected 441 `test result` lines: 2739 passed, 0 failed, 0 ignored; the log identifies the debug profile and ends with `Exit 0`.
- The log's 29 file/object entries match the current index after ignoring the blank separator before the command; `git diff -- rust tools tests` was empty and there were no untracked inputs in those paths.
- Normalized target multisets and test-result sequences match the previous debug run: 441 entries, 422 unique targets.
- Focused affected suites separately passed 308 tests with 0 failures and 0 ignores. The touched non-payload crates pass Clippy; the payload retains its known `no_std` unwinding diagnostic.
- Job receipt: `job-e7207dc15ced.log`.

## Previous formatted release job 8ead74c15d9c

- Exit status: 0; command: `python3 /tmp/opencode/run_e820_release_workspace_s.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-s-release.log` (SHA-256 `a7c1743a8da97b35b9050a80a6da34f4bdc0b60a579f737f9c54a1875c066b9b`).
- Inspected 441 `test result` lines: 2739 passed, 0 failed, 0 ignored; the log identifies the optimized `release` profile and ends with `Exit 0`.
- Its 29 file/object entries match the current index and the formatted debug snapshot. `git diff -- rust tools tests` was empty and there were no untracked inputs in those paths.
- Normalized target multisets and test-result sequences match the formatted debug run: 441 entries, 422 unique targets.
- Job receipt: `job-8ead74c15d9c.log` (the launcher recorded an empty receipt because the raw log is the evidence file).

The formatted debug and release jobs are separate profile gates for the same 29-file snapshot. The final payload build, payload verification, focused boots, and full matrix remain pending. The root-window/physical-node mismatch must be resolved before a final live-image claim; these workspace results do not establish boot parity or close that gap or the independent NPROC mismatch.

## Repaired snapshot debug job c4fd50a1643d

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-t-debug.log.gz`.
- Raw evidence: `workspace-t-debug.log.gz` (SHA-256 `da04526984d63ff9940d550272fe5d710ec7c51571b83bf86bf304892b45873a`).
- Inspected 441 `test result` lines: 2744 passed, 0 failed, 0 ignored; the log identifies the debug profile and ends with `Exit 0`.
- Its 29 file/object entries match the current index; `git diff -- rust tools tests` was empty. The normalized target multiset matches the previous run (441 entries, 422 unique targets); the five additional passing tests are the new regressions.
- Focused affected suites separately passed 149 tests with 0 failures and 0 ignores. Touched non-payload crates pass Clippy; the payload retains its known `no_std` unwinding diagnostic.
- Job receipt: `job-c4fd50a1643d.log`.

The ROM rollback, late-E820 attachment validation, and IOAPIC overflow/base fixes are implemented in this snapshot. The earlier formatted debug/release jobs are historical. Focused job `c7664f7bb002` failed at the PNP gate; see `focused-final/assessment.md`.

## Repaired snapshot release job 2f1df1050322

- Exit status: 0; command: `python3 /tmp/opencode/run_e820_release_workspace_t.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-t-release.log` (SHA-256 `b3cfaedfbfd117ab2c4cbc9e86c331d1aaa3a68d92cfcaf4408cdf873e0c1dc0`).
- Inspected 441 `test result` lines: 2744 passed, 0 failed, 0 ignored; the log identifies the optimized `release` profile and ends with `Exit 0`.
- Its 29 file/object entries match the current index and repaired debug snapshot. `git diff -- rust tools tests` was empty.
- Normalized target multisets and test-result sequences match repaired debug: 441 entries, 422 unique targets.
- Job receipt: `job-2f1df1050322.log` (empty launcher receipt; raw log is the evidence).

The repaired debug and release jobs are separate profile gates for the same snapshot. A new payload image, focused boots, and the full matrix remain pending; the root-window/physical-node mismatch and independent NPROC DIFF-FAIL remain open.

## Root-window snapshot debug job 864a9bc7d700

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-u-debug.log.gz`.
- Raw evidence: `workspace-u-debug.log.gz` (SHA-256 `b354ff143e92dd77a735796035a14b2e41667927babcd01c8143a35b6531d775`).
- Inspected 442 `test result` lines: 2751 passed, 0 failed, 0 ignored; the log identifies the debug profile and ends with `Exit 0`.
- Its 35 file/object entries match the current index; `git diff -- rust tools tests` was empty. The five newly modified ACPI/PCI paths and new `physical_nodes.rs` test are the expected snapshot expansion.
- The normalized target multiset differs only by the new `physical_nodes` test target (442 entries, 423 unique targets).
- Job receipt: `job-864a9bc7d700.log`.

## Root-window snapshot release job 7d88c2c739cb

- Exit status: 0; command: `python3 /tmp/opencode/run_root_window_release_workspace_u.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-u-release.log` (SHA-256 `e6dc01364cabcd333ce50c850142c2c3f66732be2cd9d3b520facde6f30f1353`).
- Inspected 442 `test result` lines: 2751 passed, 0 failed, 0 ignored; the log identifies the optimized `release` profile and ends with `Exit 0`.
- Its 35 file/object entries match the current index and root-window debug snapshot. `git diff -- rust tools tests` was empty.
- Normalized target multisets and test-result sequences match root-window debug: 442 entries, 423 unique targets.
- Job receipt: `job-7d88c2c739cb.log` (empty launcher receipt; raw log is the evidence).

This is a historical passing snapshot, not final verification: review found that coalescing can reuse an original RID for the bus-number allocation. The list must mark merged entries non-surviving so failure cleanup cannot release that reused slot. A new payload image, focused boots, and the full matrix remain pending.

## Coalescing-safe debug job 773117ba656b

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-v-debug.log.gz`.
- Raw evidence: `workspace-v-debug.log.gz` (SHA-256 `a956ec91f33b5b6b170556c785dcf6f789a79ee8f8662fe33127faada0efa7f1`).
- Inspected 442 `test result` lines: 2751 passed, 0 failed, 0 ignored; the log identifies the debug profile and ends with `Exit 0`.
- Its 35 file/object entries match the current index; `git diff -- rust tools tests` was empty. Normalized targets and result sequences match the previous root-window debug run.
- The coalescing ownership fix and its reused-RID cleanup regression are included in this snapshot.
- Job receipt: `job-773117ba656b.log`.

## Coalescing-safe release job 79f56d8cde79

- Exit status: 0; command: `python3 /tmp/opencode/run_root_window_release_workspace_v.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-v-release.log` (SHA-256 `2403db392f64011663c1e4ff7bfb918ef7a1b122c4e23301267eaac6e88a77b1`).
- Inspected 442 `test result` lines: 2751 passed, 0 failed, 0 ignored; the log identifies the optimized `release` profile and ends with `Exit 0`.
- Its 35 file/object entries match the current index and coalescing-safe debug snapshot. `git diff -- rust tools tests` was empty.
- Normalized target multisets and test-result sequences match coalescing-safe debug: 442 entries, 423 unique targets.
- Job receipt: `job-79f56d8cde79.log` (empty launcher receipt; raw log is the evidence).

The coalescing-safe debug and release jobs are separate profile gates for the same snapshot. A new payload image, focused boots, and the full matrix remain pending; the reference census and the earlier failed boot evidence remain separate.

## Traversal-fix debug job c973308e3b89

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-w-debug.log.gz`.
- Raw evidence: `workspace-w-debug.log.gz` (SHA-256 `26bf28dd71921abf93f77b7f9aaf1743dbbe1bd8976420a1a1734d264ff904cc`).
- Inspected 442 `test result` lines: 2753 passed, 0 failed, 0 ignored; the log identifies the debug profile and ends with `Exit 0`.
- Its 36 file/object entries match the current index; `git diff -- rust tools tests` was empty. The target multiset matches the coalescing-safe debug run (442 entries, 423 unique targets).
- The normalized result sequence differs only in `walk_tests`, which increased from 9 to 11 passing tests for the two new regressions; every other result matches.
- Focused resource tests passed 11/11 and resource Clippy passed. The new hunks add no rustfmt diagnostics beyond the crate's pre-existing formatting debt.
- Job receipt: `job-c973308e3b89.log`.

## Traversal-fix release job bba75d3ac3b0

- Exit status: 0; command: `python3 /tmp/opencode/run_root_window_release_workspace_w.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-w-release.log` (SHA-256 `b578336c08bc62a70e04037a5476a1d24956c41e42d176ec1003a82c5ec3ca47`).
- Inspected 442 `test result` lines: 2753 passed, 0 failed, 0 ignored; the log identifies the optimized `release` profile and ends with `Exit 0`.
- Its 36 file/object entries match the current index and traversal-fix debug snapshot; `git diff -- rust tools tests` was empty.
- Normalized target multisets and test-result sequences match traversal-fix debug exactly: 442 entries, 423 unique targets.
- Job receipt: `job-bba75d3ac3b0.log` (empty launcher receipt; the raw log is the evidence).

The `w` debug/release jobs are historical only: the later multi-level probe
invalidated their census implementation. They are not closure evidence.

## Corrected traversal debug job f8e99dff64a5

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-x-debug.log.gz`.
- Raw evidence: `workspace-x-debug.log.gz` (SHA-256 `16518dc7ced6fb4fb07bbff23c575ed03ca5e70e5a05cd9cc4f545d6aff47afc`).
- Inspected 442 `test result` lines: 2754 passed, 0 failed, 0 ignored; the log identifies the debug profile and ends with `Exit 0`.
- Its 36 file/object entries match the current index; `git diff -- rust tools tests` was empty. The target multiset matches the prior debug run (442 entries, 423 unique targets).
- The normalized result sequence differs only in `walk_tests`, which increased from 11 to 12 passing tests for the discriminating multi-level regression; every other result matches.
- The corrected production helper passes all 100 multi-level differential trees; focused resource tests pass 12/12 and resource Clippy passes.
- Job receipt: `job-f8e99dff64a5.log`.

## Corrected traversal release job 79e741577f9c

- Exit status: 0; command: `python3 /tmp/opencode/run_root_window_release_workspace_x.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-x-release.log` (SHA-256 `004535edb4f7f5925288486062b3a52c940ebc54ac8455852d8f2ef5508e7a27`).
- Inspected 442 `test result` lines: 2754 passed, 0 failed, 0 ignored; the log identifies the optimized `release` profile and ends with `Exit 0`.
- Its 36 file/object entries match the current index and corrected debug snapshot; `git diff -- rust tools tests` was empty.
- Normalized target multisets and test-result sequences match corrected debug exactly: 442 entries, 423 unique targets.
- Job receipt: `job-79e741577f9c.log` (empty launcher receipt; the raw log is the evidence).

## VGA-endstate debug job 8e0dc11d4a1e

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-y-debug.log.gz`.
- Raw evidence: `workspace-y-debug.log.gz` (SHA-256 `f825d3563fd7640541e784ab7724367ecbc448c33343cdec977a5b65f5ab4d4c`).
- Inspected 442 `test result` lines: 2755 passed, 0 failed, 0 ignored; the log identifies the debug profile and ends with `Exit 0`.
- Its 36 file/object entries match the current index; `git diff -- rust tools tests` was empty. The target multiset matches the corrected debug run (442 entries, 423 unique targets).
- The normalized result sequence differs only in `probe_tests`, which increased from 26 to 27 passing tests for the `vga+` preservation regression; every other result matches.
- The focused PCI suite passed 27/27 and PCI Clippy passed. The new hunks add no rustfmt diagnostics.
- Job receipt: `job-8e0dc11d4a1e.log`.

## VGA-endstate release job c8c2c7eaf2e8

- Exit status: 0; command: `python3 /tmp/opencode/run_root_window_release_workspace_y.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-y-release.log` (SHA-256 `1067d1630204f677cf7caedf7aba6cddbdb777d187f3a60da30c269905ab00b8`).
- Inspected 442 `test result` lines: 2755 passed, 0 failed, 0 ignored; the log identifies the optimized `release` profile and ends with `Exit 0`.
- Its 36 file/object entries match the current index and `vga+` debug snapshot; `git diff -- rust tools tests` was empty.
- Normalized target multisets and test-result sequences match `vga+` debug exactly: 442 entries, 423 unique targets.
- Job receipt: `job-c8c2c7eaf2e8.log` (empty launcher receipt; the raw log is the evidence).

## Decoder-and-PNP debug job b40ba995faf5

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-z-debug.log.gz`.
- Raw evidence: `workspace-z-debug.log.gz` (SHA-256 `a75ab356a70cdf225eec5c885e105ddee4d9ac8d0e7c1966587df8a3b92b24ac`).
- Inspected 442 `test result` lines: 2757 passed, 0 failed, 0 ignored; the log identifies the debug profile and ends with `Exit 0`.
- Its **38** file/object entries match the current index; `git diff -- rust tools tests` was empty. The two ACPI parser paths are intended staged inputs. The launch note's earlier “36” count was a counting error, not a snapshot mismatch.
- The target multiset matches the `vga+` debug run (442 entries, 423 unique targets). The normalized result sequence differs only in `parse.rs`, which increased from 19 to 21 passing tests for the IO-decode and memory-write-protect regressions; every other result matches.
- Focused PCI (27), ACPI parser (21), and ACPI resource-converter (4) suites passed; PCI and ACPI-parse Clippy passed. New hunks add no rustfmt diagnostics.
- Job receipt: `job-b40ba995faf5.log`.

## Decoder-and-PNP release job 3c6cf7434241

- Exit status: 0; command: `python3 /tmp/opencode/run_root_window_release_workspace_z.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-z-release.log` (SHA-256 `0188b37963697c1f6bf102af54a74e7c0a9ec61a049e4a9e6a2a3d355a8c2dc2`).
- Inspected 442 `test result` lines: 2757 passed, 0 failed, 0 ignored; the log identifies the optimized `release` profile and ends with `Exit 0`.
- Its **38** file/object entries match the current index and decoder-and-PNP debug snapshot; `git diff -- rust tools tests` was empty. The staged raw snapshot hash is `fb1fd895d68051495f656a20aa19917e6403c466ca196fee4d75a088a0e798c9`.
- Normalized target multisets and test-result sequences match debug exactly: 442 entries, 423 unique targets.
- Job receipt: `job-3c6cf7434241.log` (empty launcher receipt; the raw log is the evidence).

## Root-flag gate debug job 8032d5d8af0c

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-aa-debug.log.gz`.
- Raw evidence: `workspace-aa-debug.log.gz` (SHA-256 `f8e748fc00c7cec87c7798d5820072ea2bd795c2b13cdc30fb29f4692ace79fb`).
- Inspected 442 `test result` lines: 2757 passed, 0 failed, 0 ignored; the log identifies the debug profile and ends with `Exit 0`.
- Its **38** file/object entries match the current index and staged raw snapshot hash `00a160c4d9e9821034a71136a4a004b1fb721d00df41763f624eb1d1995abcd5`; `git diff -- rust tools tests` was empty.
- The target multiset and normalized test-result sequence match the preceding corrected debug workspace exactly: 442 entries, 423 unique targets.
- Job receipt: `job-8032d5d8af0c.log`.

## Root-flag gate release job 92b8defafc4f

- Exit status: 0; command: `python3 /tmp/opencode/run_root_window_release_workspace_aa.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-aa-release.log` (SHA-256 `0229a786158778e20dd1b0ad360b023e9eaaee42bba7f7b89f5d757d12c62b62`).
- Inspected 442 `test result` lines: 2757 passed, 0 failed, 0 ignored; the log identifies the optimized `release` profile and ends with `Exit 0`.
- Its **38** file/object entries match the current index and root-flag debug snapshot; the staged raw snapshot hash is `00a160c4d9e9821034a71136a4a004b1fb721d00df41763f624eb1d1995abcd5`; `git diff -- rust tools tests` was empty.
- Normalized target multisets and test-result sequences match debug exactly: 442 entries, 423 unique targets.
- Job receipt: `job-92b8defafc4f.log` (empty launcher receipt; the raw log is the evidence).

## IOAPIC name gate debug job ee69871c3db2

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-ab-debug.log.gz`.
- Raw evidence: `workspace-ab-debug.log.gz` (SHA-256 `a656abdced056cd461336a4fd3f3db5b0aaca7c6900d9c367051ae56f02b5cd5`).
- Inspected 442 `test result` lines: 2757 passed, 0 failed, 0 ignored; the log identifies the debug profile and ends with `Exit 0`.
- Its **38** file/object entries match the current index and staged raw snapshot hash `0fb5be269cce0a7b6431f943e930033cb49923130aef5318275ca4c3121b6007`; `git diff -- rust tools tests` was empty.
- The target multiset and normalized test-result sequence match the preceding corrected debug workspace exactly: 442 entries, 423 unique targets.
- Job receipt: `job-ee69871c3db2.log`.

## IOAPIC name gate release job 151ef6cabce7

- Exit status: 0; command: `python3 /tmp/opencode/run_root_window_release_workspace_ab.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-ab-release.log` (SHA-256 `ce03484d101c12c26febf775270e982784d1af008f196a64758373d240f624f6`).
- Inspected 442 `test result` lines: 2757 passed, 0 failed, 0 ignored; the log identifies the optimized `release` profile and ends with `Exit 0`.
- Its **38** file/object entries match the current index and IOAPIC debug snapshot; the staged raw snapshot hash is `0fb5be269cce0a7b6431f943e930033cb49923130aef5318275ca4c3121b6007`; `git diff -- rust tools tests` was empty.
- Normalized target multisets and test-result sequences match debug exactly: 442 entries, 423 unique targets.
- Job receipt: `job-151ef6cabce7.log` (empty launcher receipt; the raw log is the evidence).

## Level-6 IO census debug job c7800c485319

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-ac-debug.log.gz`.
- Raw evidence: `workspace-ac-debug.log.gz` (SHA-256 `e4d67c57593a83459f32e5c34f40c73aaf8e73ae60aa9e3223e70adfc30d55c3`).
- Inspected 442 `test result` lines: 2757 passed, 0 failed, 0 ignored; the log identifies the debug profile and ends with `Exit 0`.
- Its **38** file/object entries match the current index and staged raw snapshot hash `170ec141baf71d364a0e4ea604521f875b0d21f6a9f1e935ab8c28e354878b15`; `git diff -- rust tools tests` was empty.
- The target multiset and normalized test-result sequence match the preceding corrected debug workspace exactly: 442 entries, 423 unique targets.
- Job receipt: `job-c7800c485319.log`.

## Level-6 IO census release job 77b4f46515a2

- Exit status: 0; command: `python3 /tmp/opencode/run_root_window_release_workspace_ac.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-ac-release.log` (SHA-256 `d65cfd4ca93f7952bea77a475071ced979867b7e3f6adaf4905b5ca2c6afbb99`).
- Inspected 442 `test result` lines: 2757 passed, 0 failed, 0 ignored; the log identifies the optimized `release` profile and ends with `Exit 0`.
- Its **38** file/object entries match the current index and level-6 debug snapshot; the staged raw snapshot hash is `170ec141baf71d364a0e4ea604521f875b0d21f6a9f1e935ab8c28e354878b15`; `git diff -- rust tools tests` was empty.
- Normalized target multisets and test-result sequences match debug exactly: 442 entries, 423 unique targets.
- Job receipt: `job-77b4f46515a2.log` (empty launcher receipt; the raw log is the evidence).

The debug and release jobs are separate profile gates for the same corrected
38-file snapshot. Fresh image `1e3cf2d5…` builds and verifies; its regular
4096 MiB boot job `c5dc2293d662` passed RAN-TO-END/QEMU 99; see
`focused-current/level6-census-pass/assessment.md`. The full matrix job `acd452d017f2` failed 19/20 with only `reg512` lacking a completion sentinel; focused reproduction `62d82e6df6d3` passed DIFF-PASS, and the matrix rerun job `80c83489dcc9` passed 20/20 with all comparisons DIFF-PASS. See `matrix-level6-census-retry/assessment.md`, `matrix-level6-census-failed/assessment.md`, and `focused-current/reg512-retry-pass/assessment.md`. The previous decoder image `08172e…` and failed
boot `d49b2ce034f0` remain record-only evidence in
`focused-current/decoder-first/`; the level-6 census diagnosis is in
`focused-current/level6-tree/`. This is not live boot parity. The matrix result
above applies to the earlier `1e3cf2d5…` image, not to the late-attachment
guard snapshot below.

## Late attachment guard debug job 203cb906ae9e

- Exit status: 0; command: `python3 tools/tests/context.py --exercise docs/evidence/e820-resource-array-20270101/workspace-ad-late-guard-debug.log.gz`.
- Raw evidence: `workspace-ad-late-guard-debug.log.gz` (gzip SHA-256 `9579e69c4a0d15bf1b801aafbdddaaba9a5be3e2908e0bee2335ba0b958eaa28`; decompressed SHA-256 `44ce9fade0f9c814aa20669ac3008cf415c87d0b1b8a1642b468ea502d34a643`).
- Inspected 442 `test result` lines: 2757 passed, 0 failed, 0 ignored; the raw log ends `Exit 0` and contains no nonzero-failure result.
- The log embeds all 38 staged Rust/tool/test entries. Its snapshot SHA-256 is `f4879a12da1faf9199c97c8a9a504600d9bb6ce75c123745522f44ef93c55cb7`, matching `late-guard-source-index.txt` and the current index at inspection; `git diff --name-only -- rust tools tests` was empty.
- The command is the debug `cargo test --workspace --locked` gate, not a release run. Focused E820 reserve/resource-type tests, PCI probe tests, ACPI parse/physical-node tests, and resource external/walk tests also passed; E820 Clippy passed.
- Job receipt: `job-203cb906ae9e.log`. The release workspace, new payload image, and new boot matrix remain pending; the earlier image and 20/20 matrix are record-only for this changed snapshot.

## Late attachment guard release job 1b24591125bb

- Exit status: 0; command: `python3 /tmp/opencode/run_late_guard_release_workspace.py`, which ran `CARGO_BUILD_JOBS=24 cargo test --workspace --locked --release` in `rust/`.
- Raw evidence: `workspace-ad-late-guard-release.log` (SHA-256 `0fcdf02b04812ae78c1472110a4112ddc6ae2fb64b7204327f8b24a9d01cb0a1`). The launcher receipt is empty because this script writes the raw log directly; see `job-1b24591125bb.log`.
- Inspected 442 `test result` lines: 2757 passed, 0 failed, 0 ignored; the raw log ends `Exit 0` and contains no nonzero-failure result.
- The log embeds the same 38 staged entries and snapshot SHA-256 `f4879a12da1faf9199c97c8a9a504600d9bb6ce75c123745522f44ef93c55cb7` as the debug run and current index. Normalized target multisets match exactly (442 entries, 423 unique targets), and the normalized 442-line test-result sequence matches debug.
- The payload crate's host Clippy remains blocked by the pre-existing `unwinding panics are not supported without std` diagnostic; see `late-guard-kernel-clippy.log`. It is not counted as a passing lint gate. E820 Clippy passed.
- The debug and release jobs are separate profile gates for the same snapshot. The new payload build `9767fc3b2f70` and image verification `79d6a32f2753` passed; full matrix `d3f7a0d86261` passed 20/20 with all comparisons `DIFF-PASS`. See `matrix-late-guard/assessment.md`. The earlier image and 20/20 matrix are record-only for this changed snapshot.
