use arch_x86_mm::direct_map::*;
use arch_x86_mm::init::MapError;
use arch_x86_mm::{PMD_SHIFT, PMD_SIZE, PTE_PS, PTE_RW};
use std::collections::BTreeMap;

struct TestMemory {
    pages: BTreeMap<u64, Box<[u64; 512]>>,
    next: u64,
    allocations: usize,
    fail_after: Option<usize>,
}

impl TestMemory {
    fn new(root: u64) -> Self {
        let mut pages = BTreeMap::new();
        pages.insert(root, Box::new([0; 512]));
        Self {
            pages,
            next: root + 0xf000,
            allocations: 0,
            fail_after: None,
        }
    }

    fn page(&self, physical: u64) -> &[u64; 512] {
        self.pages.get(&physical).expect("live test page")
    }

    fn fail_after(&mut self, allocations: usize) {
        self.fail_after = Some(allocations);
    }

    fn allow_allocations(&mut self) {
        self.fail_after = None;
    }
}

impl EarlyPageTableMemory for TestMemory {
    fn allocate(&mut self, pages: usize) -> Result<u64, MapError> {
        if pages == 0 {
            return Err(MapError::Invalid);
        }
        if self
            .fail_after
            .is_some_and(|limit| self.allocations >= limit)
        {
            return Err(MapError::NoMemory);
        }
        let physical = self.next;
        self.next = self
            .next
            .checked_add((pages as u64) * PAGE_SIZE)
            .ok_or(MapError::Invalid)?;
        for offset in 0..pages {
            let address = physical + (offset as u64) * PAGE_SIZE;
            if self.pages.insert(address, Box::new([0; 512])).is_some() {
                return Err(MapError::Conflict);
            }
        }
        self.allocations += pages;
        Ok(physical)
    }

    fn read(&self, physical: u64, index: usize) -> u64 {
        assert!(index < 512);
        self.page(physical)[index]
    }

    fn write(&mut self, physical: u64, index: usize, value: u64) {
        assert!(index < 512);
        self.pages.get_mut(&physical).expect("writable test page")[index] = value;
    }
}

const ROOT: u64 = 0x1000;
const ALWAYS: fn(u64, u64) -> bool = |_, _| true;
const NEVER_MEMORY: fn(u64, u64) -> bool = |_, _| false;

fn direct_map<'a>(
    memory: &'a mut TestMemory,
    mapped: &'a mut MappedRanges,
    mask: u32,
) -> DirectMap<'a, TestMemory> {
    DirectMap::new(memory, ROOT, PAGE_OFFSET_BASE_L4, mask, false, mapped).unwrap()
}

#[test]
fn large_page_chain_has_pinned_flags_and_no_pte_allocation() {
    let mut memory = TestMemory::new(ROOT);
    let mut mapped = MappedRanges::new();
    let end = 2 * PMD_SIZE;
    let ret = direct_map(&mut memory, &mut mapped, PAGE_SIZE_2M)
        .init_memory_mapping(0, end, PAGE_KERNEL, ALWAYS, ALWAYS)
        .unwrap();

    assert_eq!(ret, end >> PAGE_SHIFT);
    assert_eq!(memory.allocations, 2, "one PUD and one PMD table");
    let pgd = memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4, PGDIR_SHIFT)];
    let pud_address = pgd & ADDR_MASK;
    assert_eq!(pgd & TABLE_FLAGS, TABLE_FLAGS);
    let pud = memory.page(pud_address);
    let pmd_address = pud[0] & ADDR_MASK;
    assert_eq!(pud[0] & TABLE_FLAGS, TABLE_FLAGS);
    let pmd = memory.page(pmd_address);
    assert_eq!(pmd[0], PAGE_KERNEL_LARGE);
    assert_eq!(pmd[1], (PMD_SIZE) | PAGE_KERNEL_LARGE);
    assert_eq!(pmd[2], 0);
    assert!(mapped.contains(0, end >> PAGE_SHIFT));
    assert_eq!(mapped.max_pfn(), end >> PAGE_SHIFT);
    assert_eq!(mapped.max_low_pfn(), end >> PAGE_SHIFT);
}

