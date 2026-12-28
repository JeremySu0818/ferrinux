# SPDX-License-Identifier: GPL-2.0-only
"""Locate private checkout receipts and shared repository state."""
import argparse
import hashlib
import os
from pathlib import Path

from job_notify import common


def key(path):
    return hashlib.sha256(os.fsencode(path.resolve())).hexdigest()[:24]


def paths(root):
    def base(variable, default):
        home = Path(os.getenv(variable, ""))
        return (home if home.is_absolute() else Path.home() / default) / "ferrinux" / repo

    repo = key(common(root))
    state = base("XDG_STATE_HOME", ".local/state")
    return dict(state=state, cache=base("XDG_CACHE_HOME", ".cache"),
                jobs=state / "jobs", receipt=state / "context" / key(root) / "ferrinux-context",
                handoff=state / "plans/handoff.md", resume=state / "backups/latest/resume.patch")


if __name__ == "__main__":
    locations = paths(Path(__file__).resolve().parents[2])
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name", choices=locations)
    print(locations[parser.parse_args().name])
