#!/usr/bin/env python3
import difflib,re,sys
from pathlib import Path
START=b"SO-SETRESGID:start"; DONE=b"SO-SETRESGID:done"
LOG_RECORD=re.compile(rb"\[[^\]]+\] [^\r\n]*(?:\r\n|\n|\r)")
REQUIRED=(
 b"SO-SETRESGID:start",b"SETRESG_SPLIT=0",b"SPLIT=0",b"EGID_SPLIT=100",b"PRIORITY_SPLIT=0",
 b"SETRESG_RESTORE=0",b"RESTORE=0",b"EGID_RESTORE=0",b"PRIORITY_RESTORE=0",
 b"SETRESG_DROP=0",b"DROP=100",b"EGID_DROP=200",b"PRIORITY_DROP=0",
 b"SETUID_DROP=0",b"UID_AFTER=1000",b"EUID_AFTER=1000",b"PRIORITY_UID_DROP=-1",
 b"SETRESG_SAVED=0",b"SAVED=100",b"EGID_SAVED=300",b"PRIORITY_GID_SAVED=-1",
 b"SETRESG_RGID_DENIED=-1",b"RGID_DENIED=100",b"EGID_RGID_DENIED=300",
 b"SETRESG_EGID_DENIED=-1",b"EGID_DENIED=100",b"EGID_EGID_DENIED=300",
 b"SETRESG_SGID_DENIED=-1",b"SGID_DENIED=100",b"EGID_SGID_DENIED=300",
 b"SETRESG_NOOP=0",b"NOOP=100",b"EGID_NOOP=300",b"SETRESG_ALL_UNCHANGED=0",
 b"SETRESG_REAL=0",b"REAL=300",b"EGID_REAL=300",b"SETRESG_BACK=-1",
 b"BACK=300",b"EGID_BACK=300",b"CLOSE=0",b"SO-SETRESGID:done")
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
