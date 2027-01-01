// SPDX-License-Identifier: GPL-2.0-only
use std::sync::Mutex;

use task::signal::{
    ExitDecision, SignalDelivery, SignalError, SignalQueue, SignalState, PF_EXITING, PF_SIGNALED,
    SIGNAL_UNKILLABLE, SIGSEGV, SIGSTOP, SIG_BLOCK, SIG_SETMASK, SIG_UNBLOCK,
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

#[test]
fn prepare_flushes_opposites_before_ignoring_continue() {
    let mut state = SignalState::new(false);
    for sig in 19..=22 {
        assert_eq!(state.force_sig(sig, false), Ok(SignalQueue::Queued));
    }
    let cont = state.force_sig(18, false);
    assert_eq!((cont, state.pending()), (Ok(SignalQueue::Dropped), 0));
    assert_eq!(state.get_signal(false, &mut 0), SignalDelivery::None);
    for sig in [17, 23, 28] {
        assert_eq!(state.force_sig(sig, false), Ok(SignalQueue::Dropped));
    }
    state.set_action_masks(0, mask(18));
    assert_eq!(state.force_sig(18, false), Ok(SignalQueue::Queued));
    assert_eq!(state.force_sig(SIGSTOP, false), Ok(SignalQueue::Queued));
    assert_eq!(state.pending(), mask(SIGSTOP));
    assert_eq!(
        state.get_signal(false, &mut 0),
        SignalDelivery::Stop(SIGSTOP)
    );
}

#[test]
fn forced_synchronous_handlers_keep_order_and_skip_blocked_entries() {
    let mut state = SignalState::new(false);
    let order = [1, 31, 11, 8, 7, 5, 4, 31];
    state.set_action_masks(0, order.iter().fold(0, |m, &sig| m | mask(sig)));
    for sig in order {
        state.force_sig(sig, false).unwrap();
    }
    state.set_blocked(mask(31));
    assert_eq!(state.get_signal(false, &mut 0), SignalDelivery::Handler(11));
    state.set_blocked(0);
    state.force_sig(11, false).unwrap();
    for sig in [31, 8, 7, 5, 4, 11, 1] {
        assert_eq!(
            state.get_signal(false, &mut 0),
            SignalDelivery::Handler(sig)
        );
    }
    assert_eq!(state.pending(), 0);
}

#[test]
fn non_core_fatal_starts_group_exit_before_dequeue() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    task::create_init_task().unwrap();
    let mut task = task::current_task_mut().unwrap();
    assert_eq!(task.force_sig(SIGSTOP), Ok(SignalQueue::Dropped));
    assert_eq!(task.force_sig(15), Ok(SignalQueue::Queued));
    assert_eq!(task.signal_state().pending(), mask(15) | mask(9));
    assert_eq!(task.signal_state().group_exit_code(), 15);
    assert_eq!(task.force_sig(SIGSEGV), Ok(SignalQueue::Dropped));
    assert_eq!(task.get_signal(), SignalDelivery::Fatal(9));
    assert_eq!(task.signal_state().pending(), mask(15));
    assert_eq!(task.do_group_exit(9), ExitDecision::GlobalInitPanic(15));
    assert_eq!(
        task.flags() & (PF_SIGNALED | PF_EXITING | 8),
        PF_SIGNALED | PF_EXITING | 8
    );
}

#[test]
fn group_exit_replaces_unkillable_flag() {
    let mut state = SignalState::new(true);
    let mut flags = 0;
    state.do_group_exit(0, true, &mut flags);
    assert_eq!(state.flags(), task::signal::SIGNAL_GROUP_EXIT);
    assert_eq!(flags, PF_EXITING | 8);
}

#[test]
fn last_init_thread_publishes_wait_status_before_panic() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for code in [0, 298, u64::MAX] {
        task::boot_task_pool(1);
        task::create_init_task().unwrap();
        let mut task = task::current_task_mut().unwrap();
        let status = ((code & 255) << 8) as i32;
        assert_eq!(
            task.exit_from_user(code),
            ExitDecision::GlobalInitPanic(status)
        );
        assert_eq!(task.signal_state().flags(), task::signal::SIGNAL_GROUP_EXIT);
        assert_eq!(task.signal_state().group_exit_code(), status);
        assert_eq!(task.signal_state().exit_code(), 0);
        assert_eq!(task.flags() & PF_SIGNALED, 0);
        assert_ne!(task.flags() & PF_EXITING, 0);
    }
}

#[test]
fn signal_mask_operations_strip_unblockable_bits_and_validate_how() {
    let mut state = SignalState::new(false);
    let requested = mask(9) | mask(19) | mask(10) | mask(64);
    assert_eq!(state.sigprocmask(SIG_SETMASK, requested), Ok(()));
    assert_eq!(state.blocked(), mask(10) | mask(64));

    assert_eq!(state.sigprocmask(SIG_BLOCK, mask(11)), Ok(()));
    assert_eq!(state.blocked(), mask(10) | mask(11) | mask(64));
    assert_eq!(state.sigprocmask(SIG_UNBLOCK, mask(10)), Ok(()));
    assert_eq!(state.blocked(), mask(11) | mask(64));

    let before = state.blocked();
    assert_eq!(
        state.sigprocmask(99, mask(12)),
        Err(SignalError::InvalidMaskOperation)
    );
    assert_eq!(state.blocked(), before);
}

#[test]
fn blocked_pending_reads_the_real_pending_queue() {
    let mut state = SignalState::new(false);
    state.set_action_masks(0, mask(10));
    assert_eq!(state.force_sig(10, false), Ok(SignalQueue::Queued));
    state.set_blocked(mask(10));
    assert_eq!(state.pending_blocked(), mask(10));

    state.set_blocked(0);
    assert_eq!(state.pending_blocked(), 0);
    assert_eq!(state.get_signal(false, &mut 0), SignalDelivery::Handler(10));
    assert_eq!(state.pending(), 0);
}