#[test]
fn small_mapping_above_4g_uses_full_width_addresses() {
    let mut memory = TestMemory::new(ROOT);
    let mut mapped = MappedRanges::new();
    let start = 0x1_0000_1000u64;
    let end = start + 2 * PAGE_SIZE;
    let ret = direct_map(&mut memory, &mut mapped, 0)
        .init_memory_mapping(start, end, PAGE_KERNEL, ALWAYS, ALWAYS)
        .unwrap();
    assert_eq!(ret, end >> PAGE_SHIFT);
    assert_eq!(memory.allocations, 3, "PUD, PMD and PTE tables");

    let pgd = memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4, PGDIR_SHIFT)];
    let pud = memory.page(pgd & ADDR_MASK);
    let pud_index = index_for_test(PAGE_OFFSET_BASE_L4 + start, PUD_SHIFT);
    let pmd = memory.page(pud[pud_index] & ADDR_MASK);
    let pmd_index = index_for_test(PAGE_OFFSET_BASE_L4 + start, PMD_SHIFT);
    let pte = memory.page(pmd[pmd_index] & ADDR_MASK);
    let pte_index = index_for_test(PAGE_OFFSET_BASE_L4 + start, PAGE_SHIFT);
    assert_eq!(pte[pte_index], start | PAGE_KERNEL);
    assert_eq!(pte[pte_index + 1], (start + PAGE_SIZE) | PAGE_KERNEL);
    assert!(mapped.contains(start >> PAGE_SHIFT, end >> PAGE_SHIFT));
}

#[test]
fn existing_huge_pmd_is_split_with_preserved_permissions() {
    let mut memory = TestMemory::new(ROOT);
    let mut mapped = MappedRanges::new();
    let end = PMD_SIZE;
    direct_map(&mut memory, &mut mapped, PAGE_SIZE_2M)
        .init_memory_mapping(0, end, PAGE_KERNEL, ALWAYS, ALWAYS)
        .unwrap();
    let before = memory.allocations;
    let pgd = memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4, PGDIR_SHIFT)];
    let pud = memory.page(pgd & ADDR_MASK);
    let pmd_address = pud[0] & ADDR_MASK;
    assert_ne!(memory.page(pmd_address)[0] & PTE_PS, 0);

    let ret = direct_map(&mut memory, &mut mapped, 0)
        .kernel_physical_mapping_init(0, end, 0, PAGE_KERNEL, &ALWAYS)
        .unwrap();
    assert_eq!(ret, end);
    assert_eq!(memory.allocations, before + 1, "only a new PTE table");
    let pmd = memory.page(pmd_address);
    assert_eq!(pmd[0] & PTE_PS, 0);
    let pte = memory.page(pmd[0] & ADDR_MASK);
    for (i, &entry) in pte.iter().enumerate() {
        let physical = (i as u64) * PAGE_SIZE;
        assert_eq!(entry, physical | PAGE_KERNEL);
        assert_eq!(entry & PTE_PS, 0);
    }
}

#[test]
fn split_range_upgrades_only_when_aligned_extent_is_memory() {
    let small = split_mem_range(0x1000, 0x2000, PAGE_SIZE_2M, false, NEVER_MEMORY).unwrap();
    assert_eq!(small.as_slice(), &[MapRange::new(0x1000, 0x2000, 0)]);

    let upgraded = split_mem_range(0x1000, 0x2000, PAGE_SIZE_2M, false, |base, size| {
        base == 0 && size == PMD_SIZE
    })
    .unwrap();
    assert_eq!(
        upgraded.as_slice(),
        &[MapRange::new(0x1000, 0x2000, PAGE_SIZE_2M)]
    );

    let empty = split_mem_range(0x2000, 0x1000, PAGE_SIZE_2M, false, ALWAYS).unwrap();
    assert!(empty.as_slice().is_empty());
}

