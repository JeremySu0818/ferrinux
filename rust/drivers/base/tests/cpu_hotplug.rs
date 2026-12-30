// SPDX-License-Identifier: GPL-2.0-only

use buddy::{
    zone_spans, BuddyObjModel, MemmapSpan, PageArena, SectionTable, NR_SECTION_ROOTS,
    PAGES_PER_SECTION, SECTION_MAP_SIZE,
};
use drivers_base::cpudev::{
    CpuHotplugError, CpuHotplugState, CPU_CMD_DATA_OFFSET_RW, CPU_CMD_OFFSET_WR,
    CPU_FLAGS_OFFSET_RW, CPU_SELECTOR_OFFSET_WR,
};
use drivers_base::model::DeviceModel;
use memblock::RegionList;
use slub::cpuhp::{CPUHP_AP_IDLE_DEAD, CPUHP_OFFLINE};
use slub::sheaf::SlubState;
use slub::slab::SlabError;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

static TEST_LOCK: Mutex<()> = Mutex::new(());
const ZONE_BASE: u64 = 0x3000_0000_0000;
const PMD_ALIGN: u64 = 2 << 20;

#[derive(Default)]
struct Storage {
    bytes: Vec<u8>,
    backing: Vec<u64>,
    maps: Vec<MemmapSpan>,
}

fn sparse_backing<'a>(
    memory: &RegionList,
    backing: &'a mut Vec<u64>,
    maps: &'a mut Vec<MemmapSpan>,
) -> SectionTable<'a> {
    let max_pfn = memory
        .iter()
        .map(|r| (r.base + r.size) >> 12)
        .max()
        .unwrap_or(0);
    let nsec = max_pfn.div_ceil(PAGES_PER_SECTION).max(1);
    let need = NR_SECTION_ROOTS * 8
        + (nsec as usize + 4) * SECTION_MAP_SIZE as usize
        + (nsec as usize) * 64
        + 65536;
    *backing = vec![0; need.div_ceil(8) + PMD_ALIGN as usize / 8];
    let raw = backing.as_mut_ptr() as u64;
    let base = (raw + PMD_ALIGN - 1) & !(PMD_ALIGN - 1);
    let roots = &mut backing[((base - raw) / 8) as usize..][..NR_SECTION_ROOTS];
    maps.resize(64, MemmapSpan::ZERO);
    let end = base + need as u64;
    let mut cursor = base + (NR_SECTION_ROOTS * 8) as u64;
    let mut alloc = move |size: u64, align: u64, _min: u64| -> u64 {
        cursor = (cursor + align - 1) & !(align - 1);
        let a = cursor;
        cursor += size;
        assert!(cursor <= end);
        a
    };
    let mut table = SectionTable::new(roots, maps);
    table.memblocks_present(memory, &mut alloc).unwrap();
    table.sparse_init(memory, &mut alloc).unwrap();
    table
}

impl Storage {
    fn seeded_model(&mut self, pages: u64) -> BuddyObjModel<'_> {
        assert!(self.bytes.is_empty());
        self.bytes = vec![0; 16 << 20];
        let mut memory = RegionList::new();
        memory.add(0, pages << 12).unwrap();
        let spans = zone_spans(&memory, pages);
        let arena = PageArena::new(sparse_backing(&memory, &mut self.backing, &mut self.maps));
        let mut model = BuddyObjModel::new(
            ZONE_BASE,
            arena,
            buddy::PageData::new(0, &mut self.bytes),
            &spans,
            false,
        );
        model.memmap_init(&memory, pages).unwrap();
        model
            .memmap_init_reserved_pages(&RegionList::new(), pages)
            .unwrap();
        model
    }
}

fn reset_rcu() {
    task::boot_task_pool(2);
    rcu::gp::gp_state().reset_scenario();
    {
        let cpus = rcu::gp::rcu_data_cpus();
        for rdp in cpus.iter() {
            // SAFETY: scenario reset abandons every previous callback and reader.
            unsafe { rdp.reset() };
        }
    }
    rcu::gp::boot_smp_cpus_if_needed(0b0011);
    task::set_current_on_cpu(1, 1);
    task::set_current_on_cpu(0, 0);
}

fn device_model() -> DeviceModel {
    let mut model = DeviceModel::NEW;
    for (cpu, did) in [(0, 0), (1, 1)] {
        model.cpus[cpu].used = true;
        model.cpus[cpu].dev = did;
        model.devices[did as usize].used = true;
    }
    model
}

