# SPDX-License-Identifier: GPL-2.0-only
"""Optional local notification transports. A receipt is not a review."""
import json
import os
from pathlib import Path
import re
import subprocess
import time


def setting(root, name):
    key = "FERRINUX_" + name.upper()
    if key in os.environ:
        return os.environ[key]
    result = subprocess.run(["git", "config", "--local", "--get", "ferrinux." + name.replace("_", "")],
                            cwd=root, text=True, capture_output=True)
    return result.stdout.strip()


def route(root):
    hook = setting(root, "job_notify")
    cli = setting(root, "session_cli")
    key = setting(root, "session_var")
    if not key and cli:
        key = Path(cli).stem.upper().replace("-", "_") + "_SESSION_ID"
    session = os.getenv("FERRINUX_JOB_SESSION") or os.getenv(key or "FERRINUX_JOB_SESSION")
    if hook:
        return dict(kind="hook", session=session)
    if cli and session and re.fullmatch(r"[a-zA-Z0-9_-]{1,160}", session):
        return dict(kind="api", session=session)
    return None


def common(directory):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    return Path(subprocess.check_output(
        ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
        cwd=directory, text=True, env=env, timeout=3, stderr=subprocess.DEVNULL
    ).strip()).resolve()


def send(root, job, finished):
    target = job["route"]
    session = target["session"]
    event = dict(id=job["id"], state=job["state"], session=session,
                 event="finished" if finished else "started")
    if target["kind"] == "hook":
        # Resolve the receiver from local configuration, never from a job record.
        command = setting(root, "job_notify")
        if not command:
            raise ValueError("receiver unavailable")
        event["wake_if_idle"] = finished and job["wake_if_idle"]
        subprocess.run([command], input=json.dumps(event), text=True, cwd=root, timeout=6,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
        return

    cli = setting(root, "session_cli")
    if not cli or not re.fullmatch(r"[a-zA-Z0-9_-]{1,160}", session):
        raise ValueError("session unavailable")
    endpoint = "/api/session/" + session

    def api(method, *args):
        return subprocess.check_output([cli, "api", method, *args], cwd=root, timeout=5,
                                       stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL)

    info = json.loads(api("GET", endpoint))["data"]
    directory = Path(info["location"]["directory"])
    if info["id"] != session or not directory.is_absolute() or common(directory) != common(root):
        raise ValueError("session belongs to another repository")
    timing = info.get("time", {})
    idle = timing.get("idle") or 0
    # An unknown, interrupted, failed or archived session must stay stopped.
    resume = bool(finished and job["wake_if_idle"] and info.get("outcome") == "succeeded"
                  and not timing.get("archived") and idle > (timing.get("busy") or 0)
                  and idle >= job["started"] * 1000)
    action = ("Inspect the exit, raw logs and tested inputs before acknowledgement." if finished
              else "Continue the recorded independent work without polling.")
    text = f"Job {job['id']} {job['state']}. {action} See python3 tools/tests/jobs.py show {job['id']}."
    payload = dict(text=text, delivery="steer" if finished else "queue", resume=resume)
    reply = api("POST", endpoint + "/synthetic", "-d", json.dumps(payload))
    if reply.strip():
        result = json.loads(reply)
        if not result or (isinstance(result, dict) and
                          (result.get("error") or result.get("success") is False)):
            raise ValueError("notification rejected")


def attempt(root, job, finished):
    try:
        send(root, job, finished)
    except (OSError, ValueError, TypeError, KeyError, subprocess.SubprocessError) as error:
        job["notice_error"] = type(error).__name__
        job["attempts"] = job.get("attempts", 0) + 1
        job["retry_at"] = time.time() + min(300, 2 ** min(job["attempts"], 9))
        return False
    job.pop("notice_error", None)
    job.pop("retry_at", None)
    if finished:
        job["notice"] = "delivered"
        job["delivered_at"] = time.time()
    return True
