# SPDX-License-Identifier: GPL-2.0-only
"""Exercise the installed check against disposable repositories and real indexes."""
import gzip
import json
import os
import shutil
import subprocess
import tempfile
import time
import unittest
from unittest.mock import patch
from pathlib import Path

import impl
import local_paths
from dependencies import ROOT


# Stand-in for a committed differential harness. Faults are selected by
# the test, never by the production checker.
HARNESS = """#!/usr/bin/env python3
import json, os, sys
mode = sys.argv[1]
if mode == 'fail':
    print('observed mismatch')
    sys.exit(7)
if mode == 'print':
    print('fixture result')
    sys.exit(0)
for side in ('LINUX', 'RUST'):
    with open(os.environ['FERRINUX_' + side + '_OBSERVATIONS'], 'w') as out:
        for n in (1, 2):
            if side == 'RUST' and mode == 'skip' and n == 2:
                continue
            size = 1 if mode == 'constant' else n
            row = dict(input=n, internal=dict(path=[dict(allocate=size), dict(free=size)]), external=dict(result=size))
            if side == 'RUST' and mode in ('internal', 'external'):
                row[mode]["mismatch"] = n
            if side == 'RUST' and mode == 'order':
                row['internal']['path'].reverse()
            if mode == 'duplicate':
                row['input'] = 1
            if mode == 'empty':
                row['internal'] = {}
            print(json.dumps(row), file=out)
"""


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args], text=True).strip()


