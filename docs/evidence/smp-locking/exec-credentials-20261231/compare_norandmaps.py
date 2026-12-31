import json
import os
import re
import sys
from pathlib import Path

# AT_RANDOM and AT_SYSINFO_EHDR still have no real producers. AT_SECURE is
# now a required producer-backed entry and must be compared, not filtered.
MISSING = {0x19, 0x21}
POINTER_KEYS = {0x19, 0x1F, 0x0F, 0x18, 0x21}


def parse(path):
    text = Path(path).read_text(errors="replace")
    probe = re.search(r"PROBE argc=([0-9a-f]+) rsp=([0-9a-f]+)", text)
    assert probe, path
    pairs = [(int(k, 16), int(v, 16)) for k, v in re.findall(
        r"^AUX ([0-9a-f]+) ([0-9a-f]+)$", text, re.M
    )]
    raw_match = re.search(r"^RAW ([0-9a-f]+(,[0-9a-f]+)*)$", text, re.M)
    raw = [int(word, 16) for word in raw_match.group(1).split(",")] if raw_match else []
    strings = dict(re.findall(r"^(EXECFN|PLATFORM|RANDOM)=(.*)$", text, re.M))
    return {
        "argc": int(probe.group(1), 16),
        "rsp": int(probe.group(2), 16),
        "pairs": pairs,
        "raw": raw,
        "strings": strings,
    }


def main(reference_path, candidate_path, output_path):
    reference = parse(reference_path)
    candidate = parse(candidate_path)
    ref_filtered = [pair for pair in reference["pairs"] if pair[0] not in MISSING]
    cand_pairs = candidate["pairs"]
    ref_keys = [key for key, _ in ref_filtered]
    cand_keys = [key for key, _ in cand_pairs]
    assert cand_keys == ref_keys, (cand_keys, ref_keys)
    assert 0x17 in cand_keys, "AT_SECURE missing from candidate"
    ref_values = dict(ref_filtered)
    cand_values = dict(cand_pairs)
    scalar_differences = {}
    for key in ref_keys:
        if key in POINTER_KEYS:
            continue
        if ref_values[key] != cand_values[key]:
            scalar_differences[key] = [ref_values[key], cand_values[key]]
    assert not scalar_differences, scalar_differences
    expected_secure = int(os.environ.get('EXPECT_SECURE', '0'))
    assert cand_values[0x17] == ref_values[0x17] == expected_secure
    assert candidate["strings"].get("EXECFN") == reference["strings"].get("EXECFN") == "/init"
    assert candidate["strings"].get("PLATFORM") == reference["strings"].get("PLATFORM") == "x86_64"
    assert "RANDOM" not in candidate["strings"]
    assert reference["raw"] and candidate["raw"]
    for side in (reference, candidate):
        argv_ptr = side["raw"][1]
        platform_ptr = dict(side["pairs"])[0x0F]
        aligned = argv_ptr & ~0xF
        assert platform_ptr + len("x86_64") + 1 == aligned, (side, hex(platform_ptr), hex(aligned))
        assert side["rsp"] & 0xF == 0
    result = {
        "verdict": "DIFF-PASS for producer-backed auxv including AT_SECURE",
        "reference_entries_filtered": len(ref_filtered),
        "candidate_entries": len(cand_pairs),
        "at_secure": cand_values[0x17],
        "missing_producers_left_open": sorted(MISSING),
        "scalar_values_match": True,
        "execfn": candidate["strings"]["EXECFN"],
        "platform": candidate["strings"]["PLATFORM"],
        "alignment_and_pointer_order_checked": True,
        "full_auxv_and_stack_randomization_parity": False,
    }
    Path(output_path).write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3])
