// SPDX-License-Identifier: GPL-2.0-only
//! Real region-array growth tests. The host allocator only supplies stable
//! storage; range selection, reservation, copying, publication and failure
//! handling are the production `memblock` implementation.

use core::ffi::c_void;
use memblock::alloc::{
    alloc_range, assign_reserved_nodes_from_memory, double_array, phys_free, DoubleArrayRequest,
    RegionArrayAlloc,
};
use memblock::{
    MemblockError, Region, RegionList, RegionListKind, MEMBLOCK_NONE, MEMBLOCK_RSRV_KERN,
    NUMA_NO_NODE,
};
use std::boxed::Box;
use std::vec::Vec;

struct HostState {
    memory: *const RegionList,
    reserved: *mut RegionList,
    current_limit: u64,
    can_resize: bool,
    allocations: Vec<Box<[Region]>>,
    fail_allocation: bool,
    last_error: Option<MemblockError>,
    grow_calls: usize,
}

unsafe fn host_array_alloc(
    context: *mut c_void,
    _address: u64,
    entries: usize,
    _alloc_size: u64,
) -> *mut Region {
    let state = unsafe { &mut *(context as *mut HostState) };
    if state.fail_allocation {
        state.fail_allocation = false;
        return core::ptr::null_mut();
    }
    let mut storage = vec![Region::new(0, 0); entries].into_boxed_slice();
    let ptr = storage.as_mut_ptr();
    // Boxes never move, so published region pointers remain stable until the
    // fixture is dropped. The list has no Drop implementation and is not used
    // after fixture teardown.
    state.allocations.push(storage);
    ptr
}

unsafe fn host_grow(
    context: *mut c_void,
    list: *mut RegionList,
    new_area_start: u64,
    new_area_size: u64,
) -> Result<(), MemblockError> {
    let state = context as *mut HostState;
    unsafe { (*state).grow_calls += 1 };
    let kind = if list.cast_const() == unsafe { (*state).memory } {
        RegionListKind::Memory
    } else if list == unsafe { (*state).reserved } {
        RegionListKind::Reserved
    } else {
        return Err(MemblockError::NoRoom);
    };
    let (memory, reserved, current_limit, can_resize) = unsafe {
        (
            (*state).memory,
            (*state).reserved,
            (*state).current_limit,
            (*state).can_resize,
        )
    };
    let alloc = RegionArrayAlloc::new(context, host_array_alloc);
    // Do not hold a HostState reference across recursive grower callbacks.
    let result = unsafe {
        double_array(DoubleArrayRequest {
            memory,
            reserved,
            list,
            kind,
            new_area_start,
            new_area_size,
            current_limit,
            can_resize,
            alloc,
        })
    };
    if let Err(error) = result {
        unsafe { (*state).last_error = Some(error) };
    }
    result
}

struct Fixture {
    // Declare owners before the state so their storage is stable when the
    // fixture is returned. No method is called after either owner is dropped.
    memory: Box<RegionList>,
    reserved: Box<RegionList>,
    state: Box<HostState>,
}

impl Fixture {
    fn build(memory_regions: &[(u64, u64, u32)], reserved_regions: &[(u64, u64, u32)]) -> Self {
        let mut memory = Box::new(RegionList::new());
        let mut reserved = Box::new(RegionList::new());
        for &(base, size, flags) in memory_regions {
            memory.add_with_flags(base, size, flags).unwrap();
        }
        for &(base, size, flags) in reserved_regions {
            reserved.add_with_flags(base, size, flags).unwrap();
        }
        let mut state = Box::new(HostState {
            memory: core::ptr::null(),
            reserved: core::ptr::null_mut(),
            current_limit: 0x2000000,
            can_resize: true,
            allocations: Vec::new(),
            fail_allocation: false,
            last_error: None,
            grow_calls: 0,
        });
        let context = core::ptr::addr_of_mut!(*state).cast::<c_void>();
        unsafe {
            memory.set_grower(context, host_grow);
            reserved.set_grower(context, host_grow);
        }
        Self {
            memory,
            reserved,
            state,
        }
    }

