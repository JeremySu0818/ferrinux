//! `do_mmap` / `get_unmapped_area` / `mmap_region`
//! host cells (mm/mmap.c).

use mmap::*;

#[test]
fn do_mmap_validation() {
    let mut mm = MmStruct::default();
    // len 0: -EINVAL.
    assert_eq!(
        do_mmap(
            &mut mm,
            0,
            0,
            0,
            PROT_READ,
            MAP_PRIVATE | MAP_ANONYMOUS,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false
        ),
        Err(-22)
    );
    // pgoff overflow: -EOVERFLOW.
    assert_eq!(
        do_mmap(
            &mut mm,
            0,
            0,
            PAGE_SIZE,
            PROT_READ,
            MAP_PRIVATE | MAP_ANONYMOUS,
            u64::MAX,
            DEFAULT_MAX_MAP_COUNT,
            false
        ),
        Err(-75)
    );
    // PAGE_ALIGN overflow: -ENOMEM.
    assert_eq!(
        do_mmap(
            &mut mm,
            0,
            0,
            u64::MAX,
            PROT_READ,
            MAP_PRIVATE | MAP_ANONYMOUS,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false
        ),
        Err(-12)
    );
    // First anonymous mapping is top-aligned:
    // its end is mmap_base.
    let start = do_mmap(
        &mut mm,
        0,
        0,
        0x3000,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(start + 0x3000, mm.mmap_base);
    assert_eq!(mm.map_count, 1);
    let v = mm.find_vma(start).unwrap();
    assert_eq!(v.vm_end - v.vm_start, 0x3000);
    assert_ne!(v.vm_flags & (VM_READ | VM_WRITE), 0);
    // MAP_PRIVATE: no VM_SHARED / VM_MAYSHARE.
    assert_eq!(v.vm_flags & (VM_SHARED | VM_MAYSHARE), 0);
    assert_ne!(v.vm_flags & VM_MAY_ACCESS, 0);
    // READ_IMPLIES_EXEC adds VM_EXEC.
    let start2 = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        true,
    )
    .unwrap();
    assert_ne!(mm.find_vma(start2).unwrap().vm_flags & VM_EXEC, 0);
    // map_count over the limit: -ENOMEM.
    let mut mm = MmStruct {
        map_count: 5,
        ..Default::default()
    };
    assert_eq!(
        do_mmap(
            &mut mm,
            0,
            0,
            PAGE_SIZE,
            PROT_READ,
            MAP_PRIVATE | MAP_ANONYMOUS,
            0,
            4,
            false
        ),
        Err(-12)
    );
}

