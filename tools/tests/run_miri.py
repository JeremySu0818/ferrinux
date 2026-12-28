#!/usr/bin/env python3
"""Build Cargo Miri test artifacts once, then run targets concurrently.

Cargo Miri writes a JSON run-info file for each test executable instead of a
native executable.  ``cargo-miri runner`` executes that file with the original
rustc arguments and environment.  This runner builds all requested targets
first, then invokes those run-info files directly in a process pool.  It does
not filter or partition tests within a target, so each target retains its
normal libtest scheduling and semantics.

The host-side ``--list`` pass is an acceptance check, not a test filter: every
listed test must be observed exactly once in the corresponding Miri log. Any
``cfg(miri)``-only difference from that host list fails closed for review rather
than silently dropping or adding tests.
"""

from __future__ import annotations

import argparse
import fcntl
from contextlib import contextmanager
from concurrent.futures import ThreadPoolExecutor, as_completed
from collections import Counter
from dataclasses import dataclass
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tempfile
import time


REPO_ROOT = Path(__file__).resolve().parents[2]
RUST_DIR = REPO_ROOT / "rust"
DEFAULT_MIRIFLAGS = "-Zmiri-ignore-leaks"
EXECUTABLE_RE = re.compile(r"^\s*Executable\s+(.+?)\s*$")
RUNNING_TEST_RE = re.compile(r"^\s*Running tests/(.+?)\.rs(?:\s|$)")
LIST_TEST_RE = re.compile(r"^(.+?): test\s*$")
OBSERVED_TEST_RE = re.compile(r"^test\s+(.+?)\s+\.\.\.(?:\s|$)", re.MULTILINE)
RESULT_RE = re.compile(
    r"^test result:\s+(ok|FAILED)\.\s+(\d+) passed;\s+(\d+) failed;\s+(\d+) ignored;",
    re.MULTILINE,
)


@dataclass(frozen=True)
class TargetResult:
    target: str
    returncode: int
    seconds: float
    expected: tuple[str, ...]
    observed: tuple[str, ...]
    passed: int
    failed: int
    ignored: int
    log: Path
    error: str = ""

    @property
    def ok(self) -> bool:
        return (
            self.returncode == 0
            and not self.error
            and Counter(self.expected) == Counter(self.observed)
            and self.failed == self.ignored == 0
            and self.passed == len(self.expected) > 0
        )


def parse_build_artifacts(output: str, targets: list[str]) -> dict[str, Path]:
    """Map each requested target to its Cargo Miri run-info artifact.

    Cargo prints either a bare executable path after ``Running tests/NAME.rs``
    or, with ``--no-run -v``, a backtick-quoted ``cargo-miri runner PATH``
    command without the running-target line.  Handle both forms and use the
    artifact filename rather than assuming output order.
    """

    artifacts: dict[str, Path] = {}
    current: str | None = None
    for line in output.splitlines():
        running = RUNNING_TEST_RE.match(line)
        if running:
            current = running.group(1)
            continue
        executable = EXECUTABLE_RE.match(line)
        if not executable:
            continue
        command = shlex.split(executable.group(1).strip().strip("`"))
        if not command:
            continue
        if "runner" in command:
            runner_index = command.index("runner")
            if runner_index + 1 >= len(command):
                raise ValueError(f"missing runner artifact in: {line}")
            artifact = Path(command[runner_index + 1])
        else:
            artifact = Path(command[-1])
        target = next(
            (
                name
                for name in sorted(targets, key=len, reverse=True)
                if artifact.name.startswith(name + "-")
            ),
            current if current in targets else None,
        )
        if target is None:
            continue
        if target in artifacts:
            raise ValueError(f"duplicate executable for test target {target}")
        artifacts[target] = artifact
        current = None
    missing = [target for target in targets if target not in artifacts]
    if missing:
        raise ValueError(f"Cargo did not report artifacts for: {', '.join(missing)}")
    for target, artifact in artifacts.items():
        if not artifact.is_file():
            raise ValueError(f"artifact for {target} does not exist: {artifact}")
    return artifacts


def run_info_cwd(artifact: Path) -> Path:
    """Read the package directory Cargo used for this test artifact."""

    data = json.loads(artifact.read_text(encoding="utf-8"))
    current = data["current_dir"]
    if isinstance(current, dict):
        # Rust's OsString JSON representation on Unix is {"Unix": [bytes]}.
        current = bytes(current["Unix"]).decode()
    return Path(current)


