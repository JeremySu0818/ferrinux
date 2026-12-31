// SPDX-License-Identifier: GPL-2.0-only
use std::sync::Mutex;

use task::signal::{
    ExitDecision, SignalDelivery, SignalError, SignalQueue, SignalState, PF_EXITING, PF_SIGNALED,
    SIGNAL_UNKILLABLE, SIGSEGV, SIGSTOP,
};

static TEST_LOCK: Mutex<()> = Mutex::new(());

const fn mask(sig: u32) -> u64 {
    1u64 << (sig - 1)
}

#[test]
fn forced_segv_reaches_global_init_group_exit() {
    let mut state = SignalState::new(true);
    let mut task_flags = 0;
    assert_eq!(state.flags() & SIGNAL_UNKILLABLE, SIGNAL_UNKILLABLE);
    assert_eq!(state.force_sig(SIGSEGV, true), Ok(SignalQueue::Queued));
    assert_eq!(state.flags() & SIGNAL_UNKILLABLE, 0);
    assert_eq!(state.pending(), mask(SIGSEGV));
    assert_eq!(
        state.get_signal(true, &mut task_flags),
        SignalDelivery::Fatal(SIGSEGV)
    );
    assert_ne!(task_flags & PF_SIGNALED, 0);
    assert_eq!(
        state.do_group_exit(SIGSEGV as i32, true, &mut task_flags),
        ExitDecision::GlobalInitPanic(SIGSEGV as i32)
    );
    assert_eq!(state.group_exit_code(), SIGSEGV as i32);
    assert_ne!(task_flags & PF_EXITING, 0);
}

#[test]
fn syscall_exit_shift_and_first_group_code_are_preserved() {
    let mut state = SignalState::new(true);
    let mut task_flags = 0;
    let code = task::signal::sys_exit_code(42);
    assert_eq!(code, 0x2a00);
    assert_eq!(
        state.do_group_exit(code, true, &mut task_flags),
        ExitDecision::GlobalInitPanic(0x2a00)
    );
    assert_eq!(
        state.do_group_exit(SIGSEGV as i32, true, &mut task_flags),
        ExitDecision::GlobalInitPanic(0x2a00)
    );
}

#[test]
fn forced_delivery_unblocks_and_resets_ignored_action() {
    let mut state = SignalState::new(false);
    let mut task_flags = 0;
    state.set_blocked(mask(SIGSEGV));
    state.set_action_masks(mask(SIGSEGV), 0);
    assert_eq!(state.force_sig(SIGSEGV, false), Ok(SignalQueue::Queued));
    assert_eq!(state.blocked(), 0);
    assert_eq!(state.pending(), mask(SIGSEGV));
    assert_eq!(
        state.get_signal(false, &mut task_flags),
        SignalDelivery::Fatal(SIGSEGV)
    );
}

#[test]
fn handler_stop_and_invalid_inputs_are_not_silently_discarded() {
    let mut handler = SignalState::new(false);
    let mut task_flags = 0;
    handler.set_action_masks(0, mask(SIGSEGV));
    assert_eq!(handler.force_sig(SIGSEGV, false), Ok(SignalQueue::Queued));
    assert_eq!(
        handler.get_signal(false, &mut task_flags),
        SignalDelivery::Handler(SIGSEGV)
    );
    assert_eq!(handler.pending(), 0);

    let mut stop = SignalState::new(false);
    assert_eq!(stop.force_sig(SIGSTOP, false), Ok(SignalQueue::Queued));
    assert_eq!(
        stop.get_signal(false, &mut task_flags),
        SignalDelivery::Stop(SIGSTOP)
    );

    let mut invalid = SignalState::new(false);
    assert_eq!(invalid.force_sig(0, false), Err(SignalError::InvalidSignal));
    assert_eq!(
        invalid.force_sig(65, false),
        Err(SignalError::InvalidSignal)
    );
}

#[test]
fn published_init_uses_the_same_signal_producer() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    task::create_init_task().unwrap();
    let mut task = task::current_task_mut().unwrap();
    assert_eq!(
        task.signal_state().flags() & SIGNAL_UNKILLABLE,
        SIGNAL_UNKILLABLE
    );
    assert_eq!(task.force_sig(SIGSEGV), Ok(SignalQueue::Queued));
    assert_eq!(task.get_signal(), SignalDelivery::Fatal(SIGSEGV));
    assert_eq!(
        task.do_group_exit(SIGSEGV as i32),
        ExitDecision::GlobalInitPanic(SIGSEGV as i32)
    );
}
