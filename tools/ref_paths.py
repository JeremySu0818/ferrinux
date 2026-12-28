#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Reference artifacts shared by linked worktrees, with explicit overrides."""
import os
from pathlib import Path
import subprocess
import sys


def reference_root(repo):
    explicit = os.getenv("FERRINUX_REF_ROOT")
    if explicit:
        return Path(explicit).resolve()
    # Prefer the common checkout for linked worktrees. Exported source
    # archives have no Git administrative directory.
    repo = Path(repo).resolve()
    if (repo / ".git").is_file():
        env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        common = subprocess.check_output(
            ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
            cwd=repo, env=env, text=True).strip()
        repo = Path(common).parent
    return repo.parent / "ferrinux-ref"


BASE = reference_root(Path(__file__).resolve().parents[1])
LINUX = os.getenv("FERRINUX_REF_LINUX") or os.getenv("FERRINUX_REF") or str(BASE / "linux")
BUILDS = Path(os.getenv("FERRINUX_BUILDS") or BASE / "builds")
CONFIG = (os.getenv("FERRINUX_REF_CONFIG") or os.getenv("FERRINUX_CONFIG")
          or str(BUILDS / "defconfig-20261217T021654Z/.config"))

if __name__ == "__main__":
    print({"base": BASE, "linux": LINUX, "config": CONFIG, "builds": BUILDS}[sys.argv[1]])
