// SPDX-License-Identifier: GPL-2.0-only
//! Production RCU offline-owner integration through `slub_cpu_dead`.

mod rcu_fixture;

use buddy::{MIGRATE_UNMOVABLE, ZONE_DMA};
use rcu_fixture::{test_cache, Storage};
use slub::cache::SLAB_TYPESAFE_BY_RCU;
use slub::cpuhp::{
    cpuhp_offline_with_owner, CpuhpRcuOwner, RcuOfflineOwner, CPUHP_AP_IDLE_DEAD, CPUHP_OFFLINE,
    CPUHP_RCUTREE_PREP,
};
use slub::flush::register_slub_cpuhp;
use slub::rcu::{free_slab_deferred, synchronize_rcu, RcuKind};
use slub::sheaf::{new_slab, SlubState};
use slub::slab::{alloc_from_new_slab, SlabError, NUMA_NO_NODE, SLAB_ALLOC_DEFAULT};
use slub::slabmem;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

static TEST_LOCK: Mutex<()> = Mutex::new(());

struct NoopOwner;

impl CpuhpRcuOwner for NoopOwner {
    fn report_dead(&mut self, _cpu: usize) {}
    fn dead_cpu(&mut self, _cpu: usize) {}
    fn migrate_callbacks(&mut self, _outgoing: usize, _destination: usize) {}

    fn migrate_slub_callbacks(
        &mut self,
        _outgoing: usize,
        _destination: usize,
        _state: &mut SlubState,
        _model: &mut buddy::BuddyObjModel<'_>,
    ) -> Result<(), SlabError> {
        Ok(())
    }
}

fn duplicate_cb(
    _state: &mut SlubState,
    _model: &mut buddy::BuddyObjModel<'_>,
    _zonelist: &[usize],
    _cpu: usize,
) -> Result<(), SlabError> {
    Ok(())
}

static WALK_EVENTS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

fn walk_event(event: &'static str) {
    WALK_EVENTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(event);
}

fn ap_callback(
    _state: &mut SlubState,
    _model: &mut buddy::BuddyObjModel<'_>,
    _zonelist: &[usize],
    _cpu: usize,
) -> Result<(), SlabError> {
    walk_event("ap");
    Ok(())
}

fn control_callback(
    _state: &mut SlubState,
    _model: &mut buddy::BuddyObjModel<'_>,
    _zonelist: &[usize],
    _cpu: usize,
) -> Result<(), SlabError> {
    walk_event("control");
    Ok(())
}

fn slub_callback(
    _state: &mut SlubState,
    _model: &mut buddy::BuddyObjModel<'_>,
    _zonelist: &[usize],
    _cpu: usize,
) -> Result<(), SlabError> {
    walk_event("slub");
    Ok(())
}

struct RecordingOwner;

impl CpuhpRcuOwner for RecordingOwner {
    fn report_dead(&mut self, _cpu: usize) {
        walk_event("report");
    }

    fn dead_cpu(&mut self, _cpu: usize) {
        walk_event("dead");
    }

    fn migrate_callbacks(&mut self, _outgoing: usize, _destination: usize) {
        walk_event("migrate");
    }

    fn migrate_slub_callbacks(
        &mut self,
        _outgoing: usize,
        _destination: usize,
        _state: &mut SlubState,
        _model: &mut buddy::BuddyObjModel<'_>,
    ) -> Result<(), SlabError> {
        Ok(())
    }
}

struct PanicMigrationOwner {
    inner: RcuOfflineOwner,
    panic_once: bool,
    panic_dead_once: bool,
    fail_slub_once: bool,
}

impl CpuhpRcuOwner for PanicMigrationOwner {
    fn validate(&self, outgoing: usize, destination: usize) -> Result<(), SlabError> {
        self.inner.validate(outgoing, destination)
    }

    fn validate_at(
        &self,
        outgoing: usize,
        destination: usize,
        previous: i32,
    ) -> Result<(), SlabError> {
        self.inner.validate_at(outgoing, destination, previous)
    }

    fn report_dead(&mut self, cpu: usize) {
        self.inner.report_dead(cpu);
    }

