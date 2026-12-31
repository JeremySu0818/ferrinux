#!/usr/bin/env python3
import difflib,re,sys
from pathlib import Path
START=b"SO-SETREGID:start"; DONE=b"SO-SETREGID:done"
LOG_RECORD=re.compile(rb"\[[^\]]+\] [^\r\n]*(?:\r\n|\n|\r)")
# (setregid rc, getresgid rc, real, effective, saved, fsgid, getgid, getegid)
EXPECTED={
 "SAVED":(0,0,100,300,300,300,100,300),
 "REAL":(0,0,100,300,300,300,100,300),
 "RDENIED":(-1,0,100,300,300,300,100,300),
 "EDENIED":(-1,0,100,300,300,300,100,300),
 "SAVED_PRESERVE":(0,0,100,100,300,100,100,100),
 "SAVED_REAL_DENIED":(-1,0,100,100,300,100,100,100),
 "ATOMIC_DENIED":(-1,0,100,100,300,100,100,100),
 "NOOP":(0,0,100,100,300,100,100,100),
}
SUFFIXES=("RC","GETRC","R","E","S","F","GID","EGID")
REQUIRED=[b"SO-SETREGID:start",b"SETREGID_ROOT=0",b"SETREGID_SAVED_ROOT=0",b"SETUID_DROP=0"]
REQUIRED += [f"{tag}_{suffix}={value}".encode() for tag,values in EXPECTED.items() for suffix,value in zip(SUFFIXES,values)]
REQUIRED += [b"SO-SETREGID:done"]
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
