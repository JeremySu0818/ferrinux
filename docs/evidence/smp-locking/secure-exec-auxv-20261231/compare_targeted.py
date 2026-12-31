import json
import os
import re
import sys
from pathlib import Path

MISSING = {0x19, 0x21}
POINTER_KEYS = {0x19, 0x1F, 0x0F, 0x18, 0x21}
OPEN_CREDENTIAL_KEY = int(os.environ.get('OPEN_CREDENTIAL_KEY', '12'), 0)
EXPECTED_SECURE = int(os.environ.get('EXPECT_SECURE', '1'), 0)
EXPECTED_OPEN_REFERENCE = int(os.environ.get('EXPECTED_OPEN_REFERENCE', '1000'), 0)
EXPECTED_OPEN_CANDIDATE = int(os.environ.get('EXPECTED_OPEN_CANDIDATE', '0'), 0)
KEY_NAMES = {0x0B: 'AT_UID', 0x0C: 'AT_EUID', 0x0D: 'AT_GID', 0x0E: 'AT_EGID'}


def parse(path):
    text = Path(path).read_text(errors='replace')
    probe = re.search(r'PROBE argc=([0-9a-f]+) rsp=([0-9a-f]+)', text)
    assert probe, path
    pairs = [(int(k, 16), int(v, 16)) for k, v in re.findall(
        r'^AUX ([0-9a-f]+) ([0-9a-f]+)$', text, re.M
    )]
    raw_match = re.search(r'^RAW ([0-9a-f]+(,[0-9a-f]+)*)$', text, re.M)
    raw = [int(word, 16) for word in raw_match.group(1).split(',')] if raw_match else []
    strings = dict(re.findall(r'^(EXECFN|PLATFORM|RANDOM)=(.*)$', text, re.M))
    return {'rsp': int(probe.group(2), 16), 'pairs': pairs, 'raw': raw, 'strings': strings}


def main(reference_path, candidate_path, output_path):
    reference = parse(reference_path)
    candidate = parse(candidate_path)
    ref_filtered = [pair for pair in reference['pairs'] if pair[0] not in MISSING]
    cand_pairs = candidate['pairs']
    assert [k for k, _ in cand_pairs] == [k for k, _ in ref_filtered]
    ref_values = dict(ref_filtered)
    cand_values = dict(cand_pairs)
    assert ref_values[0x17] == cand_values[0x17] == EXPECTED_SECURE
    differences = {}
    for key in ref_values:
        if key in POINTER_KEYS or key == OPEN_CREDENTIAL_KEY:
            continue
        if ref_values[key] != cand_values[key]:
            differences[key] = [ref_values[key], cand_values[key]]
    assert not differences, differences
    assert ref_values[OPEN_CREDENTIAL_KEY] == EXPECTED_OPEN_REFERENCE
    assert cand_values[OPEN_CREDENTIAL_KEY] == EXPECTED_OPEN_CANDIDATE
    assert candidate['strings'].get('EXECFN') == reference['strings'].get('EXECFN') == '/init'
    assert candidate['strings'].get('PLATFORM') == reference['strings'].get('PLATFORM') == 'x86_64'
    assert 'RANDOM' not in candidate['strings']
    for side in (reference, candidate):
        argv_ptr = side['raw'][1]
        platform_ptr = dict(side['pairs'])[0x0F]
        aligned = argv_ptr & ~0xF
        assert platform_ptr + len('x86_64') + 1 == aligned
        assert side['rsp'] & 0xF == 0
    result = {
        'verdict': 'targeted DIFF-PASS for AT_SECURE; exec credential transition remains open',
        'reference_entries_filtered': len(ref_filtered),
        'candidate_entries': len(cand_pairs),
        'at_secure': cand_values[0x17],
        'open_credential': {
            'key': KEY_NAMES.get(OPEN_CREDENTIAL_KEY, hex(OPEN_CREDENTIAL_KEY)),
            'reference': ref_values[OPEN_CREDENTIAL_KEY],
            'candidate': cand_values[OPEN_CREDENTIAL_KEY],
        },
        'open_scalar_differences': [OPEN_CREDENTIAL_KEY],
        'missing_producers_left_open': sorted(MISSING),
        'scalar_values_except_open_credential_match': True,
        'alignment_and_pointer_order_checked': True,
        'full_auxv_and_stack_randomization_parity': False,
    }
    Path(output_path).write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2], sys.argv[3])