fn hotplug() -> CpuHotplugState {
    let mut hotplug = CpuHotplugState::new();
    hotplug.init(2, |_| true, |_| true, |cpu| cpu as u64);
    hotplug
}

#[test]
fn remove_offlines_cpu_through_production_owner() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_rcu();
    let mut storage = Storage::default();
    let mut buddy = storage.seeded_model(1024);
    let mut model = device_model();
    let mut state = SlubState::new();
    let mut hotplug = hotplug();

    hotplug
        .remove_cpu(1, 0, 1, &mut model, &mut state, &mut buddy, &[])
        .unwrap();

    assert!(!hotplug.cpus[1].online);
    assert!(model.devices[1].offline);
    assert!(!state.cpu_online[1]);
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_OFFLINE);
    assert_eq!(rcu::gp::gp_state().state.n_online_cpus, 1);
    assert!(!rcu::gp::rcu_data_cpus()[1].cpu_started);

    // device_offline is idempotent after a complete offline transition; it
    // must not turn the remaining single-online-CPU state into -EBUSY.
    hotplug
        .remove_cpu(1, 0, 1, &mut model, &mut state, &mut buddy, &[])
        .unwrap();
    assert_eq!(rcu::gp::gp_state().state.n_online_cpus, 1);
}

#[test]
fn pres_register_read_write_and_event_clear() {
    let mut hotplug = hotplug();
    hotplug.cpus[1].removing = true;
    hotplug.write(CPU_SELECTOR_OFFSET_WR, 32, 1).unwrap();
    assert_ne!(hotplug.read(CPU_FLAGS_OFFSET_RW, 8) & 4, 0);
    hotplug.write(CPU_FLAGS_OFFSET_RW, 8, 4).unwrap();
    assert_eq!(hotplug.read(CPU_FLAGS_OFFSET_RW, 8) & 4, 0);
    hotplug.write(CPU_CMD_OFFSET_WR, 8, 0).unwrap();
    assert_eq!(hotplug.read(CPU_CMD_DATA_OFFSET_RW, 32), 1);
    hotplug.write(CPU_CMD_OFFSET_WR, 8, 1).unwrap();
    hotplug.write(CPU_CMD_DATA_OFFSET_RW, 32, 9).unwrap();
    assert_eq!(hotplug.cpus[1].ost_event, 9);
}

#[test]
fn sync_read_does_not_grow_native_topology_for_firmware_slots() {
    let mut hotplug = hotplug();
    hotplug.sync_read(CPU_SELECTOR_OFFSET_WR, 2);
    hotplug.sync_read(CPU_FLAGS_OFFSET_RW, 1);

    assert!(!hotplug.cpus[2].present);
    assert!(!hotplug.cpus[2].online);
    assert_eq!(hotplug.read(CPU_FLAGS_OFFSET_RW, 8), 0);

    // The same operation remains live for a native possible CPU.
    hotplug.sync_read(CPU_SELECTOR_OFFSET_WR, 1);
    hotplug.sync_read(CPU_FLAGS_OFFSET_RW, 0);
    assert!(!hotplug.cpus[1].present);
}

#[test]
fn remove_rejects_non_hotpluggable_cpu_before_mutation() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_rcu();
    let mut storage = Storage::default();
    let mut buddy = storage.seeded_model(1024);
    let mut model = device_model();
    let mut state = SlubState::new();
    let mut hotplug = hotplug();

    assert_eq!(
        hotplug.remove_cpu(0, 1, 0, &mut model, &mut state, &mut buddy, &[]),
        Err(CpuHotplugError::NotSupported(SlabError::CpuhpInvalidState(
            CPUHP_OFFLINE,
        )))
    );
    assert!(hotplug.cpus[0].online);
    assert!(state.cpu_online[0]);
    assert_eq!(model.cpus[0].dev, 0);
}

static REMOVE_RETRY_CALLS: AtomicUsize = AtomicUsize::new(0);

fn fail_remove_once(
    _state: &mut SlubState,
    _model: &mut BuddyObjModel<'_>,
    _zonelist: &[usize],
    _cpu: usize,
) -> Result<(), SlabError> {
    if REMOVE_RETRY_CALLS.fetch_add(1, Ordering::SeqCst) == 0 {
        Err(SlabError::RcuQueueOverflow)
    } else {
        Ok(())
    }
}