    fn dead_cpu(&mut self, cpu: usize) {
        if self.panic_dead_once {
            self.panic_dead_once = false;
            panic!("injected dead-count unwind");
        }
        self.inner.dead_cpu(cpu);
    }

    fn migrate_callbacks(&mut self, outgoing: usize, destination: usize) {
        if self.panic_once {
            self.panic_once = false;
            panic!("injected callback migration unwind");
        }
        self.inner.migrate_callbacks(outgoing, destination);
    }

    fn migrate_slub_callbacks(
        &mut self,
        outgoing: usize,
        destination: usize,
        state: &mut SlubState,
        model: &mut buddy::BuddyObjModel<'_>,
    ) -> Result<(), SlabError> {
        if self.fail_slub_once {
            self.fail_slub_once = false;
            return Err(SlabError::RcuQueueOverflow);
        }
        self.inner
            .migrate_slub_callbacks(outgoing, destination, state, model)
    }

    fn callbacks_migrated(&self) -> bool {
        self.inner.callbacks_migrated()
    }

    fn dead_count_updated(&self) -> bool {
        self.inner.dead_count_updated()
    }
}

#[test]
fn owner_operations_follow_cpuhp_walk_boundaries() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    WALK_EVENTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    // CPUHP_AP_CACHECTRL_STARTING=86 is in the outgoing AP teardown
    // range. State 42 is a lower control-CPU callback after RCUTREE_PREP.
    for (step, callback) in [
        (86, ap_callback as slub::cpuhp::CpuhpCallback),
        (42, control_callback as slub::cpuhp::CpuhpCallback),
        (10, slub_callback as slub::cpuhp::CpuhpCallback),
    ] {
        state
            .cpuhp
            .setup_state_nocalls(step, Some("walk-order"), None, Some(callback))
            .unwrap();
    }

    let mut owner = RecordingOwner;
    cpuhp_offline_with_owner(&mut state, &mut model, &[], 1, 0, &mut owner).unwrap();

    let events = WALK_EVENTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    assert_eq!(
        events,
        vec!["ap", "report", "migrate", "dead", "control", "slub"]
    );
}

static RETRY_CALLS: AtomicUsize = AtomicUsize::new(0);

fn fail_once_control(
    _state: &mut SlubState,
    _model: &mut buddy::BuddyObjModel<'_>,
    _zonelist: &[usize],
    _cpu: usize,
) -> Result<(), SlabError> {
    if RETRY_CALLS.fetch_add(1, Ordering::SeqCst) == 0 {
        Err(SlabError::RcuQueueOverflow)
    } else {
        Ok(())
    }
}

#[test]
fn owner_retry_preserves_completed_rcu_transitions() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(2);
    {
        let mut gp = rcu::gp::gp_state();
        gp.reset_scenario();
    }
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
    RETRY_CALLS.store(0, Ordering::SeqCst);

    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state
        .cpuhp
        .setup_state_nocalls(42, Some("retry-control"), None, Some(fail_once_control))
        .unwrap();
    let mut owner = RcuOfflineOwner::new(1).unwrap();

    assert_eq!(
        cpuhp_offline_with_owner(&mut state, &mut model, &[], 1, 0, &mut owner),
        Err(SlabError::RcuQueueOverflow)
    );
    cpuhp_offline_with_owner(&mut state, &mut model, &[], 1, 0, &mut owner).unwrap();
    drop(owner);
    assert_eq!(RETRY_CALLS.load(Ordering::SeqCst), 2);
    assert_eq!(rcu::gp::gp_state().state.n_online_cpus, 1);
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_OFFLINE);
}

#[test]
fn owner_recovers_interrupted_callback_migration() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(2);
    {
        let mut gp = rcu::gp::gp_state();
        gp.reset_scenario();
    }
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

    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    let mut owner = PanicMigrationOwner {
        inner: RcuOfflineOwner::new(1).unwrap(),
        panic_once: true,
        panic_dead_once: false,
        fail_slub_once: false,
    };
    let first = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        cpuhp_offline_with_owner(&mut state, &mut model, &[], 1, 0, &mut owner)
    }));
    assert!(first.is_err());
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_AP_IDLE_DEAD);

    cpuhp_offline_with_owner(&mut state, &mut model, &[], 1, 0, &mut owner).unwrap();
    drop(owner);
    assert_eq!(rcu::gp::gp_state().state.n_online_cpus, 1);
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_OFFLINE);
}