    fn empty() -> Self {
        Self::build(&[(0x100000, 0xf00000, MEMBLOCK_NONE)], &[])
    }

    fn filled_reserved() -> Self {
        let mut reserved = Vec::new();
        for i in 0..128u64 {
            reserved.push((0x100000 + i * 0x1000, 0x100, MEMBLOCK_RSRV_KERN));
        }
        Self::build(&[(0x100000, 0xf00000, MEMBLOCK_NONE)], &reserved)
    }

    fn prepare_read(&mut self) {
        let state = core::ptr::addr_of_mut!(*self.state);
        unsafe {
            (*state).memory = core::ptr::addr_of!(*self.memory);
            (*state).reserved = core::ptr::addr_of_mut!(*self.reserved);
        }
    }

    fn prepare_write(&mut self) {
        let state = core::ptr::addr_of_mut!(*self.state);
        unsafe {
            (*state).memory = core::ptr::addr_of_mut!(*self.memory).cast_const();
            (*state).reserved = core::ptr::addr_of_mut!(*self.reserved);
        }
    }

    fn allocate(&mut self) -> u64 {
        self.prepare_read();
        let limit = self.state.current_limit;
        alloc_range(&self.memory, &mut self.reserved, 24, 64, 0, limit)
    }

    fn add_memory(&mut self, base: u64, size: u64, flags: u32) {
        self.prepare_write();
        self.memory.add_with_flags(base, size, flags).unwrap();
    }

    fn free_reserved(&mut self, base: u64, size: u64) {
        self.prepare_read();
        phys_free(&mut self.reserved, base, size);
    }
}

fn assert_minimal(list: &RegionList) {
    let mut previous_end = 0u64;
    for (index, region) in list.iter().enumerate() {
        assert!(region.size != 0);
        if index != 0 {
            assert!(region.base >= previous_end, "overlap at {index}");
            assert!(
                region.base > previous_end
                    || region.flags != list.get(index - 1).unwrap().flags
                    || region.nid != list.get(index - 1).unwrap().nid,
                "unmerged adjacent regions at {index}"
            );
        }
        previous_end = region.end();
    }
}

#[test]
fn reserved_array_grows_through_real_allocation_caller() {
    let mut fixture = Fixture::empty();
    let mut allocated = Vec::new();
    for _ in 0..300 {
        let address = fixture.allocate();
        assert_ne!(address, 0, "allocation failed before memory exhaustion");
        allocated.push(address);
    }

    assert!(fixture.reserved.max() >= 512);
    assert!(fixture.reserved.cnt() > 128);
    assert!(fixture.state.grow_calls >= 2);
    assert!(fixture
        .reserved
        .iter()
        .all(|r| r.flags & MEMBLOCK_RSRV_KERN != 0));
    assert_eq!(
        fixture.reserved.total_size(),
        fixture.reserved.iter().map(|r| r.size).sum::<u64>()
    );
    assert_minimal(&fixture.reserved);
    for address in allocated {
        assert!(fixture
            .reserved
            .iter()
            .any(|r| { r.base <= address && address + 24 <= r.base.wrapping_add(r.size) }));
    }
}

