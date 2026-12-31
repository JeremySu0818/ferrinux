use arch_x86_mm::*;

fn huge_pd() -> [u64; 512] {
    let mut pd = [0u64; 512];
    for (i, slot) in pd.iter_mut().enumerate() {
        *slot = ((i as u64) << PMD_SHIFT) | PTE_PRESENT | PTE_RW | PTE_USER | PTE_PS;
    }
    pd
}

#[test]
fn free_init_pages_range_aligns_and_empties() {
    assert_eq!(
        free_init_pages_range(0x1000, 0x2000),
        Some((0x1000, 0x2000))
    );
    assert_eq!(free_init_pages_range(0x1001, 0x2000), None);
    assert_eq!(free_init_pages_range(0x1000, 0x1000), None);
    assert_eq!(free_init_pages_range(0x1001, 0x1fff), None);
}

#[test]
fn split_converts_huge_to_4k() {
    let mut pd = huge_pd();
    let mut new_pd = [0u64; 512];
    let ok = split_pd_entry(&mut pd, 8, &mut new_pd, 0x1234000, |phys| {
        let mut f = PTE_RW | PTE_USER;
        if phys >= 0x1001000 {
            f |= PTE_NX;
        }
        f
    });
    assert!(ok);
    assert_eq!(pd[8], 0x1234000 | 0x7);
    assert_eq!(new_pd[0], 0x1000000 | 0x7); // RW|US, no NX
    assert_eq!(new_pd[1], 0x1001000 | 0x7 | PTE_NX);
    assert_eq!(new_pd[511], 0x11ff000 | 0x7 | PTE_NX);
    // Non-huge entry is rejected.
    let mut new_pd2 = [0u64; 512];
    assert!(!split_pd_entry(&mut pd, 8, &mut new_pd2, 0x999000, |_| 0x7));
}

#[test]
fn split_drops_accessed_dirty_bits() {
    // Boot-time huge entries accumulate A/D (bits
    // 5,6): 0x1e3. The installed non-leaf entry must
    // carry only P|RW|US (+NX if set).
    let mut pd = huge_pd();
    pd[8] |= 0x60;
    let mut new_pd = [0u64; 512];
    assert!(split_pd_entry(&mut pd, 8, &mut new_pd, 0x1234000, |_| 0x7));
    assert_eq!(pd[8], 0x1234000 | 0x7);
}

#[test]
fn mark_rodata_ro_protects_and_counts() {
    let mut pd = huge_pd();
    let mut pds = [[0u64; 512]; 2];
    let ext = RodataExtents {
        text_start: 0x1000000,
        text_end: 0x10f4f50,
        rodata_start: 0x10f50b0,
        rodata_end: 0x110f690,
        data_start: 0x110f690,
        image_end: 0x13e0980,
    };
    let r = mark_rodata_ro(&mut pd, &mut pds, &[0x12ee000, 0x1251000], &ext, &[]);
    assert_eq!(r.protect_kb, (0x1110000 - 0x1000000) >> 10);
    assert_eq!(r.text_rodata_gap, None);
    assert_eq!(r.rodata_data_gap, None);
    // Text page: RO (no RW), no NX. Data page: RW + NX.
    assert_eq!(pds[0][0] & PTE_RW, 0);
    assert_eq!(pds[0][0] & PTE_NX, 0);
    assert_eq!(pds[0][256] & PTE_RW, 0); // 0x1100000 rodata: RO
    assert_eq!(pds[0][256] & PTE_NX, PTE_NX);
    assert_eq!(pds[1][0] & PTE_RW, PTE_RW); // 0x1200000 data: RW+NX
    assert_eq!(pds[1][0] & PTE_NX, PTE_NX);
}

#[test]
fn split_count_covers_image_pmds() {
    let ext = RodataExtents {
        text_start: 0x1000000,
        text_end: 0x10f4f50,
        rodata_start: 0x10f50b0,
        rodata_end: 0x110f690,
        data_start: 0x110f690,
        image_end: 0x13e0980,
    };
    // PD[8] (0x1000000..0x1200000) and PD[9].
    assert_eq!(split_count(&ext), 2);
    // The contiguous image has no freeable gaps.
    assert_eq!(rodata_gap_extents(&ext), (None, None));
}