#[test]
fn owner_recovers_interrupted_dead_count() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(2);
    {
        let mut gp = rcu::gp::gp_state();
        gp.reset_scenario();
    }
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

    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    let mut owner = PanicMigrationOwner {
        inner: RcuOfflineOwner::new(1).unwrap(),
        panic_once: false,
        panic_dead_once: true,
        fail_slub_once: false,
    };
    let first = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        cpuhp_offline_with_owner(&mut state, &mut model, &[], 1, 0, &mut owner)
    }));
    assert!(first.is_err());
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_RCUTREE_PREP - 1);

    cpuhp_offline_with_owner(&mut state, &mut model, &[], 1, 0, &mut owner).unwrap();
    drop(owner);
    assert_eq!(rcu::gp::gp_state().state.n_online_cpus, 1);
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_OFFLINE);
}

#[test]
fn offline_owner_preserves_reader_and_migrates_callback() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(2);
    {
        let mut gp = rcu::gp::gp_state();
        gp.reset_scenario();
    }
    {
        let cpus = rcu::gp::rcu_data_cpus();
        for rdp in cpus.iter() {
            // SAFETY: scenario reset abandons every previous callback and reader.
            unsafe { rdp.reset() };
        }
    }
    rcu::gp::boot_smp_cpus_if_needed(0b0011);
    {
        let mut gp = rcu::gp::gp_state();
        gp.state.gp_seq = 12;
        gp.state.gp_state = rcu::gp::RCU_GP_DOING_FQS;
        gp.node.gp_seq = 12;
        gp.node.qsmask = 0b10;
    }

    task::set_current_on_cpu(1, 1);
    task::rcu_read_lock();

    // Produce real XArray node callbacks while the reader on CPU1 remains
    // open.  The node pool is scenario-owned and has no surviving users.
    // SAFETY: this test holds the serialization lock and abandons the prior
    // scenario's nodes before rebuilding the cache.
    unsafe { xarray::node_cache().rebuild(8) };
    let xa = xarray::XArray::new();
    let value = xarray::xa_mk_value(9);
    unsafe {
        assert_eq!(xarray::xa_store(&xa, 64, value, xarray::GFP_KERNEL), 0);
        assert_eq!(xarray::xa_erase(&xa, 64), value);
    }
    task::set_current_on_cpu(0, 0);

    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 800)
        .unwrap();
    let mut state = SlubState::new();
    let mut cache = test_cache(0);
    cache.sheaf_capacity = 4;
    let id = state.registry.insert(cache).unwrap();
    let main0 = state.sheaf_pool.alloc(id, 4).unwrap();
    state.cache_sheaves[id as usize].percpu[0].main = main0;
    let main1 = state.sheaf_pool.alloc(id, 4).unwrap();
    state.cache_sheaves[id as usize].percpu[1].main = main1;
    state.barns[id as usize].allocated = true;
    let zones = [ZONE_DMA];
    let slab = new_slab(
        &mut state,
        &mut model,
        &zones,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    let snapshot = *state.registry.get(id).unwrap();
    let mut out = [0u64; 1];
    alloc_from_new_slab(
        &mut model,
        &mut state.node_lists[id as usize],
        &snapshot,
        slab.base_pfn,
        &mut out,
        1,
    )
    .unwrap();
    state.sheaf_pool.get_mut(main1).unwrap().objects[0] = out[0];
    state.sheaf_pool.get_mut(main1).unwrap().size = 1;
    register_slub_cpuhp(&mut state).unwrap();

    let mut expected = Vec::new();
    {
        let cpus = rcu::gp::rcu_data_cpus();
        let mut current = cpus[1].cblist.head();
        while !current.is_null() {
            let node = current as u64 - xarray::XA_NODE_RCU_HEAD_OFFSET as u64;
            assert!(
                xarray::node_cache().id_of(node).is_some(),
                "offline fixture callback is not an XArray node"
            );
            expected.push(current as usize);
            current = unsafe { (*current).next };
        }
    }
    assert_eq!(expected.len(), 2, "the store/erase must free two nodes");

    let mut owner = RcuOfflineOwner::new(1).unwrap();
    cpuhp_offline_with_owner(&mut state, &mut model, &zones, 1, 0, &mut owner).unwrap();
    drop(owner);

    {
        let gp = rcu::gp::gp_state();
        assert_eq!(gp.state.n_online_cpus, 1);
        assert_eq!(gp.node.qsmaskinitnext & 0b10, 0);
    }
    {
        let cpus = rcu::gp::rcu_data_cpus();
        assert!(!cpus[1].cpu_started);
        assert!(!cpus[1].cblist.is_enabled());
        assert_eq!(cpus[1].cblist.n_cbs(), 0);
        for expected_head in expected {
            let mut current = cpus[0].cblist.head();
            let mut found = false;
            while !current.is_null() {
                if current as usize == expected_head {
                    found = true;
                    break;
                }
                current = unsafe { (*current).next };
            }
            assert!(found, "an outgoing XArray callback was not migrated");
        }
    }
    assert!(!state.cpu_online[1]);
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_OFFLINE);
    assert!(!state.cpus[1].interrupts_enabled());
    assert!(state.cpus[0].interrupts_enabled());
    assert_eq!(state.sheaf_pool.get(main1).unwrap().size, 0);
    assert_eq!(task::task_mut(1).rcu_read_lock_nesting, 1);

    task::set_current_on_cpu(1, 1);
    task::rcu_read_unlock();
    assert_eq!(task::task_mut(1).rcu_read_lock_nesting, 0);
}