#[test]
fn growth_failure_is_atomic_and_retryable() {
    let mut fixture = Fixture::filled_reserved();
    assert_eq!(fixture.reserved.cnt(), 128);
    assert_eq!(fixture.reserved.max(), 128);
    let before: Vec<Region> = fixture.reserved.iter().copied().collect();
    let total = fixture.reserved.total_size();

    fixture.state.fail_allocation = true;
    assert_eq!(fixture.allocate(), 0);
    assert_eq!(
        fixture.state.last_error,
        Some(MemblockError::ResizeFailed {
            kind: RegionListKind::Reserved,
            old: 128,
            new: 256,
        })
    );
    assert_eq!(fixture.reserved.max(), 128);
    assert_eq!(fixture.reserved.cnt(), 128);
    assert_eq!(fixture.reserved.total_size(), total);
    assert_eq!(fixture.reserved.iter().copied().collect::<Vec<_>>(), before);

    fixture.state.last_error = None;
    assert_ne!(fixture.allocate(), 0, "retry did not make progress");
    assert_eq!(fixture.reserved.max(), 256);
    assert!(fixture.reserved.cnt() > 128);
    assert_eq!(
        fixture.reserved.total_size(),
        fixture.reserved.iter().map(|r| r.size).sum::<u64>()
    );
    assert_minimal(&fixture.reserved);
}

#[test]
fn memory_array_growth_reserves_the_replacement_in_reserved_list() {
    let mut memory = Vec::new();
    for i in 0..127u64 {
        memory.push((0x100000 + i * 0x1000, 0x100, MEMBLOCK_NONE));
    }
    // The 128th entry is a large free range from which the replacement can
    // be allocated. The next disjoint add crosses the initial capacity.
    memory.push((0x1000000, 0x200000, MEMBLOCK_NONE));
    let mut fixture = Fixture::build(&memory, &[]);
    let before: Vec<Region> = fixture.memory.iter().copied().collect();
    let old_total = fixture.memory.total_size();

    fixture.add_memory(0x2000000, 0x100, MEMBLOCK_NONE);
    assert_eq!(fixture.memory.max(), 256);
    assert_eq!(fixture.memory.cnt(), 129);
    assert_eq!(fixture.memory.total_size(), old_total + 0x100);
    assert_eq!(
        &fixture.memory.iter().take(128).copied().collect::<Vec<_>>()[..],
        &before[..]
    );
    // Top-down placement in [0x1000000,0x1200000), with an 8 KiB array.
    assert_eq!(
        fixture.reserved.get(0),
        Some(Region::with_node(
            0x11fe000,
            0x2000,
            MEMBLOCK_RSRV_KERN,
            NUMA_NO_NODE,
        ))
    );
    assert_minimal(&fixture.memory);
    assert_minimal(&fixture.reserved);
}

#[test]
fn node_assignment_grows_before_isolation_and_preserves_accounting() {
    let mut fixture = Fixture::filled_reserved();
    let target = fixture.reserved.get(10).unwrap();
    fixture.prepare_write();
    fixture
        .reserved
        .set_node(target.base + 0x40, 0x40, 1)
        .unwrap();

    assert!(fixture.reserved.max() >= 256);
    assert!(fixture.reserved.iter().any(|region| {
        region.base == target.base + 0x40 && region.size == 0x40 && region.nid == 1
    }));
    assert_eq!(
        fixture.reserved.total_size(),
        fixture
            .reserved
            .iter()
            .map(|region| region.size)
            .sum::<u64>()
    );
    assert_minimal(&fixture.reserved);
}

#[test]
fn node_assignment_growth_failure_is_atomic() {
    let mut fixture = Fixture::filled_reserved();
    let target = fixture.reserved.get(10).unwrap();
    fixture.prepare_write();
    let before: Vec<Region> = fixture.reserved.iter().copied().collect();
    let total = fixture.reserved.total_size();
    fixture.state.fail_allocation = true;

    let result = fixture.reserved.set_node(target.base + 0x40, 0x40, 1);
    assert!(matches!(
        result,
        Err(MemblockError::ResizeFailed {
            kind: RegionListKind::Reserved,
            ..
        })
    ));
    assert_eq!(fixture.reserved.max(), 128);
    assert_eq!(fixture.reserved.total_size(), total);
    assert_eq!(fixture.reserved.iter().copied().collect::<Vec<_>>(), before);
}

