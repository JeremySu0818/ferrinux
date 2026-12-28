#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""Compare the pinned userspace VMA harness with the backed Rust range tests."""

import argparse
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PIN = "d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5"
CASES = ("A/1", "A/2", "A/3", "AB/2", "AB/3", "AB/4")


def run(cwd, *cmd):
    print("+", *cmd, flush=True)
    proc = subprocess.run(cmd, cwd=cwd, text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT)
    print(proc.stdout, end="", flush=True)
    proc.check_returncode()
    if "runtime error:" in proc.stdout or "ERROR: AddressSanitizer" in proc.stdout:
        raise RuntimeError("sanitizer diagnostic")
    return proc.stdout


def reference(linux, tmp):
    if run(linux, "git", "rev-parse", "HEAD").strip() != PIN:
        raise RuntimeError("reference HEAD differs from pin")
    paths = ("tools/testing/vma", "tools/testing/shared", "tools/include",
             "tools/arch/x86", "tools/lib", "tools/scripts", "lib", "include", "mm")
    archive = tmp / "sources.tar"
    run(linux, "git", "archive", "-o", str(archive), PIN, *paths)
    run(tmp, "tar", "-xf", str(archive))
    work = tmp / "tools/testing/vma"
    run(work, "make", "-j2")
    run(work, "./vma")
    main = work / "main.c"
    source = main.read_text()
    include = '#include "../../../mm/vma_init.c"'
    if source.count(include) != 1 or source.count("int main(void)") != 1:
        raise RuntimeError("unexpected upstream test driver")
    source = source.replace(include, (HERE / "inject.h").read_text() +
                            include + "\n#undef kmem_cache_alloc")
    source = source.replace("int main(void)", "int stock_main(void)")
    # Import complete definitions from the pin, with no edits to their bodies.
    remap = (tmp / "mm/mremap.c").read_text()

    def definition(signature, ending="\n}"):
        start = remap.index(signature)
        return remap[start:remap.index(ending, start) + len(ending)] + "\n"

    uapi = (tmp / "include/uapi/linux/mman.h").read_text()
    source += "\n".join(line for line in uapi.splitlines()
                        if line.startswith("#define MREMAP_")) + "\n"
    source += definition("enum mremap_type {", "\n};")
    source += definition("struct vma_remap_struct {", "\n};")
    for name in ("__check_map_count_against_split", "needs_pre_split",
                 "check_map_count_against_split", "check_map_count_against_split_early"):
        source += definition("static bool " + name + "(")
    source += definition("static void unmap_source_vma(")
    for signature in ("static bool vrm_calc_charge(", "static void vrm_uncharge(",
                      "static void vrm_stat_account(", "static unsigned long expand_vma_in_place("):
        source += definition(signature)
    main.write_text(source + "\n" + (HERE / "probe.c").read_text())
    run(work, "make", "-j2")
    return run(work, "./vma")


def observations(log, label):
    rows = [line for line in log.splitlines() if re.match(r"^AB?/", line)]
    if [row.split()[0] for row in rows] != list(CASES):
        raise RuntimeError(f"{label} missing, duplicated or reordered unmap cases")
    limits = [line for line in log.splitlines() if line.startswith("limit ")]
    cleanup = [line for line in log.splitlines() if line.startswith("cleanup ")]
    if label == "Linux":
        # Only the reference exposes the late check and iterator state.
        limits = [re.sub(r" move=[01]$", "", line) for line in limits]
        cleanup = [line.replace(" invalidated=1", "") for line in cleanup]
    keys = [f"limit keep={keep} count={n}" for keep in (0, 1) for n in range(59, 65)]
    if [line.partition(" early=")[0] for line in limits] != keys:
        raise RuntimeError(f"{label} incomplete limit matrix")
    if [line.partition(" count=")[0] for line in cleanup] != [
        f"cleanup fail={i}" for i in range(3)
    ]:
        raise RuntimeError(f"{label} incomplete cleanup matrix")
    anonymous = [line for line in log.splitlines() if line.startswith("anonymous ")]
    if [line.partition(" same=")[0] for line in anonymous] != [
        f"anonymous keep={keep} target={target}"
        for keep in (0, 1) for target in (8192, 16384, 36864)
    ]:
        raise RuntimeError(f"{label} incomplete anonymous copy matrix")
    fixed = [line for line in log.splitlines() if line.startswith("fixed ")]
    if [line.partition(" ret=")[0] for line in fixed] != [
        f"fixed interior={interior} fail={fail}"
        for interior in (0, 1) for fail in (0, 1)
    ]:
        raise RuntimeError(f"{label} incomplete fixed replacement matrix")
    growth = [line for line in log.splitlines() if line.startswith("growth ")]
    if [line.partition(" count=")[0] for line in growth] != [
        f"growth delta={delta} writable={w}" for delta in (4096, 8192) for w in (0, 1)
    ]:
        raise RuntimeError(f"{label} incomplete growth matrix")
    return rows + limits + cleanup + anonymous + fixed + growth


def compare(c_log, rust_log):
    linux = observations(c_log, "Linux")
    rust = observations(rust_log, "Rust")
    for expected, observed in zip(linux, rust, strict=True):
        if expected != observed:
            raise RuntimeError(f"differential mismatch\nLinux {expected}\nRust {observed}")
    print("Matched 6 unmaps, 12 early limits, 3 cleanup states, 6 anonymous copies, 4 fixed replacements and 4 expansions.")
    print("Move return and page-table effects remain unverified.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--linux", type=Path, default=ROOT.parent / "ferrinux-ref/linux")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        c_log = reference(args.linux.resolve(), Path(tmp))
    rust_log = ""
    for target, test in (
        ("slab_mm_tests", "do_munmap_directional_capacity_matrix"),
        ("slab_mm_tests", "mremap_copy_then_source_split_matrix"),
        (None, "slab_mm::checked_read_tests::anonymous_copy_matrix"),
        (None, "slab_mm::checked_read_tests::fixed_replacement_matrix"),
        (None, "slab_mm::checked_read_tests::remap_growth_matrix"),
        ("mmap_tests", "do_mremap_map_count_preflight"),
    ):
        result = run(ROOT / "rust", "cargo", "test", "--locked", "-p", "mmap",
                     *(("--test", target) if target else ("--lib",)), test, "--", "--exact", "--nocapture")
        if f"test {test} ... ok" not in result or "1 passed; 0 failed; 0 ignored;" not in result:
            raise RuntimeError(f"missing test completion for {test}")
        rust_log += result
    compare(c_log, rust_log)


if __name__ == "__main__":
    main()
