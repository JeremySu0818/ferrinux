#!/usr/bin/env python3
import importlib.util
import json
from pathlib import Path
spec=importlib.util.spec_from_file_location('probes','/tmp/opencode/run_unknown_probes.py')
p=importlib.util.module_from_spec(spec); spec.loader.exec_module(p)
p.OUT=Path('/tmp/opencode/loglevel-before')
base='console=ttyS0 panic=-1 '
cases=[
 ('debug',base+'debug'),('loglevel4',base+'loglevel=4'),('loglevel6',base+'loglevel=6'),
 ('loglevel0',base+'loglevel=0'),('loglevel-neg1',base+'loglevel=-1'),('loglevel255',base+'loglevel=255'),
 ('loglevel-bad',base+'loglevel=abc'),('ignore',base+'ignore_loglevel'),
 ('quiet-ignore',base+'quiet ignore_loglevel'),('ignore-quiet',base+'ignore_loglevel quiet'),
 ('loglevel7-quiet',base+'loglevel=7 quiet'),('quiet-loglevel7',base+'quiet loglevel=7'),
]
for name,append in cases:
    case=p.OUT/name; case.mkdir(parents=True,exist_ok=True)
    (case/'input.append').write_text(append+'\n')
    rr,rl=p.run_one(name,'reference',p.REFERENCE,append)
    cr,cl=p.run_one(name,'candidate',p.CANDIDATE,append)
    summary={}
    for side,path in [('reference',rl),('candidate',cl)]:
        lines=path.read_bytes().splitlines()
        selected=[]
        for line in lines:
            if any(x in line for x in [b'Linux version',b'Command line:',b'Malformed early',b'debug: ignoring',b'Unknown kernel',b'Kernel panic']):
                selected.append(line.decode('utf-8','backslashreplace'))
        summary[side]={'rc':rr if side=='reference' else cr,'lines':len(lines),'selected':selected}
    print(json.dumps({'case':name,'append':append,'sides':summary}),flush=True)
