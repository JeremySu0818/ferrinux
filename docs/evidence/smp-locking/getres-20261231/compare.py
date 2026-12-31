#!/usr/bin/env python3
import difflib,re,sys
from pathlib import Path
START=b"SO-GETRES:start"; DONE=b"SO-GETRES:done"
LOG_RECORD=re.compile(rb"\[[^\]]+\] [^\r\n]*(?:\r\n|\n|\r)")
REQUIRED=(
 b"SO-GETRES:start",b"SETRES_GID=0",b"SETRES_UID=0",
 b"UID_OK_RC=0",b"UID_OK_0=100",b"UID_OK_1=200",b"UID_OK_2=300",
 b"GID_OK_RC=0",b"GID_OK_0=100",b"GID_OK_1=200",b"GID_OK_2=300",
 b"UID_FAULT2_RC=-14",b"UID_FAULT2_0=100",b"UID_FAULT2_1=3735928559",b"UID_FAULT2_2=3735928559",
 b"UID_FAULT3_RC=-14",b"UID_FAULT3_0=100",b"UID_FAULT3_1=200",b"UID_FAULT3_2=3735928559",
 b"UID_FAULT1_RC=-14",b"UID_FAULT1_0=3735928559",b"UID_FAULT1_1=3735928559",b"UID_FAULT1_2=3735928559",
 b"GID_FAULT2_RC=-14",b"GID_FAULT2_0=100",b"GID_FAULT2_1=3735928559",b"GID_FAULT2_2=3735928559",
 b"GID_FAULT3_RC=-14",b"GID_FAULT3_0=100",b"GID_FAULT3_1=200",b"GID_FAULT3_2=3735928559",
 b"GID_FAULT1_RC=-14",b"GID_FAULT1_0=3735928559",b"GID_FAULT1_1=3735928559",b"GID_FAULT1_2=3735928559",
 b"SO-GETRES:done")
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
