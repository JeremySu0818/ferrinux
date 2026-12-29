// SPDX-License-Identifier: GPL-2.0-only
#[allow(dead_code)]
mod rcu_fixture;

use buddy::ZONE_DMA;
use rcu_fixture::Storage;
use slub::cpuhp::{
    cpuhp_ap_online, cpuhp_up_callbacks, cpuhp_up_callbacks_with_target, notify_cpu_starting,
    set_cpu_online, CPUHP_AP_ONLINE, CPUHP_BRINGUP_CPU, CPUHP_OFFLINE, CPUHP_ONLINE,
};
use slub::sheaf::{SlubState, NR_POSSIBLE_CPUS};
use slub::slab::SlabError;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static TEST_LOCK: Mutex<()> = Mutex::new(());
static EVENTS: Mutex<Vec<(char, usize, usize, bool)>> = Mutex::new(Vec::new());
static FAIL_STARTUP_10: AtomicBool = AtomicBool::new(false);
static FAIL_TEARDOWN_8: AtomicBool = AtomicBool::new(false);
static NESTED_UP_REJECTED: AtomicBool = AtomicBool::new(false);

fn record(kind: char, step: usize, state: &SlubState, cpu: usize) {
    EVENTS.lock().unwrap_or_else(|e| e.into_inner()).push((
        kind,
        step,
        state.cpuhp.cpu_state[cpu] as usize,
        state.cpu_online[cpu],
    ));
}

fn startup_6(
    state: &mut SlubState,
    _model: &mut buddy::BuddyObjModel<'_>,
    _zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    record('S', 6, state, cpu);
    Ok(())
}

fn startup_10(
    state: &mut SlubState,
    _model: &mut buddy::BuddyObjModel<'_>,
    _zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    record('S', 10, state, cpu);
    if FAIL_STARTUP_10.swap(false, Ordering::SeqCst) {
        Err(SlabError::RcuQueueOverflow)
    } else {
        Ok(())
    }
}

fn startup_84(
    state: &mut SlubState,
    _model: &mut buddy::BuddyObjModel<'_>,
    _zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    record('S', 84, state, cpu);
    Err(SlabError::RcuQueueOverflow)
}

fn startup_85(
    state: &mut SlubState,
    _model: &mut buddy::BuddyObjModel<'_>,
    _zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    record('S', 85, state, cpu);
    Ok(())
}

fn startup_143(
    state: &mut SlubState,
    _model: &mut buddy::BuddyObjModel<'_>,
    _zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    record('S', 143, state, cpu);
    Err(SlabError::RcuQueueOverflow)
}

fn teardown_8(
    state: &mut SlubState,
    _model: &mut buddy::BuddyObjModel<'_>,
    _zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    record('T', 8, state, cpu);
    if FAIL_TEARDOWN_8.swap(false, Ordering::SeqCst) {
        Err(SlabError::SheafDeferQueueOverflow)
    } else {
        Ok(())
    }
}

fn teardown_6(
    state: &mut SlubState,
    _model: &mut buddy::BuddyObjModel<'_>,
    _zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    record('T', 6, state, cpu);
    Ok(())
}

fn reentrant_up(
    state: &mut SlubState,
    model: &mut buddy::BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    let nested = cpuhp_up_callbacks(state, model, zonelist, cpu, CPUHP_BRINGUP_CPU);
    NESTED_UP_REJECTED.store(
        matches!(nested, Err(SlabError::CpuhpTransitionActive)),
        Ordering::SeqCst,
    );
    Err(SlabError::RcuQueueOverflow)
}

fn reset() {
    EVENTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    FAIL_STARTUP_10.store(false, Ordering::SeqCst);
    FAIL_TEARDOWN_8.store(false, Ordering::SeqCst);
    NESTED_UP_REJECTED.store(false, Ordering::SeqCst);
}

fn register(
    state: &mut SlubState,
    step: i32,
    startup: Option<slub::cpuhp::CpuhpCallback>,
    teardown: Option<slub::cpuhp::CpuhpCallback>,
) {
    state
        .cpuhp
        .setup_state_nocalls(step, Some("up-test"), startup, teardown)
        .unwrap();
}

