# SPDX-License-Identifier: GPL-2.0-only
"""Unit tests for the build-once parallel Cargo Miri runner."""

import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import fcntl
import os

import run_miri


class MiriRunnerTests(unittest.TestCase):
    def test_shared_slot_and_low_memory_backpressure(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, {
                "FERRINUX_JOB_COMMON": tmp, "FERRINUX_MIRI_RESERVE_MIB": "1024",
                "FERRINUX_MIRI_WORKER_MIB": "4096"}):
            with run_miri.admission(), (Path(tmp) / "ferrinux-miri.lock").open() as other:
                with self.assertRaises(BlockingIOError):
                    fcntl.flock(other, fcntl.LOCK_EX | fcntl.LOCK_NB)
            with patch.object(run_miri, "available_memory", side_effect=[512 << 20, 9 << 30]), \
                    patch.object(run_miri.time, "sleep") as sleep:
                self.assertEqual(run_miri.worker_limit(), 2)
                sleep.assert_called_once()

    def test_smp_discovers_independent_targets_and_keeps_baseline(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            for name in ("smp_ownership_tests.rs", "smp_next.rs", "smp_later.rs", "other.rs"):
                (root / name).touch()
            self.assertEqual(run_miri.slub_smp_targets(root), [
                "sheaf_tests", "defer_tests", "freelist_atomic_tests",
                "smp_ownership_tests", "flush_tests", "lock_tests", "smp_later", "smp_next",
            ])

    def test_smp_rejects_missing_wrong_or_duplicate_selection(self):
        import contextlib
        import io
        for args in (["-p", "slub"], ["-p", "buddy", "--slub-smp"],
                     ["-p", "slub", "--slub-smp", "-t", "sheaf_tests"]):
            with self.subTest(args=args), contextlib.redirect_stderr(io.StringIO()):
                with self.assertRaises(SystemExit) as error:
                    run_miri.main([*args, "--list-targets"])
                self.assertEqual(error.exception.code, 2)

    def test_artifacts_follow_running_target_not_output_order(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            alpha = root / "alpha-deadbeef"
            beta = root / "beta-cafebabe"
            alpha.write_text("{}")
            beta.write_text("{}")
            output = f"""  Running tests/beta.rs (target/debug/beta)
  Executable {beta}
  Running tests/alpha.rs (target/debug/alpha)
  Executable {alpha}
"""
            artifacts = run_miri.parse_build_artifacts(output, ["alpha", "beta"])
            self.assertEqual(artifacts, {"alpha": alpha, "beta": beta})

    def test_no_run_runner_commands_are_parsed_without_running_lines(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            alpha = root / "alpha-deadbeef"
            beta = root / "beta-cafebabe"
            alpha.write_text("{}")
            beta.write_text("{}")
            output = f"""  Executable `cargo-miri runner {alpha}`
  Executable `cargo-miri runner {beta}`
"""
            artifacts = run_miri.parse_build_artifacts(output, ["alpha", "beta"])
            self.assertEqual(artifacts, {"alpha": alpha, "beta": beta})

    def test_target_prefix_collision_uses_longest_name(self):
        with tempfile.TemporaryDirectory() as temporary:
            artifact = Path(temporary) / "foo-bar-deadbeef"
            foo = Path(temporary) / "foo-cafebabe"
            artifact.write_text("{}")
            foo.write_text("{}")
            output = (
                f"  Executable `cargo-miri runner {artifact}`\n"
                f"  Executable `cargo-miri runner {foo}`\n"
            )
            artifacts = run_miri.parse_build_artifacts(output, ["foo", "foo-bar"])
            self.assertEqual(artifacts, {"foo": foo, "foo-bar": artifact})

    def test_run_info_package_directory_is_preserved(self):
        with tempfile.TemporaryDirectory() as temporary:
            artifact = Path(temporary) / "run-info"
            artifact.write_text(
                json.dumps({"current_dir": {"Unix": list(b"/tmp/package-root")}})
            )
            self.assertEqual(run_miri.run_info_cwd(artifact), Path("/tmp/package-root"))

    def test_libtest_list_and_result_parsing_include_ignored_tests(self):
        listed = "first: test\nsecond: test\nthird: benchmark\n3 tests, 0 benchmarks\n"
        self.assertEqual(run_miri.parse_listed_tests(listed), ("first", "second"))
        output = """test first ... ok
test second ... ignored
test result: ok. 1 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.01s
"""
        self.assertEqual(run_miri.parse_observed_tests(output), ("first", "second"))
        self.assertEqual(run_miri.parse_result_counts(output), (1, 0, 1))

    def test_rejects_all_ignored_partial_ignored_and_empty_runs(self):
        for names, passed, ignored in [(("a",), 0, 1), (("a", "b"), 1, 1), ((), 0, 0)]:
            with self.subTest(names=names):
                error = run_miri.result_error(names, names, passed, 0, ignored)
                self.assertIn("required tests did not run", error)
                result = run_miri.TargetResult(
                    "example", 0, 0.0, names, names, passed, 0, ignored, Path("example.log")
                )
                self.assertFalse(result.ok)

    def test_warning_interrupted_test_is_observed(self):
        output = """test first ... ok
test second ... warning: integer-to-pointer cast
  --> tests/example.rs:1:1

ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
"""
        self.assertEqual(run_miri.parse_observed_tests(output), ("first", "second"))
        self.assertEqual(run_miri.parse_result_counts(output), (2, 0, 0))

    def test_result_validation_rejects_missing_duplicate_and_count_mismatch(self):
        self.assertIn(
            "missing=['b']",
            run_miri.result_error(("a", "b"), ("a",), 1, 0, 0),
        )
        self.assertIn(
            "unexpected=['a']",
            run_miri.result_error(("a", "b"), ("a", "a", "b"), 2, 0, 0),
        )
        self.assertIn(
            "result count mismatch",
            run_miri.result_error(("a",), ("a",), 0, 0, 0),
        )
        self.assertEqual(run_miri.result_error(("a",), ("a",), 1, 0, 0), "")

    def test_nonzero_target_exit_fails_even_with_matching_test_names(self):
        result = run_miri.TargetResult(
            target="example",
            returncode=1,
            seconds=0.0,
            expected=("a",),
            observed=("a",),
            passed=1,
            failed=0,
            ignored=0,
            log=Path("example.log"),
        )
        self.assertFalse(result.ok)

    def test_workers_follow_memory_cpu_affinity_and_target_count(self):
        self.assertEqual(run_miri.default_jobs(4, 24, 57 << 30), 4)
        self.assertEqual(run_miri.default_jobs(24, 24, 57 << 30), 14)
        self.assertEqual(run_miri.default_jobs(8, 2, 57 << 30), 2)
        self.assertEqual(run_miri.default_jobs(4, 24, 10 << 30), 2)
        self.assertEqual(run_miri.default_jobs(4, 24, None), 2)
        self.assertEqual(run_miri.default_jobs(4, 24, 0), 1)


if __name__ == "__main__":
    unittest.main()
