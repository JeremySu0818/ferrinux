#!/usr/bin/env python3
import difflib,re,sys
from pathlib import Path
START=b"SO-SETRESUID:start"; DONE=b"SO-SETRESUID:done"
LOG_RECORD=re.compile(rb"\[[^\]]+\] [^\r\n]*(?:\r\n|\n|\r)")
REQUIRED=(
 b"SO-SETRESUID:start",b"SETRES_SPLIT=0",b"SPLIT=0",b"EUID_SPLIT=100",
 b"PRIORITY_SPLIT=-1",b"SETRES_RESTORE=0",b"RESTORE=0",b"EUID_RESTORE=0",
 b"PRIORITY_RESTORE=0",b"SETRES_DROP=0",b"DROP=100",b"EUID_DROP=200",
 b"PRIORITY_DROP=-1",b"SETRES_SAVED=0",b"SAVED=100",b"EUID_SAVED=300",
 b"SETRES_RUID_DENIED=-1",b"RUID_DENIED=100",b"EUID_RUID_DENIED=300",
 b"SETRES_EUID_DENIED=-1",b"EUID_DENIED=100",b"EUID_EUID_DENIED=300",
 b"SETRES_SUID_DENIED=-1",b"SUID_DENIED=100",b"EUID_SUID_DENIED=300",
 b"SETRES_NOOP=0",b"NOOP=100",b"EUID_NOOP=300",b"SETRES_ALL_UNCHANGED=0",
 b"SETRES_REAL=0",b"REAL=300",b"EUID_REAL=300",b"SETRES_BACK=-1",
 b"BACK=300",b"EUID_BACK=300",b"CLOSE=0",b"SO-SETRESUID:done")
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