fn events() -> Vec<(char, usize, usize, bool)> {
    EVENTS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[test]
fn up_walk_preserves_online_publication_boundary() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset();
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state.cpuhp.cpu_state[1] = CPUHP_OFFLINE;
    state.cpuhp.target[1] = CPUHP_OFFLINE;
    state.cpu_online[1] = false;
    register(&mut state, 6, Some(startup_6), Some(teardown_6));
    register(&mut state, 10, Some(startup_10), Some(teardown_8));

    cpuhp_up_callbacks(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_BRINGUP_CPU).unwrap();
    assert_eq!(events(), vec![('S', 6, 6, false), ('S', 10, 10, false)]);
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_BRINGUP_CPU);
    assert_eq!(state.cpuhp.target[1], CPUHP_BRINGUP_CPU);
    assert!(state.cpuhp.bringup[1]);
    assert!(!state.cpuhp.rollback[1]);
    assert!(!state.cpu_online[1]);

    // An already-reached BP target is a no-op, not a second callback walk.
    cpuhp_up_callbacks(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_BRINGUP_CPU).unwrap();
    assert_eq!(events().len(), 2);
}

#[test]
fn failed_startup_rolls_back_and_can_retry() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset();
    FAIL_STARTUP_10.store(true, Ordering::SeqCst);
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state.cpuhp.cpu_state[1] = CPUHP_OFFLINE;
    state.cpuhp.target[1] = CPUHP_OFFLINE;
    state.cpu_online[1] = false;
    register(&mut state, 6, Some(startup_6), Some(teardown_6));
    register(&mut state, 10, Some(startup_10), Some(teardown_8));

    assert_eq!(
        cpuhp_up_callbacks(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_BRINGUP_CPU),
        Err(SlabError::RcuQueueOverflow)
    );
    assert_eq!(
        events(),
        vec![('S', 6, 6, false), ('S', 10, 10, false), ('T', 6, 5, false),]
    );
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_OFFLINE);
    assert_eq!(state.cpuhp.target[1], CPUHP_OFFLINE);
    assert!(!state.cpuhp.bringup[1]);
    assert!(state.cpuhp.rollback[1]);
    assert!(!state.cpu_online[1]);
    assert_eq!(state.cpuhp.last_error[1], Some(SlabError::RcuQueueOverflow));
    assert_eq!(state.cpuhp.rollback_error[1], None);

    EVENTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    cpuhp_up_callbacks(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_BRINGUP_CPU).unwrap();
    assert_eq!(events(), vec![('S', 6, 6, false), ('S', 10, 10, false)]);
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_BRINGUP_CPU);
    assert!(!state.cpu_online[1]);
    assert_eq!(state.cpuhp.last_error[1], None);
    assert_eq!(state.cpuhp.rollback_error[1], None);
}

#[test]
fn rollback_failure_preserves_partial_state_and_both_errors() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset();
    FAIL_STARTUP_10.store(true, Ordering::SeqCst);
    FAIL_TEARDOWN_8.store(true, Ordering::SeqCst);
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state.cpuhp.cpu_state[1] = 5;
    state.cpuhp.target[1] = 5;
    state.cpu_online[1] = false;
    register(&mut state, 6, Some(startup_6), Some(teardown_6));
    register(&mut state, 8, None, Some(teardown_8));
    register(&mut state, 10, Some(startup_10), Some(teardown_8));

    assert_eq!(
        cpuhp_up_callbacks(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_BRINGUP_CPU),
        Err(SlabError::RcuQueueOverflow)
    );
    assert_eq!(
        events(),
        vec![('S', 6, 6, false), ('S', 10, 10, false), ('T', 8, 7, false),]
    );
    assert_eq!(state.cpuhp.cpu_state[1], 7);
    assert_eq!(state.cpuhp.target[1], 5);
    assert!(!state.cpuhp.bringup[1]);
    assert!(state.cpuhp.rollback[1]);
    assert!(!state.cpu_online[1]);
    assert_eq!(state.cpuhp.last_error[1], Some(SlabError::RcuQueueOverflow));
    assert_eq!(
        state.cpuhp.rollback_error[1],
        Some(SlabError::SheafDeferQueueOverflow)
    );
}