#[test]
fn upgraded_partial_ranges_use_aligned_large_leaves() {
    for (size, mask, expected_allocations) in
        [(PMD_SIZE, PAGE_SIZE_2M, 2), (PUD_SIZE, PAGE_SIZE_1G, 1)]
    {
        let mut memory = TestMemory::new(ROOT);
        let mut mapped = MappedRanges::new();
        let ret = direct_map(&mut memory, &mut mapped, mask)
            .init_memory_mapping(
                size + PAGE_SIZE,
                size + 2 * PAGE_SIZE,
                PAGE_KERNEL,
                ALWAYS,
                ALWAYS,
            )
            .unwrap();
        assert_eq!(ret, 2 * size / PAGE_SIZE);
        assert_eq!(memory.allocations, expected_allocations);
        let pgd = memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4, PGDIR_SHIFT)];
        let pud = memory.page(pgd & ADDR_MASK);
        let leaf = if mask == PAGE_SIZE_1G {
            pud[1]
        } else {
            memory.page(pud[0] & ADDR_MASK)[1]
        };
        assert_eq!(leaf, size | PAGE_KERNEL_LARGE);
    }
}

#[test]
fn after_bootmem_preserves_existing_entries_past_the_requested_end() {
    for after_bootmem in [false, true] {
        let mut memory = TestMemory::new(ROOT);
        let mut mapped = MappedRanges::new();
        let mut map = DirectMap::new(
            &mut memory,
            ROOT,
            PAGE_OFFSET_BASE_L4,
            0,
            after_bootmem,
            &mut mapped,
        )
        .unwrap();
        for start in [0, PMD_SIZE, PUD_SIZE] {
            map.init_memory_mapping(start, start + 2 * PAGE_SIZE, PAGE_KERNEL, ALWAYS, ALWAYS)
                .unwrap();
        }
        map.init_memory_mapping(0, PAGE_SIZE, PAGE_KERNEL, ALWAYS, NEVER_MEMORY)
            .unwrap();
        let pgd = memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4, PGDIR_SHIFT)];
        let pud = memory.page(pgd & ADDR_MASK);
        let pmd = memory.page(pud[0] & ADDR_MASK);
        let pte = memory.page(pmd[0] & ADDR_MASK);
        assert_eq!(pud[1] != 0, after_bootmem);
        assert_eq!(pmd[1] != 0, after_bootmem);
        assert_eq!(pte[1] != 0, after_bootmem);
    }
}

#[test]
fn mapped_ranges_merge_sort_and_keep_original_high_water_marks() {
    let mut mapped = MappedRanges::new();
    mapped.add(0x2000, 0x3000);
    mapped.add(0x1000, 0x2000);
    mapped.add(0x5000, 0x6000);
    mapped.add(0x4000, 0x5000);
    assert_eq!(
        mapped.ranges(),
        &[PfnRange::new(0x1000, 0x3000), PfnRange::new(0x4000, 0x6000)]
    );
    mapped.add(0x2000, 0x4000);
    assert_eq!(mapped.ranges(), &[PfnRange::new(0x1000, 0x6000)]);
    assert!(mapped.contains(0x1000, 0x6000));
    assert!(!mapped.contains(0x1000, 0x6001));
    assert_eq!(mapped.max_pfn(), 0x6000);

    mapped.add(0x1000, 0x9000);
    mapped.add(0x2000, 0x3000);
    assert_eq!(
        mapped.max_pfn(),
        0x9000,
        "merged end must not replace caller end"
    );
    mapped.reset_max_pfn();
    assert_eq!(mapped.max_pfn(), 0);
    assert_eq!(mapped.max_low_pfn(), 0x9000);
    mapped.add(0xa000, 0xb000);
    assert_eq!(mapped.max_pfn(), 0xb000);
}

