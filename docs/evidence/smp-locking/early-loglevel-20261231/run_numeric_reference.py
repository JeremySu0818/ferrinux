#!/usr/bin/env python3
import importlib.util
import json
from pathlib import Path
spec=importlib.util.spec_from_file_location('probes','/tmp/opencode/run_unknown_probes.py')
p=importlib.util.module_from_spec(spec); spec.loader.exec_module(p)
p.OUT=Path('/tmp/opencode/loglevel-numeric-reference')
values=['0','00','01','07','08','09','0x','0xg','0x0','0x1','08foo','08,foo','08-foo','','-','+1']
for index,value in enumerate(values):
    name=f'v{index}'
    append='console=ttyS0 panic=-1 loglevel='+value
    case=p.OUT/name; case.mkdir(parents=True,exist_ok=True)
    (case/'input.append').write_text(append+'\n')
    rc,log=p.run_one(name,'reference',p.REFERENCE,append)
    lines=log.read_bytes().splitlines()
    selected=[line.decode('utf-8','backslashreplace') for line in lines if any(x in line for x in [b'Malformed',b'Linux version',b'Command line:',b'FERRINUX-INIT'])]
    print(json.dumps({'value':value,'rc':rc,'lines':len(lines),'selected':selected}),flush=True)
