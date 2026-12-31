#!/usr/bin/env python3
import importlib.util
import json
from pathlib import Path
spec=importlib.util.spec_from_file_location('probes','/tmp/opencode/run_unknown_probes.py')
p=importlib.util.module_from_spec(spec); spec.loader.exec_module(p)
p.OUT=Path('/tmp/opencode/loglevel-recheck')
base='console=ttyS0 panic=-1'
for name,suffix in [('loglevel0',' loglevel=0'),('bad-quiet',' loglevel=abc quiet'),('quiet-acpi',' quiet acpi_apic_instance=3'),('loglevel08',' loglevel=08')]:
    append=base+suffix
    case=p.OUT/name; case.mkdir(parents=True,exist_ok=True)
    (case/'input.append').write_text(append+'\n')
    rr,rl=p.run_one(name,'reference',p.REFERENCE,append)
    cr,cl=p.run_one(name,'candidate',p.CANDIDATE,append)
    result={'case':name,'reference_rc':rr,'candidate_rc':cr}
    for side,path in [('reference',rl),('candidate',cl)]:
        lines=path.read_bytes().splitlines()
        result[side]={'lines':len(lines),'boot_line':repr(lines[7] if len(lines)>7 else b''),
                      'init_done':b'FERRINUX-INIT: done, requesting orderly shutdown' in b'\n'.join(lines)}
    print(json.dumps(result),flush=True)
