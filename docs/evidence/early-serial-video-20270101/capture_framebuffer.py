#!/usr/bin/env python3
"""Capture and compare VGA text through the compressed extract-kernel line."""
from pathlib import Path
import hashlib
import json
import socket
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[3]
REF = ROOT.parent / "ferrinux-ref"
QEMU = REF / "qemu-11.1.4/usr/bin/qemu-system-x86_64"
REFERENCE = REF / "builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage"
CANDIDATE = ROOT / "dist/ferrinux-mb1-x86_64.bin"
INITRAMFS = REF / "initramfs-test.cpio.gz"
APPEND = "console=ttyS0 panic=-1 debug quiet earlyprintk=serial,ttyS0,115200"
EXTRACT = b"early console in extract_kernel"


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def symbol(path, name):
    for line in subprocess.check_output(["nm", "-n", str(path)], text=True).splitlines():
        fields = line.split()
        if len(fields) >= 3 and fields[2] == name:
            return int(fields[0], 16)
    raise RuntimeError(f"symbol {name} not found in {path}")


def monitor_command(sock, text):
    sock.sendall((text + "\n").encode())
    time.sleep(0.2)
    sock.setblocking(False)
    data = b""
    try:
        while True:
            chunk = sock.recv(65536)
            if not chunk:
                break
            data += chunk
    except BlockingIOError:
        pass
    sock.setblocking(True)
    return data


def capture(side, kernel, elf, symbol_name, out):
    zp = 0x10000 + symbol(elf, symbol_name)
    serial = out / f"{side}.serial"
    monitor = out / f"{side}.sock"
    vga = out / f"{side}.vga.bin"
    zpbin = out / f"{side}.zp.bin"
    for path in (serial, monitor, vga, zpbin):
        if path.exists():
            path.unlink()
    process = subprocess.Popen([
        str(QEMU), "-machine", "q35", "-cpu", "qemu64", "-m", "256", "-smp", "4",
        "-kernel", str(kernel), "-initrd", str(INITRAMFS), "-append", APPEND,
        "-device", "isa-debug-exit,iobase=0x501,iosize=0x04", "-display", "none",
        "-serial", f"file:{serial}", "-monitor", f"unix:{monitor},server=on,wait=off",
        "-S", "-no-reboot",
    ], cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    sock = None
    try:
        deadline = time.time() + 10
        while time.time() < deadline:
            if monitor.exists():
                try:
                    sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                    sock.connect(str(monitor))
                    break
                except OSError:
                    if sock:
                        sock.close()
                    sock = None
            if process.poll() is not None:
                raise RuntimeError(f"QEMU exited {process.returncode}")
            time.sleep(0.05)
        if sock is None:
            raise RuntimeError("monitor did not connect")
        time.sleep(0.2)
        monitor_command(sock, "cont")
        deadline = time.time() + 20
        while time.time() < deadline:
            if serial.exists() and EXTRACT in serial.read_bytes():
                break
            if process.poll() is not None:
                raise RuntimeError(f"QEMU exited before extract line: {process.returncode}")
            time.sleep(0.005)
        else:
            raise RuntimeError("extract line not observed")
        monitor_command(sock, "stop")
        monitor_command(sock, f'pmemsave 0xb8000 4000 "{vga}"')
        monitor_command(sock, f'pmemsave {zp} 64 "{zpbin}"')
        monitor_command(sock, "quit")
        process.wait(timeout=5)
    finally:
        if sock is not None:
            sock.close()
        if process.poll() is None:
            process.kill()
            process.wait()
    data = vga.read_bytes()
    rows = [bytes(data[row * 160 + column * 2] for column in range(80)).decode("latin1")
            for row in range(25)]
    extract_row = next((index for index, text in enumerate(rows) if EXTRACT.decode() in text), None)
    return {
        "zp": zp, "screen_info": zpbin.read_bytes()[:16].hex(),
        "vga_sha256": sha256(vga), "rows": rows, "extract_row": extract_row,
        "serial_sha256": sha256(serial),
    }


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(
        "/tmp/opencode/compressed-video-framebuffer-final")
    out.mkdir(parents=True, exist_ok=True)
    reference = capture("reference", REFERENCE,
                        REF / "builds/defconfig-20261217T021654Z/arch/x86/boot/setup.elf",
                        "boot_params", out)
    candidate = capture("candidate", CANDIDATE, ROOT / "build/setup.elf",
                        "zp_boot_params", out)
    ref_row = reference["extract_row"]
    cand_row = candidate["extract_row"]
    rows_match = (
        ref_row is not None and cand_row is not None and ref_row == cand_row
        and reference["rows"][:ref_row + 1] == candidate["rows"][:cand_row + 1]
    )
    summary = {
        "append": APPEND,
        "reference_image_sha256": sha256(REFERENCE),
        "candidate_image_sha256": sha256(CANDIDATE),
        "reference": reference, "candidate": candidate,
        "rows_through_extract_match": rows_match,
    }
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print("reference extract row", ref_row, "candidate extract row", cand_row,
          "rows_match", rows_match)
    for side, result in (("reference", reference), ("candidate", candidate)):
        print(side, "screen_info", result["screen_info"])
        for index, text in enumerate(result["rows"]):
            if text.strip() and index <= (ref_row or 0):
                print(side, "row", index, repr(text))
    return 0 if rows_match else 1


if __name__ == "__main__":
    sys.exit(main())
