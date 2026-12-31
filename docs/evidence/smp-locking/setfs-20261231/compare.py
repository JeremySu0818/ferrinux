#!/usr/bin/env python3
import difflib,re,sys
from pathlib import Path
START=b"SO-SETFS:start"; DONE=b"SO-SETFS:done"
LOG_RECORD=re.compile(rb"\[[^\]]+\] [^\r\n]*(?:\r\n|\n|\r)")
REQUIRED=(
 b"SO-SETFS:start",b"FSUID_ROOT_DROP=0",b"FSUID_ROOT_RESTORE=1000",
 b"FSGID_ROOT_DROP=0",b"FSGID_ROOT_RESTORE=1000",b"SETRES_GID=0",b"SETRES_UID=0",
 b"FSUID_SAVED=200",b"FSUID_REAL=300",b"FSUID_EFFECTIVE=100",b"FSUID_DENIED=200",b"FSUID_INVALID=200",
 b"FSGID_SAVED=200",b"FSGID_REAL=300",b"FSGID_EFFECTIVE=100",b"FSGID_DENIED=200",b"FSGID_INVALID=200",
 b"SO-SETFS:done")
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