#[test]
fn first_fit_and_fixed() {
    let mut mm = MmStruct::default();
    // Two mappings, top-down: the second lands
    // immediately below the first.
    let a = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    let b = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(b + PAGE_SIZE, a);
    // MAP_FIXED at an explicit address.
    let fixed = 0x4000_0000u64;
    let f = do_mmap(
        &mut mm,
        0,
        fixed,
        PAGE_SIZE,
        PROT_READ,
        MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(f, fixed);
    // MAP_FIXED over an existing VMA unmaps it first.
    assert_eq!(
        do_mmap(
            &mut mm,
            0,
            a,
            PAGE_SIZE,
            PROT_READ | PROT_WRITE,
            MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false
        ),
        Ok(a)
    );
    assert_eq!(mm.find_vma(a).unwrap().vm_flags & VM_WRITE, VM_WRITE);
    // MAP_FIXED_NOREPLACE over an occupied range: -EEXIST.
    assert_eq!(
        do_mmap(
            &mut mm,
            0,
            a,
            PAGE_SIZE,
            PROT_READ,
            MAP_FIXED_NOREPLACE | MAP_PRIVATE | MAP_ANONYMOUS,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false
        ),
        Err(-17)
    );
    // MAP_FIXED_NOREPLACE into a free range succeeds.
    let free = 0x4001_0000u64;
    assert_eq!(
        do_mmap(
            &mut mm,
            0,
            free,
            PAGE_SIZE,
            PROT_READ,
            MAP_FIXED_NOREPLACE | MAP_PRIVATE | MAP_ANONYMOUS,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false
        ),
        Ok(free)
    );
    // A hint inside a gap is honored.
    let g = get_unmapped_area(&mm, fixed + PAGE_SIZE, PAGE_SIZE).unwrap();
    assert_eq!(g, fixed + PAGE_SIZE);
    // A hint below an existing VMA with room: the gap
    // before it is used.
    assert_eq!(get_unmapped_area(&mm, 0x1000, PAGE_SIZE), Some(0x1000));
}

#[test]
fn do_munmap_split_trim_remove() {
    let mut mm = MmStruct::default();
    let a = do_mmap(
        &mut mm,
        0,
        0,
        0x4000,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    // Unaligned start: -EINVAL.
    assert_eq!(do_munmap(&mut mm, a + 1, PAGE_SIZE), Err(-22));
    // Range past the VMA: the middle page is removed
    // by splitting into two remainders.
    assert_eq!(do_munmap(&mut mm, a + PAGE_SIZE, PAGE_SIZE), Ok(()));
    assert_eq!(mm.map_count, 2);
    assert_eq!(mm.find_vma(a).unwrap().vm_end, a + PAGE_SIZE);
    assert_eq!(
        mm.find_vma(a + PAGE_SIZE).unwrap().vm_start,
        a + 2 * PAGE_SIZE
    );
    // Removing a whole VMA.
    assert_eq!(do_munmap(&mut mm, a, PAGE_SIZE), Ok(()));
    assert_eq!(mm.map_count, 1);
    // Trimming the tail of the last VMA.
    assert_eq!(do_munmap(&mut mm, a + 3 * PAGE_SIZE, PAGE_SIZE), Ok(()));
    assert_eq!(
        mm.find_vma(a + 2 * PAGE_SIZE).unwrap().vm_end,
        a + 3 * PAGE_SIZE
    );
    // A range over empty space: success, no change.
    assert_eq!(do_munmap(&mut mm, 0x5000_0000, PAGE_SIZE), Ok(()));
    // Zero length: -EINVAL.
    assert_eq!(do_munmap(&mut mm, a, 0), Err(-22));
    // pgoff advances with the right remainder.
    let mut mm = MmStruct::default();
    let s = do_mmap(
        &mut mm,
        0,
        0,
        0x4000,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0x10,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(do_munmap(&mut mm, s, PAGE_SIZE), Ok(()));
    assert_eq!(
        mm.find_vma(s + PAGE_SIZE).unwrap().vm_pgoff,
        (s >> PAGE_SHIFT) + 1
    );
}

fn protection_mm(flags: &[u64]) -> MmStruct {
    let mut mm = MmStruct::default();
    for (i, &vm_flags) in flags.iter().enumerate() {
        let page = i as u64 + 1;
        mm.vmas[i] = Some(VmArea {
            vm_start: page * PAGE_SIZE,
            vm_end: (page + 1) * PAGE_SIZE,
            vm_pgoff: page,
            vm_flags,
            vm_file: 0,
            allocated: true,
            unfaulted_anon: false,
        });
    }
    mm.map_count = flags.len();
    mm
}

#[test]
fn mprotect_denial_preserves_unvisited_neighbors() {
    let read = VM_READ | VM_MAYREAD | VM_MAYWRITE;
    let denied = VM_READ | VM_MAYREAD;
    let mut mm = protection_mm(&[read, denied, read, read]);
    let before = mm.vmas;
    assert_eq!(
        do_mprotect(&mut mm, 0x1000, 0x4000, PROT_WRITE, false),
        Err(-13)
    );
    assert_eq!(
        mm.vmas[0].unwrap().vm_flags,
        VM_WRITE | VM_MAYREAD | VM_MAYWRITE
    );
    assert_eq!(mm.map_count, 4);
    assert_eq!(mm.vmas[1..], before[1..]);
    assert_eq!(
        do_mprotect(&mut mm, 0x3000, 0x2000, PROT_WRITE, false),
        Ok(())
    );
    assert_eq!(mm.map_count, 3);
    assert_eq!(mm.vmas[2].unwrap().vm_end, 0x5000);
}

#[test]
fn mprotect_noop_does_not_merge_and_change_stops_at_immediate_neighbor() {
    let read = VM_READ | VM_MAYREAD | VM_MAYWRITE;
    let write = VM_WRITE | VM_MAYREAD | VM_MAYWRITE;
    let mut mm = protection_mm(&[read, write, write]);
    let before = mm.vmas;
    assert_eq!(
        do_mprotect(&mut mm, 0x2000, 0x2000, PROT_WRITE, false),
        Ok(())
    );
    assert_eq!(mm.vmas, before);
    assert_eq!(
        do_mprotect(&mut mm, 0x1000, 0x1000, PROT_WRITE, false),
        Ok(())
    );
    assert_eq!(mm.map_count, 2);
    assert_eq!(mm.vmas[0].unwrap().vm_end, 0x3000);
    assert_eq!(mm.vmas[1], before[2]);
}

#[test]
fn mprotect_partial_merge_needs_no_spare_slot() {
    let read = VM_READ | VM_MAYREAD | VM_MAYWRITE;
    let write = VM_WRITE | VM_MAYREAD | VM_MAYWRITE;
    for left in [false, true] {
        let mut mm = protection_mm(&[read; MAX_VMAS]);
        let i = MAX_VMAS - 2;
        let base = mm.vmas[i].unwrap().vm_start;
        let mut last = mm.vmas[i + 1].unwrap();
        last.vm_end += PAGE_SIZE;
        if left {
            mm.vmas[i].as_mut().unwrap().vm_flags = write;
        } else {
            mm.vmas[i].as_mut().unwrap().vm_end += PAGE_SIZE;
            last.vm_start += PAGE_SIZE;
            last.vm_pgoff += 1;
            last.vm_flags = write;
        }
        mm.vmas[i + 1] = Some(last);
        assert_eq!(
            do_mprotect(&mut mm, base + PAGE_SIZE, PAGE_SIZE, PROT_WRITE, false),
            Ok(())
        );
        assert_eq!(mm.map_count, MAX_VMAS);
        let boundary = base + if left { 2 * PAGE_SIZE } else { PAGE_SIZE };
        assert_eq!(mm.vmas[i].unwrap().vm_end, boundary);
        assert_eq!(mm.vmas[i + 1].unwrap().vm_start, boundary);
        assert_eq!(mm.vmas[i + 1].unwrap().vm_pgoff, boundary >> PAGE_SHIFT);
        assert_eq!(mm.find_vma(base + PAGE_SIZE).unwrap().vm_flags, write);
    }
}

#[test]
fn do_mprotect_split_and_may() {
    let mut mm = MmStruct::default();
    let a = do_mmap(
        &mut mm,
        0,
        0,
        0x4000,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    // Unaligned start: -EINVAL. Both grow bits: -EINVAL.
    assert_eq!(
        do_mprotect(&mut mm, a + 1, PAGE_SIZE, PROT_READ, false),
        Err(-22)
    );
    assert_eq!(
        do_mprotect(&mut mm, a, PAGE_SIZE, PROT_GROWSDOWN | PROT_GROWSUP, false),
        Err(-22)
    );
    // Invalid prot bit: -EINVAL.
    assert_eq!(do_mprotect(&mut mm, a, PAGE_SIZE, 0x40, false), Err(-22));
    // Zero length: success.
    assert_eq!(do_mprotect(&mut mm, a, 0, PROT_READ, false), Ok(()));
    // No VMA covering the start: -ENOMEM.
    assert_eq!(
        do_mprotect(&mut mm, 0x5000_0000, PAGE_SIZE, PROT_READ, false),
        Err(-12)
    );
    // Middle page becomes read-only: the VMA splits in two.
    assert_eq!(
        do_mprotect(&mut mm, a + PAGE_SIZE, PAGE_SIZE, PROT_READ, false),
        Ok(())
    );
    assert_eq!(mm.map_count, 3);
    assert_eq!(
        mm.find_vma(a + PAGE_SIZE).unwrap().vm_flags & VM_ACCESS_FLAGS,
        VM_READ
    );
    assert_eq!(
        mm.find_vma(a).unwrap().vm_flags & VM_ACCESS_FLAGS,
        VM_READ | VM_WRITE
    );
    // Whole-range change.
    assert_eq!(do_mprotect(&mut mm, a, 0x4000, PROT_EXEC, false), Ok(()));
    assert_eq!(mm.find_vma(a).unwrap().vm_flags & VM_ACCESS_FLAGS, VM_EXEC);
    // MAY* gate: a noexec file mapping has no
    // VM_MAYEXEC, so mprotect to PROT_EXEC is
    // -EACCES.
    let nx = FileMap {
        f_mode: FMODE_READ,
        can_mmap: true,
        noexec: true,
        ..Default::default()
    };
    let n = do_mmap_file(
        &mut mm,
        7,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
        &nx,
    )
    .unwrap();
    assert_eq!(
        do_mprotect(&mut mm, n, PAGE_SIZE, PROT_EXEC, false),
        Err(-13)
    );
    assert_eq!(do_mprotect(&mut mm, n, PAGE_SIZE, PROT_READ, false), Ok(()));
}

#[test]
fn do_mremap_param_gates() {
    let mut mm = MmStruct::default();
    let a = do_mmap(
        &mut mm,
        0,
        0,
        0x4000,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    // Unknown flag bit: -EINVAL.
    assert_eq!(
        do_mremap(&mut mm, a, PAGE_SIZE, PAGE_SIZE, 0x8, 0),
        Err(-22)
    );
    // Unaligned addr: -EINVAL.
    assert_eq!(
        do_mremap(&mut mm, a + 1, PAGE_SIZE, PAGE_SIZE, 0, 0),
        Err(-22)
    );
    // Zero new_len: -EINVAL.
    assert_eq!(do_mremap(&mut mm, a, PAGE_SIZE, 0, 0, 0), Err(-22));
    // MREMAP_FIXED without MAYMOVE: -EINVAL.
    assert_eq!(
        do_mremap(&mut mm, a, PAGE_SIZE, PAGE_SIZE, MREMAP_FIXED, 0x5000_0000),
        Err(-22)
    );
    // DONTUNMAP with a resize: -EINVAL.
    assert_eq!(
        do_mremap(
            &mut mm,
            a,
            PAGE_SIZE,
            2 * PAGE_SIZE,
            MREMAP_MAYMOVE | MREMAP_DONTUNMAP,
            0x5000_0000
        ),
        Err(-22)
    );
    // No VMA at addr: -EFAULT.
    assert_eq!(
        do_mremap(&mut mm, 0x6000_0000, PAGE_SIZE, PAGE_SIZE, 0, 0),
        Err(-14)
    );
    // A shrink may cross the VMA end; only the overlapping suffix is removed.
    assert_eq!(do_mremap(&mut mm, a, 0x5000, PAGE_SIZE, 0, 0), Ok(a));
    assert_eq!(mm.find_vma(a).unwrap().vm_end, a + PAGE_SIZE);
    assert_eq!(mm.map_count, 1);
}

#[test]
fn do_mremap_check_prep_range_and_errcodes() {
    let (mut mm, source) = mremap_source();
    let original = mm.vmas[0];
    assert_eq!(
        do_mremap(&mut mm, source, 2 * PAGE_SIZE, 2 * PAGE_SIZE, 0, 0),
        Ok(source)
    );
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.vmas[0], original);

    let (mut mm, source) = mremap_source();
    let original = mm.vmas[0];
    assert_eq!(
        do_mremap(&mut mm, source, 2 * PAGE_SIZE, 3 * PAGE_SIZE, 0, 0),
        Err(-14)
    );
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.vmas[0], original);

    let (mut mm, source) = mremap_source();
    let original = mm.vmas[0];
    assert_eq!(
        do_mremap(&mut mm, source, 2 * PAGE_SIZE, PAGE_SIZE, 0, 0),
        Ok(source)
    );
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.vmas[0], original);

    let mut mm = MmStruct::default();
    assert_eq!(
        do_mremap(&mut mm, 0x1000, PAGE_SIZE, PAGE_SIZE, 0, 0),
        Err(-14)
    );
    assert_eq!(mm.map_count, 0);
}

#[test]
fn do_mremap_overlap_precedes_source_lookup() {
    let mut mm = MmStruct::default();
    assert_eq!(
        do_mremap(
            &mut mm,
            0x1000,
            PAGE_SIZE,
            PAGE_SIZE,
            MREMAP_FIXED | MREMAP_MAYMOVE,
            0x1000,
        ),
        Err(-22)
    );
    assert_eq!(mm.map_count, 0);

    let mut mm = MmStruct::default();
    assert_eq!(
        do_mremap(
            &mut mm,
            0x1000,
            PAGE_SIZE,
            PAGE_SIZE,
            MREMAP_FIXED | MREMAP_MAYMOVE,
            0x4000,
        ),
        Err(-14)
    );
    assert_eq!(mm.map_count, 0);

    let (mut mm, source) = mremap_source();
    let original = mm.vmas[0];
    assert_eq!(
        do_mremap(
            &mut mm,
            source,
            PAGE_SIZE,
            PAGE_SIZE,
            MREMAP_FIXED | MREMAP_MAYMOVE,
            source,
        ),
        Err(-22)
    );
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.vmas[0], original);
}

fn mremap_source() -> (MmStruct, u64) {
    let mut mm = MmStruct::default();
    let addr = do_mmap(
        &mut mm,
        0,
        0x1000,
        PAGE_SIZE,
        PROT_READ,
        MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(addr, 0x1000);
    (mm, addr)
}

fn mremap_blocked_source() -> (MmStruct, u64) {
    let (mut mm, source) = mremap_source();
    let blocker = do_mmap(
        &mut mm,
        0,
        source + PAGE_SIZE,
        PAGE_SIZE,
        PROT_WRITE,
        MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(blocker, source + PAGE_SIZE);
    assert_eq!(mm.map_count, 2);
    (mm, source)
}

fn mremap_occupied_source() -> (MmStruct, u64, u64) {
    let (mut mm, source) = mremap_source();
    let target = do_mmap(
        &mut mm,
        0,
        0x4000,
        PAGE_SIZE,
        PROT_WRITE,
        MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS,
        2,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(target, 0x4000);
    assert_eq!(mm.map_count, 2);
    (mm, source, target)
}

fn mremap_two_vmas() -> MmStruct {
    let mut mm = MmStruct::default();
    mm.vmas[0] = Some(VmArea {
        vm_start: 0x1000,
        vm_end: 0x2000,
        vm_flags: VM_READ | VM_MAYREAD,
        vm_pgoff: 1,
        vm_file: 0,
        allocated: true,
        unfaulted_anon: false,
    });
    mm.vmas[1] = Some(VmArea {
        vm_start: 0x2000,
        vm_end: 0x3000,
        vm_flags: VM_WRITE | VM_MAYWRITE,
        vm_pgoff: 2,
        vm_file: 0,
        allocated: true,
        unfaulted_anon: false,
    });
    mm.map_count = 2;
    mm
}

fn mremap_zero_source(shared: bool) -> (MmStruct, u64) {
    let (mut mm, source) = mremap_source();
    if shared {
        mm.vmas[0].as_mut().unwrap().vm_flags |= VM_SHARED | VM_MAYSHARE;
    }
    (mm, source)
}

fn mremap_full_mm(count: usize) -> MmStruct {
    assert!((2..=MAX_VMAS).contains(&count));
    let mut mm = MmStruct::default();
    mm.vmas[0] = Some(VmArea {
        vm_start: 0x1000,
        vm_end: 0x2000,
        vm_flags: VM_READ | VM_MAYREAD,
        vm_pgoff: 1,
        vm_file: 0,
        allocated: true,
        unfaulted_anon: false,
    });
    mm.vmas[1] = Some(VmArea {
        vm_start: 0x4000,
        vm_end: 0x5000,
        vm_flags: VM_READ | VM_MAYREAD,
        vm_pgoff: 2,
        vm_file: 0,
        allocated: true,
        unfaulted_anon: false,
    });
    for i in 2..count {
        let start = 0x10000 + (i as u64 - 2) * PAGE_SIZE;
        mm.vmas[i] = Some(VmArea {
            vm_start: start,
            vm_end: start + PAGE_SIZE,
            vm_flags: VM_READ | VM_MAYREAD,
            vm_pgoff: i as u64,
            vm_file: 0,
            allocated: true,
            unfaulted_anon: false,
        });
    }
    mm.map_count = count;
    mm
}

fn mremap_locked_mm(locked: bool) -> MmStruct {
    let mut mm = MmStruct::default();
    mm.vmas[0] = Some(VmArea {
        vm_start: 0x1000,
        vm_end: 0x2000,
        vm_flags: VM_READ | VM_MAYREAD | if locked { VM_LOCKED } else { 0 },
        vm_pgoff: 0,
        vm_file: 0,
        allocated: true,
        unfaulted_anon: false,
    });
    mm.map_count = 1;
    mm.locked_vm = if locked { 1 } else { 0 };
    mm
}

fn mremap_record(mm: &MmStruct, start: u64, end: u64) -> VmArea {
    mm.vmas[mm.find_vma_intersection(start, end).unwrap()].unwrap()
}

#[test]
fn do_mremap_dontunmap_requires_maymove() {
    let (mut mm, source) = mremap_source();
    let original = mm.vmas[0];
    let result = do_mremap(&mut mm, source, PAGE_SIZE, PAGE_SIZE, MREMAP_DONTUNMAP, 0);
    assert_eq!(result, Err(-22));
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.vmas[0], original);
}

#[test]
fn do_mremap_dontunmap_null_target_copies() {
    let (mut mm, source) = mremap_source();
    let original = mm.vmas[0];
    let target = do_mremap(
        &mut mm,
        source,
        PAGE_SIZE,
        PAGE_SIZE,
        MREMAP_MAYMOVE | MREMAP_DONTUNMAP,
        0,
    )
    .unwrap();
    assert_ne!(target, source);
    assert_eq!(mm.map_count, 2);
    assert!(mm.vmas.contains(&original));
    assert!(mm
        .find_vma_intersection(target, target + PAGE_SIZE)
        .is_some());
}

#[test]
fn do_mremap_wrapped_old_len_rejects_dontunmap_resize() {
    let (mut mm, source) = mremap_source();
    let original = mm.vmas[0];
    assert_eq!(
        do_mremap(
            &mut mm,
            source,
            u64::MAX,
            PAGE_SIZE,
            MREMAP_MAYMOVE | MREMAP_DONTUNMAP,
            0,
        ),
        Err(-22)
    );
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.vmas[0], original);
}

#[test]
fn do_mremap_maymove_hint_without_resize_is_noop() {
    let (mut mm, source) = mremap_source();
    let original = mm.vmas[0];
    assert_eq!(
        do_mremap(
            &mut mm,
            source,
            PAGE_SIZE,
            PAGE_SIZE,
            MREMAP_MAYMOVE,
            0x4000,
        ),
        Ok(source)
    );
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.vmas[0], original);
    assert!(mm
        .find_vma_intersection(0x4000, 0x4000 + PAGE_SIZE)
        .is_none());
}

#[test]
fn do_mremap_maymove_hint_expand_ignores_hint() {
    let (mut mm, source) = mremap_blocked_source();
    let expected = mm.mmap_base - 2 * PAGE_SIZE;
    let target = do_mremap(
        &mut mm,
        source,
        PAGE_SIZE,
        2 * PAGE_SIZE,
        MREMAP_MAYMOVE,
        0x4000,
    )
    .unwrap();
    assert_eq!(target, expected);
    assert_ne!(target, 0x4000);
    assert_eq!(mm.map_count, 2);
    assert!(mm
        .find_vma_intersection(source, source + PAGE_SIZE)
        .is_none());
    assert!(mm
        .find_vma_intersection(0x4000, 0x4000 + PAGE_SIZE)
        .is_none());
    assert!(mm
        .find_vma_intersection(target, target + 2 * PAGE_SIZE)
        .is_some());
}

#[test]
fn do_mremap_fixed_replaces_occupied_target() {
    let (mut mm, source, target) = mremap_occupied_source();
    let result = do_mremap(
        &mut mm,
        source,
        PAGE_SIZE,
        PAGE_SIZE,
        MREMAP_FIXED | MREMAP_MAYMOVE,
        target,
    );
    assert_eq!(result, Ok(target));
    assert_eq!(mm.map_count, 1);
    assert!(mm
        .find_vma_intersection(source, source + PAGE_SIZE)
        .is_none());
    let index = mm
        .find_vma_intersection(target, target + PAGE_SIZE)
        .unwrap();
    let moved = mm.vmas[index].unwrap();
    assert_eq!(moved.vm_pgoff, target >> PAGE_SHIFT);
    assert_eq!(moved.vm_flags & VM_ACCESS_FLAGS, VM_READ);
}

#[test]
fn do_mremap_fixed_move_multiple_vmas() {
    let mut mm = mremap_two_vmas();
    let result = do_mremap(
        &mut mm,
        0x1000,
        2 * PAGE_SIZE,
        2 * PAGE_SIZE,
        MREMAP_FIXED | MREMAP_MAYMOVE,
        0x8000,
    );
    assert_eq!(result, Ok(0x8000));
    assert_eq!(mm.map_count, 2);
    assert!(mm.find_vma_intersection(0x1000, 0x3000).is_none());
    let first = mremap_record(&mm, 0x8000, 0x9000);
    let second = mremap_record(&mm, 0x9000, 0xa000);
    assert_eq!((first.vm_flags, first.vm_pgoff), (VM_READ | VM_MAYREAD, 1));
    assert_eq!(
        (second.vm_flags, second.vm_pgoff),
        (VM_WRITE | VM_MAYWRITE, 2)
    );
}

#[test]
fn do_mremap_fixed_move_multiple_vmas_with_gap() {
    let mut mm = mremap_two_vmas();
    mm.vmas[1] = Some(VmArea {
        vm_start: 0x3000,
        vm_end: 0x4000,
        ..mm.vmas[1].unwrap()
    });
    let result = do_mremap(
        &mut mm,
        0x1000,
        3 * PAGE_SIZE,
        3 * PAGE_SIZE,
        MREMAP_FIXED | MREMAP_MAYMOVE,
        0x8000,
    );
    assert_eq!(result, Ok(0x8000));
    assert_eq!(mm.map_count, 2);
    let first = mremap_record(&mm, 0x8000, 0x9000);
    let second = mremap_record(&mm, 0xa000, 0xb000);
    assert_eq!((first.vm_flags, first.vm_pgoff), (VM_READ | VM_MAYREAD, 1));
    assert_eq!(
        (second.vm_flags, second.vm_pgoff),
        (VM_WRITE | VM_MAYWRITE, 2)
    );
    assert!(mm.find_vma_intersection(0x9000, 0xa000).is_none());
}

#[test]
fn do_mremap_fixed_move_multiple_vmas_with_interior_boundaries() {
    let mut mm = mremap_two_vmas();
    mm.vmas[0] = Some(VmArea {
        vm_end: 0x4000,
        ..mm.vmas[0].unwrap()
    });
    mm.vmas[1] = Some(VmArea {
        vm_start: 0x5000,
        vm_end: 0x6000,
        ..mm.vmas[1].unwrap()
    });
    let result = do_mremap(
        &mut mm,
        0x2000,
        4 * PAGE_SIZE,
        4 * PAGE_SIZE,
        MREMAP_FIXED | MREMAP_MAYMOVE,
        0x8000,
    );
    assert_eq!(result, Ok(0x8000));
    assert_eq!(mm.map_count, 3);
    let left = mremap_record(&mm, 0x1000, 0x2000);
    let first = mremap_record(&mm, 0x8000, 0xa000);
    let second = mremap_record(&mm, 0xb000, 0xc000);
    assert_eq!(
        (left.vm_start, left.vm_end, left.vm_pgoff),
        (0x1000, 0x2000, 1)
    );
    assert_eq!((first.vm_flags, first.vm_pgoff), (VM_READ | VM_MAYREAD, 2));
    assert_eq!(
        (second.vm_flags, second.vm_pgoff),
        (VM_WRITE | VM_MAYWRITE, 2)
    );
    assert!(mm.find_vma_intersection(0x2000, 0x6000).is_none());
}

#[test]
fn do_mremap_zero_old_len_shared_and_private() {
    let (mut mm, source) = mremap_zero_source(true);
    let original = mm.vmas[0];
    let target = do_mremap(&mut mm, source, u64::MAX, PAGE_SIZE, MREMAP_MAYMOVE, 0).unwrap();
    assert_ne!(target, source);
    assert_eq!(mm.map_count, 2);
    assert!(mm.vmas.contains(&original));
    assert!(mm
        .find_vma_intersection(target, target + PAGE_SIZE)
        .is_some());

    let (mut mm, source) = mremap_zero_source(false);
    let original = mm.vmas[0];
    assert_eq!(
        do_mremap(&mut mm, source, u64::MAX, PAGE_SIZE, MREMAP_MAYMOVE, 0),
        Err(-22)
    );
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.vmas[0], original);

    let (mut mm, source) = mremap_zero_source(true);
    let original = mm.vmas[0];
    assert_eq!(
        do_mremap(
            &mut mm,
            source,
            u64::MAX,
            PAGE_SIZE,
            MREMAP_FIXED | MREMAP_MAYMOVE,
            0x4000,
        ),
        Ok(0x4000)
    );
    assert_eq!(mm.map_count, 2);
    assert!(mm.vmas.contains(&original));
    assert!(mm.find_vma_intersection(0x4000, 0x5000).is_some());

    let (mut mm, source) = mremap_zero_source(false);
    let original = mm.vmas[0];
    assert_eq!(
        do_mremap(
            &mut mm,
            source,
            u64::MAX,
            PAGE_SIZE,
            MREMAP_FIXED | MREMAP_MAYMOVE,
            0x4000,
        ),
        Err(-22)
    );
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.vmas[0], original);
}