#[test]
fn offline_owner_migrates_real_slub_callback_queue() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(2);
    {
        let mut gp = rcu::gp::gp_state();
        gp.reset_scenario();
    }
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

    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 800)
        .unwrap();
    let mut state = SlubState::new();
    state.current_cpu = 1;
    let id = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let zones = [ZONE_DMA];
    let alloc = new_slab(
        &mut state,
        &mut model,
        &zones,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("slab");
    let pfn = alloc.base_pfn;
    free_slab_deferred(&mut state, &mut model, id, pfn).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 1);
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);

    let mut owner = RcuOfflineOwner::new(1).unwrap();
    cpuhp_offline_with_owner(&mut state, &mut model, &zones, 1, 0, &mut owner).unwrap();
    drop(owner);

    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 0);
    let destination = state.rcu_for_cpu_ref(0).unwrap();
    assert!(destination
        .pending_slice()
        .iter()
        .flatten()
        .any(|(kind, _)| matches!(kind, RcuKind::Slab(candidate, _) if *candidate == pfn)));

    state.current_cpu = 0;
    for _ in 0..4 {
        if state.rcu_for_cpu_ref(0).unwrap().pending_len() == 0 {
            break;
        }
        synchronize_rcu(&mut state, &mut model, &zones).unwrap();
    }
    assert!(!slabmem::is_slab(&model, pfn));
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);
}

#[test]
fn offline_owner_retries_slub_migration_after_preflight_failure() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(2);
    {
        let mut gp = rcu::gp::gp_state();
        gp.reset_scenario();
    }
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

    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 800)
        .unwrap();
    let mut state = SlubState::new();
    state.current_cpu = 1;
    let id = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let zones = [ZONE_DMA];
    let alloc = new_slab(
        &mut state,
        &mut model,
        &zones,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("slab");
    let pfn = alloc.base_pfn;
    free_slab_deferred(&mut state, &mut model, id, pfn).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 1);

    let mut owner = PanicMigrationOwner {
        inner: RcuOfflineOwner::new(1).unwrap(),
        panic_once: false,
        panic_dead_once: false,
        fail_slub_once: true,
    };
    assert_eq!(
        cpuhp_offline_with_owner(&mut state, &mut model, &zones, 1, 0, &mut owner),
        Err(SlabError::RcuQueueOverflow)
    );
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_AP_IDLE_DEAD);
    assert_eq!(state.cpuhp.last_error[1], Some(SlabError::RcuQueueOverflow));
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 1);

    cpuhp_offline_with_owner(&mut state, &mut model, &zones, 1, 0, &mut owner).unwrap();
    drop(owner);
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 0);

    state.current_cpu = 0;
    for _ in 0..4 {
        if state.rcu_for_cpu_ref(0).unwrap().pending_len() == 0 {
            break;
        }
        synchronize_rcu(&mut state, &mut model, &zones).unwrap();
    }
    assert!(!slabmem::is_slab(&model, pfn));
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);
}