#[test]
fn failed_first_table_is_not_published_and_retry_succeeds() {
    let mut memory = TestMemory::new(ROOT);
    memory.fail_after(0);
    let mut mapped = MappedRanges::new();
    let error = direct_map(&mut memory, &mut mapped, 0)
        .init_memory_mapping(0, PAGE_SIZE, PAGE_KERNEL, ALWAYS, ALWAYS)
        .unwrap_err();
    assert_eq!(error, MapError::NoMemory);
    assert_eq!(
        memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4, PGDIR_SHIFT)],
        0
    );

    memory.allow_allocations();
    let ret = direct_map(&mut memory, &mut mapped, 0)
        .init_memory_mapping(0, PAGE_SIZE, PAGE_KERNEL, ALWAYS, ALWAYS)
        .unwrap();
    assert_eq!(ret, 1);
    assert_ne!(
        memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4, PGDIR_SHIFT)],
        0
    );
    assert!(mapped.contains(0, 1));
}

#[test]
fn one_gib_leaves_are_built_without_pmd_tables() {
    let mut memory = TestMemory::new(ROOT);
    let mut mapped = MappedRanges::new();
    let end = 2 * PUD_SIZE;
    let ret = direct_map(&mut memory, &mut mapped, PAGE_SIZE_1G)
        .init_memory_mapping(0, end, PAGE_KERNEL, ALWAYS, ALWAYS)
        .unwrap();
    assert_eq!(ret, end >> PAGE_SHIFT);
    assert_eq!(memory.allocations, 1, "only the PUD table is needed");
    let pgd = memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4, PGDIR_SHIFT)];
    let pud = memory.page(pgd & ADDR_MASK);
    assert_eq!(pud[0], PAGE_KERNEL_LARGE);
    assert_eq!(pud[1], PUD_SIZE | PAGE_KERNEL_LARGE);
    assert_eq!(pud[2], 0);
}

#[test]
fn readonly_alias_splits_only_the_covered_leaves_and_keeps_cache_attributes() {
    let mut memory = TestMemory::new(ROOT);
    let mut mapped = MappedRanges::new();
    direct_map(&mut memory, &mut mapped, PAGE_SIZE_1G)
        .init_memory_mapping(0, 2 * PUD_SIZE, PAGE_KERNEL, ALWAYS, ALWAYS)
        .unwrap();
    let pgd = memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4, PGDIR_SHIFT)];
    let pud_address = pgd & ADDR_MASK;
    let huge_pat = 1 << 12;
    memory.write(pud_address, 0, PAGE_KERNEL_LARGE | huge_pat);

    let mut flushes = 0;
    direct_map(&mut memory, &mut mapped, 0)
        .protect_readonly(PAGE_SIZE, 2 * PAGE_SIZE, || flushes += 1)
        .unwrap();
    assert_eq!(flushes, 3, "one invalidation per split and one for RO");
    assert_eq!(memory.allocations, 3, "one PUD, one PMD and one PTE table");

    let pud = memory.page(pud_address);
    assert_eq!(pud[1], PUD_SIZE | PAGE_KERNEL_LARGE);
    let pmd = memory.page(pud[0] & ADDR_MASK);
    assert_eq!(pmd[1], PMD_SIZE | PAGE_KERNEL_LARGE | huge_pat);
    let pte = memory.page(pmd[0] & ADDR_MASK);
    assert_eq!(pte[0], PAGE_KERNEL | PTE_PS);
    assert_eq!(
        pte[1],
        (PAGE_SIZE | PAGE_KERNEL | PTE_PS) & !(PTE_RW | PTE_DIRTY)
    );
    assert_eq!(pte[2], (2 * PAGE_SIZE) | PAGE_KERNEL | PTE_PS);
}

#[test]
fn readonly_alias_keeps_a_published_split_on_allocation_failure() {
    let mut memory = TestMemory::new(ROOT);
    let mut mapped = MappedRanges::new();
    direct_map(&mut memory, &mut mapped, PAGE_SIZE_1G)
        .init_memory_mapping(0, PUD_SIZE, PAGE_KERNEL, ALWAYS, ALWAYS)
        .unwrap();
    memory.fail_after(2);
    let mut flushes = 0;
    assert_eq!(
        direct_map(&mut memory, &mut mapped, 0)
            .protect_readonly(PAGE_SIZE, 2 * PAGE_SIZE, || flushes += 1),
        Err(MapError::NoMemory)
    );
    let pgd = memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4, PGDIR_SHIFT)];
    let pud = memory.page(pgd & ADDR_MASK);
    let pmd_address = pud[0] & ADDR_MASK;
    assert_eq!(memory.page(pmd_address)[0], PAGE_KERNEL_LARGE);
    assert_eq!(memory.allocations, 2);
    assert_eq!(flushes, 2);

    memory.allow_allocations();
    direct_map(&mut memory, &mut mapped, 0)
        .protect_readonly(0, PMD_SIZE, || flushes += 1)
        .unwrap();
    assert_eq!(
        memory.page(pmd_address)[0],
        PAGE_KERNEL_LARGE & !(PTE_RW | PTE_DIRTY)
    );
    assert_eq!(memory.allocations, 2, "full PMD remains a huge mapping");
    assert_eq!(flushes, 3);
}