#[test]
fn do_mremap_map_count_preflight() {
    for count in 59..=MAX_VMAS {
        let mut mm = mremap_full_mm(count);
        let before = mm.vmas;
        let result = do_mremap(
            &mut mm,
            0x1000,
            PAGE_SIZE,
            PAGE_SIZE,
            MREMAP_FIXED | MREMAP_MAYMOVE,
            0x4000,
        );
        println!(
            "limit keep=0 count={count} early={}",
            u8::from(result.is_ok())
        );
        if count <= 60 {
            assert_eq!(result, Ok(0x4000));
        } else {
            assert_eq!(result, Err(-12));
            assert_eq!(mm.map_count, count);
            assert_eq!(mm.vmas, before);
        }
    }

    for count in 59..=MAX_VMAS {
        let mut mm = mremap_full_mm(count);
        let before = mm.vmas;
        let result = do_mremap(
            &mut mm,
            0x1000,
            PAGE_SIZE,
            PAGE_SIZE,
            MREMAP_FIXED | MREMAP_MAYMOVE | MREMAP_DONTUNMAP,
            0x4000,
        );
        println!(
            "limit keep=1 count={count} early={}",
            u8::from(result.is_ok())
        );
        if count == 59 {
            assert_eq!(result, Ok(0x4000));
            assert_eq!(mm.map_count, count);
            assert!(mm.find_vma_intersection(0x1000, 0x2000).is_some());
        } else {
            assert_eq!(result, Err(-12));
            assert_eq!(mm.map_count, count);
            assert_eq!(mm.vmas, before);
        }
    }
}

#[test]
fn mremap_locked_subrange_keeps_both_outer_locks() {
    for fixed in [0, MREMAP_FIXED] {
        let locks = VM_LOCKED | VM_LOCKONFAULT;
        let mut mm = protection_mm(&[VM_READ | locks]);
        mm.vmas[0].as_mut().unwrap().vm_end = 0x4000;
        mm.locked_vm = 3;
        let target = do_mremap(
            &mut mm,
            0x2000,
            PAGE_SIZE,
            PAGE_SIZE,
            MREMAP_MAYMOVE | MREMAP_DONTUNMAP | fixed,
            0x6000,
        )
        .unwrap();
        assert_eq!(mm.map_count, 4);
        for (addr, expected) in [
            (0x1000, locks),
            (0x2000, 0),
            (0x3000, locks),
            (target, locks),
        ] {
            let v = mm.find_vma(addr).unwrap();
            assert_eq!((v.vm_start, v.vm_end), (addr, addr + PAGE_SIZE));
            assert_eq!(v.vm_flags & locks, expected);
        }
        assert_eq!(mm.locked_vm, 3);
        do_munmap(&mut mm, 0x1000, 0x3000).unwrap();
        assert_eq!(mm.locked_vm, 1);
        do_munmap(&mut mm, target, PAGE_SIZE).unwrap();
        assert_eq!(mm.locked_vm, 0);
    }
}