#[test]
fn reserved_node_assignment_continues_after_nonfatal_growth_failure() {
    let reserved: Vec<(u64, u64, u32)> = (0..128u64)
        .map(|index| (0x100000 + index * 0x1000, 0x100, MEMBLOCK_RSRV_KERN))
        .collect();
    let mut fixture = Fixture::build(
        &[
            (0x100000, 0x1000, MEMBLOCK_NONE),
            (0x200000, 0x20000, MEMBLOCK_NONE),
            (0x300000, 0x20000, MEMBLOCK_NONE),
        ],
        &reserved,
    );
    fixture.prepare_write();
    fixture.memory.set_node(0x100000, 0x1000, 1).unwrap();
    fixture.prepare_read();
    fixture.state.fail_allocation = true;
    let result = assign_reserved_nodes_from_memory(&fixture.memory, &mut fixture.reserved);
    assert!(matches!(
        result,
        Err(MemblockError::ResizeFailed {
            kind: RegionListKind::Reserved,
            ..
        })
    ));
    assert!(fixture.state.grow_calls >= 2);
    assert!(fixture
        .reserved
        .iter()
        .any(|region| region.base == 0x100000 && region.nid == 1));
}

#[test]
fn removal_grows_before_isolation_and_preserves_accounting() {
    let mut fixture = Fixture::filled_reserved();
    let target = fixture.reserved.get(10).unwrap();
    let old_total = fixture.reserved.total_size();
    fixture.free_reserved(target.base + 0x40, 0x40);

    assert_eq!(fixture.reserved.max(), 256);
    assert!(fixture.reserved.cnt() >= 128);
    // The 256-entry replacement is 6144 bytes, page-aligned to 0x2000 and
    // reserved before the 0x40-byte excision is committed.
    assert_eq!(fixture.reserved.total_size(), old_total + 0x2000 - 0x40);
    assert_eq!(
        fixture.reserved.total_size(),
        fixture.reserved.iter().map(|r| r.size).sum::<u64>()
    );
    assert!(!fixture
        .reserved
        .iter()
        .any(|r| { r.base < target.base + 0x80 && r.base + r.size > target.base + 0x40 }));
    assert_minimal(&fixture.reserved);
}

#[test]
fn reserved_growth_excludes_the_pending_range() {
    let mut reserved = Vec::new();
    for i in 0..128u64 {
        // Keep the full array outside the memory window used for this probe.
        reserved.push((0x3000000 + i * 0x1000, 0x100, MEMBLOCK_RSRV_KERN));
    }
    let mut fixture = Fixture::build(&[(0x100000, 0x10000, MEMBLOCK_NONE)], &reserved);

    let pending = fixture.allocate();
    assert_eq!(pending, 0x10ffc0);
    assert_eq!(fixture.reserved.max(), 256);
    let array = fixture
        .reserved
        .iter()
        .find(|r| r.size == 0x2000)
        .expect("replacement-array reservation");
    // The first search starts at pending_end and cannot fit. The fallback
    // search ends at pending_base and chooses this lower, non-overlapping slot.
    assert_eq!(array.base, 0x10d000);
    assert!(array.base + array.size <= pending);
    assert!(fixture
        .reserved
        .iter()
        .any(|r| { r.base <= pending && pending + 24 <= r.base.wrapping_add(r.size) }));
    assert_minimal(&fixture.reserved);
}

#[test]
fn disabled_resize_is_atomic() {
    let mut fixture = Fixture::filled_reserved();
    fixture.state.can_resize = false;
    let before: Vec<Region> = fixture.reserved.iter().copied().collect();
    let total = fixture.reserved.total_size();

    assert_eq!(fixture.allocate(), 0);
    assert_eq!(
        fixture.state.last_error,
        Some(MemblockError::ResizeDisabled {
            kind: RegionListKind::Reserved,
        })
    );
    assert_eq!(fixture.reserved.max(), 128);
    assert_eq!(fixture.reserved.cnt(), 128);
    assert_eq!(fixture.reserved.total_size(), total);
    assert_eq!(fixture.reserved.iter().copied().collect::<Vec<_>>(), before);
}