#[test]
fn mark_rodata_ro_excludes_working_pages_from_nx() {
    let mut pd = huge_pd();
    let mut pds = [[0u64; 512]; 1];
    let ext = RodataExtents {
        text_start: 0x1000000,
        text_end: 0x10f5000,
        rodata_start: 0x10f5000,
        rodata_end: 0x110f690,
        data_start: 0x110f690,
        image_end: 0x11fffff,
    };
    // Exclude the last 16 pages of PD[8] (a stack
    // region): they must stay executable-flag-clear
    // (NX absent) while neighbours get NX.
    let _ = mark_rodata_ro(
        &mut pd,
        &mut pds,
        &[0x12ee000],
        &ext,
        &[(0x11fe000, 0x1200000)],
    );
    assert_eq!(pds[0][511] & PTE_NX, 0);
    assert_eq!(pds[0][510] & PTE_NX, 0);
    assert_eq!(pds[0][400] & PTE_NX, PTE_NX);
}

#[test]
fn check_w_x_counts_only_rw_without_nx() {
    let mut pd = huge_pd();
    assert_eq!(check_w_x(&pd, &[None; 512]), 512);
    let ext = RodataExtents {
        text_start: 0x1000000,
        text_end: 0x10f5000,
        rodata_start: 0x10f5000,
        rodata_end: 0x110f690,
        data_start: 0x110f690,
        image_end: 0x11fffff,
    };
    let mut pd_arr = [[0u64; 512]; 1];
    let _ = mark_rodata_ro(&mut pd, &mut pd_arr, &[0x12ee000], &ext, &[]);
    let mut tables: [Option<&[u64; 512]>; 512] = [None; 512];
    tables[8] = Some(&pd_arr[0]);
    // PD[8] split: text pages RO (no W+X), rodata/data NX.
    assert_eq!(check_w_x(&pd, &tables), 511);
}

#[test]
fn nx_remaining_huge_pages_marks_only_present_huge_entries() {
    let mut pd = huge_pd();
    pd[0] &= !PTE_PRESENT;
    pd[1] &= !PTE_PS;
    let original = pd;

    nx_remaining_huge_pages(&mut pd);

    assert_eq!(pd[0], original[0], "non-present entries stay unchanged");
    assert_eq!(pd[1], original[1], "non-leaf entries stay unchanged");
    for entry in &pd[2..] {
        assert_ne!(*entry & PTE_NX, 0);
    }
    assert_eq!(check_w_x(&pd, &[None; 512]), 0);
}

use arch_x86_mm::init::{Frames, InitMm, MapError, Page};

#[derive(Default)]
struct TestFrames {
    limit: Option<usize>,
    live: std::collections::BTreeSet<usize>,
}

impl Frames for TestFrames {
    fn allocate(&mut self) -> Option<&'static mut Page> {
        if self.limit == Some(self.live.len()) {
            return None;
        }
        let ptr = Box::into_raw(Box::new(Page([u64::MAX; 512])));
        assert!(self.live.insert(ptr as usize));
        // SAFETY: Box just transferred this fresh frame.
        Some(unsafe { &mut *ptr })
    }

    unsafe fn release(&mut self, page: &'static mut Page) {
        let ptr = page as *mut Page;
        assert!(self.live.remove(&(ptr as usize)));
        // SAFETY: the tree returned the unique Box allocation exactly once.
        unsafe { drop(Box::from_raw(ptr)) };
    }
}

#[test]
fn init_user_copy_stays_inside_one_mapped_pmd() {
    let mut frames = TestFrames::default();
    let mut mm = InitMm::new(&mut frames).unwrap();
    for start in [0x200000, 0xfe00000] {
        for page in (start..start + 0x200000).step_by(4096) {
            mm.map(page, &[], true, false, true).unwrap();
        }
    }
    let init_user_range = |addr, len| mm.permits(addr, len, false);
    for start in [0x200000, 0xfe00000] {
        assert!(init_user_range(start, 0x200000));
        assert!(init_user_range(start + 1, 56));
        assert!(!init_user_range(start - 1, 2));
        assert!(!init_user_range(start + 0x1fffff, 2));
        assert!(!init_user_range(start, usize::MAX));
    }
    assert!(!init_user_range(0, 1));
    assert!(init_user_range(0, 0));
    assert!(!init_user_range(usize::MAX, 2));
}

#[test]
fn access_ok_checks_user_limit_and_overflow_without_mapping() {
    assert!(access_ok(1, 16));
    assert!(access_ok(0, 0));
    assert!(access_ok(USER_PTR_MAX, 0));
    assert!(access_ok(USER_PTR_MAX - 16, 16));
    assert!(!access_ok(USER_PTR_MAX - 15, 16));
    assert!(!access_ok(USER_PTR_MAX, 1));
    assert!(!access_ok(USER_PTR_MAX - 15, 17));
    assert!(!access_ok(usize::MAX - 15, 16));
    assert!(!access_ok(usize::MAX, 0));
}