#[test]
fn mapping_crosses_pgdir_boundary_with_independent_chains() {
    let mut memory = TestMemory::new(ROOT);
    let mut mapped = MappedRanges::new();
    let start = PGDIR_SIZE - PMD_SIZE;
    let end = PGDIR_SIZE + PMD_SIZE;
    let ret = direct_map(&mut memory, &mut mapped, PAGE_SIZE_2M)
        .kernel_physical_mapping_init(start, end, PAGE_SIZE_2M, PAGE_KERNEL, &ALWAYS)
        .unwrap();
    assert_eq!(ret, end);
    assert_eq!(memory.allocations, 4, "two PUD/PMD pairs");
    let first_pgd = memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4, PGDIR_SHIFT)];
    let second_pgd =
        memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4 + PGDIR_SIZE, PGDIR_SHIFT)];
    assert_ne!(first_pgd, 0);
    assert_ne!(second_pgd, 0);
    let first_pud = memory.page(first_pgd & ADDR_MASK);
    let second_pud = memory.page(second_pgd & ADDR_MASK);
    let first_pmd = memory.page(first_pud[511] & ADDR_MASK);
    let second_pmd = memory.page(second_pud[0] & ADDR_MASK);
    assert_eq!(first_pmd[511], start | PAGE_KERNEL_LARGE);
    assert_eq!(second_pmd[0], PGDIR_SIZE | PAGE_KERNEL_LARGE);
}

#[test]
fn direct_map_requires_pud_aligned_page_offset_base() {
    let mut memory = TestMemory::new(ROOT);
    let mut mapped = MappedRanges::new();
    // A 2 MiB-aligned base that is not 1 GiB-aligned desynchronizes PUD/PMD
    // slots across 1 GiB boundaries and breaks 1 GiB leaf mappings.
    assert!(DirectMap::new(
        &mut memory,
        ROOT,
        PAGE_OFFSET_BASE_L4 + PMD_SIZE,
        PAGE_SIZE_2M,
        false,
        &mut mapped,
    )
    .is_err());

    // A 1 GiB-aligned KASLR base remains valid across a 512 GiB PGD boundary.
    let kaslr_base = PAGE_OFFSET_BASE_L4 + PUD_SIZE;
    let start = PGDIR_SIZE - 2 * PUD_SIZE;
    let end = PGDIR_SIZE;
    let mut map = DirectMap::new(
        &mut memory,
        ROOT,
        kaslr_base,
        PAGE_SIZE_1G,
        false,
        &mut mapped,
    )
    .unwrap();
    assert_eq!(
        map.kernel_physical_mapping_init(start, end, PAGE_SIZE_1G, PAGE_KERNEL, &ALWAYS),
        Ok(end)
    );
    let first_pgd = memory.page(ROOT)[index_for_test(kaslr_base + start, PGDIR_SHIFT)];
    let second_pgd = memory.page(ROOT)[index_for_test(kaslr_base + start + PUD_SIZE, PGDIR_SHIFT)];
    assert_ne!(first_pgd, 0);
    assert_ne!(second_pgd, 0);
    assert_eq!(
        memory.page(first_pgd & ADDR_MASK)[511],
        start | PAGE_KERNEL_LARGE
    );
    assert_eq!(
        memory.page(second_pgd & ADDR_MASK)[0],
        (start + PUD_SIZE) | PAGE_KERNEL_LARGE
    );
}