class ContextTests(unittest.TestCase):
    def setUp(self):
        # Disposable repositories must never contact the host receiver or
        # inherit a caller's reference paths and alternate Git index.
        clean = {k: v for k, v in os.environ.items()
                 if not k.startswith(("FERRINUX_", "GIT_"))}
        self.enterContext(patch.dict(os.environ, clean, clear=True))
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name) / "work"
        os.environ["XDG_STATE_HOME"] = str(self.root.parent / "state space")
        os.environ["XDG_CACHE_HOME"] = str(self.root.parent / "cache space")
        ref = self.root.parent / "ferrinux-ref/linux"
        for repo in (self.root, ref):
            git(temp.name, "init", "-q", str(repo))
            git(repo, "config", "user.name", "Test")
            git(repo, "config", "user.email", "test@example.invalid")
            git(repo, "config", "core.hooksPath", ".githooks")
        (ref / "source.c").write_text("source\n")
        git(ref, "add", "source.c")
        git(ref, "commit", "-qm", "reference")
        self.pin = git(ref, "rev-parse", "HEAD")
        self.tracker = "docs/inventory/dependency-tracking.md"
        self.row = "| unit | work | - | Process input | - |\n"
        self.command = "python3 tools/tests/context.py unit source.c:1-1 rust/a.rs:1-1 rust/test.rs:1-1"
        skill = "docs/engineering/ferrinux-impl"
        shutil.copytree(ROOT / skill, self.root / skill)
        git(self.root, "add", skill)
        for path in ("tools/tests/context.py", "tools/tests/dependencies.py",
                     "tools/tests/impl.py", "tools/tests/jobs.py",
                     "tools/tests/job_notify.py", "tools/tests/local_paths.py", "tools/ref_paths.py"):
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / path, self.root / path)
            git(self.root, "add", path)
        for path, body in {
            ".gitignore": "__pycache__/\ntarget/\n",
            "rust/Cargo.toml": '[package]\nname="probe"\nversion="0.1.0"\nedition="2021"\n',
            "rust/src/lib.rs": '#[test] fn doubles() { assert_eq!(2 * 3, 6) }',
            self.tracker: self.row, "docs/provenance.md": f"| Commit | `{self.pin}` |",
            "AGENTS.md": "rules", "PROGRESS.md": self.command, "PLAN.md": "plan",
            "rust/a.rs": "fn implementation() {}\nfn caller() { implementation() }", "rust/test.rs": "test",
        }.items():
            self.stage(path, body)
        subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=self.root / "rust", check=True)
        git(self.root, "add", "rust/Cargo.lock")
        self.stage("tools/probe", HARNESS)
        (self.root / "tools/probe").chmod(0o755)
        git(self.root, "add", "tools/probe")
        git(self.root, "commit", "-qm", "baseline")
        self.head = git(self.root, "rev-parse", "HEAD")
        (self.root / ".githooks").mkdir()
        shutil.copy(ROOT / ".githooks/pre-commit", self.root / ".githooks")

    def stage(self, path, body):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(body)
        git(self.root, "add", path)

    def context(self, *args, ok=True):
        run = subprocess.run(["python3", "tools/tests/context.py", *args], cwd=self.root,
                             text=True, capture_output=True)
        self.assertEqual(run.returncode == 0, ok, run.stdout + run.stderr)
        return run.stdout if ok else run.stderr

    def exercise(self, name):
        log = "docs/evidence/unit/" + name
        self.context("--exercise", log)
        git(self.root, "add", log)
        return log

    def load(self, assess=True):
        output = subprocess.check_output(self.command.split()[:2], cwd=self.root, text=True)
        for section in ("rules", "plan", self.command):
            self.assertEqual(output.splitlines().count(section), 1)
        self.assertEqual(output.count("Process input"), 1)
        for expected in (self.pin, self.head, "implementation", "test"):
            self.assertIn(expected, output)

        self.assertIn("--- linux-semantics ---", output)
        self.assertNotIn("--- concurrency ---", output)
        if assess:
            self.context("--skills")

    def review(self):
        subprocess.check_output(["python3", "tools/tests/context.py", "--review"], cwd=self.root)

    def reject(self, reason):
        run = subprocess.run(["git", "commit", "-qm", "reject"], cwd=self.root,
                             capture_output=True, text=True)
        self.assertNotEqual(run.returncode, 0)
        self.assertIn(reason, run.stderr)

    def job(self, *args, ok=True):
        result = subprocess.run(["python3", "tools/tests/jobs.py", *args], cwd=self.root,
                                text=True, capture_output=True, timeout=15)
        self.assertEqual(result.returncode == 0, ok, result.stdout + result.stderr)
        return result.stdout

    def test_detached_handoff_does_not_hold_shell_or_wake_stopped_session(self):
        self.load()
        # Only a fake local CLI receives notifications. The test blocks until
        # the launcher has returned and the context reader observed its work.
        cli = self.root / "inbox"
        cli.write_text("""#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
if sys.argv[2] == "GET":
    print(json.dumps(dict(data=dict(id="ses_test", location=dict(directory=os.getcwd())))))
elif sys.argv[2] == "POST":
    assert sys.argv[3] == "/api/session/ses_test/synthetic"
    with Path("messages").open("a") as stream:
        print(sys.argv[-1], file=stream)
""")
        cli.chmod(0o755)
        env = dict(os.environ, FERRINUX_SESSION_CLI="inbox", INBOX_SESSION_ID="ses_test",
                   PATH=str(self.root) + os.pathsep + os.environ["PATH"])
        log = self.root.parent / "result"
        stop = self.root.parent / "continue"
        args = ["python3", "tools/tests/jobs.py", "start", "--rust-snapshot",
                "--log", str(log), "--why", "private test detail", "--work", "trace next caller",
                "--resume", "check rejection", "--", "python3", "-c",
                "import pathlib,sys,time\nfor i in range(300):\n"
                " if pathlib.Path(sys.argv[1]).exists(): sys.exit(17)\n time.sleep(.05)", str(stop)]
        try:
            result = subprocess.run(args, cwd=self.root, env=env, capture_output=True,
                                    check=True, timeout=6, text=True)
            job = result.stdout.split()[0]
            paths = local_paths.paths(self.root)
            self.assertTrue((paths["cache"] / "snapshots" / job / "source").is_dir())
            self.assertTrue((paths["jobs"] / job / "job.json").is_file())
            self.assertFalse(list((self.root / ".git").glob("ferrinux-*")))
            self.assertIn("LAUNCHED ONLY", result.stdout)
            self.assertIn("trace next caller", self.context("--skills"))
            self.job("ack", job, ok=False)
        finally:
            stop.touch()
        inbox = self.root / "messages"
        for _ in range(100):
            if json.loads(self.job("show", job))["notice"] == "delivered":
                break
            time.sleep(.05)
        messages = [json.loads(line) for line in inbox.read_text().splitlines()]
        # A queued start can be consumed hours after the steered failure
        # and ACK. The foreground handshake already delivered the start.
        self.assertEqual([m["delivery"] for m in messages], ["steer"])
        self.assertIn("failed", messages[0]["text"])
        for message in messages:
            self.assertIs(message["resume"], False)
            self.assertIn(job, message["text"])
            self.assertNotIn("private test detail", message["text"])
        self.assertEqual(json.loads(self.job("show", job))["exit"], 17)
        self.assertIn("failed(17)", self.context())
        self.job("ack", job)

    def test_detached_launch_error_does_not_report_success(self):
        args = ["python3", "tools/tests/jobs.py", "start", "--log", "log",
                "--why", "check", "--work", "design", "--resume", "inspect",
                "--", "./no-such-program"]
        result = subprocess.run(args, cwd=self.root, capture_output=True, timeout=6,
                                env=dict(os.environ, FERRINUX_SESSION_CLI=""), text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("launch-error", result.stdout)
        self.assertNotIn("LAUNCHED ONLY", result.stdout)

    def test_snapshot_includes_staged_external_fixtures(self):
        fixture = "docs/evidence/vfs-range/reference.txt"
        self.stage("rust/a.rs", "staged")
        scenario = "tools/oracle/buddy-alloc/scenarios.txt"
        self.stage(scenario, "cases")
        self.stage(fixture, "reference")
        (self.root / fixture).write_text("unstaged")
        log = self.root.parent / "fixture.log"
        result = self.job("run", "--rust-snapshot", "--log", str(log),
                          "--why", "fixture", "--work", "trace", "--resume", "check",
                          "--", "cat", fixture, scenario)
        job = result.split()[0]
        self.assertEqual(log.read_text(), "referencecases")
        self.assertTrue(json.loads(self.job("show", job))["matches_index"])
        self.stage(fixture, "changed")
        self.assertFalse(json.loads(self.job("show", job))["matches_index"])
        self.job("ack", job)

    def test_background_handoff(self):
        self.stage("rust/a.rs", "staged")
        (self.root / "rust/a.rs").write_text("unstaged")
        log = self.root.parent / "output.log"
        args = ["python3", "tools/tests/jobs.py", "run", "--rust-snapshot", "--log", str(log),
                "--why", "check snapshot", "--work", "trace callers", "--resume", "review error",
                "--", "python3", "-c", "import sys; input(); print(open('rust/a.rs').read()); sys.exit(9)"]
        with subprocess.Popen(args, cwd=self.root, text=True, stdout=subprocess.PIPE,
                              stdin=subprocess.PIPE) as proc:
            try:
                job = proc.stdout.readline().split()[0]
                self.assertIn("continue trace callers", self.context())
                self.job("ack", job, ok=False)
                self.assertTrue(json.loads(self.job("show", job))["matches_index"])
                self.stage("rust/a.rs", "later")
            finally:
                output, _ = proc.communicate("go\n", timeout=15)
        self.assertEqual(proc.returncode, 9)
        self.assertEqual(log.read_text(), "staged\n")
        self.assertIn("failed(9)", output)
        self.assertIn("review error", output)
        self.assertIn("review error", self.context())
        info = json.loads(self.job("show", job))
        self.assertFalse(info["matches_index"])
        self.assertEqual(info["exit"], 9)
        self.assertFalse((local_paths.paths(self.root)["cache"] / "snapshots" / job).exists())
        self.job("ack", job)
        self.assertNotIn(job, self.context())
        self.assertTrue(log.exists())

    def test_interrupted_and_unacknowledged_handoffs(self):
        root = local_paths.paths(self.root)["jobs"]
        now = time.time()
        for i in range(16):
            folder = root / f"{i:012x}"
            folder.mkdir(parents=True)
            job = dict(id=folder.name, started=now - 100, head=self.head, why="probe",
                       work="work", resume="resume", log="outside", snapshot="live",
                       ended=now - i, state="passed")
            if i == 0:
                job.pop("ended")
                job["state"] = "running"
                (folder / "source").mkdir()
            (folder / "job.json").write_text(json.dumps(job))
        self.assertIn("interrupted", self.context())
        self.assertEqual(len(list(root.iterdir())), 16)
        self.assertFalse((root / "000000000000/source").exists())
        for record in root.glob("*/job.json"):
            job = json.loads(record.read_text())
            job["ended"] = now - 49 * 3600
            record.write_text(json.dumps(job))
        self.assertIn("interrupted", self.job("list"))
        self.assertEqual(len(list(root.iterdir())), 16)

    def test_linked_worker_routes_to_main_and_verifies_original_index(self):
        other = self.root.parent / "linked checkout"
        git(self.root, "worktree", "add", "--detach", str(other))
        cli = self.root.parent / "local client"
        inbox = self.root.parent / "receipt"
        cli.write_text("""#!/usr/bin/env python3
import json, os, sys, time
from pathlib import Path
if sys.argv[2] == "GET":
    print(json.dumps(dict(data=dict(id="session", location=dict(directory=os.environ["ORIGIN"]),
        outcome=os.environ["OUTCOME"], time=dict(idle=time.time()*1000, busy=1)))))
else:
    message = json.loads(sys.argv[-1])
    if message["delivery"] == "steer":
        Path(os.environ["INBOX"]).write_text(sys.argv[-1])
""")
        cli.chmod(0o755)
        for outcome in ("interrupted", "succeeded"):
            env = dict(os.environ, FERRINUX_SESSION_CLI=str(cli), FERRINUX_JOB_SESSION="session",
                       ORIGIN=str(self.root), INBOX=str(inbox), OUTCOME=outcome)
            output = subprocess.check_output(
                ["python3", "tools/tests/jobs.py", "start", "--rust-snapshot", "--wake-if-idle",
                 "--log", outcome, "--why", "test", "--work", "next", "--resume", "check",
                 "--", "true"], cwd=other, env=env, text=True)
            job = output.split()[0]
            self.assertIn(job, self.job("list"))
            for _ in range(40):
                info = json.loads(self.job("show", job))
                if info["notice"] == "delivered":
                    break
                time.sleep(.05)
            self.assertEqual(info["notice"], "delivered", info)
            self.assertEqual(json.loads(inbox.read_text())["resume"], outcome == "succeeded")
            self.assertTrue(info["matches_index"])
            (other / "rust/a.rs").write_text(outcome)
            git(other, "add", "rust/a.rs")
            self.assertFalse(json.loads(self.job("show", job))["matches_index"])
            self.job("ack", job)
            inbox.unlink()

    def test_offline_hook_retries_and_ack_preserves_log(self):
        cli = self.root / "receiver"
        cli.write_text("""#!/usr/bin/env python3
import json, sys
from pathlib import Path
data = json.load(sys.stdin)
if data["event"] == "finished":
    if not Path("offline").exists():
        Path("offline").touch()
        sys.exit(2)
    with Path("messages").open("a") as out:
        print(json.dumps(data), file=out)
""")
        cli.chmod(0o755)
        git(self.root, "config", "ferrinux.jobnotify", str(cli))
        job = self.job("start", "--log", "raw", "--why", "private", "--work", "next",
                       "--resume", "check", "--", "false").split()[0]
        for _ in range(75):
            info = json.loads(self.job("show", job))
            if info["notice"] == "delivered":
                break
            time.sleep(.05)
        self.assertEqual(info["notice"], "delivered")
        self.assertEqual(info["attempts"], 1)
        self.assertEqual(info["exit"], 1)
        self.job("dispatch")
        messages = (self.root / "messages").read_text().splitlines()
        self.assertEqual(len(messages), 1)
        self.assertNotIn("private", messages[0])
        self.assertEqual(json.loads(messages[0])["id"], job)
        self.job("ack", job)
        self.assertTrue((self.root / "raw").exists())

    def test_reference_resolution_uses_common_checkout_and_explicit_overrides(self):
        linked = self.root.parent / "nested" / "work tree"
        git(self.root, "worktree", "add", "--detach", str(linked))
        def resolve(*args, **env):
            return subprocess.check_output(["python3", "tools/ref_paths.py", *args],
                                           cwd=linked, text=True, env=dict(os.environ, **env)).strip()
        self.assertEqual(resolve("linux"), str(self.root.parent / "ferrinux-ref/linux"))
        subprocess.run(["python3", "tools/tests/jobs.py", "run", "--log", "paths.log",
                        "--why", "ref", "--work", "check", "--resume", "review", "--",
                        "python3", "tools/ref_paths.py", "linux"], cwd=linked, check=True,
                       stdout=subprocess.PIPE)
        self.assertEqual((linked / "paths.log").read_text().strip(), resolve("linux"))
        self.assertEqual(resolve("linux", FERRINUX_REF_LINUX="/custom source"), "/custom source")
        self.assertEqual(resolve("builds", FERRINUX_REF_ROOT="/base dir"), "/base dir/builds")
        self.assertEqual(resolve("config", FERRINUX_CONFIG="custom"), "custom")

    def test_linked_hook_uses_reference_head(self):
        linked = self.root.parent / "nested" / "linked"
        git(self.root, "worktree", "add", "--detach", str(linked))
        (linked / ".githooks").mkdir()
        shutil.copy(ROOT / ".githooks/pre-commit", linked / ".githooks")
        (linked / "note.md").write_text("linked review")
        git(linked, "add", "note.md")
        for flags in ([], ["--skills"], ["--review"]):
            subprocess.check_output(["python3", "tools/tests/context.py", *flags], cwd=linked)
        git(linked, "commit", "--only", "-qm", "linked", "--", "note.md")
        self.assertNotEqual(git(linked, "rev-parse", "HEAD"), self.head)
        self.assertEqual(git(self.root, "rev-parse", "HEAD"), self.head)

    def test_abandoned_worker_recovered_once(self):
        folder = local_paths.paths(self.root)["jobs"] / "abc123abc123"
        folder.mkdir(parents=True)
        job = dict(id=folder.name, state="running", started=time.time(), head=self.head,
                   snapshot="live", why="verify", work="next", resume="check", log="raw",
                   notice="pending", route=dict(kind="hook", session=None), wake_if_idle=False)
        (folder / "job.json").write_text(json.dumps(job))
        receiver = self.root / "receiver"
        receiver.write_text("#!/bin/sh\ncat >> receipts\n")
        receiver.chmod(0o755)
        git(self.root, "config", "ferrinux.jobnotify", str(receiver))
        self.job("_watch", job["id"])
        self.job("dispatch")
        self.assertEqual(json.loads((self.root / "receipts").read_text())["state"], "interrupted")
        self.assertEqual(json.loads(self.job("show", job["id"]))["notice"], "delivered")

    def test_foreign_inbox_is_rejected(self):
        import job_notify
        remote = self.root.parent / "ferrinux-ref/linux"
        job = dict(route=dict(kind="api", session="session"), id="abc", state="passed")
        response = json.dumps(dict(data=dict(id="session", location=dict(directory=str(remote)))))
        with patch.object(job_notify, "setting", return_value="inbox"), \
                patch.object(job_notify, "common", side_effect=[remote, self.root]), \
                patch.object(subprocess, "check_output", return_value=response) as calls:
            self.assertFalse(job_notify.attempt(self.root, job, True))
            self.assertEqual(calls.call_count, 1)
            self.assertIn("retry_at", job)

    def test_job_log_is_exclusive(self):
        args = ["run", "--log", "result", "--why", "check", "--work", "design",
                "--resume", "inspect", "--", "echo", "once"]
        self.assertIn("passed", self.job(*args))
        self.assertIn("launch-error", self.job(*args, ok=False))
        self.assertEqual((self.root / "result").read_text(), "once\n")

    def test_refresh_after_commit(self):
        self.stage("rust/a.rs", "changed")
        self.reject("Missing current context")
        self.load()
        self.reject("Run context.py --exercise")
        self.exercise("first.log")
        self.reject("Review the staged diff")
        self.review()
        self.stage("rust/a.rs", "revised")
        self.reject("Tested inputs changed")
        log = self.exercise("second.log.gz")
        with gzip.open(self.root / log, "rt") as stream:
            self.assertIn("1 passed", stream.read())
        self.reject("Review the staged diff")
        self.review()
        git(self.root, "commit", "-qm", "implementation")
        self.stage("rust/a.rs", "next")
        self.reject("Missing current context")

    def test_new_case_reminds_the_next_session_about_target_placement(self):
        self.load()
        self.stage("rust/mm/slub/tests/smp_next.rs", "#[test]\nfn next_case() {}")
        self.assertIn("tests/smp_<topic>.rs", self.context("--skills"))

    def test_maintenance_scope(self):
        self.load()
        output = self.context("--maintenance")
        self.assertIn("rules", output)
        self.assertNotIn("fn implementation()", output)
        self.assertNotIn("Process input", output)
        self.stage("tools/tests/probe.py", "def poll_irq(): pass")
        self.reject("--skills")
        self.assertIn("--- concurrency ---", self.context("--skills"))
        self.reject("Review the staged diff")
        self.assertIn("--- scope ---", self.context("--review"))
        self.context("--check")
        self.stage("docs/engineering/a.md", "new")
        self.reject("Review the staged diff")
        self.review()
        self.stage("rust/a.rs", "fn changed() {}")
        self.reject("migration context")
        self.context("--exercise", "docs/evidence/unit/gate.log", ok=False)
        self.load()
        self.reject("--exercise")

    def test_maintenance_review_and_head_binding(self):
        self.context("--maintenance")
        self.stage("PROGRESS.md", "Updated notes\n" + self.command)
        self.context("--skills")
        self.review()
        self.stage("docs/engineering/ferrinux-impl/references/scope.md", "updated scope")
        self.reject("Review the staged diff")
        self.assertIn("updated scope", self.context("--review"))
        git(self.root, "commit", "-qm", "workflow")
        self.stage("PLAN.md", "next plan")
        self.reject("Missing current context")

    def test_maintenance_cannot_switch_or_close(self):
        self.context("--maintenance")
        self.context("--skills")
        self.stage("PROGRESS.md", self.command.replace("1-1", "1-2"))
        self.reject("migration context")
        self.stage("PROGRESS.md", self.command)
        self.stage(self.tracker, self.row.replace("work", "closed"))
        self.reject("migration context")
        self.context("--verify", "unit", "docs/evidence/unit/test.log", "--", "tools/probe", "ok", ok=False)

    def test_skill_refresh_by_page(self):
        self.load()
        self.context("--skills", "concurrency", "failure-recovery")
        self.stage("docs/engineering/ferrinux-impl/references/concurrency.md", "changed")
        self.reject("--skills")
        output = self.context("--skills")
        self.assertIn("--- concurrency ---", output)
        self.assertNotIn("--- failure-recovery ---", output)
        self.assertNotIn("--- SKILL ---", output)
        self.review()
        self.stage("docs/engineering/ferrinux-impl/references/rust-soundness.md", "unused")
        self.assertNotIn("--- rust-soundness ---", self.context("--skills"))
        self.reject("Review the staged diff")
        self.review()
        self.context("--check")
        self.stage("docs/engineering/ferrinux-impl/references/counterexamples.md", "new core")
        self.reject("--skills")
        output = self.context("--skills")
        self.assertIn("--- counterexamples ---", output)
        self.assertNotIn("--- concurrency ---", output)
        self.reject("Review the staged diff")

    def test_risk_delivery(self):
        self.load(assess=False)
        self.stage("rust/device.rs", "fn publish() {}")
        self.reject("--skills")
        self.assertNotIn("--- concurrency ---", self.context("--skills"))
        self.stage("rust/device.rs", "unsafe fn start_dma() { transfer()? }")
        self.assertIn("--skills", self.context("--review", ok=False))
        output = self.context("--skills")
        for name in ("rust-soundness", "concurrency", "failure-recovery"):
            self.assertIn(f"--- {name} ---", output)
            self.assertNotIn(f"--- {name} ---", self.context("--skills"))
        self.assertIn("Unknown risk", self.context("--skills", "unknown", ok=False))
        self.assertIn("--- concurrency ---", self.context("--skills", "concurrency"))
        self.load(assess=False)
        self.assertIn("--skills", self.context("--exercise", "docs/evidence/a.log", ok=False))
        self.context("--skills")
        self.stage("docs/engineering/ferrinux-impl/references/concurrency.md", "new material")
        self.assertIn("Reload", self.context("--review", ok=False))

    def test_interface_risk(self):
        for line in ("ns_capable(ns, cap)", "saved_cred", "CAP_SYS_ADMIN", "user_ns",
                     "syscall(fd)", "copy_from_user(dst, src, len)", "put_user(value, p)",
                     "access_ok(buf, n)", "ioctl(cmd)", "sockopt.optlen"):
            with self.subTest(line=line):
                self.assertIn("interface", impl.risks(line))
        self.assertNotIn("interface", impl.risks("let cap = cap_size(credit_count + user_count);"))

        self.load()
        self.stage("docs/evidence/unit/log", "ns_capable()")
        self.assertNotIn("--- interface ---", self.context("--skills"))
        self.stage("rust/a.rs", "fn allowed() -> bool { capable(flag) }")
        self.assertIn("interface", self.context("--review", ok=False))
        self.assertIn("--- interface ---", self.context("--skills"))
        self.assertNotIn("--- interface ---", self.context("--skills"))
        self.assertIn("--- interface ---", self.context("--skills", "interface"))

    def test_removed_risk_and_manual_addition(self):
        self.load()
        self.stage("rust/src/lib.rs", "#[test] fn doubles() {}")
        self.assertIn("failure-recovery", self.context("--review", ok=False))
        output = self.context("--skills", "rust-soundness")
        self.assertIn("--- rust-soundness ---", output)
        self.assertIn("--- failure-recovery ---", output)
        self.assertNotIn("--- concurrency ---", output)

    def test_failed_or_empty_run_invalidates_success(self):
        self.load()
        self.stage("rust/src/lib.rs", "#[test] fn sum() { assert_eq!(1+1, 2) }")
        self.context("--skills")
        log = self.exercise("pass.log")
        self.assertIn("--- adversarial-review ---", self.context("--review"))
        original = (self.root / log).read_text()
        self.stage(log, "fake")
        self.reject("original workspace log")
        self.stage(log, original)
        (self.root / "rust/src/lib.rs").write_text("unstaged")
        self.reject("Stage all tested")
        self.stage("rust/src/lib.rs", "#[test] fn sum() { assert_eq!(1+1, 3) }")
        self.context("--exercise", "docs/evidence/fail.log", ok=False)
        self.assertIn("FAILED", (self.root / "docs/evidence/fail.log").read_text())
        self.stage("rust/src/lib.rs", "#[test] fn sum() { assert_eq!(1+1, 2) }")
        self.reject("Run context.py --exercise")
        self.stage("rust/src/lib.rs", "")
        self.assertIn("No passing", self.context("--exercise", "docs/evidence/empty.log", ok=False))

    def test_build_only_scope(self):
        self.load()
        self.stage("Kconfig", "config WIDGET")
        self.reject("Review the staged diff")
        report = self.context("--review")
        self.assertIn("'build': 1", report)
        self.assertIn("--- scope ---", report)
        git(self.root, "commit", "-qm", "build only")

    def test_tool_change_requires_review(self):
        self.load()
        self.stage("tools/check.py", "def poll_irq(): pass")
        self.reject("--skills")
        self.assertIn("--- concurrency ---", self.context("--skills"))
        self.reject("Review the staged diff")
        self.review()
        self.load()
        self.reject("Review the staged diff")
        self.review()
        git(self.root, "commit", "-qm", "reviewed tool")

    def test_operator_isolation_and_profile_hint(self):
        self.load()
        self.stage("prompts/private.md", "unsafe async fn hidden_irq() {}")
        self.stage("rust/資料.rs", "debug_assert!(size_of::<T>() > 0)")
        self.reject("--skills")
        output = self.context("--skills")
        self.assertNotIn("--- concurrency ---", output)
        self.assertIn("release and debug", output)
        self.assertIn("target layout", output)
        self.exercise("run.log.gz")
        review = self.context("--review")
        self.assertNotIn("private.md", review)
        git(self.root, "commit", "-qm", "profile change")

    def test_gate_and_handoff(self):
        self.load()
        self.stage(self.tracker, self.row.replace("Process input", "Accept constant"))
        self.reject("preserve the original gate")
        self.stage(self.tracker, self.row)
        self.stage("PROGRESS.md", self.command.replace("1-1", "1-999"))
        self.reject("Invalid range")

    def test_deleted_range_requires_new_handoff(self):
        self.load()
        self.stage("rust/a.rs", "")
        self.reject("Invalid range")

    def test_switch_needs_blocker(self):
        self.load()
        other = "| other | work | - | Other check | - |\n"
        self.stage(self.tracker, self.row.replace("work | -", "work | other") + other)
        next_task = self.command.replace(" unit ", " other ")
        self.stage("PROGRESS.md", next_task)
        self.reject("Keep unit active")
        self.stage("PROGRESS.md", next_task + "\nBlocked unit on other missing producer")
        self.stage(self.tracker, self.row + other)
        self.reject("unresolved prerequisite")
        self.stage(self.tracker, self.row.replace("work | -", "work | other") + other)
        self.review()
        git(self.root, "commit", "-qm", "record dependency")

    def test_wrong_excerpt(self):
        bad = self.command.replace("rust/a.rs", "rust/test.rs")
        result = subprocess.run(bad.split(), cwd=self.root, capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Wrong active excerpts", result.stderr)

    def verify(self, script, log="raw.log"):
        return subprocess.run(["python3", "tools/tests/context.py", "--verify", "unit",
                               "docs/evidence/unit/" + log, "--", "tools/probe", script],
                              cwd=self.root, capture_output=True, text=True)

    def test_failed_command_retains_log(self):
        self.load()
        self.assertEqual(self.verify("ok", "previous.log").returncode, 0)
        result = self.verify("fail")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("exit 7", result.stdout)
        self.assertEqual((self.root / "docs/evidence/unit/raw.log").read_text(),
                         "observed mismatch\n\nExit 7\n")
        self.assertFalse((local_paths.paths(self.root)["receipt"].with_suffix(".unit")).exists())

    def test_no_inline_success(self):
        self.load()
        result = subprocess.run(["python3", "tools/tests/context.py", "--verify", "unit",
                                 "docs/evidence/test.log", "--", "python3", "-c", "print(1)"],
                                cwd=self.root, capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("committed executable", result.stderr)

    def test_differential_failures(self):
        self.load()
        for mode, error in (("internal", "on internal"), ("external", "on external"),
                            ("empty", "missing internal"), ("print", "Missing separate"),
                            ("order", "on internal"), ("duplicate", "duplicate input"),
                            ("skip", "different inputs"), ("constant", "Vary inputs")):
            with self.subTest(mode=mode):
                result = self.verify(mode, mode + ".log")
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(error, result.stderr)
                self.assertFalse((local_paths.paths(self.root)["receipt"].with_suffix(".unit")).exists())

    def test_dirty_reference(self):
        self.load()
        (self.root.parent / "ferrinux-ref/linux/source.c").write_text("drift")
        result = self.verify("ok")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Reference has tracked changes", result.stderr)

    def test_closure(self):
        self.load()
        proof = "docs/evidence/unit/README.md"
        self.stage(self.tracker, self.row.replace("work", "closed").replace("| - |\n", f"| {proof} |\n"))
        self.stage(proof, "CLOSED")
        self.reject("missing ## Acceptance")
        result = self.verify("ok")
        self.assertEqual(result.returncode, 0, result.stderr)
        receipt = "\n".join(result.stdout.splitlines()[-4:])
        self.stage(proof, f"""## Acceptance unit
{receipt}
Configuration fixture
Upstream source.c:1-1 source
Implementation rust/a.rs:1-1 implementation
Consumer rust/a.rs:2-2 caller
Failure limit
Counterexample limit plus one
Internal size matches
External result matches
Constants no new constants
Result matches
Gaps none
""")
        accepted = (self.root / proof).read_text()
        self.stage(proof, accepted.replace("rust/a.rs:1-1 implementation", "rust/test.rs:1-1 absent"))
        self.reject("absent from Implementation")
        self.stage(proof, accepted.replace("rust/a.rs:2-2 caller", "rust/a.rs:1-1 implementation"))
        self.reject("separate production caller")
        self.stage(proof, accepted)
        self.reject("original unmodified")
        original = (self.root / "docs/evidence/unit/raw.log").read_text()
        self.stage("docs/evidence/unit/raw.log", "edited")
        self.reject("original unmodified")
        self.stage("docs/evidence/unit/raw.log", original)
        self.review()
        git(self.root, "commit", "-qm", "verified")
