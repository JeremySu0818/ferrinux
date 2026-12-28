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

import job_notify
import local_paths

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import ref_paths

ID = re.compile(r"[0-9a-f]{12}")


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def store():
    return local_paths.paths(ROOT)["jobs"]


def stores(root):
    # Keep old worktree receipts visible to launchers from older revisions.
    yield root
    common = job_notify.common(ROOT)
    for old in [common / "ferrinux-jobs", *sorted(common.glob("worktrees/*/ferrinux-jobs"))]:
        if old.is_dir() and not old.is_symlink():
            yield old


def locate(root, job_id):
    for directory in stores(root):
        folder = directory / job_id
        if folder.is_dir() and not folder.is_symlink():
            return folder
    raise FileNotFoundError("Unknown job " + job_id)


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


def snapshot(folder):
    return local_paths.paths(ROOT)["cache"] / "snapshots" / folder.name


def discard_snapshot(folder):
    cached = snapshot(folder)
    if cached.is_dir() and not cached.is_symlink():
        shutil.rmtree(cached)
    # Older workers kept the source beside the record.
    if (folder / "source").exists():
        shutil.rmtree(folder / "source")
    (folder / "index").unlink(missing_ok=True)


def collect(root, ack=None):
    """Caller holds the store lock. A live owner or child holds the job lock."""
    records = []
    for directory in stores(root):
        if directory == root:
            records.extend(collect_directory(root, ack))
        else:
            with locked(directory):
                records.extend(collect_directory(directory, ack))
    if ack and not any(job["id"] == ack and job["state"] != "running" for job in records):
        raise ValueError("Only a finished, unacknowledged job can be cleared")
    return [job for job in records if job["id"] != ack]


def collect_directory(root, ack):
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
                done.append(job)
                if folder.name == ack:
                    shutil.rmtree(folder)
        except BlockingIOError:
            if record.exists():
                live.append(json.loads(record.read_text()))
    if ack and any(job["id"] == ack for job in live):
        raise ValueError("Only a finished, unacknowledged job can be cleared")
    return live + sorted(done, key=lambda job: job["ended"], reverse=True)


def summary(job):
    running = job["state"] == "running"
    action = job["work"] if running else job["resume"]
    elapsed = int(job.get("ended", time.time()) - job["started"])
    status = job["state"]
    if "exit" in job:
        status += f'({job["exit"]})'
    return (f'{job["id"]} {status} {elapsed}s {job["head"][:10]} '
            f'{job["snapshot"][:12]} | {job["why"]} | '
            f'{"continue" if running else "review"} {action} | notice={job.get("notice", "local")} | log {job["log"]}')


