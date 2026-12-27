#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Run verification synchronously or hand it to a detached worker."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import sys
import time
import uuid
from contextlib import contextmanager, ExitStack

ROOT = Path(__file__).resolve().parents[2]
KEEP = 12
TTL = 48 * 3600
ID = re.compile(r"[0-9a-f]{12}")


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def store():
    return ROOT / os.fsdecode(git("rev-parse", "--git-path", "ferrinux-jobs").strip())


@contextmanager
def locked(directory, nonblocking=False):
    fd = os.open(directory, os.O_DIRECTORY)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | (fcntl.LOCK_NB if nonblocking else 0))
        yield fd
    finally:
        os.close(fd)


def save(folder, job):
    tmp = folder / "new"
    tmp.write_text(json.dumps(job) + "\n")
    tmp.replace(folder / "job.json")


def discard_snapshot(folder):
    if (folder / "source").exists():
        shutil.rmtree(folder / "source")
    (folder / "index").unlink(missing_ok=True)


def collect(root, ack=None):
    """Caller holds the store lock. A live owner or child holds the job lock."""
    now = time.time()
    live, done = [], []
    for folder in root.iterdir():
        if not ID.fullmatch(folder.name) or not folder.is_dir() or folder.is_symlink():
            continue
        record = folder / "job.json"
        try:
            with locked(folder, True):
                if not record.exists():  # interrupted before publication
                    shutil.rmtree(folder)
                    continue
                job = json.loads(record.read_text())
                if job["state"] == "running":
                    job.update(state="interrupted", ended=now)
                    save(folder, job)
                discard_snapshot(folder)
                done.append((job, folder))
        except BlockingIOError:
            if record.exists():
                live.append(json.loads(record.read_text()))
    if ack and not any(folder.name == ack for _, folder in done):
        raise ValueError("Only a finished, unacknowledged job can be cleared")
    saved = []
    for job, folder in sorted(done, key=lambda pair: pair[0]["ended"], reverse=True):
        if folder.name == ack or now - job["ended"] >= TTL or len(saved) >= KEEP:
            shutil.rmtree(folder)
        else:
            saved.append(job)
    return live + saved


def summary(job):
    running = job["state"] == "running"
    action = job["work"] if running else job["resume"]
    elapsed = int(job.get("ended", time.time()) - job["started"])
    status = job["state"]
    if "exit" in job:
        status += f'({job["exit"]})'
    return (f'{job["id"]} {status} {elapsed}s {job["head"][:10]} '
            f'{job["snapshot"][:12]} | {job["why"]} | '
            f'{"continue" if running else "review"} {action} | log {job["log"]}')


def report(ack=None):
    root = store()
    if not root.exists() and not ack:
        return
    with locked(root):
        jobs = collect(root, ack)
    if jobs:
        print("Local background jobs (temporary, see tools/tests/jobs.py show ID)")
        for job in jobs:
            print(summary(job))


def rust_inputs():
    # Freeze the index entries themselves, so later staging cannot race checkout.
    return git("ls-files", "--stage", "-z", "--", "rust", "tools/tests/run_miri.py")


def checkout(folder, entries):
    env = dict(os.environ, GIT_INDEX_FILE=str(folder / "index"))
    subprocess.run(["git", "update-index", "-z", "--index-info"], cwd=ROOT,
                   input=entries, env=env, check=True)
    source = folder / "source"
    subprocess.run(["git", "checkout-index", "--all", f"--prefix={source}/"],
                   cwd=ROOT, env=env, check=True)
    return source


def notify(job, *, finished):
    """Leave one continuation and one receipt in the originating local inbox."""
    session = os.getenv("OPENCODE_SESSION_ID", "")
    if not re.fullmatch(r"ses_[A-Za-z0-9_-]+", session):
        return
    route = "/api/session/" + session
    try:
        response = subprocess.check_output(["opencode", "api", "GET", route], cwd=ROOT,
                                           timeout=3, stderr=subprocess.DEVNULL)
        info = json.loads(response)["data"]
        if info["id"] != session or Path(info["location"]["directory"]).resolve() != ROOT:
            return
        job_id = job["id"]
        if finished:
            action = f"Job {job_id} {job['state']}. Inspect the exit, raw logs and tested inputs."
        else:
            action = (f"Job {job_id} runs independently. If still running, do the recorded "
                      "work now. Continue with the next independent caller or counterexample. "
                      "Do not end the turn to wait or repeat status checks.")
        # Never forward commands, user notes or log contents. Never wake a stopped session.
        payload = dict(text=f"{action} See python3 tools/tests/jobs.py show {job_id}.",
                       delivery="steer" if finished else "queue", resume=False)
        subprocess.run(["opencode", "api", "POST", route + "/synthetic", "-d", json.dumps(payload)],
                       cwd=ROOT, timeout=3, check=True, stdout=subprocess.DEVNULL,
                       stderr=subprocess.DEVNULL)
    except (OSError, subprocess.SubprocessError, ValueError, KeyError, TypeError):
        # Local records remain authoritative even if the host goes away.
        return