#[test]
fn mremap_hint_transfers_both_lock_bits_once() {
    for hint in [0, 0x5000] {
        let mut mm = mremap_locked_mm(true);
        let locks = VM_LOCKED | VM_LOCKONFAULT;
        mm.vmas[0].as_mut().unwrap().vm_flags |= VM_LOCKONFAULT;
        let target = do_mremap(
            &mut mm,
            0x1000,
            PAGE_SIZE,
            PAGE_SIZE,
            MREMAP_MAYMOVE | MREMAP_DONTUNMAP,
            hint,
        )
        .unwrap();
        assert_ne!(target, 0x1000);
        assert_eq!(mm.find_vma(0x1000).unwrap().vm_flags & locks, 0);
        assert_eq!(mm.find_vma(target).unwrap().vm_flags & locks, locks);
        assert_eq!(mm.locked_vm, 1);
        do_munmap(&mut mm, target, PAGE_SIZE).unwrap();
        assert_eq!(mm.locked_vm, 0);
        assert_eq!(mm.map_count, 1);
    }
}

#[test]
fn mremap_restricted_source_precedes_target_removal() {
    for flag in [VM_DONTEXPAND, VM_PFNMAP] {
        let mut mm = protection_mm(&[VM_READ | flag, VM_WRITE]);
        let before = mm.vmas;
        let fixed = MREMAP_FIXED | MREMAP_MAYMOVE;
        for target_flags in [fixed, MREMAP_MAYMOVE] {
            assert_eq!(
                do_mremap(
                    &mut mm,
                    0x1000,
                    PAGE_SIZE,
                    PAGE_SIZE,
                    target_flags | MREMAP_DONTUNMAP,
                    0x2000
                ),
                Err(-22)
            );
            assert_eq!(mm.vmas, before);
        }
        assert_eq!(
            do_mremap(&mut mm, 0x1000, PAGE_SIZE, 2 * PAGE_SIZE, fixed, 0x2000),
            Err(-14)
        );
        assert_eq!(mm.vmas, before);
        assert_eq!(
            do_mremap(&mut mm, 0x1000, PAGE_SIZE, PAGE_SIZE, 0, 0),
            Ok(0x1000)
        );
    }
}

#[test]
fn mremap_growth_rejects_page_offset_wrap_before_expansion() {
    let mut mm = protection_mm(&[VM_READ]);
    mm.vmas[0].as_mut().unwrap().vm_pgoff = u64::MAX - 1;
    let before = mm.vmas;
    assert_eq!(
        do_mremap(&mut mm, 0x1000, PAGE_SIZE, 2 * PAGE_SIZE, 0, 0),
        Err(-22)
    );
    assert_eq!(mm.vmas, before);
    mm.vmas[0].as_mut().unwrap().vm_pgoff -= 1;
    assert_eq!(
        do_mremap(&mut mm, 0x1000, PAGE_SIZE, 2 * PAGE_SIZE, 0, 0),
        Ok(0x1000)
    );
}

#[test]
fn do_mremap_dontunmap_lock_accounting() {
    let mut mm = mremap_locked_mm(true);
    let result = do_mremap(
        &mut mm,
        0x1000,
        PAGE_SIZE,
        PAGE_SIZE,
        MREMAP_FIXED | MREMAP_MAYMOVE | MREMAP_DONTUNMAP,
        0x4000,
    );
    assert_eq!(result, Ok(0x4000));
    let source = mremap_record(&mm, 0x1000, 0x2000);
    let target = mremap_record(&mm, 0x4000, 0x5000);
    assert_eq!(source.vm_flags & VM_LOCKED, 0);
    assert_ne!(target.vm_flags & VM_LOCKED, 0);
    assert_eq!(mm.locked_vm, 1);

    let mut mm = mremap_locked_mm(false);
    let result = do_mremap(
        &mut mm,
        0x1000,
        PAGE_SIZE,
        PAGE_SIZE,
        MREMAP_FIXED | MREMAP_MAYMOVE | MREMAP_DONTUNMAP,
        0x4000,
    );
    assert_eq!(result, Ok(0x4000));
    assert_eq!(mm.locked_vm, 0);
    assert!(mm
        .vmas
        .iter()
        .flatten()
        .all(|v| v.vm_flags & VM_LOCKED == 0));
}