def report(ack=None):
    root = store()
    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    with locked(root):
        jobs = collect(root, ack)
    if jobs:
        print("Repository jobs (until review, see tools/tests/jobs.py show ID)")
        for job in jobs:
            print(summary(job))
        if any(due(job) for job in jobs):
            subprocess.Popen([sys.executable, __file__, "dispatch"], cwd=ROOT,
                             start_new_session=True, stdin=subprocess.DEVNULL,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def rust_inputs():
    # Freeze the index entries themselves, so later staging cannot race checkout.
    return git("ls-files", "--stage", "-z", "--", "rust", "tools/tests/run_miri.py")


def checkout(folder, entries):
    folder = snapshot(folder)
    folder.mkdir(mode=0o700, parents=True)
    env = dict(os.environ, GIT_INDEX_FILE=str(folder / "index"))
    subprocess.run(["git", "update-index", "-z", "--index-info"], cwd=ROOT,
                   input=entries, env=env, check=True)
    source = folder / "source"
    subprocess.run(["git", "checkout-index", "--all", f"--prefix={source}/"],
                   cwd=ROOT, env=env, check=True)
    return source


def due(job):
    return (job.get("notice") == "pending" and job["state"] != "running"
            and job.get("retry_at", 0) <= time.time())


def dispatch(only=None):
    """Serialize delivery per record, without holding the scheduler lock over I/O."""
    root = store()
    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    with locked(root):
        records = collect(root)
    for item in records:
        if not due(item) or (only and item["id"] != only):
            continue
        try:
            folder = locate(root, item["id"])
            with locked(folder, True):
                job = json.loads((folder / "job.json").read_text())
                if due(job):
                    job_notify.attempt(ROOT, job, True)
                    save(folder, job)
        except (BlockingIOError, FileNotFoundError):
            continue


def retry(job):
    # Keep retrying while the receiver is offline. On worker loss, startup
    # rescans pending notifications. A concurrent ACK ends this loop.
    record = store() / job["id"] / "job.json"
    while True:
        dispatch(job["id"])
        try:
            current = json.loads(record.read_text())
        except FileNotFoundError:
            return
        if current.get("notice") != "pending":
            return
        time.sleep(max(1, min(300, current.get("retry_at", 0) - time.time())))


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
    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    folder = root / uuid.uuid4().hex[:12]
    entries = rust_inputs() if args.rust_snapshot else None
    if entries == b"":
        raise ValueError("No staged Rust inputs")
    job = dict(id=folder.name, state="running", started=time.time(),
               head=git("rev-parse", "HEAD").decode().strip(),
               snapshot=hashlib.sha256(entries).hexdigest() if entries else "live",
               why=args.why, work=args.work, resume=args.resume, command=shlex.join(command),
               log=str(args.log.absolute()), miriflags=os.getenv("MIRIFLAGS"))
    detached = args.action == "_worker"
    route = job_notify.route(ROOT) if detached else None
    job.update(origin=str(ROOT), route=route, wake_if_idle=args.wake_if_idle,
               notice="pending" if route else "local")
    if len(json.dumps(job)) > 8192:
        raise ValueError("Job metadata exceeds 8 KiB")
    with ExitStack() as owner:
        with locked(root):
            records = collect(root)
            if entries and any(Path(arg).name == "run_miri.py" for arg in command):
                # Only block duplicate simultaneous requests. A finished result
                # always needs a human/agent check of the full toolchain identity.
                args_key = list(command)
                if "--log-dir" in args_key:
                    i = args_key.index("--log-dir")
                    del args_key[i:i+2]
                key = [job["snapshot"], args_key, job["miriflags"], os.getenv("RUSTFLAGS"),
                       os.getenv("CARGO"), os.getenv("RUSTUP_TOOLCHAIN")]
                job["request"] = hashlib.sha256(json.dumps(key).encode()).hexdigest()
                for other in records:
                    if other["state"] == "running" and other.get("request") == job["request"]:
                        if detached:
                            print(json.dumps(dict(job, state="duplicate",
                                                  error="Matching Miri request running: " + other["id"])), flush=True)
                        raise ValueError("Matching Miri request running: " + other["id"])
            folder.mkdir()
            fd = owner.enter_context(locked(folder))
            save(folder, job)
        if not detached:
            print(summary(job), flush=True)
        try:
            with args.log.open("xb") as out:
                cwd = checkout(folder, entries) if entries is not None else ROOT
                env = os.environ.copy()
                env["FERRINUX_JOB_STATE"] = str(root.parent)
                env["FERRINUX_REF_ROOT"] = str(ref_paths.BASE)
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
                if route:
                    try:
                        subprocess.Popen([sys.executable, __file__, "_watch", job["id"]], cwd=ROOT,
                                         start_new_session=True, stdin=subprocess.DEVNULL,
                                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                    except OSError:
                        job["watch_failed"] = True
                try:
                    print(json.dumps(job), flush=True)
                except BrokenPipeError:
                    pass  # A lost launcher must not lose the child's receipt.
                if process.poll() is None and route:
                    job_notify.attempt(ROOT, job, False)
                    save(folder, job)
            rc = process.wait()
            job.update(state="passed" if rc == 0 else "failed", exit=rc)
        job.pop("retry_at", None)
        job.update(ended=time.time())
        save(folder, job)
        discard_snapshot(folder)
    if route and (job["state"] == "launch-error" or job.get("watch_failed")):
        retry(job)
    if not detached:
        print(summary(job), flush=True)
    return rc if rc >= 0 else 128 - rc


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    launch = argparse.ArgumentParser(add_help=False)
    for name in ("why", "work", "resume"):
        launch.add_argument("--" + name, required=True)
    launch.add_argument("--wake-if-idle", action="store_true",
                        help="permit the receiver to resume a normally idle session after completion")
    launch.add_argument("--log", type=Path, required=True)
    launch.add_argument("--rust-snapshot", action="store_true",
                        help="run from isolated staged rust/ and tools/tests/run_miri.py")
    launch.add_argument("command", nargs=argparse.REMAINDER)
    sub.add_parser("run", parents=[launch], help="wait and return the actual test exit code")
    sub.add_parser("start", parents=[launch], help="detach and return after launch only")
    sub.add_parser("_worker", parents=[launch])
    sub.add_parser("list")
    sub.add_parser("dispatch", help="retry due notifications once")
    for name in ("show", "ack", "_watch"):
        sub.add_parser(name).add_argument("id")
    args = parser.parse_args()
    if args.action in ("run", "start", "_worker"):
        command = args.command[1:] if args.command[:1] == ["--"] else args.command
        if not command or any(not value.strip() or len(value) > 240 or not value.isprintable()
                              for value in (args.why, args.work, args.resume)):
            parser.error("Supply a command and three short, single-line handoff fields")
        return start() if args.action == "start" else run(args, command)
    if args.action == "dispatch":
        dispatch()
    elif args.action == "list":
        report()
    elif not ID.fullmatch(args.id):
        parser.error("Invalid job ID")
    elif args.action == "_watch":
        # The command inherits this lock from its worker. If the worker
        # disappears, recover only once the command itself has also exited.
        folder = store() / args.id
        with locked(folder):
            record = json.loads((folder / "job.json").read_text())
        if record.get("notice") == "pending":
            retry(record)
    elif args.action == "ack":
        report(args.id)
    else:
        root = store()
        root.mkdir(mode=0o700, parents=True, exist_ok=True)
        with locked(root):
            collect(root)
            folder = locate(root, args.id)
            job = json.loads((folder / "job.json").read_text())
            if "origin" not in job:
                gitdir = folder.parent.parent
                if folder.parent == root or gitdir == job_notify.common(ROOT):
                    job["origin"] = str(job_notify.common(ROOT).parent)
                elif (gitdir / "gitdir").exists():
                    job["origin"] = str(Path((gitdir / "gitdir").read_text().strip()).parent)
        if job["snapshot"] != "live":
            origin = job.get("origin")
            job["matches_index"] = None
            if (origin and (Path(origin) / ".git").exists()
                    and job_notify.common(origin) == job_notify.common(ROOT)):
                entries = subprocess.check_output(
                    ["git", "ls-files", "--stage", "-z", "--", "rust", "tools/tests/run_miri.py"],
                    cwd=origin, env={k: v for k, v in os.environ.items() if not k.startswith("GIT_")})
                job["matches_index"] = job["snapshot"] == hashlib.sha256(entries).hexdigest()
        print(json.dumps(job, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError, subprocess.CalledProcessError) as exc:
        sys.exit(str(exc))