#[test]
fn huge_page_install_and_split_translate_pat_bits() {
    const PTE_PAT_LARGE: u64 = 1 << 12;
    let prot_with_4k_pat = PAGE_KERNEL | PTE_PS;

    // 1. Installing a 1 GiB leaf with 4K PAT sets PTE_PAT_LARGE (bit 12).
    let mut memory = TestMemory::new(ROOT);
    let mut mapped = MappedRanges::new();
    direct_map(&mut memory, &mut mapped, PAGE_SIZE_1G)
        .kernel_physical_mapping_init(0, PUD_SIZE, PAGE_SIZE_1G, prot_with_4k_pat, &ALWAYS)
        .unwrap();
    let pgd = memory.page(ROOT)[index_for_test(PAGE_OFFSET_BASE_L4, PGDIR_SHIFT)];
    let pud_addr = pgd & ADDR_MASK;
    assert_eq!(memory.page(pud_addr)[0], PAGE_KERNEL_LARGE | PTE_PAT_LARGE);

    // 2. Splitting that 1 GiB leaf into 2 MiB PMDs preserves PTE_PAT_LARGE.
    direct_map(&mut memory, &mut mapped, PAGE_SIZE_2M)
        .kernel_physical_mapping_init(0, PUD_SIZE, PAGE_SIZE_2M, PAGE_KERNEL, &ALWAYS)
        .unwrap();
    let pmd_addr = memory.page(pud_addr)[0] & ADDR_MASK;
    assert_eq!(memory.page(pmd_addr)[0], PAGE_KERNEL_LARGE | PTE_PAT_LARGE);
    assert_eq!(
        memory.page(pmd_addr)[1],
        PMD_SIZE | PAGE_KERNEL_LARGE | PTE_PAT_LARGE
    );

    // 3. Splitting one 2 MiB leaf into 4 KiB PTEs moves PTE_PAT_LARGE -> bit 7.
    direct_map(&mut memory, &mut mapped, 0)
        .kernel_physical_mapping_init(0, PMD_SIZE, 0, PAGE_KERNEL, &ALWAYS)
        .unwrap();
    let pte_addr = memory.page(pmd_addr)[0] & ADDR_MASK;
    assert_eq!(memory.page(pte_addr)[0], PAGE_KERNEL | PTE_PS);
    assert_eq!(memory.page(pte_addr)[1], PAGE_SIZE | PAGE_KERNEL | PTE_PS);
    assert_eq!(
        memory.page(pte_addr)[0] & PTE_PAT_LARGE,
        0,
        "4 KiB PTE must not carry PTE_PAT_LARGE in its PFN field"
    );
}

#[test]
fn gbpages_options_are_whole_words_and_ordered() {
    assert!(gbpages_enabled(b"console=ttyS0"));
    assert!(!gbpages_enabled(b"nogbpages"));
    assert!(gbpages_enabled(b"nogbpages gbpages"));
    assert!(!gbpages_enabled(b"gbpages nogbpages"));
    assert!(gbpages_enabled(b"nogbpages_extra"));
    assert!(!gbpages_enabled(b"nogbpages\t"));
    assert!(!gbpages_enabled(b"nogbpages=ignored"));
    assert!(!gbpages_enabled(b"\"nogbpages\"\n"));
    assert!(gbpages_enabled(b"unrelated=\"value nogbpages here\""));
    assert!(gbpages_enabled(b"-- nogbpages"));
    assert!(!gbpages_enabled(b"--=value nogbpages"));
}

#[derive(Default)]
struct LowPagesBackendMock {
    mem_result: u64,
    brk_result: u64,
    after_result: u64,
    mem_calls: Vec<(u64, u64, u64, u64)>,
    brk_calls: Vec<(u64, u64)>,
    after_calls: Vec<u64>,
    zeroed: Vec<(u64, u64)>,
}

impl LowPagesBackend for LowPagesBackendMock {
    fn memblock_alloc(&mut self, size: u64, align: u64, start: u64, end: u64) -> u64 {
        self.mem_calls.push((size, align, start, end));
        self.mem_result
    }