#[test]
fn remove_retry_preserves_completed_owner_steps() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_rcu();
    REMOVE_RETRY_CALLS.store(0, Ordering::SeqCst);
    let mut storage = Storage::default();
    let mut buddy = storage.seeded_model(1024);
    let mut model = device_model();
    let mut state = SlubState::new();
    let mut hotplug = hotplug();
    state
        .cpuhp
        .setup_state_nocalls(42, Some("remove-retry"), None, Some(fail_remove_once))
        .unwrap();

    assert_eq!(
        hotplug.remove_cpu(1, 0, 1, &mut model, &mut state, &mut buddy, &[]),
        Err(CpuHotplugError::Failure(SlabError::RcuQueueOverflow))
    );
    assert_eq!(
        hotplug.remove_cpu(1, 0, 0, &mut model, &mut state, &mut buddy, &[]),
        Err(CpuHotplugError::Busy(SlabError::CpuhpTransitionActive))
    );
    assert_eq!(REMOVE_RETRY_CALLS.load(Ordering::SeqCst), 1);
    assert!(!state.cpu_online[1]);
    assert!(hotplug.cpus[1].online);
    hotplug
        .remove_cpu(1, 0, 1, &mut model, &mut state, &mut buddy, &[])
        .unwrap();

    assert!(!hotplug.cpus[1].online);
    assert!(model.devices[1].offline);
    assert!(!state.cpu_online[1]);
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_OFFLINE);
    assert_eq!(REMOVE_RETRY_CALLS.load(Ordering::SeqCst), 2);
}

#[test]
fn remove_rejects_inconsistent_partial_state_before_mutation() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_rcu();
    let mut storage = Storage::default();
    let mut buddy = storage.seeded_model(1024);
    let mut model = device_model();
    let mut state = SlubState::new();
    let mut hotplug = hotplug();
    state.cpuhp.cpu_state[1] = CPUHP_AP_IDLE_DEAD;
    state.cpu_online[1] = false;

    assert_eq!(
        hotplug.remove_cpu(1, 0, 1, &mut model, &mut state, &mut buddy, &[]),
        Err(CpuHotplugError::Invalid(SlabError::CpuhpInvalidState(
            CPUHP_AP_IDLE_DEAD,
        )))
    );
    assert!(hotplug.cpus[1].online);
    assert!(!model.devices[1].offline);
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_AP_IDLE_DEAD);
    assert_eq!(rcu::gp::gp_state().state.n_online_cpus, 2);
    assert!(rcu::gp::rcu_data_cpus()[1].cpu_started);
}

#[test]
fn error_classes_preserve_source_and_ost_status() {
    let busy = CpuHotplugError::from(SlabError::RcuBarrierStall);
    assert_eq!(busy, CpuHotplugError::Busy(SlabError::RcuBarrierStall));
    assert_eq!(busy.source(), SlabError::RcuBarrierStall);
    assert_eq!(busy.acpi_ost_status(), 0x82);

    let unsupported = CpuHotplugError::NotSupported(SlabError::CpuhpInvalidState(0));
    assert_eq!(unsupported.acpi_ost_status(), 0x80);
    assert_eq!(
        CpuHotplugError::from(SlabError::CpuhpDynamicStateUnsupported(42)),
        CpuHotplugError::Failure(SlabError::CpuhpDynamicStateUnsupported(42))
    );
    let invalid = CpuHotplugError::from(SlabError::CpuOutOfRange(9));
    assert_eq!(invalid.acpi_ost_status(), 0x01);
    let failure = CpuHotplugError::from(SlabError::RcuQueueOverflow);
    assert_eq!(
        failure,
        CpuHotplugError::Failure(SlabError::RcuQueueOverflow)
    );
    assert_eq!(failure.acpi_ost_status(), 0x01);
}

#[test]
fn remove_rejects_last_online_cpu() {
    let mut storage = Storage::default();
    let mut buddy = storage.seeded_model(1024);
    let mut model = device_model();
    let mut state = SlubState::new();
    let mut hotplug = hotplug();
    hotplug.cpus[0].online = false;
    state.cpu_online[0] = false;
    state.cpuhp.cpu_state[0] = CPUHP_OFFLINE;
    model.devices[0].offline = true;

    assert_eq!(
        hotplug.remove_cpu(1, 0, 1, &mut model, &mut state, &mut buddy, &[]),
        Err(CpuHotplugError::Busy(SlabError::RcuBarrierStall))
    );
    assert!(hotplug.cpus[1].online);
    assert!(state.cpu_online[1]);
    assert_eq!(model.cpus[1].dev, 1);
}