#[test]
fn up_rejects_bad_cpu_and_nested_transition_atomically() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset();
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state.cpuhp.cpu_state[1] = CPUHP_OFFLINE;
    state.cpuhp.target[1] = CPUHP_OFFLINE;
    state.cpu_online[1] = false;
    register(&mut state, 6, Some(reentrant_up), None);

    assert_eq!(
        cpuhp_up_callbacks(
            &mut state,
            &mut model,
            &[ZONE_DMA],
            NR_POSSIBLE_CPUS,
            CPUHP_BRINGUP_CPU,
        ),
        Err(SlabError::CpuOutOfRange(NR_POSSIBLE_CPUS))
    );
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_OFFLINE);
    assert!(!state.cpu_online[1]);

    assert_eq!(
        cpuhp_up_callbacks(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_BRINGUP_CPU),
        Err(SlabError::RcuQueueOverflow)
    );
    assert!(NESTED_UP_REJECTED.load(Ordering::SeqCst));
    assert!(!state.cpuhp.transition_active());
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_OFFLINE);
    assert!(!state.cpu_online[1]);
}

#[test]
fn up_rejects_ap_target_and_preserves_later_state() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset();
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state.cpuhp.cpu_state[1] = CPUHP_OFFLINE;
    state.cpuhp.target[1] = CPUHP_OFFLINE;
    state.cpu_online[1] = false;
    register(&mut state, 6, Some(startup_6), None);

    assert_eq!(
        cpuhp_up_callbacks(
            &mut state,
            &mut model,
            &[ZONE_DMA],
            1,
            CPUHP_BRINGUP_CPU + 1,
        ),
        Err(SlabError::CpuhpInvalidState(CPUHP_BRINGUP_CPU + 1))
    );
    assert!(events().is_empty());
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_OFFLINE);

    state.cpuhp.cpu_state[1] = CPUHP_BRINGUP_CPU + 1;
    cpuhp_up_callbacks(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_BRINGUP_CPU).unwrap();
    assert!(events().is_empty());
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_BRINGUP_CPU + 1);
    assert!(!state.cpu_online[1]);
}

#[test]
fn ap_target_preserves_final_target_and_publication_boundary() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset();
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state.cpuhp.cpu_state[1] = CPUHP_OFFLINE;
    state.cpuhp.target[1] = CPUHP_OFFLINE;
    state.cpu_online[1] = false;
    register(&mut state, 6, Some(startup_6), Some(teardown_6));
    register(&mut state, 10, Some(startup_10), Some(teardown_8));
    register(&mut state, 84, Some(startup_84), None);
    register(&mut state, 85, Some(startup_85), None);

    cpuhp_up_callbacks_with_target(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_ONLINE).unwrap();
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_BRINGUP_CPU);
    assert_eq!(state.cpuhp.target[1], CPUHP_ONLINE);
    assert!(!state.cpu_online[1]);
    assert_eq!(events(), vec![('S', 6, 6, false), ('S', 10, 10, false)]);

    notify_cpu_starting(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_ONLINE).unwrap();
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_AP_ONLINE);
    assert_eq!(state.cpuhp.target[1], CPUHP_ONLINE);
    assert!(!state.cpu_online[1]);
    assert_eq!(state.cpuhp.last_error[1], Some(SlabError::RcuQueueOverflow));
    assert!(events().contains(&('S', 85, 85, false)));

    set_cpu_online(&mut state, 1, true).unwrap();
    assert!(state.cpu_online[1]);
    cpuhp_ap_online(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_ONLINE).unwrap();
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_ONLINE);
    assert_eq!(state.cpuhp.target[1], CPUHP_ONLINE);
    assert!(state.cpu_online[1]);

    let event_count = events().len();
    notify_cpu_starting(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_ONLINE).unwrap();
    cpuhp_ap_online(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_ONLINE).unwrap();
    assert_eq!(events().len(), event_count);
}

#[test]
fn ap_online_failure_preserves_mask_and_original_error() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset();
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state.cpuhp.cpu_state[1] = CPUHP_AP_ONLINE;
    state.cpuhp.target[1] = CPUHP_ONLINE;
    state.cpu_online[1] = true;
    register(&mut state, 143, Some(startup_143), None);

    assert_eq!(
        cpuhp_ap_online(&mut state, &mut model, &[ZONE_DMA], 1, CPUHP_ONLINE),
        Err(SlabError::RcuQueueOverflow)
    );
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_AP_ONLINE);
    assert_eq!(state.cpuhp.target[1], CPUHP_AP_ONLINE);
    assert!(state.cpuhp.rollback[1]);
    assert!(state.cpu_online[1]);
    assert_eq!(state.cpuhp.last_error[1], Some(SlabError::RcuQueueOverflow));
}
