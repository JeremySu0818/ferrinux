#!/usr/bin/env python3
"""Compare the complete busy-poll preference/budget probe transcript."""
import difflib
import gzip
import re
import sys
from pathlib import Path

START = b"SO-BUSY-POLL-OPTIONS:start"
DONE = b"SO-BUSY-POLL-OPTIONS:done"
LOG_RECORD = re.compile(rb"\[[^\]]+\] [^\r\n]*(?:\r\n|\n|\r)")
REQUIRED = (
    b"UID=0", b"SOCKET1=3", b"SOCKET2=4",
    b"INIT_PREFER_VALUE=0", b"INIT_PREFER_RC=0", b"INIT_PREFER_LEN=4",
    b"INIT_BUDGET_GET_RC=-92",
    b"ROOT_PREFER_TWO_SET=0", b"ROOT_PREFER_TWO_VALUE=1",
    b"ROOT_PREFER_NEG_SET=0", b"ROOT_PREFER_NEG_VALUE=1",
    b"ROOT_PREFER_CLEAR_SET=0", b"ROOT_PREFER_CLEAR_VALUE=0",
    b"ROOT_BUDGET_NEG_OTHER=-22", b"ROOT_BUDGET_BIG_OTHER=-22",
    b"ROOT_BUDGET_TEN=0", b"DROP_UID=0", b"UID_AFTER=1000",
    b"UNPRIV_PREFER_ONE_SET=-1", b"UNPRIV_PREFER_ONE_VALUE=0",
    b"UNPRIV_PREFER_NEG_SET=-1", b"UNPRIV_PREFER_NEG_VALUE=0",
    b"UNPRIV_PREFER_ZERO_SET=0", b"UNPRIV_PREFER_ZERO_VALUE=0",
    b"UNPRIV_BUDGET_ELEVEN=-1", b"UNPRIV_BUDGET_ELEVEN_AGAIN=-1",
    b"UNPRIV_BUDGET_NEG=-22", b"UNPRIV_BUDGET_BIG=-1",
    b"UNPRIV_BUDGET_BIG_AGAIN=-1", b"UNPRIV_BUDGET_TEN=0",
    b"UNPRIV_BUDGET_NINE=0", b"UNPRIV_BUDGET_TEN_AGAIN=-1",
    b"UNPRIV_BUDGET_NINE_AGAIN=0", b"UNPRIV_BUDGET_ZERO=0",
    b"UNPRIV_BUDGET_ONE=-1", b"UNPRIV_BUDGET_ZERO_AGAIN=0",
    b"FINAL_PREFER_VALUE=0", b"FINAL_PREFER_RC=0", b"FINAL_PREFER_LEN=4",
    b"FINAL_BUDGET_GET_RC=-92", b"INVALID_OTHER_ONE=-1",
    b"INVALID_OTHER_ZERO=0", b"SHORT_PREFER=-22",
    b"AFTER_SHORT_PREFER_VALUE=0", b"SHORT_BUDGET=-22",
    b"AFTER_SHORT_BUDGET_ONE=-1", b"AFTER_SHORT_BUDGET_ZERO=0",
    b"BAD_PREFER_PTR=-14", b"BAD_LEVEL_SET=-92",
    b"SHORT_PREFER_GET_RC=0", b"SHORT_PREFER_GET_LEN=2",
    b"ZERO_PREFER_GET_RC=0", b"ZERO_PREFER_GET_LEN=0",
    b"OVER_PREFER_GET_VALUE=0", b"OVER_PREFER_GET_RC=0",
    b"OVER_PREFER_GET_LEN=4", b"CLOSE1=0", b"CLOSE2=0", DONE,
)


def read_bytes(path):
    path = Path(path)
    if path.suffix == ".gz":
        with gzip.open(path, "rb") as stream:
            return stream.read()
    return path.read_bytes()


def transcript(data):
    start = data.index(START)
    end = data.index(DONE, start) + len(DONE)
    section = LOG_RECORD.sub(b"", data[start:end])
    return section.replace(b"\r\n", b"\n").replace(b"\r", b"\n")


def main(reference_path, rust_path):
    reference = transcript(read_bytes(reference_path))
    rust = transcript(read_bytes(rust_path))
    problems = []
    for name, text in (("reference", reference), ("rust", rust)):
        missing = [field.decode() for field in REQUIRED if field not in text]
        if missing:
            problems.append(f"{name} missing {missing}")
    if reference != rust:
        print("".join(difflib.unified_diff(
            reference.decode(errors="replace").splitlines(True),
            rust.decode(errors="replace").splitlines(True),
            fromfile="reference", tofile="rust",
        )))
        return 1
    if problems:
        print("\n".join(problems))
        return 2
    print(f"DIFF-PASS; complete transcript {len(reference)} bytes per side")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: compare.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