def parse_listed_tests(output: str) -> tuple[str, ...]:
    """Return libtest's complete host-side test list, including ignored tests."""

    return tuple(
        match.group(1) for line in output.splitlines() if (match := LIST_TEST_RE.match(line))
    )


def parse_observed_tests(output: str) -> tuple[str, ...]:
    return tuple(match.group(1) for match in OBSERVED_TEST_RE.finditer(output))


def parse_result_counts(output: str) -> tuple[int, int, int]:
    matches = list(RESULT_RE.finditer(output))
    if not matches:
        return (0, 0, 0)
    match = matches[-1]
    return (int(match.group(2)), int(match.group(3)), int(match.group(4)))


def result_error(
    expected: tuple[str, ...], observed: tuple[str, ...], passed: int, failed: int, ignored: int
) -> str:
    """Return a diagnostic for any test-set or libtest-count discrepancy."""

    if Counter(expected) != Counter(observed):
        missing = sorted((Counter(expected) - Counter(observed)).elements())
        unexpected = sorted((Counter(observed) - Counter(expected)).elements())
        return f"test-set mismatch; missing={missing}, unexpected={unexpected}"
    if len(observed) != len(expected):
        return "test-set mismatch; duplicate test execution"
    if passed + failed + ignored != len(expected):
        return f"result count mismatch: {passed}+{failed}+{ignored} != {len(expected)}"
    if ignored or not passed:
        return f"required tests did not run: passed={passed}, ignored={ignored}"
    return ""


def available_memory() -> int | None:
    """Available bytes on Linux. Respect a tighter cgroup v2 limit."""
    try:
        lines = Path("/proc/meminfo").read_text().splitlines()
        free = next(int(line.split()[1]) * 1024 for line in lines if line.startswith("MemAvailable:"))
        group = Path("/sys/fs/cgroup")
        if (group / "memory.max").exists():
            limit = (group / "memory.max").read_text().strip()
            if limit != "max":
                free = min(free, int(limit) - int((group / "memory.current").read_text()))
        return free
    except (OSError, ValueError, IndexError, StopIteration):
        return None


def default_jobs(target_count: int, cpu_count: int, memory: int | None) -> int:
    # Budget twice the observed large-process footprint with room for growth.
    # Keep the previous two-worker limit when memory telemetry is unavailable.
    slots = 2 if memory is None else memory // (4 << 30)
    return max(1, min(target_count, cpu_count, slots))


def run_command(
    command: list[str], *, cwd: Path, env: dict[str, str], log: Path
) -> tuple[int, str]:
    with log.open("w", encoding="utf-8") as stream:
        completed = subprocess.run(
            command,
            cwd=cwd,
            env=env,
            stdout=stream,
            stderr=subprocess.STDOUT,
            check=False,
        )
    return completed.returncode, log.read_text(encoding="utf-8", errors="replace")


