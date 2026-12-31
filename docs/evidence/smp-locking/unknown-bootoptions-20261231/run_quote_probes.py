#!/usr/bin/env python3
import importlib.util
import json
from pathlib import Path

spec = importlib.util.spec_from_file_location('probes', '/tmp/opencode/run_unknown_probes.py')
probes = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probes)
probes.OUT = Path('/tmp/opencode/unknown-quote-probes')
BASE = 'console=ttyS0 panic=-1'
CASES = [
    ('quoted-value-space', BASE + ' zz_unknown="value with space"'),
    ('quoted-whole-token', BASE + ' "zz_unknown=value with space"'),
    ('quoted-bare-space', BASE + ' "zz_unknown value"'),
    ('empty-value', BASE + ' zz_unknown='),
    ('equals-in-value', BASE + ' zz_unknown="a=b"'),
    ('leading-equals', BASE + ' =value'),
    ('adjacent-quote', BASE + ' zz_unknown="bar"baz'),
]
results = []
for name, append in CASES:
    case = probes.OUT / name
    case.mkdir(parents=True, exist_ok=True)
    (case / 'input.append').write_text(append + '\n')
    ref_rc, ref_log = probes.run_one(name, 'reference', probes.REFERENCE, append)
    cand_rc, cand_log = probes.run_one(name, 'candidate', probes.CANDIDATE, append)
    ref_lines = probes.interesting(ref_log)
    cand_lines = probes.interesting(cand_log)
    result = {
        'case': name, 'append': append, 'reference_rc': ref_rc,
        'candidate_rc': cand_rc, 'reference': ref_lines, 'candidate': cand_lines,
        'message_match': ref_lines == cand_lines,
        'termination_match': ref_rc == cand_rc,
    }
    result['message_pass'] = result['message_match'] and ref_rc == 0 and cand_rc == 0
    results.append(result)
    print(json.dumps(result), flush=True)
(probes.OUT / 'results.json').write_text(json.dumps(results, indent=2) + '\n')
raise SystemExit(0 if all(r['message_pass'] for r in results) else 1)