def start():
    # stdout is a one-line launch handshake. No host shell streams or stdin
    # remain connected to the test. The worker owns the job lock and result.
    worker = subprocess.Popen([sys.executable, __file__, "_worker", *sys.argv[2:]],
                              start_new_session=True, stdin=subprocess.DEVNULL,
                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    with worker.stdout as pipe:
        line = pipe.readline()
    if not line:
        raise ValueError("Worker exited before launch. Check jobs.py list and the log.")
    job = json.loads(line)
    print(summary(job))
    if job["state"] != "running":
        raise ValueError(job.get("error", "Launch failed"))
    print("LAUNCHED ONLY. Do the recorded work now. Do not wait or poll.")
    return 0


def run(args, command):
    root = store()
    root.mkdir(mode=0o700, exist_ok=True)
    folder = root / uuid.uuid4().hex[:12]
    entries = rust_inputs() if args.rust_snapshot else None
    if entries == b"":
        raise ValueError("No staged Rust inputs")
    job = dict(id=folder.name, state="running", started=time.time(),
               head=git("rev-parse", "HEAD").decode().strip(),
               snapshot=hashlib.sha256(entries).hexdigest() if entries else "live",
               why=args.why, work=args.work, resume=args.resume, command=shlex.join(command),
               log=str(args.log.absolute()), miriflags=os.getenv("MIRIFLAGS"))
    if len(json.dumps(job)) > 8192:
        raise ValueError("Job metadata exceeds 8 KiB")
    with ExitStack() as owner:
        with locked(root):
            collect(root)
            folder.mkdir()
            fd = owner.enter_context(locked(folder))
            save(folder, job)
        detached = args.action == "_worker"
        if not detached:
            print(summary(job), flush=True)
        try:
            with args.log.open("xb") as out:
                cwd = checkout(folder, entries) if entries is not None else ROOT
                env = os.environ.copy()
                if entries is not None:
                    env["CARGO_TARGET_DIR"] = str(cwd / "rust/target")
                # The child keeps the job lock if its wrapper is interrupted.
                process = subprocess.Popen(command, cwd=cwd, env=env, stdout=out,
                                           stderr=subprocess.STDOUT, pass_fds=(fd,))
        except (OSError, subprocess.CalledProcessError) as error:
            job.update(state="launch-error", error=str(error)[:500])
            rc = 1
            if detached:
                print(json.dumps(job), flush=True)
        else:
            if detached:
                job["pid"] = process.pid
                save(folder, job)
                try:
                    print(json.dumps(job), flush=True)
                except BrokenPipeError:
                    pass  # A lost launcher must not lose the child's receipt.
                if process.poll() is None:
                    notify(job, finished=False)
            rc = process.wait()
            job.update(state="passed" if rc == 0 else "failed", exit=rc)
        job.update(ended=time.time())
        save(folder, job)
        discard_snapshot(folder)
    if detached:
        notify(job, finished=True)
    else:
        print(summary(job), flush=True)
    with locked(root):
        collect(root)
    return rc if rc >= 0 else 128 - rc


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    launch = argparse.ArgumentParser(add_help=False)
    for name in ("why", "work", "resume"):
        launch.add_argument("--" + name, required=True)
    launch.add_argument("--log", type=Path, required=True)
    launch.add_argument("--rust-snapshot", action="store_true",
                        help="run from isolated staged rust/ and tools/tests/run_miri.py")
    launch.add_argument("command", nargs=argparse.REMAINDER)
    sub.add_parser("run", parents=[launch], help="wait and return the actual test exit code")
    sub.add_parser("start", parents=[launch], help="detach and return after launch only")
    sub.add_parser("_worker", parents=[launch])
    sub.add_parser("list")
    for name in ("show", "ack"):
        sub.add_parser(name).add_argument("id")
    args = parser.parse_args()
    if args.action in ("run", "start", "_worker"):
        command = args.command[1:] if args.command[:1] == ["--"] else args.command
        if not command or any(not value.strip() or len(value) > 240 or not value.isprintable()
                              for value in (args.why, args.work, args.resume)):
            parser.error("Supply a command and three short, single-line handoff fields")
        return start() if args.action == "start" else run(args, command)
    if args.action == "list":
        report()
    elif not ID.fullmatch(args.id):
        parser.error("Invalid job ID")
    elif args.action == "ack":
        report(args.id)
    else:
        root = store()
        with locked(root):
            collect(root)
            job = json.loads((root / args.id / "job.json").read_text())
        if job["snapshot"] != "live":
            job["matches_index"] = job["snapshot"] == hashlib.sha256(rust_inputs()).hexdigest()
        print(json.dumps(job, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError, subprocess.CalledProcessError) as exc:
        sys.exit(str(exc))