#[test]
fn owner_rejects_idle_dead_state_without_report() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(2);
    {
        let mut gp = rcu::gp::gp_state();
        gp.reset_scenario();
    }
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

    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state.cpuhp.cpu_state[1] = CPUHP_AP_IDLE_DEAD;
    state.cpu_online[1] = false;
    let mut owner = RcuOfflineOwner::new(1).unwrap();

    assert_eq!(
        cpuhp_offline_with_owner(&mut state, &mut model, &[], 1, 0, &mut owner),
        Err(SlabError::CpuhpInvalidState(CPUHP_AP_IDLE_DEAD))
    );
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_AP_IDLE_DEAD);
    drop(owner);
    assert_eq!(rcu::gp::gp_state().state.n_online_cpus, 2);
    assert!(rcu::gp::rcu_data_cpus()[1].cpu_started);
}

#[test]
fn owner_rejects_uninitialized_rcu() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    {
        let mut gp = rcu::gp::gp_state();
        gp.reset_scenario();
    }
    {
        let cpus = rcu::gp::rcu_data_cpus();
        for rdp in cpus.iter() {
            // SAFETY: scenario reset abandons every previous callback and reader.
            unsafe { rdp.reset() };
        }
    }

    assert!(matches!(
        RcuOfflineOwner::new(0),
        Err(SlabError::RcuCpuUnavailable(0))
    ));
}

#[test]
fn owner_rejects_unstarted_destination() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    {
        let mut gp = rcu::gp::gp_state();
        gp.reset_scenario();
    }
    {
        let cpus = rcu::gp::rcu_data_cpus();
        for rdp in cpus.iter() {
            // SAFETY: scenario reset abandons every previous callback and reader.
            unsafe { rdp.reset() };
        }
    }
    rcu::gp::boot_smp_cpus_if_needed(0b0001);
    task::set_current_on_cpu(0, 0);

    let owner = RcuOfflineOwner::new(0).unwrap();
    assert_eq!(owner.validate(0, 1), Err(SlabError::RcuCpuUnavailable(1)));
}

#[test]
fn owner_rejects_duplicate_rcutree_startup_callback() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state
        .cpuhp
        .setup_state_nocalls(
            CPUHP_RCUTREE_PREP,
            Some("duplicate-rcu-startup"),
            Some(duplicate_cb),
            None,
        )
        .unwrap();
    let mut owner = NoopOwner;

    assert_eq!(
        cpuhp_offline_with_owner(&mut state, &mut model, &[], 1, 0, &mut owner),
        Err(SlabError::CpuhpBusy(CPUHP_RCUTREE_PREP))
    );
}

#[test]
fn owner_rejects_duplicate_rcutree_callback() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state
        .cpuhp
        .setup_state_nocalls(
            CPUHP_RCUTREE_PREP,
            Some("duplicate-rcu-prepare"),
            None,
            Some(duplicate_cb),
        )
        .unwrap();
    let mut owner = NoopOwner;

    assert_eq!(
        cpuhp_offline_with_owner(&mut state, &mut model, &[], 1, 0, &mut owner),
        Err(SlabError::CpuhpBusy(CPUHP_RCUTREE_PREP))
    );
}

#[test]
fn owner_retry_skips_completed_slub_migration() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
    RETRY_CALLS.store(0, Ordering::SeqCst);

    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 905)
        .unwrap();
    let mut state = SlubState::new();
    let _cache = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    state
        .cpuhp
        .setup_state_nocalls(42, Some("retry-control"), None, Some(fail_once_control))
        .unwrap();
    let mut owner = RcuOfflineOwner::new(1).unwrap();

    assert_eq!(
        cpuhp_offline_with_owner(&mut state, &mut model, &[ZONE_DMA], 1, 0, &mut owner),
        Err(SlabError::RcuQueueOverflow)
    );
    assert!(owner.callbacks_migrated());

    // Even if a stray callback is present on the dead CPU before retry, a
    // completed migration must be idempotent and not migrate a second time.
    state
        .rcu_for_cpu(1)
        .unwrap()
        .call_rcu(RcuKind::Barrier(777))
        .unwrap();
    let before_dst = state.rcu_for_cpu_ref(0).unwrap().pending_len();
    cpuhp_offline_with_owner(&mut state, &mut model, &[ZONE_DMA], 1, 0, &mut owner).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), before_dst);
    drop(owner);
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_OFFLINE);
}