    fn extend_brk(&mut self, size: u64, align: u64) -> u64 {
        self.brk_calls.push((size, align));
        self.brk_result
    }

    fn alloc_pages(&mut self, bytes: u64) -> u64 {
        self.after_calls.push(bytes);
        self.after_result
    }

    fn zero(&mut self, physical: u64, bytes: u64) {
        self.zeroed.push((physical, bytes));
    }
}

#[test]
fn low_pages_cursor_memblock_brk_and_zeroing_follow_the_pin() {
    let mut state = LowPagesState {
        start: 0x100,
        end: 0x100,
        top: 0x102,
        min_pfn_mapped: 1,
        max_pfn_mapped: 2,
        ..LowPagesState::new()
    };
    let mut backend = LowPagesBackendMock::default();
    assert_eq!(alloc_low_pages(&mut state, &mut backend, 2), Ok(0x100000));
    assert_eq!(state.end, 0x102);
    assert_eq!(backend.zeroed, [(0x100000, 2 * PAGE_SIZE)]);
    assert!(backend.mem_calls.is_empty() && backend.brk_calls.is_empty());

    backend.mem_result = 0x500000;
    assert_eq!(alloc_low_pages(&mut state, &mut backend, 1), Ok(0x500000));
    assert_eq!(backend.mem_calls, [(PAGE_SIZE, PAGE_SIZE, 0x1000, 0x2000)]);
    assert_eq!(backend.zeroed.last(), Some(&(0x500000, PAGE_SIZE)));

    state.can_use_brk_pgt = false;
    backend.mem_result = 0;
    backend.brk_result = 0x600000;
    assert_eq!(
        alloc_low_pages(&mut state, &mut backend, 1),
        Err(MapError::NoMemory)
    );
    assert!(backend.brk_calls.is_empty(), "overlap disables the brk leg");

    state.can_use_brk_pgt = true;
    assert_eq!(alloc_low_pages(&mut state, &mut backend, 1), Ok(0x600000));
    assert_eq!(backend.brk_calls, [(PAGE_SIZE, PAGE_SIZE)]);
    assert_eq!(backend.zeroed.last(), Some(&(0x600000, PAGE_SIZE)));
}

#[test]
fn low_pages_after_bootmem_delegates_without_touching_cursor() {
    let mut state = LowPagesState {
        end: 0x100,
        top: 0x101,
        after_bootmem: true,
        ..LowPagesState::new()
    };
    let mut backend = LowPagesBackendMock {
        after_result: 0x700000,
        ..LowPagesBackendMock::default()
    };
    assert_eq!(alloc_low_pages(&mut state, &mut backend, 3), Ok(0x700000));
    assert_eq!(state.end, 0x100);
    assert_eq!(backend.after_calls, [3 * PAGE_SIZE]);
    assert!(
        backend.zeroed.is_empty() && backend.mem_calls.is_empty() && backend.brk_calls.is_empty()
    );

    backend.after_result = 0;
    assert_eq!(
        alloc_low_pages(&mut state, &mut backend, 1),
        Err(MapError::NoMemory)
    );
    assert_eq!(
        alloc_low_pages(&mut state, &mut backend, 0),
        Err(MapError::Invalid)
    );
}

#[test]
fn low_pages_failure_does_not_zero_or_advance_cursor() {
    let mut state = LowPagesState {
        end: 0x100,
        top: 0x100,
        ..LowPagesState::new()
    };
    let mut backend = LowPagesBackendMock::default();
    assert_eq!(
        alloc_low_pages(&mut state, &mut backend, 1),
        Err(MapError::NoMemory)
    );
    assert_eq!(state.end, 0x100);
    assert!(backend.zeroed.is_empty());
    assert_eq!(backend.brk_calls, [(PAGE_SIZE, PAGE_SIZE)]);
}

// Integration tests cannot use the module's private index helper; this is the
// same architectural bit extraction, kept explicit at the observation site.
const fn index_for_test(address: u64, shift: u32) -> usize {
    ((address >> shift) & 511) as usize
}