def tool_path(toolchain: str, name: str) -> str:
    completed = subprocess.run(
        ["rustup", "which", name, "--toolchain", toolchain],
        cwd=RUST_DIR,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if completed.returncode != 0:
        raise RuntimeError(
            f"rustup could not locate {name} for {toolchain}: {completed.stderr.strip()}"
        )
    return completed.stdout.strip()


def sysroot(cargo: str, toolchain: str, env: dict[str, str]) -> str:
    completed = subprocess.run(
        [cargo, f"+{toolchain}", "miri", "setup", "--print-sysroot"],
        cwd=RUST_DIR,
        env=env,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if completed.returncode != 0:
        raise RuntimeError(
            f"cargo-miri setup failed: {completed.stderr.strip() or completed.stdout.strip()}"
        )
    lines = [line for line in completed.stdout.splitlines() if line.strip()]
    if not lines:
        raise RuntimeError("cargo-miri setup returned no sysroot")
    return lines[-1].strip()


def list_tests(
    cargo: str, package: str, target: str, log: Path, cwd: Path
) -> tuple[str, ...]:
    command = [cargo, "test", "--locked", "-p", package, "--test", target, "--", "--list"]
    returncode, output = run_command(command, cwd=cwd, env=os.environ.copy(), log=log)
    if returncode != 0:
        raise RuntimeError(f"host test listing failed for {target}; see {log}")
    tests = parse_listed_tests(output)
    if not tests:
        raise RuntimeError(f"host test listing for {target} was empty; refusing a vacuous gate")
    if len(set(tests)) != len(tests):
        raise RuntimeError(f"host test listing for {target} contains duplicates")
    return tests


def execute_target(
    target: str,
    artifact: Path,
    expected: tuple[str, ...],
    cargo_miri: str,
    miri_sysroot: str,
    miriflags: str,
    env: dict[str, str],
    log: Path,
    cwd: Path,
) -> TargetResult:
    started = time.monotonic()
    command = [cargo_miri, "runner", str(artifact)]
    run_env = env.copy()
    run_env["MIRI_SYSROOT"] = miri_sysroot
    run_env["MIRIFLAGS"] = miriflags
    returncode, output = run_command(command, cwd=cwd, env=run_env, log=log)
    observed = parse_observed_tests(output)
    passed, failed, ignored = parse_result_counts(output)
    error = result_error(expected, observed, passed, failed, ignored)
    return TargetResult(
        target=target,
        returncode=returncode,
        seconds=time.monotonic() - started,
        expected=expected,
        observed=observed,
        passed=passed,
        failed=failed,
        ignored=ignored,
        log=log,
        error=error,
    )


def make_log_dir(argument: str | None) -> Path:
    if argument:
        path = Path(argument)
        path.mkdir(parents=True, exist_ok=False)
        return path
    return Path(tempfile.mkdtemp(prefix="miri-parallel-"))


# Keep the original targets mandatory even if a file disappears.
SLUB_SMP = ("sheaf_tests", "defer_tests", "freelist_atomic_tests",
            "smp_ownership_tests", "flush_tests", "lock_tests")


def slub_smp_targets(directory: Path) -> list[str]:
    names = {path.stem for path in directory.iterdir()
             if path.is_file() and path.name.startswith("smp_") and path.suffix == ".rs"}
    return [*SLUB_SMP, *sorted(names.difference(SLUB_SMP))]


@contextmanager
def admission():
    """Serialize large suites across linked worktrees, including exported snapshots."""
    common = os.getenv("FERRINUX_JOB_COMMON")
    if not common:
        common = subprocess.check_output(
            ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
            cwd=REPO_ROOT, text=True).strip()
    with (Path(common) / "ferrinux-miri.lock").open("a") as lock:
        print("Waiting for repository Miri slot", flush=True)
        fcntl.flock(lock, fcntl.LOCK_EX)
        yield


def worker_limit():
    # Admission estimates, not memory limits. Never revoke a running suite.
    reserve = int(os.getenv("FERRINUX_MIRI_RESERVE_MIB", "2048"))
    cost = int(os.getenv("FERRINUX_MIRI_WORKER_MIB", "11264"))
    if reserve < 0 or cost < 1:
        raise ValueError("Invalid Miri reserve or worker budget")
    while True:
        free = available_memory()
        if free is None:
            return 1
        slots = (free // (1 << 20) - reserve) // cost
        if slots > 0:
            return slots
        print(f"Waiting for {reserve + cost} MiB available before Miri", flush=True)
        time.sleep(15)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-p", "--package", required=True)
    parser.add_argument(
        "-t",
        "--target",
        action="append",
        default=[],
        help="integration test target; repeat for every target in the gate",
    )
    parser.add_argument("--slub-smp", action="store_true",
                        help="include all baseline SLUB SMP targets and tests/smp_*.rs")
    parser.add_argument("--list-targets", action="store_true",
                        help="print the selected targets and exit without running tests")
    parser.add_argument("--cargo", default=os.environ.get("CARGO", "cargo"))
    parser.add_argument("--toolchain", default="nightly")
    parser.add_argument(
        "--jobs",
        type=int,
        default=None,
        help="target-local workers (default: one per target up to CPU affinity and available memory)",
    )
    parser.add_argument("--log-dir", help="new directory for raw logs and results.json")
    parser.add_argument(
        "--miriflags",
        default=os.environ.get("MIRIFLAGS", DEFAULT_MIRIFLAGS),
        help="Miri flags for both the build and direct runner (default: %(default)s)",
    )
    args = parser.parse_args(argv)
    targets = args.target
    if args.slub_smp:
        if args.package != "slub":
            parser.error("--slub-smp requires -p slub")
        targets = slub_smp_targets(RUST_DIR / "mm/slub/tests") + targets
    if not targets:
        parser.error("supply --target or --slub-smp")
    if len(set(targets)) != len(targets):
        parser.error("duplicate --target; each target must be requested once")
    if args.list_targets:
        print(*targets, sep="\n")
        return 0
    jobs = args.jobs
    if jobs is None:
        cpus = len(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else os.cpu_count() or 1
        jobs = default_jobs(len(targets), cpus, available_memory())
        if "FERRINUX_MIRI_JOBS" in os.environ:
            try:
                jobs = int(os.environ["FERRINUX_MIRI_JOBS"])
            except ValueError:
                parser.error("FERRINUX_MIRI_JOBS must be an integer")
    if jobs < 1:
        parser.error("--jobs must be at least 1")

    with admission():
        return run_suite(args, targets, min(jobs, worker_limit(), len(targets)), parser)


def run_suite(args, targets, jobs, parser):
    try:
        log_dir = make_log_dir(args.log_dir)
    except OSError as error:
        parser.error(str(error))
    env = os.environ.copy()
    env["MIRIFLAGS"] = args.miriflags
    build_command = [args.cargo, f"+{args.toolchain}", "miri", "test", "--locked", "-p", args.package]
    for target in targets:
        build_command.extend(["--test", target])
    build_command.extend(["--no-run", "-v"])
    build_log = log_dir / "build.log"
    print(f"Building {len(targets)} Miri test artifacts with {args.cargo} +{args.toolchain}")
    returncode, build_output = run_command(
        build_command, cwd=RUST_DIR, env=env, log=build_log
    )
    if returncode != 0:
        print(build_output, end="")
        print(f"MIRI BUILD FAILED; see {build_log}", file=sys.stderr)
        return returncode or 1
    try:
        artifacts = parse_build_artifacts(build_output, targets)
        package_cwd = run_info_cwd(artifacts[targets[0]])
        cargo_miri = tool_path(args.toolchain, "cargo-miri")
        miri_sysroot = sysroot(args.cargo, args.toolchain, env)
        expected = {
            target: list_tests(
                args.cargo,
                args.package,
                target,
                log_dir / f"{target}.list.log",
                package_cwd,
            )
            for target in targets
        }
    except (OSError, RuntimeError, ValueError) as error:
        print(f"MIRI setup/listing failed: {error}", file=sys.stderr)
        return 1

    print(f"Running {len(targets)} targets with {jobs} worker(s); logs: {log_dir}")
    results: dict[str, TargetResult] = {}
    with ThreadPoolExecutor(max_workers=jobs) as executor:
        futures = {
            executor.submit(
                execute_target,
                target,
                artifacts[target],
                expected[target],
                cargo_miri,
                miri_sysroot,
                args.miriflags,
                env,
                log_dir / f"{target}.log",
                package_cwd,
            ): target
            for target in targets
        }
        for future in as_completed(futures):
            target = futures[future]
            try:
                results[target] = future.result()
            except Exception as error:  # retain the other targets' raw logs
                results[target] = TargetResult(
                    target=target,
                    returncode=1,
                    seconds=0.0,
                    expected=expected[target],
                    observed=(),
                    passed=0,
                    failed=0,
                    ignored=0,
                    log=log_dir / f"{target}.log",
                    error=str(error),
                )

    ordered = [results[target] for target in targets]
    serializable = []
    total_passed = total_failed = total_ignored = 0
    lines = [f"MIRI PARALLEL package={args.package} jobs={jobs}"]
    for result in ordered:
        total_passed += result.passed
        total_failed += result.failed
        total_ignored += result.ignored
        serializable.append(
            {
                "target": result.target,
                "returncode": result.returncode,
                "seconds": result.seconds,
                "expected_tests": list(result.expected),
                "observed_tests": list(result.observed),
                "passed": result.passed,
                "failed": result.failed,
                "ignored": result.ignored,
                "log": str(result.log),
                "error": result.error,
            }
        )
        lines.append(
            f"{result.target}: rc={result.returncode} seconds={result.seconds:.3f} "
            f"passed={result.passed} failed={result.failed} ignored={result.ignored} "
            f"log={result.log}"
        )
        if result.error:
            lines.append(f"  {result.error}")
    passed_gate = all(result.ok for result in ordered)
    lines.append(
        f"TOTAL passed={total_passed} failed={total_failed} ignored={total_ignored} "
        f"expected={sum(len(result.expected) for result in ordered)}"
    )
    lines.append("RESULT PASS" if passed_gate else "RESULT FAIL")
    summary = "\n".join(lines) + "\n"
    (log_dir / "summary.txt").write_text(summary, encoding="utf-8")
    (log_dir / "results.json").write_text(
        json.dumps({"package": args.package, "jobs": jobs, "targets": serializable}, indent=2)
        + "\n",
        encoding="utf-8",
    )
    print(summary, end="")
    return 0 if passed_gate else 1


if __name__ == "__main__":
    raise SystemExit(main())