#[test]
fn sparse_user_pages_follow_leaf_permissions_and_replacement() {
    let mut frames = TestFrames::default();
    {
        let mut mm = InitMm::new(&mut frames).unwrap();
        mm.share_pmd(0x1000000, PTE_PRESENT | PTE_RW | PTE_PS)
            .unwrap();
        assert_eq!(
            mm.map(0x1001000, &[], true, false, true),
            Err(MapError::Conflict)
        );
        assert!(!mm.permits(0x1000000, 1, false));
        assert_eq!(
            mm.map(USER_PTR_MAX, &[], true, false, true),
            Err(MapError::Invalid)
        );
        mm.map(0x3ff000, &[1], true, false, true).unwrap();
        mm.map(0x401000, &[2], false, true, true).unwrap();
        assert!(mm.permits(0x401000, 4096, false));
        assert!(!mm.permits(0x401000, 1, true));
        assert!(!mm.permits(0x3fffff, 2, false));
        mm.map(0x400000, &[], true, false, true).unwrap();
        assert!(mm.permits(0x3fffff, 2, true));
        assert!(!mm.permits(0x3fffff, 4098, true));
        mm.map(0x401000, &[], false, false, false).unwrap();
        assert!(!mm.permits(0x401000, 1, false));
        mm.map(USER_PTR_MAX - 4096, &[], true, false, true).unwrap();
        assert!(mm.permits(USER_PTR_MAX - 1, 1, true));
        assert!(!mm.permits(USER_PTR_MAX - 1, 2, true));
    }
    assert!(frames.live.is_empty());
}

#[test]
fn rollback_frees_only_private_frames_at_each_allocation_failure() {
    for limit in 0..9 {
        let mut frames = TestFrames {
            limit: Some(limit),
            ..Default::default()
        };
        let attempt = |frames: &mut TestFrames| {
            let mut mm = InitMm::new(frames)?;
            mm.map(0x401000, &[0xff; 4096], false, true, true)?;
            mm.map(USER_PTR_MAX - 4096, &[], true, false, true)
        };
        assert_eq!(attempt(&mut frames), Err(MapError::NoMemory));
        assert!(frames.live.is_empty());
        frames.limit = None;
        attempt(&mut frames).unwrap();
        assert!(frames.live.is_empty());
    }
}

#[test]
fn published_alias_shares_only_validated_pages_and_preserves_nx() {
    let mut frames = TestFrames::default();
    let mut upper = [0; 256];
    let mut mm = InitMm::new(&mut frames).unwrap();
    mm.map(0x401000, &[0xaa; 4096], true, false, true).unwrap();
    mm.map(0x401000, &[1, 2, 3], false, true, true).unwrap();
    mm.map(0x402000, &[], true, false, true).unwrap();
    let root = mm.publish(&mut upper);
    assert_eq!(
        upper[0] & (PTE_USER | PTE_NX | PTE_PRESENT),
        PTE_NX | PTE_PRESENT
    );
    assert!(upper[1..].iter().all(|&e| e == 0));
    // SAFETY: published tables belong to this test until explicit teardown.
    let table = |e: u64| {
        let addr = (e & 0x000f_ffff_ffff_f000) as usize;
        assert!(frames.live.contains(&addr));
        // SAFETY: the live Box is initialized and no frame is being mutated.
        unsafe { &(*(addr as *const Page)).0 }
    };
    assert_eq!(table(root)[0] & !PTE_USER, upper[0] & !PTE_NX);
    let leaves = table(table(table(upper[0])[0])[2]);
    assert_eq!(leaves[0], 0);
    assert_eq!(leaves[1] & (PTE_NX | PTE_RW | PTE_USER), PTE_USER);
    assert_eq!(leaves[2] & (PTE_NX | PTE_RW), PTE_NX | PTE_RW);
    assert_eq!(
        table(leaves[1])[0],
        u64::from_ne_bytes([1, 2, 3, 0, 0, 0, 0, 0])
    );
    assert!(table(leaves[1])[1..].iter().all(|&word| word == 0));
    for addr in frames.live {
        // SAFETY: no page walker or borrow survives. Each registered Box
        // was leaked exactly once by TestFrames and the set is unique.
        unsafe { drop(Box::from_raw(addr as *mut Page)) };
    }
}
