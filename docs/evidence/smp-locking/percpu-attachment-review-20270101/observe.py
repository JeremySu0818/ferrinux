"""Observe the first two SLUB requests in an isolated Q35 guest."""
from pathlib import Path
import os
import subprocess
import tempfile
import time

here = Path(__file__).resolve().parent
os.environ["FERRINUX_QEMU_LOGS"] = str(here)
image = "dist/ferrinux-mb1-x86_64.bin"
payload = "rust/target/x86_64-unknown-none/release/ferrinux-x86-64"
names = subprocess.check_output(["nm", "-nC", payload], text=True).splitlines()
def location(suffix):
    address, = [line.split()[0] for line in names if line.endswith(suffix)]
    return "0x" + address

subprocess.run(["sha256sum", image, payload], check=True)
source = Path("docs/evidence/smp-locking/percpu-dynamic-20270101/final2-live/gdb.script")
with tempfile.TemporaryDirectory() as tmp:
    sock = Path(tmp) / "guest.sock"
    script = source.read_text().replace("127.0.0.1:1260", str(sock))
    script = script.replace("0x104ac00", location("::payload_percpu_alloc"))
    script = script.replace("0x115a830", location("::alloc_from_chunk"))
    script = script.replace("/tmp/opencode/percpu-dynamic-", str(here) + "/")
    script = script.replace("/home/jeremy/ferrinux/", str(Path.cwd()) + "/")
    script = script.replace("    disable 2", """    set $base = *(unsigned long*)($chunk + 64)
    set $start = *(int*)($chunk + 100)
    set $cpu = 0
    while $cpu < 4
      x/4gx $base+$start+$cpu*524288
      set $cpu = $cpu + 1
    end
    disable 2
    detach
    quit""")
    (here / "guest.gdb").write_text(script)
    with subprocess.Popen(["sh", "tools/qemu/run_kernel.sh", "--kernel", image,
                           "--tag", "allocation", "--timeout", "40", "--extra-qemu",
                           "-S", "-chardev", f"socket,path={sock},server=on,wait=off,id=debug",
                           "-gdb", "chardev:debug"]) as guest:
        for _ in range(200):
            if sock.exists() or guest.poll() is not None:
                break
            time.sleep(.02)
        subprocess.run(["gdb", "-nx", "-batch", "-x", str(here / "guest.gdb")], check=True, timeout=45)
        if guest.wait():
            raise SystemExit(guest.returncode)