#[test]
fn migrated_pending_callback_waits_for_destination_grace_period() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(2);
    rcu::gp::gp_state().reset_scenario();
    {
        let cpus = rcu::gp::rcu_data_cpus();
        for rdp in cpus.iter() {
            // SAFETY: fresh serialized scenario abandons prior callback heads.
            unsafe { rdp.reset() };
        }
    }
    rcu::gp::boot_smp_cpus_if_needed(0b0011);
    task::set_current_on_cpu(1, 1);
    task::set_current_on_cpu(0, 0);

    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 900)
        .unwrap();
    let mut state = SlubState::new();
    let cache = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    synchronize_rcu(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().completed_gp, 1);
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().completed_gp, 0);

    // An RCU reader on CPU0 spans CPU1's pending deferral and offline handoff.
    task::rcu_read_lock();

    state.current_cpu = 1;
    let slab = new_slab(
        &mut state,
        &mut model,
        &[ZONE_DMA],
        cache,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    free_slab_deferred(&mut state, &mut model, cache, slab.base_pfn).unwrap();
    state.current_cpu = 0;

    let mut owner = RcuOfflineOwner::new(1).unwrap();
    cpuhp_offline_with_owner(&mut state, &mut model, &[ZONE_DMA], 1, 0, &mut owner).unwrap();
    drop(owner);

    assert_eq!(
        slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]),
        Err(SlabError::RcuGracePending)
    );
    assert!(
        slabmem::is_slab(&model, slab.base_pfn),
        "migrated pending slab must survive while reader holds rcu_read_lock"
    );

    task::rcu_read_unlock();
    slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    assert!(!slabmem::is_slab(&model, slab.base_pfn));
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);
}

#[test]
fn migrated_higher_generation_source_drains_without_stall() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(2);
    rcu::gp::gp_state().reset_scenario();
    {
        let cpus = rcu::gp::rcu_data_cpus();
        for rdp in cpus.iter() {
            // SAFETY: fresh serialized scenario abandons prior callback heads.
            unsafe { rdp.reset() };
        }
    }
    rcu::gp::boot_smp_cpus_if_needed(0b0011);
    task::set_current_on_cpu(1, 1);
    task::set_current_on_cpu(0, 0);

    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 901)
        .unwrap();
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 902)
        .unwrap();
    let mut state = SlubState::new();
    let cache = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();

    // CPU1 advances two grace periods while CPU0 remains at completed_gp == 0.
    state.current_cpu = 1;
    let done_slab = new_slab(
        &mut state,
        &mut model,
        &[ZONE_DMA],
        cache,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    synchronize_rcu(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    free_slab_deferred(&mut state, &mut model, cache, done_slab.base_pfn).unwrap();
    // Advance CPU1's completed_gp so done_slab is DONE on CPU1, then enqueue
    // a pending slab at stamp 3.
    state.rcu_for_cpu(1).unwrap().completed_gp = 2;
    let pend_slab = new_slab(
        &mut state,
        &mut model,
        &[ZONE_DMA],
        cache,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    free_slab_deferred(&mut state, &mut model, cache, pend_slab.base_pfn).unwrap();
    state.current_cpu = 0;

    let mut owner = RcuOfflineOwner::new(1).unwrap();
    cpuhp_offline_with_owner(&mut state, &mut model, &[ZONE_DMA], 1, 0, &mut owner).unwrap();
    drop(owner);

    slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    assert!(!slabmem::is_slab(&model, done_slab.base_pfn));
    assert!(!slabmem::is_slab(&model, pend_slab.base_pfn));
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);
}
