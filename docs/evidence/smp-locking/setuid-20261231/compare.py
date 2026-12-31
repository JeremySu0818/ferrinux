#!/usr/bin/env python3
import difflib,re,sys
from pathlib import Path
START=b"SO-SETUID:start"; DONE=b"SO-SETUID:done"
LOG_RECORD=re.compile(rb"\[[^\]]+\] [^\r\n]*(?:\r\n|\n|\r)")
REQUIRED=(b"UID=0",b"GID=0",b"EUID=0",b"EGID=0",b"SETUID=0",b"UID_AFTER=1000",b"EUID_AFTER=1000",b"SETUID_BACK=-1",b"UNPRIV_PRIORITY=-1",b"UNPRIV_DEBUG=-13",b"UNPRIV_CLEAR=0",b"CLOSE=0",DONE)
def transcript(data):
 s=data.index(START); e=data.index(DONE,s)+len(DONE)
 return LOG_RECORD.sub(b"",data[s:e]).replace(b"\r\n",b"\n").replace(b"\r",b"\n")
def main(a,b):
 x=transcript(Path(a).read_bytes()); y=transcript(Path(b).read_bytes()); problems=[]
 for name,text in (("reference",x),("rust",y)):
  missing=[f.decode() for f in REQUIRED if f not in text]
  if missing: problems.append(f"{name} missing {missing}")
 if x!=y:
  print("".join(difflib.unified_diff(x.decode(errors="replace").splitlines(True),y.decode(errors="replace").splitlines(True),fromfile="reference",tofile="rust")))
  return 1
 if problems:
  print("\n".join(problems)); return 2
 print(f"DIFF-PASS; complete transcript {len(x)} bytes per side"); return 0
if __name__=="__main__": raise SystemExit(main(sys.argv[1],sys.argv[2]))
