#!/usr/bin/env python3
"""Convert the ctor SLUB differential dump into verifier JSONL.

The input is the scenario identity from scenarios.txt.  The dump contains
operation echoes (O and b) followed by the Q/V/L/N/S/W state records.  The
b record carries a normalized byte window: pointer-valued words have already
been converted to pfn-relative offsets by the C observer, while the Rust
mirror stores those offsets directly.

usage: observations.py <scenarios.txt> <dump.txt> <out.jsonl>
"""
import json
import sys


def parse_scenarios(path):
    cases = []
    with open(path, encoding="utf-8") as source:
        for line in source:
            if line.startswith("S "):
                parts = line[2:].rstrip("\n").split(" ", 1)
                cases.append((parts[0], parts[1] if len(parts) > 1 else ""))
    return cases


def state_record(line):
    tok = line.split()
    kind = tok[0]
    if kind == "Q":
        return {"rec": "Q", "slabs": int(tok[1]), "o0_left": int(tok[2]),
                "o1_left": int(tok[3])}
    if kind == "V":
        return {"rec": "V", "unreclaimable": int(tok[1]),
                "reclaimable": int(tok[2])}
    if kind == "L":
        return {"rec": "L", "pfn": int(tok[1]), "order": int(tok[2]),
                "objects": int(tok[3]), "inuse": int(tok[4]),
                "on_partial": int(tok[5]), "cache": tok[6],
                "freelist_head": int(tok[7])}
    if kind == "N":
        return {"rec": "N", "cache": tok[1], "nr_partial": int(tok[2]),
                "nr_slabs": int(tok[3]), "total_objects": int(tok[4]),
                "partial_pfns": [int(p) for p in tok[5:]]}
    if kind == "S":
        toks = tok[2:]
        pairs = [int(t) for t in toks[:-3]]
        return {"rec": "S", "cache": tok[1], "sheaf_sizes": pairs,
                "nr_full": int(toks[-3]), "nr_empty": int(toks[-2]),
                "sheaf_partial": int(toks[-1])}
    if kind == "W":
        return {"rec": "W", "cb": tok[1], "cache": tok[2], "val": int(tok[3])}
    raise ValueError(f"unknown state record: {line!r}")


def op_record(line):
    tok = line.split()
    if tok[0] == "O":
        op, name, obj = tok[1], tok[2], int(tok[3])
        external = {"op": op, "cache": name, "obj": obj}
        internal = ({"rec": "alloc-fail", "cache": name} if op == "E"
                    else {"rec": "op-" + op, "cache": name, "obj": obj})
        return internal, external
    if tok[0] == "Z":
        name, obj, size = tok[1], int(tok[2]), int(tok[3])
        return ({"rec": "op-Z", "cache": name, "obj": obj},
                {"op": "Z", "cache": name, "obj": obj, "ksize": size})
    if tok[0] in ("P", "U"):
        name, lock = tok[1], tok[2]
        return ({"rec": "op-" + tok[0], "cache": name, "lock": lock},
                {"op": tok[0], "cache": name, "lock": lock})
    if tok[0] == "T":
        cpu = int(tok[1])
        return {"rec": "op-T", "cpu": cpu}, {"op": "T", "cpu": cpu}
    if tok[0] == "D":
        cpu = int(tok[1])
        return {"rec": "op-D", "cpu": cpu}, {"op": "D", "cpu": cpu}
    if tok[0] == "h":
        cpu, online, state, ret = map(int, tok[1:5])
        event = {"rec": "op-h", "cpu": cpu, "online": online,
                 "state": state, "ret": ret}
        return event, {"op": "h", "cpu": cpu, "online": online,
                       "state": state, "ret": ret}
    if tok[0] == "R":
        name, cpu = tok[1], int(tok[2])
        return ({"rec": "op-R", "cache": name, "cpu": cpu},
                {"op": "R", "cache": name, "cpu": cpu})
    if tok[0] == "b":
        if len(tok) != 7:
            raise ValueError(f"bad b record: {line!r}")
        name = tok[1]
        pfn, index, offset, length = map(int, tok[2:6])
        bytes_hex = tok[6]
        if len(bytes_hex) != length * 2 or any(c not in "0123456789abcdef" for c in bytes_hex):
            raise ValueError(f"bad b byte window: {line!r}")
        event = {"rec": "op-b", "cache": name, "pfn": pfn, "index": index,
                 "offset": offset, "length": length, "bytes": bytes_hex}
        external = {"op": "b", "cache": name, "pfn": pfn, "index": index,
                    "offset": offset, "length": length, "bytes": bytes_hex}
        return event, external
    raise ValueError(f"unknown op record: {line!r}")


def main():
    scen_path, dump_path, out_path = sys.argv[1:4]
    cases = parse_scenarios(scen_path)
    with open(dump_path, encoding="utf-8") as source:
        lines = [ln.rstrip("\n") for ln in source if ln.strip()]

    # Operation echoes precede the state block for each scenario.  A new
    # operation after state starts the next scenario.
    blocks = [{"ops": [], "state": []} for _ in cases]
    k, seen_state = 0, False
    for ln in lines:
        if ln[0] in "OZPUTDRhb":
            if seen_state:
                k += 1
                seen_state = False
            if k >= len(blocks):
                raise ValueError(f"dump has more scenarios than the corpus ({len(cases)}): {ln!r}")
            blocks[k]["ops"].append(ln)
        elif ln[0] in "QVLNSW":
            blocks[k]["state"].append(ln)
            seen_state = True
        else:
            raise ValueError(f"unknown record: {ln!r}")
    if k + 1 != len(cases):
        raise ValueError(f"dump has {k + 1} scenarios, corpus has {len(cases)}")

    with open(out_path, "w", encoding="utf-8") as out:
        for (name, family), blk in zip(cases, blocks):
            events, external_ops = [], []
            for ln in blk["ops"]:
                internal, external = op_record(ln)
                events.append(internal)
                external_ops.append(external)
            for ln in blk["state"]:
                events.append(state_record(ln))
            if not events or not external_ops:
                raise ValueError(f"scenario {name}: empty internal/external")
            out.write(json.dumps({
                "input": {"scenario": name, "family": family},
                "internal": {"path": events},
                "external": {"ops": external_ops},
            }, allow_nan=False) + "\n")
    print(f"observations: {len(cases)} scenarios -> {out_path}")


if __name__ == "__main__":
    main()
