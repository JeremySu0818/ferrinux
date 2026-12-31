#!/usr/bin/env python3
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent

def observe(directory, log_name):
    directory = ROOT / directory
    log = directory / log_name
    meta = Path(str(log) + ".meta").read_text()
    lines = log.read_text(errors="replace").splitlines()
    failure = [line for line in lines if "print_unknown_bootoptions: Failed to allocate" in line]
    normal = [line for line in lines if "Unknown kernel command line parameters" in line]
    done = [line for line in lines if "FERRINUX-INIT: done, requesting orderly shutdown" in line]
    job = json.loads((directory / "job.json").read_text())
    assert len(failure) == 1, (directory, failure)
    assert not normal, (directory, normal)
    assert len(done) == 1, (directory, done)
    assert job["state"] == "passed" and job["exit"] == 0, job
    assert "qemu_exit=99" in meta, meta
    normalized = re.sub(r"^\[[^]]+\] ", "", failure[0])
    return {
        "directory": directory.name,
        "log": str(log.relative_to(ROOT)),
        "job": job["id"],
        "failure": normalized,
        "completion": done[0],
        "qemu_exit": 99,
        "normal_notice_absent": True,
    }

candidate = observe("candidate", "unknown-alloc-inject2-20261231T105641Z.log")
reference = observe("reference", "unknown-alloc-reference-20261231T105729Z.log")
assert candidate["failure"] == reference["failure"], (candidate, reference)
result = {
    "result": "DIFF-PASS",
    "scope": "unknown-string allocation failure diagnostic and orderly termination only",
    "candidate": candidate,
    "reference": reference,
    "full_boot_comparison": "not claimed; GDB injection and timestamps differ",
}
(ROOT / "comparison.json").write_text(json.dumps(result, indent=2) + "\n")
print(json.dumps(result, indent=2))