#[test]
fn do_mremap_shrink_and_grow_in_place() {
    let mut mm = MmStruct::default();
    let a = do_mmap(
        &mut mm,
        0,
        0,
        0x4000,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    // Shrink: only the first page remains.
    assert_eq!(do_mremap(&mut mm, a, 0x4000, PAGE_SIZE, 0, 0), Ok(a));
    assert_eq!(mm.find_vma(a).unwrap().vm_end, a + PAGE_SIZE);
    assert_eq!(mm.map_count, 1);
    // Grow back in place: room is free.
    assert_eq!(do_mremap(&mut mm, a, PAGE_SIZE, 0x3000, 0, 0), Ok(a));
    assert_eq!(mm.find_vma(a).unwrap().vm_end, a + 0x3000);
    assert_eq!(mm.map_count, 1);
    // Same length: no-op.
    assert_eq!(do_mremap(&mut mm, a, 0x3000, 0x3000, 0, 0), Ok(a));
    assert_eq!(mm.map_count, 1);
}

#[test]
fn do_mremap_move_fixed_and_maymove() {
    let mut mm = MmStruct::default();
    let a = do_mmap(
        &mut mm,
        0,
        0,
        0x4000,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0x20,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    // FIXED move to an explicit address: source unmapped.
    assert_eq!(
        do_mremap(
            &mut mm,
            a,
            0x4000,
            0x4000,
            MREMAP_MAYMOVE | MREMAP_FIXED,
            0x5000_0000
        ),
        Ok(0x5000_0000)
    );
    assert_eq!(mm.map_count, 1);
    assert_eq!(
        mm.find_vma(0x5000_0000).unwrap().vm_pgoff,
        0x5000_0000 >> PAGE_SHIFT
    );
    assert_eq!(mm.find_vma(a), None);
    // DONTUNMAP move: both copies remain.
    assert_eq!(
        do_mremap(
            &mut mm,
            0x5000_0000,
            0x4000,
            0x4000,
            MREMAP_MAYMOVE | MREMAP_FIXED | MREMAP_DONTUNMAP,
            0x6000_0000
        ),
        Ok(0x6000_0000)
    );
    assert_eq!(mm.map_count, 2);
    // FIXED replaces an occupied target and then removes the source.
    assert_eq!(
        do_mremap(
            &mut mm,
            0x6000_0000,
            0x4000,
            0x4000,
            MREMAP_MAYMOVE | MREMAP_FIXED,
            0x5000_0000
        ),
        Ok(0x5000_0000)
    );
    assert_eq!(mm.map_count, 1);
    assert!(mm.find_vma_intersection(0x5000_0000, 0x5000_4000).is_some());
    assert!(mm.find_vma_intersection(0x6000_0000, 0x6000_4000).is_none());
    // Top-down pair: the second lands below.
    let b = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    let c = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(b, c + PAGE_SIZE);
    // A fixed VMA directly above `b` blocks its grow.
    let _ = do_mmap(
        &mut mm,
        0,
        b + PAGE_SIZE,
        PAGE_SIZE,
        PROT_WRITE,
        MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    // Without MAYMOVE, a grow blocked above is -ENOMEM.
    assert_eq!(
        do_mremap(&mut mm, b, PAGE_SIZE, 2 * PAGE_SIZE, 0, 0),
        Err(-12)
    );
    // MAYMOVE without a hint grows by moving elsewhere.
    let moved = do_mremap(&mut mm, b, PAGE_SIZE, 2 * PAGE_SIZE, MREMAP_MAYMOVE, 0).unwrap();
    assert_ne!(moved, b);
    assert_eq!(mm.find_vma(moved).unwrap().vm_end, moved + 2 * PAGE_SIZE);
    assert_eq!(mm.find_vma_intersection(b, b + PAGE_SIZE), None);
    // `c` itself is untouched.
    assert_eq!(mm.find_vma(c).unwrap().vm_end, c + PAGE_SIZE);
}

#[test]
fn madvise_middle_page_and_restore_leave_outer_flags_intact() {
    let mut mm = protection_mm(&[VM_READ]);
    mm.vmas[0].as_mut().unwrap().vm_end = 0x4000;
    let before = mm.vmas;
    assert_eq!(
        do_madvise(&mut mm, 0x2000, PAGE_SIZE, MADV_DONTFORK),
        Ok(())
    );
    assert_eq!(mm.map_count, 3);
    for (i, flags) in [VM_READ, VM_READ | VM_DONTCOPY, VM_READ]
        .into_iter()
        .enumerate()
    {
        let v = mm.vmas[i].unwrap();
        assert_eq!(v.vm_flags, flags);
        assert_eq!(v.vm_pgoff, i as u64 + 1);
        assert_eq!(v.vm_end - v.vm_start, PAGE_SIZE);
    }
    assert_eq!(do_madvise(&mut mm, 0x2000, PAGE_SIZE, MADV_DOFORK), Ok(()));
    assert_eq!(mm.vmas, before);
}

#[test]
fn madvise_split_exhaustion_is_eagain_and_noop_keeps_records() {
    let mut mm = protection_mm(&[VM_READ; MAX_VMAS]);
    let last = mm.vmas[MAX_VMAS - 1].as_mut().unwrap();
    last.vm_end += PAGE_SIZE;
    let start = last.vm_start;
    let before = mm.vmas;
    assert_eq!(
        do_madvise(&mut mm, start, PAGE_SIZE, MADV_DONTFORK),
        Err(-11)
    );
    assert_eq!(mm.vmas, before);
    assert_eq!(do_madvise(&mut mm, start, PAGE_SIZE, MADV_NORMAL), Ok(()));
    assert_eq!(mm.vmas, before);
}

#[test]
fn madvise_continues_across_hole_while_mlock_stops() {
    let mut mm = protection_mm(&[VM_READ, VM_READ]);
    let second = mm.vmas[1].as_mut().unwrap();
    second.vm_start += PAGE_SIZE;
    second.vm_end += PAGE_SIZE;
    second.vm_pgoff += 1;
    assert_eq!(do_madvise(&mut mm, 0x1000, 0x3000, MADV_DONTFORK), Err(-12));
    for v in mm.vmas.iter().flatten() {
        assert_ne!(v.vm_flags & VM_DONTCOPY, 0);
    }
    let second = mm.vmas[1];
    assert_eq!(
        do_mlock(&mut mm, 0x1000, 0x3000, true, 3, false, true),
        Err(-12)
    );
    assert_eq!(mm.locked_vm, 1);
    assert_eq!(mm.vmas[1], second);
    assert_eq!(
        do_mlock(&mut mm, 0x2000, 0x2000, true, 3, false, true),
        Err(-12)
    );
    assert_eq!(mm.vmas[1], second);
    assert_eq!(
        do_munlock(&mut mm, 0x1000, 0x3000, 0, false, false),
        Err(-12)
    );
    assert_eq!(mm.locked_vm, 0);
}

#[test]
fn munlock_ignores_lock_limits_and_clears_both_bits() {
    let mut mm = protection_mm(&[VM_READ | VM_LOCKED | VM_LOCKONFAULT]);
    mm.locked_vm = 1;
    assert_eq!(
        do_munlock(&mut mm, 0x1000, PAGE_SIZE, 0, false, false),
        Ok(())
    );
    assert_eq!(mm.locked_vm, 0);
    assert_eq!(mm.vmas[0].unwrap().vm_flags, VM_READ);
}

#[test]
fn mlock_limit_precedes_range_overflow_but_munlock_skips_limit() {
    let mut mm = protection_mm(&[VM_READ | VM_LOCKED]);
    mm.locked_vm = 1;
    let top = u64::MAX - PAGE_SIZE + 1;
    assert_eq!(
        do_mlock(&mut mm, top, PAGE_SIZE, true, 1, false, true),
        Err(-12)
    );
    assert_eq!(
        do_mlock(&mut mm, top, PAGE_SIZE, true, 2, false, true),
        Err(-22)
    );
    assert_eq!(
        do_munlock(&mut mm, top, PAGE_SIZE, 0, false, false),
        Err(-22)
    );
    assert_eq!(do_mlock(&mut mm, 0x1000, 0, true, 0, false, true), Err(-12));
    assert_eq!(
        do_munlock(&mut mm, 0x1001, u64::MAX, 0, false, false),
        Ok(())
    );
    assert_eq!(mm.locked_vm, 1);
}

#[test]
fn mlock_converts_onfault_and_charges_only_new_pages() {
    let mut mm = protection_mm(&[
        VM_READ | VM_LOCKED | VM_LOCKONFAULT,
        VM_READ,
        VM_READ | VM_LOCKED,
    ]);
    mm.locked_vm = 2;
    assert_eq!(
        do_mlock(&mut mm, 0x1000, 0x3000, true, 3, false, true),
        Ok(())
    );
    assert_eq!(mm.locked_vm, 3);
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.vmas[0].unwrap().vm_flags, VM_READ | VM_LOCKED);
    assert_eq!(
        do_munlock(&mut mm, 0x2000, PAGE_SIZE, 0, false, false),
        Ok(())
    );
    assert_eq!(mm.map_count, 3);
    assert_eq!(mm.locked_vm, 2);
    assert_eq!(mm.vmas[1].unwrap().vm_flags, VM_READ);
}

#[test]
fn mlock_skips_unsupported_and_unchanged_subranges() {
    for flags in [VM_IO, VM_HUGETLB, VM_LOCKED] {
        let mut mm = protection_mm(&[VM_READ | flags]);
        mm.vmas[0].as_mut().unwrap().vm_end = 0x4000;
        mm.locked_vm = if flags == VM_LOCKED { 3 } else { 0 };
        let before = mm.clone();
        assert_eq!(
            do_mlock(&mut mm, 0x2000, PAGE_SIZE, true, 3, false, true),
            Ok(())
        );
        assert_eq!(mm.map_count, 1);
        assert_eq!(mm.vmas, before.vmas);
        assert_eq!(mm.locked_vm, before.locked_vm);
    }
}

#[test]
fn do_madvise_flag_behaviors() {
    let mut mm = MmStruct::default();
    let a = do_mmap(
        &mut mm,
        0,
        0,
        0x4000,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(do_madvise(&mut mm, a, PAGE_SIZE, MADV_SEQUENTIAL), Ok(()));
    assert_ne!(mm.find_vma(a).unwrap().vm_flags & VM_SEQ_READ, 0);
    assert_eq!(do_madvise(&mut mm, a, PAGE_SIZE, MADV_RANDOM), Ok(()));
    let f = mm.find_vma(a).unwrap().vm_flags;
    assert_ne!(f & VM_RAND_READ, 0);
    assert_eq!(f & VM_SEQ_READ, 0);
    assert_eq!(do_madvise(&mut mm, a, PAGE_SIZE, MADV_NORMAL), Ok(()));
    assert_eq!(
        mm.find_vma(a).unwrap().vm_flags & (VM_SEQ_READ | VM_RAND_READ),
        0
    );
    assert_eq!(do_madvise(&mut mm, a, PAGE_SIZE, MADV_DONTFORK), Ok(()));
    assert_ne!(mm.find_vma(a).unwrap().vm_flags & VM_DONTCOPY, 0);
    assert_eq!(do_madvise(&mut mm, a, PAGE_SIZE, MADV_DOFORK), Ok(()));
    assert_eq!(mm.find_vma(a).unwrap().vm_flags & VM_DONTCOPY, 0);
    assert_eq!(do_madvise(&mut mm, a, PAGE_SIZE, MADV_DONTDUMP), Ok(()));
    assert_ne!(mm.find_vma(a).unwrap().vm_flags & VM_DONTDUMP, 0);
    assert_eq!(do_madvise(&mut mm, a, PAGE_SIZE, MADV_DODUMP), Ok(()));
    assert_eq!(mm.find_vma(a).unwrap().vm_flags & VM_DONTDUMP, 0);
    // WIPEONFORK on anonymous private memory.
    assert_eq!(do_madvise(&mut mm, a, PAGE_SIZE, MADV_WIPEONFORK), Ok(()));
    assert_ne!(mm.find_vma(a).unwrap().vm_flags & VM_WIPEONFORK, 0);
    assert_eq!(do_madvise(&mut mm, a, PAGE_SIZE, MADV_KEEPONFORK), Ok(()));
    assert_eq!(mm.find_vma(a).unwrap().vm_flags & VM_WIPEONFORK, 0);
}

#[test]
fn do_madvise_gates_and_remove() {
    let mut mm = MmStruct::default();
    let a = do_mmap(
        &mut mm,
        0,
        0,
        0x4000,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    // Invalid behavior (THP/KSM are unset).
    assert_eq!(do_madvise(&mut mm, a, PAGE_SIZE, 14), Err(-22));
    assert_eq!(do_madvise(&mut mm, a, PAGE_SIZE, 999), Err(-22));
    // Unaligned start; zero length is success.
    assert_eq!(do_madvise(&mut mm, a + 1, PAGE_SIZE, MADV_NORMAL), Err(-22));
    assert_eq!(do_madvise(&mut mm, a, 0, MADV_NORMAL), Ok(()));
    // No VMA in range: -ENOMEM.
    assert_eq!(
        do_madvise(&mut mm, 0x5000_0000, PAGE_SIZE, MADV_NORMAL),
        Err(-12)
    );
    // Page-level behaviors: coverage only, flags unchanged.
    let before = mm.find_vma(a).unwrap().vm_flags;
    assert_eq!(do_madvise(&mut mm, a, PAGE_SIZE, MADV_DONTNEED), Ok(()));
    assert_eq!(mm.find_vma(a).unwrap().vm_flags, before);
    // Trailing gap past `b`: behavior applies, then -ENOMEM.
    let b = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(do_madvise(&mut mm, a, 0x6000, MADV_DONTFORK), Err(-12));
    assert_ne!(mm.find_vma(a).unwrap().vm_flags & VM_DONTCOPY, 0);
    // Top-down: the second mapping sits below `a`.
    assert_eq!(mm.find_vma(b).unwrap().vm_start + PAGE_SIZE, a);
    // A private anonymous mapping cannot back a file hole.
    let before = mm.vmas;
    assert_eq!(
        do_madvise(&mut mm, a + PAGE_SIZE, PAGE_SIZE, MADV_REMOVE),
        Err(-22)
    );
    assert_eq!(mm.vmas, before);
}

#[test]
fn fixed_denials_preserve_old_mapping_and_charge() {
    let mut mm = mremap_locked_mm(true);
    let before = mm.vmas;
    let rw = FileMap {
        f_mode: FMODE_READ | FMODE_WRITE,
        can_mmap: true,
        ..Default::default()
    };
    for (file, prot, flags, error) in [
        (
            FileMap {
                seals_err: -1,
                ..rw
            },
            PROT_READ,
            MAP_PRIVATE,
            -1,
        ),
        (
            FileMap {
                f_mode: FMODE_READ,
                ..rw
            },
            PROT_WRITE,
            MAP_SHARED,
            -13,
        ),
        (
            FileMap {
                f_mode: FMODE_WRITE,
                ..rw
            },
            PROT_READ,
            MAP_SHARED,
            -13,
        ),
        (FileMap { noexec: true, ..rw }, PROT_EXEC, MAP_SHARED, -1),
        (
            FileMap {
                can_mmap: false,
                ..rw
            },
            PROT_READ,
            MAP_SHARED,
            -19,
        ),
        (rw, PROT_READ, MAP_SHARED | MAP_GROWSDOWN, -22),
        (rw, PROT_READ, 0, -22),
    ] {
        assert_eq!(
            vm_mmap(
                &mut mm,
                Some((9, &file)),
                0x1000,
                PAGE_SIZE,
                prot,
                MAP_FIXED | flags,
                0,
                MAX_VMAS,
                false
            ),
            Err(error)
        );
        assert_eq!(mm.map_count, 1);
        assert_eq!(mm.vmas, before);
        assert_eq!(mm.locked_vm, 1);
    }
    assert_eq!(
        vm_mmap(
            &mut mm,
            Some((9, &FileMap::default())),
            0x1000,
            PAGE_SIZE,
            PROT_READ,
            MAP_FIXED_NOREPLACE | MAP_PRIVATE,
            0,
            MAX_VMAS,
            false
        ),
        Err(-17)
    );
    assert_eq!(mm.vmas, before);
    assert_eq!(
        vm_mmap(
            &mut mm,
            Some((9, &rw)),
            0x1000,
            PAGE_SIZE,
            PROT_READ,
            MAP_FIXED | MAP_PRIVATE,
            0,
            MAX_VMAS,
            false
        ),
        Ok(0x1000)
    );
    assert_eq!(mm.vmas[0].unwrap().vm_file, 9);
    assert_eq!(mm.locked_vm, 0);
}

#[test]
fn fixed_unaligned_or_invalid_anonymous_type_keeps_neighbor() {
    let mut mm = mremap_locked_mm(true);
    let before = mm.vmas;
    for (addr, flags) in [
        (0xfff, MAP_PRIVATE),
        (0x1000, 0),
        (0x1000, MAP_SHARED | MAP_GROWSDOWN),
    ] {
        assert_eq!(
            do_mmap(
                &mut mm,
                0,
                addr,
                PAGE_SIZE,
                PROT_READ,
                MAP_FIXED | MAP_ANONYMOUS | flags,
                0,
                MAX_VMAS,
                false
            ),
            Err(-22)
        );
        assert_eq!(mm.vmas, before);
        assert_eq!(mm.locked_vm, 1);
    }
}

#[test]
fn file_noexec_blocks_personality_upgrade_and_future_execute() {
    let file = FileMap {
        f_mode: FMODE_READ,
        can_mmap: true,
        noexec: true,
        ..Default::default()
    };
    for flags in [MAP_PRIVATE, MAP_SHARED] {
        let mut mm = MmStruct::default();
        let addr = do_mmap_file(
            &mut mm, 7, 0, PAGE_SIZE, PROT_READ, flags, 0, MAX_VMAS, true, &file,
        )
        .unwrap();
        assert_eq!(
            mm.find_vma(addr).unwrap().vm_flags & (VM_EXEC | VM_MAYEXEC),
            0
        );
        assert_eq!(
            do_mprotect(&mut mm, addr, PAGE_SIZE, PROT_EXEC, false),
            Err(-13)
        );
    }
}

#[test]
fn do_mmap_file_legs() {
    let rw = FileMap {
        f_mode: FMODE_READ | FMODE_WRITE,
        can_mmap: true,
        ..Default::default()
    };
    let mut mm = MmStruct::default();
    // Shared file mapping: VM_SHARED, pgoff preserved.
    let s = do_mmap_file(
        &mut mm,
        7,
        0,
        2 * PAGE_SIZE,
        PROT_READ,
        MAP_SHARED,
        0x10,
        DEFAULT_MAX_MAP_COUNT,
        false,
        &rw,
    )
    .unwrap();
    let v = mm.find_vma(s).unwrap();
    assert_ne!(v.vm_flags & (VM_SHARED | VM_MAYSHARE), 0);
    assert_eq!(v.vm_pgoff, 0x10);
    assert_eq!(v.vm_file, 7);
    // Private file mapping: no VM_SHARED.
    let p = do_mmap_file(
        &mut mm,
        7,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
        &rw,
    )
    .unwrap();
    assert_eq!(mm.find_vma(p).unwrap().vm_flags & VM_SHARED, 0);
    // Shared without FMODE_WRITE: MAYWRITE and SHARED cleared.
    let ro = FileMap {
        f_mode: FMODE_READ,
        can_mmap: true,
        ..Default::default()
    };
    let r = do_mmap_file(
        &mut mm,
        7,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_SHARED,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
        &ro,
    )
    .unwrap();
    let f = mm.find_vma(r).unwrap().vm_flags;
    assert_eq!(f & (VM_SHARED | VM_MAYWRITE), 0);
    // Private without FMODE_READ: -EACCES.
    let wo = FileMap {
        f_mode: FMODE_WRITE,
        can_mmap: true,
        ..Default::default()
    };
    assert_eq!(
        do_mmap_file(
            &mut mm,
            7,
            0,
            PAGE_SIZE,
            PROT_READ,
            MAP_PRIVATE,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false,
            &wo
        ),
        Err(-13)
    );
    // noexec with PROT_EXEC: -EPERM; without exec, MAYEXEC cleared.
    let nx = FileMap {
        f_mode: FMODE_READ,
        can_mmap: true,
        noexec: true,
        ..Default::default()
    };
    assert_eq!(
        do_mmap_file(
            &mut mm,
            7,
            0,
            PAGE_SIZE,
            PROT_READ | PROT_EXEC,
            MAP_PRIVATE,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false,
            &nx
        ),
        Err(-1)
    );
    let n = do_mmap_file(
        &mut mm,
        7,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
        &nx,
    )
    .unwrap();
    assert_eq!(mm.find_vma(n).unwrap().vm_flags & VM_MAYEXEC, 0);
    // can_mmap false: -ENODEV. Swapfile shared: -ETXTBSY.
    let nm = FileMap {
        f_mode: FMODE_READ,
        can_mmap: false,
        ..Default::default()
    };
    assert_eq!(
        do_mmap_file(
            &mut mm,
            7,
            0,
            PAGE_SIZE,
            PROT_READ,
            MAP_PRIVATE,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false,
            &nm
        ),
        Err(-19)
    );
    let sw = FileMap {
        f_mode: FMODE_READ | FMODE_WRITE,
        can_mmap: true,
        is_swapfile: true,
        ..Default::default()
    };
    assert_eq!(
        do_mmap_file(
            &mut mm,
            7,
            0,
            PAGE_SIZE,
            PROT_WRITE,
            MAP_SHARED,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false,
            &sw
        ),
        Err(-26)
    );
    do_mmap_file(
        &mut mm,
        7,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_SHARED,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
        &sw,
    )
    .unwrap();
    // Append + write shared: -EACCES. Seals failure propagates.
    let ap = FileMap {
        f_mode: FMODE_READ | FMODE_WRITE,
        can_mmap: true,
        is_append: true,
        ..Default::default()
    };
    assert_eq!(
        do_mmap_file(
            &mut mm,
            7,
            0,
            PAGE_SIZE,
            PROT_READ,
            MAP_SHARED,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false,
            &ap
        ),
        Err(-13)
    );
    let sealed = FileMap {
        f_mode: FMODE_READ,
        can_mmap: true,
        seals_err: -13,
        ..Default::default()
    };
    assert_eq!(
        do_mmap_file(
            &mut mm,
            7,
            0,
            PAGE_SIZE,
            PROT_READ,
            MAP_PRIVATE,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false,
            &sealed
        ),
        Err(-13)
    );
    // Anonymous MAP_SHARED ignores pgoff.
    let a = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_SHARED,
        0x99,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(mm.find_vma(a).unwrap().vm_pgoff, 0);
}

fn brk_mm() -> MmStruct {
    let mut mm = MmStruct::default();
    mm.vmas[0] = Some(VmArea {
        vm_start: 0x1000,
        vm_end: 0x2000,
        vm_flags: VM_READ | VM_WRITE | VM_MAYREAD | VM_MAYWRITE | VM_MAYEXEC,
        vm_pgoff: 1,
        vm_file: 0,
        allocated: true,
        unfaulted_anon: false,
    });
    mm.map_count = 1;
    mm.brk = 0x1800;
    mm.start_brk = 0x1000;
    mm
}

#[test]
fn do_brk_unaligned_growth_uses_aligned_oldbrk() {
    let mut mm = brk_mm();
    assert_eq!(do_brk(&mut mm, 0x3000, DEFAULT_MAX_MAP_COUNT), 0x3000);
    assert_eq!(mm.brk, 0x3000);
    assert_eq!(mm.vmas[0].unwrap().vm_end, 0x3000);

    let mut mm = brk_mm();
    assert_eq!(do_brk(&mut mm, 0x1800, DEFAULT_MAX_MAP_COUNT), 0x1800);
    assert_eq!(do_brk(&mut mm, 0x1fff, DEFAULT_MAX_MAP_COUNT), 0x1fff);
    assert_eq!(mm.brk, 0x1fff);
    assert_eq!(mm.vmas[0].unwrap().vm_end, 0x2000);
}

#[test]
fn brk_missing_shrink_mapping_keeps_raw_break() {
    let mut mm = brk_mm();
    mm.vmas[0] = None;
    mm.map_count = 0;
    assert_eq!(do_brk(&mut mm, 0x1000, DEFAULT_MAX_MAP_COUNT), 0x1800);
    assert_eq!(mm.brk, 0x1800);
    assert_eq!(mm.map_count, 0);
}

#[test]
fn brk_overlap_keeps_raw_break() {
    let mut mm = brk_mm();
    mm.vmas[1] = Some(VmArea {
        vm_start: 0x2000,
        vm_end: 0x3000,
        vm_pgoff: 2,
        ..mm.vmas[0].unwrap()
    });
    mm.map_count = 2;
    let before = mm.vmas;
    assert_eq!(do_brk(&mut mm, 0x3000, DEFAULT_MAX_MAP_COUNT), 0x1800);
    assert_eq!(mm.brk, 0x1800);
    assert_eq!(mm.vmas, before);
    assert_eq!(mm.map_count, 2);
}

#[test]
fn brk_shrink_across_hole_removes_only_intersecting_pages() {
    let mut mm = brk_mm();
    mm.brk = 0x3800;
    mm.vmas[1] = Some(VmArea {
        vm_start: 0x3000,
        vm_end: 0x4000,
        vm_pgoff: 3,
        ..mm.vmas[0].unwrap()
    });
    mm.map_count = 2;
    let first = mm.vmas[0];
    assert_eq!(do_brk(&mut mm, 0x1800, DEFAULT_MAX_MAP_COUNT), 0x1800);
    assert_eq!(mm.brk, 0x1800);
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.vmas[0], first);
    assert!(mm.find_vma(0x3000).is_none());
}

#[test]
fn brk_checks_raw_minimum_before_same_page_and_bounds_growth() {
    let mut empty = MmStruct::default();
    assert_eq!(do_brk(&mut empty, u64::MAX, DEFAULT_MAX_MAP_COUNT), 0);
    assert_eq!(empty.brk, 0);

    let mut mm = brk_mm();
    mm.start_brk = 0x1400;
    mm.task_size = 0x3000;
    let before = mm.vmas;
    for request in [0x13ff, 0x3001, u64::MAX] {
        assert_eq!(do_brk(&mut mm, request, DEFAULT_MAX_MAP_COUNT), 0x1800);
        assert_eq!(mm.brk, 0x1800);
        assert_eq!(mm.vmas, before);
    }
    assert_eq!(do_brk(&mut mm, 0x1400, DEFAULT_MAX_MAP_COUNT), 0x1400);
    assert_eq!(do_brk(&mut mm, 0x3000, DEFAULT_MAX_MAP_COUNT), 0x3000);
}

#[test]
fn brk_guard_depends_on_next_mapping() {
    for (start, flags, expected) in [
        (0x3000, VM_READ, 0x1800),
        (0x4000, VM_READ, 0x3000),
        (0x3000 + STACK_GUARD_GAP, VM_GROWSDOWN, 0x1800),
        (0x4000 + STACK_GUARD_GAP, VM_GROWSDOWN, 0x3000),
    ] {
        let mut mm = brk_mm();
        mm.vmas[1] = Some(VmArea {
            vm_start: start,
            vm_end: start + PAGE_SIZE,
            vm_flags: flags,
            vm_pgoff: start >> PAGE_SHIFT,
            ..mm.vmas[0].unwrap()
        });
        mm.map_count = 2;
        let next = mm.vmas[1];
        assert_eq!(do_brk(&mut mm, 0x3000, DEFAULT_MAX_MAP_COUNT), expected);
        assert_eq!(mm.brk, expected);
        assert_eq!(mm.vmas[0].unwrap().vm_end, page_align(expected));
        assert_eq!(mm.vmas[1], next);
    }
}

#[test]
fn do_brk_grow_extend_shrink() {
    let mut mm = MmStruct {
        start_brk: 0x1000_0000,
        brk: 0x1000_0000,
        ..Default::default()
    };
    // First growth creates the heap VMA.
    assert_eq!(
        do_brk(&mut mm, 0x1000_2000, DEFAULT_MAX_MAP_COUNT),
        0x1000_2000
    );
    let v = mm.find_vma(0x1000_0000).unwrap();
    assert_eq!(v.vm_end, 0x1000_2000);
    assert!(v.unfaulted_anon);
    assert_ne!(v.vm_flags & (VM_READ | VM_WRITE), 0);
    assert_eq!(mm.map_count, 1);
    // Further growth extends in place.
    assert_eq!(
        do_brk(&mut mm, 0x1000_4000, DEFAULT_MAX_MAP_COUNT),
        0x1000_4000
    );
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.find_vma(0x1000_0000).unwrap().vm_end, 0x1000_4000);
    // Shrink unmaps the tail.
    assert_eq!(
        do_brk(&mut mm, 0x1000_1000, DEFAULT_MAX_MAP_COUNT),
        0x1000_1000
    );
    assert_eq!(mm.find_vma(0x1000_0000).unwrap().vm_end, 0x1000_1000);
    assert_eq!(mm.brk, 0x1000_1000);
    // Shrink below the heap start: no VMA covers it, unchanged.
    assert_eq!(
        do_brk(&mut mm, 0x0fff_0000, DEFAULT_MAX_MAP_COUNT),
        0x1000_1000
    );
    // A downward-growing stack within STACK_GUARD_GAP blocks growth.
    let mut mm2 = MmStruct {
        start_brk: 0x1000_0000,
        brk: 0x1000_0000,
        ..Default::default()
    };
    let _ = do_mmap(
        &mut mm2,
        0,
        0x1001_0000,
        PAGE_SIZE,
        PROT_READ,
        MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS | MAP_GROWSDOWN,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_ne!(mm2.vmas[0].unwrap().vm_flags & VM_GROWSDOWN, 0);
    assert_eq!(
        do_brk(&mut mm2, 0x1000_2000, DEFAULT_MAX_MAP_COUNT),
        0x1000_0000
    );
    assert_eq!(mm2.brk, 0x1000_0000);
}

#[test]
fn do_mlock_unlock_accounting() {
    let mut mm = MmStruct::default();
    let a = do_mmap(
        &mut mm,
        0,
        0,
        0x4000,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    // Lock the middle page: splits into three.
    assert_eq!(
        do_mlock(&mut mm, a + PAGE_SIZE, PAGE_SIZE, true, 64, false, true),
        Ok(())
    );
    assert_eq!(mm.map_count, 3);
    assert_eq!(mm.locked_vm, 1);
    assert_ne!(mm.find_vma(a + PAGE_SIZE).unwrap().vm_flags & VM_LOCKED, 0);
    assert_eq!(mm.find_vma(a).unwrap().vm_flags & VM_LOCKED, 0);
    // Re-locking the same page: no double count.
    assert_eq!(
        do_mlock(&mut mm, a + PAGE_SIZE, PAGE_SIZE, true, 64, false, true),
        Ok(())
    );
    assert_eq!(mm.locked_vm, 1);
    // Unlocking it releases the accounting.
    assert_eq!(
        do_munlock(&mut mm, a + PAGE_SIZE, PAGE_SIZE, 64, false, true),
        Ok(())
    );
    assert_eq!(mm.locked_vm, 0);
    assert_eq!(mm.find_vma(a + PAGE_SIZE).unwrap().vm_flags & VM_LOCKED, 0);
    // Unaligned start rounds down, len rounds up.
    assert_eq!(
        do_mlock(&mut mm, a + PAGE_SIZE + 1, 1, true, 64, false, true),
        Ok(())
    );
    assert_eq!(mm.locked_vm, 1);
    // Re-locking the whole range over a tight
    // limit discounts the already-locked page.
    assert_eq!(do_mlock(&mut mm, a, 0x4000, true, 4, false, true), Ok(()));
    assert_eq!(mm.locked_vm, 4);
    // Fresh mm: 4 pages over a 2-page limit fails.
    let mut mm2 = MmStruct::default();
    let b = do_mmap(
        &mut mm2,
        0,
        0,
        0x4000,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(
        do_mlock(&mut mm2, b, 0x4000, true, 2, false, true),
        Err(-12)
    );
    // CAP_IPC_LOCK bypasses the limit.
    assert_eq!(do_mlock(&mut mm2, b, 0x4000, true, 2, true, true), Ok(()));
    assert_eq!(mm2.locked_vm, 4);
    // can_do_mlock false: -EPERM.
    assert_eq!(
        do_mlock(&mut mm2, b, PAGE_SIZE, true, 64, false, false),
        Err(-1)
    );
}

#[test]
fn mmap_region_merges_adjacent() {
    let mut mm = MmStruct::default();
    // Two adjacent anonymous mappings with the
    // same flags and contiguous pgoff merge.
    let a = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        1,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    let b = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(b + PAGE_SIZE, a);
    assert_eq!(mm.map_count, 1);
    let merged = mm.find_vma(b).unwrap();
    assert_eq!(merged.vm_start, b);
    assert_eq!(merged.vm_end, a + PAGE_SIZE);
    // Private anonymous offsets follow the address even for unrelated inputs.
    let mut mm2 = MmStruct::default();
    let x = do_mmap(
        &mut mm2,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    let y = do_mmap(
        &mut mm2,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        5,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(y + PAGE_SIZE, x);
    assert_eq!(mm2.map_count, 1);
    assert_eq!(mm2.find_vma(y).unwrap().vm_pgoff, y >> PAGE_SHIFT);
    // A gap in file offsets prevents merging.
    let mut files = MmStruct::default();
    let file = FileMap {
        f_mode: FMODE_READ,
        can_mmap: true,
        ..Default::default()
    };
    for offset in [0, 5] {
        do_mmap_file(
            &mut files,
            7,
            0,
            PAGE_SIZE,
            PROT_READ,
            MAP_PRIVATE,
            offset,
            DEFAULT_MAX_MAP_COUNT,
            false,
            &file,
        )
        .unwrap();
    }
    assert_eq!(files.map_count, 2);
    // Different prot prevents merging.
    let mut mm3 = MmStruct::default();
    let u = do_mmap(
        &mut mm3,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    let w = do_mmap(
        &mut mm3,
        0,
        0,
        PAGE_SIZE,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        1,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(w + PAGE_SIZE, u);
    assert_eq!(mm3.map_count, 2);
    // Filling a gap between two mergeable VMAs
    // merges both sides into one.
    let mut mm4 = MmStruct::default();
    let p = do_mmap(
        &mut mm4,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    let q = do_mmap(
        &mut mm4,
        0,
        p + 2 * PAGE_SIZE,
        PAGE_SIZE,
        PROT_READ,
        MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS,
        2,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(q, p + 2 * PAGE_SIZE);
    assert_eq!(mm4.map_count, 2);
    // Hint the gap between them (top-down would
    // otherwise take the space above `q`).
    let mid = do_mmap(
        &mut mm4,
        0,
        p + PAGE_SIZE,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        1,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(mid, p + PAGE_SIZE);
    assert_eq!(mm4.map_count, 1);
    assert_eq!(mm4.find_vma(p).unwrap().vm_end, p + 3 * PAGE_SIZE);
}

#[test]
fn flag_changes_remerge_adjacent_vmas() {
    // mprotect: split the middle page, then
    // restore its prot: back to one VMA.
    let mut mm = MmStruct::default();
    let a = do_mmap(
        &mut mm,
        0,
        0,
        0x4000,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(
        do_mprotect(&mut mm, a + PAGE_SIZE, PAGE_SIZE, PROT_READ, false),
        Ok(())
    );
    assert_eq!(mm.map_count, 3);
    assert_eq!(
        do_mprotect(
            &mut mm,
            a + PAGE_SIZE,
            PAGE_SIZE,
            PROT_READ | PROT_WRITE,
            false
        ),
        Ok(())
    );
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.find_vma(a).unwrap().vm_end, a + 0x4000);
    // mlock: lock the middle page, then the
    // whole range: one locked VMA.
    assert_eq!(
        do_mlock(&mut mm, a + PAGE_SIZE, PAGE_SIZE, true, 64, false, true),
        Ok(())
    );
    assert_eq!(mm.map_count, 3);
    assert_eq!(do_mlock(&mut mm, a, 0x4000, true, 64, false, true), Ok(()));
    assert_eq!(mm.map_count, 1);
    assert_eq!(mm.locked_vm, 4);
    // madvise: SEQ on every split piece merges.
    let mut mm2 = MmStruct::default();
    let b = do_mmap(
        &mut mm2,
        0,
        0,
        0x4000,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(
        do_mprotect(
            &mut mm2,
            b + PAGE_SIZE,
            PAGE_SIZE,
            PROT_READ | PROT_WRITE,
            false
        ),
        Ok(())
    );
    assert_eq!(mm2.map_count, 3);
    assert_eq!(do_madvise(&mut mm2, b, 0x4000, MADV_SEQUENTIAL), Ok(()));
    // The middle piece keeps its distinct prot,
    // so only the outer pieces are still split.
    assert_eq!(mm2.map_count, 3);
    assert_eq!(
        do_mprotect(&mut mm2, b + PAGE_SIZE, PAGE_SIZE, PROT_READ, false),
        Ok(())
    );
    assert_eq!(mm2.map_count, 1);
}

#[test]
fn remap_file_pages_emulation() {
    let rw = FileMap {
        f_mode: FMODE_READ | FMODE_WRITE,
        can_mmap: true,
        ..Default::default()
    };
    let mut mm = MmStruct::default();
    let a = do_mmap_file(
        &mut mm,
        7,
        0,
        0x4000,
        PROT_READ | PROT_WRITE,
        MAP_SHARED,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
        &rw,
    )
    .unwrap();
    // Re-map the first two pages at pgoff 0x40.
    assert_eq!(
        remap_file_pages(&mut mm, a, 0x2000, 0, 0x40, 0, DEFAULT_MAX_MAP_COUNT),
        Ok(())
    );
    assert_eq!(mm.find_vma(a).unwrap().vm_pgoff, 0x40);
    assert_eq!(mm.find_vma(a).unwrap().vm_flags & VM_SHARED, VM_SHARED);
    assert_eq!(mm.find_vma(a + 0x2000).unwrap().vm_pgoff, 2);
    // Non-zero prot: -EINVAL.
    assert_eq!(
        remap_file_pages(
            &mut mm,
            a,
            PAGE_SIZE,
            PROT_READ,
            0,
            0,
            DEFAULT_MAX_MAP_COUNT
        ),
        Err(-22)
    );
    // Private VMA: -EINVAL.
    let p = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(
        remap_file_pages(&mut mm, p, PAGE_SIZE, 0, 0, 0, DEFAULT_MAX_MAP_COUNT),
        Err(-22)
    );
    // Anonymous shared VMA: -EINVAL.
    let s = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_SHARED,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(
        remap_file_pages(&mut mm, s, PAGE_SIZE, 0, 0, 0, DEFAULT_MAX_MAP_COUNT),
        Err(-22)
    );
    // Zero size: -EINVAL.
    assert_eq!(
        remap_file_pages(&mut mm, a, 0, 0, 0, 0, DEFAULT_MAX_MAP_COUNT),
        Err(-22)
    );
}

#[test]
fn map_32bit_bottom_up() {
    let mut mm = MmStruct::default();
    // MAP_32BIT lands in the 32-bit window,
    // bottom-up from 0x40000000.
    let a = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_32BIT | MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(a, MAP_32BIT_BEGIN);
    let b = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_32BIT | MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(b, a + PAGE_SIZE);
    // A regular mapping is top-down from mmap_base.
    let c = do_mmap(
        &mut mm,
        0,
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(c + PAGE_SIZE, mm.mmap_base);
    // A mapping that would exceed the window fails.
    let mut mm2 = MmStruct {
        ..Default::default()
    };
    // Occupy the whole window start with a fixed mapping.
    let _ = do_mmap(
        &mut mm2,
        0,
        MAP_32BIT_BEGIN,
        0x4000_0000,
        PROT_READ,
        MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(
        do_mmap(
            &mut mm2,
            0,
            0,
            PAGE_SIZE,
            PROT_READ,
            MAP_32BIT | MAP_PRIVATE | MAP_ANONYMOUS,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false
        ),
        Err(-12)
    );
}

#[test]
fn map_above4g_low_limit() {
    let mut mm = MmStruct::default();
    // A low hint must not pull a MAP_ABOVE4G
    // mapping below 4 GiB.
    let a = do_mmap(
        &mut mm,
        0,
        0x1000,
        PAGE_SIZE,
        PROT_READ,
        MAP_ABOVE4G | MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert!(a >= SZ_4G);
    // A hint already above 4 GiB is honored.
    let b = do_mmap(
        &mut mm,
        0,
        0x0020_0000_0000,
        PAGE_SIZE,
        PROT_READ,
        MAP_ABOVE4G | MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(b, 0x0020_0000_0000);
}

#[test]
fn hint_failure_falls_back_to_topdown() {
    let mut mm = MmStruct::default();
    // Occupy the low hint region completely.
    let _ = do_mmap(
        &mut mm,
        0,
        0x1000,
        0x1000,
        PROT_READ,
        MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    // A hint inside the occupied page falls
    // back to the top-down gap.
    let a = do_mmap(
        &mut mm,
        0,
        0x1000,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(a + PAGE_SIZE, mm.mmap_base);
    // A hint past task_size also falls back.
    let task_size = mm.task_size;
    let mmap_base = mm.mmap_base;
    let b = do_mmap(
        &mut mm,
        0,
        task_size,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE | MAP_ANONYMOUS,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(b + PAGE_SIZE, mmap_base - PAGE_SIZE);
}

#[test]
fn vm_mmap_offset_gates() {
    let mut mm = MmStruct::default();
    // Byte offset form: pgoff = offset >> PAGE_SHIFT.
    let a = vm_mmap(
        &mut mm,
        Some((
            7,
            &FileMap {
                f_mode: FMODE_READ,
                can_mmap: true,
                ..Default::default()
            },
        )),
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE,
        0x20_000,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(mm.find_vma(a).unwrap().vm_pgoff, 0x20);
    let start = do_mmap_file(
        &mut mm,
        7,
        0,
        3 * PAGE_SIZE,
        PROT_READ,
        MAP_PRIVATE,
        0x10,
        DEFAULT_MAX_MAP_COUNT,
        false,
        &FileMap {
            f_mode: FMODE_READ,
            can_mmap: true,
            ..Default::default()
        },
    )
    .unwrap();
    do_munmap(&mut mm, start, PAGE_SIZE).unwrap();
    assert_eq!(mm.find_vma(start + PAGE_SIZE).unwrap().vm_pgoff, 0x11);
    // Unaligned offset: -EINVAL.
    assert_eq!(
        vm_mmap(
            &mut mm,
            None,
            0,
            PAGE_SIZE,
            PROT_READ,
            MAP_PRIVATE | MAP_ANONYMOUS,
            0x1001,
            DEFAULT_MAX_MAP_COUNT,
            false
        ),
        Err(-22)
    );
    // Offset + PAGE_ALIGN(len) overflow: -EINVAL.
    assert_eq!(
        vm_mmap(
            &mut mm,
            None,
            0,
            PAGE_SIZE,
            PROT_READ,
            MAP_PRIVATE | MAP_ANONYMOUS,
            u64::MAX - 0xfff,
            DEFAULT_MAX_MAP_COUNT,
            false
        ),
        Err(-22)
    );
    // File form runs the file legs.
    let rw = FileMap {
        f_mode: FMODE_READ | FMODE_WRITE,
        can_mmap: true,
        ..Default::default()
    };
    let f = vm_mmap(
        &mut mm,
        Some((7, &rw)),
        0,
        PAGE_SIZE,
        PROT_READ,
        MAP_SHARED,
        0,
        DEFAULT_MAX_MAP_COUNT,
        false,
    )
    .unwrap();
    assert_eq!(mm.find_vma(f).unwrap().vm_file, 7);
}

#[test]
fn vma_table_exhaustion_is_enomem() {
    // The model's 64-entry VMA array (upstream
    // uses a dynamic Maple Tree; this is a
    // recorded model bound, not behavior).
    let mut mm = MmStruct::default();
    for i in 0..MAX_VMAS {
        let addr = 0x1000_0000u64 + (i as u64) * 2 * PAGE_SIZE;
        assert!(do_mmap(
            &mut mm,
            0,
            addr,
            PAGE_SIZE,
            PROT_READ,
            MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false
        )
        .is_ok());
    }
    assert_eq!(mm.map_count, MAX_VMAS);
    let overflow = 0x1000_0000u64 + (MAX_VMAS as u64) * 2 * PAGE_SIZE;
    assert_eq!(
        do_mmap(
            &mut mm,
            0,
            overflow,
            PAGE_SIZE,
            PROT_READ,
            MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS,
            0,
            DEFAULT_MAX_MAP_COUNT,
            false
        ),
        Err(-12)
    );
}

#[test]
fn flag_translation() {
    let flags = vm_flags_from(
        PROT_READ | PROT_EXEC,
        MAP_SHARED | MAP_NORESERVE | MAP_HUGETLB,
    );
    assert_ne!(flags & VM_READ, 0);
    assert_ne!(flags & VM_EXEC, 0);
    assert_eq!(flags & VM_WRITE, 0);
    assert_ne!(flags & VM_SHARED, 0);
    assert_ne!(flags & VM_MAYSHARE, 0);
    assert_ne!(flags & VM_NORESERVE, 0);
    assert_ne!(flags & VM_HUGETLB, 0);
    assert_eq!(vm_flags_from(PROT_READ, MAP_PRIVATE) & VM_NORESERVE, 0);
    assert_ne!(flags & VM_MAY_ACCESS, 0);
}

#[test]
fn madvise_remove_punches_file_bytes_without_unmapping_or_leaking_a_reference() {
    use fs_core::{
        dentry::DentryTable, inode::InodeTable, mount::Path, open::FileTable,
        superblock::FileSystemRegistry, NIL, S_IFREG,
    };
    let mut registry = FileSystemRegistry::default();
    let mut inodes = InodeTable::default();
    let mut dentries = DentryTable::default();
    let mut files = FileTable::default();
    let sb = registry.sget(b"ramfs", 0, |_| {}).unwrap();
    registry.get_mut(sb).unwrap().s_maxbytes = 1 << 40;
    let ino = inodes.new_inode(sb).unwrap();
    inodes.get_mut(ino).unwrap().i_mode = S_IFREG | 0o644;
    let dentry = dentries.d_alloc(NIL, b"punch").unwrap();
    dentries.d_instantiate(dentry, ino);
    let slot = files.alloc_empty_file(0).unwrap();
    let file = files.get_mut(slot).unwrap();
    file.f_path = Path { mnt: 0, dentry };
    file.f_mode = fs_core::FMODE_WRITE | fs_core::FMODE_CAN_WRITE;
    let mut mm = MmStruct::default();
    let shared = VM_SHARED | VM_MAYWRITE;
    let base = 0x10000;
    mmap_region(&mut mm, base, base + 3 * PAGE_SIZE, shared, 2, 42).unwrap();
    let before = mm.vmas;
    let start = base + PAGE_SIZE;
    assert_eq!(do_madvise(&mut mm, start, 1, MADV_REMOVE), Err(-95));
    let mut contents = vec![0x35; 5 * PAGE_SIZE as usize];
    for error in [-5, 0] {
        let mut calls = 0;
        let mut ctx = MadviseFiles {
            registry: &registry,
            dentries: &dentries,
            inodes: &inodes,
            files: &mut files,
            resolve: &|handle| (handle == 42).then_some(slot),
            fallocate: &mut |file, mode, off, len| {
                assert_eq!((file, mode, off, len), (slot, 3, 0x3000, 0x1000));
                calls += 1;
                if error == 0 {
                    contents[off as usize..(off + len) as usize].fill(0);
                }
                error
            },
        };
        assert_eq!(
            do_madvise_with_files(&mut mm, start, 1, MADV_REMOVE, Some(&mut ctx)),
            if error == 0 { Ok(()) } else { Err(error) }
        );
        assert_eq!(calls, 1);
        assert_eq!(files.get(slot).unwrap().count, 1);
        assert_eq!(mm.vmas, before);
        for (index, byte) in contents.iter().enumerate() {
            assert_eq!(
                *byte,
                if error == 0 && (0x3000..0x4000).contains(&index) {
                    0
                } else {
                    0x35
                }
            );
        }
    }

    for (flags, handle, error) in [
        (VM_LOCKED | shared, 42, -22),
        (VM_MAYWRITE, 42, -13),
        (VM_SHARED, 42, -13),
        (shared, 99, -22),
    ] {
        let mut mm = MmStruct::default();
        mmap_region(&mut mm, base, base + PAGE_SIZE, flags, 0, handle).unwrap();
        let before = mm.vmas;
        let mut ctx = MadviseFiles {
            registry: &registry,
            dentries: &dentries,
            inodes: &inodes,
            files: &mut files,
            resolve: &|id| (id == 42).then_some(slot),
            fallocate: &mut |_, _, _, _| panic!("unexpected punch"),
        };
        assert_eq!(
            do_madvise_with_files(&mut mm, base, PAGE_SIZE, MADV_REMOVE, Some(&mut ctx)),
            Err(error)
        );
        assert_eq!(mm.vmas, before);
        assert_eq!(files.get(slot).unwrap().count, 1);
    }
}
