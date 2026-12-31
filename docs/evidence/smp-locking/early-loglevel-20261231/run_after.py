#!/usr/bin/env python3
import importlib.util
import json
from pathlib import Path
spec=importlib.util.spec_from_file_location('probes','/tmp/opencode/run_unknown_probes.py')
p=importlib.util.module_from_spec(spec); spec.loader.exec_module(p)
p.OUT=Path('/tmp/opencode/loglevel-replay-after')
base='console=ttyS0 panic=-1'
cases=[
 ('baseline',base),('quiet',base+' quiet'),('debug',base+' debug'),
 ('loglevel4',base+' loglevel=4'),('loglevel6',base+' loglevel=6'),
 ('loglevel0',base+' loglevel=0'),('loglevel-neg1',base+' loglevel=-1'),
 ('loglevel255',base+' loglevel=255'),('loglevel7',base+' loglevel=7'),
 ('loglevel-bad',base+' loglevel=abc'),('ignore',base+' ignore_loglevel'),
 ('quiet-ignore',base+' quiet ignore_loglevel'),('ignore-quiet',base+' ignore_loglevel quiet'),
 ('loglevel7-quiet',base+' loglevel=7 quiet'),('quiet-loglevel7',base+' quiet loglevel=7'),
 ('loglevel0x',base+' loglevel=0x'),('loglevel08',base+' loglevel=08'),
 ('loglevel-overflow',base+' loglevel=18446744073709551616'),
 ('loglevel-neg-overflow',base+' loglevel=-18446744073709551616'),
 ('bad-quiet',base+' loglevel=abc quiet'),('quiet-bad',base+' quiet loglevel=abc'),
 ('quiet-acpi',base+' quiet acpi_apic_instance=3'),
]
results=[]
for name,append in cases:
    case=p.OUT/name; case.mkdir(parents=True,exist_ok=True)
    (case/'input.append').write_text(append+'\n')
    rr,rl=p.run_one(name,'reference',p.REFERENCE,append)
    cr,cl=p.run_one(name,'candidate',p.CANDIDATE,append)
    sides={}
    for side,path,rc in [('reference',rl,rr),('candidate',cl,cr)]:
        lines=path.read_bytes().splitlines()
        selected=[]
        for line in lines:
            if any(x in line for x in [b'Linux version',b'Command line:',b'Kernel command line:',b'Malformed early',b'debug: ignoring',b'Unknown kernel',b'Kernel panic',b'ACPI: Shall']):
                selected.append(line.decode('utf-8','backslashreplace'))
        sides[side]={'rc':rc,'lines':len(lines),'selected':selected,
                     'init_done':b'FERRINUX-INIT: done, requesting orderly shutdown' in b'\n'.join(lines)}
    result={'case':name,'append':append,'sides':sides}
    results.append(result)
    print(json.dumps(result),flush=True)
(p.OUT/'results.json').write_text(json.dumps(results,indent=2)+'\n')
