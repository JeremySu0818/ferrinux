// SPDX-License-Identifier: GPL-2.0-only
//! Bounded per-task signal and group-exit state.
//!
//! The payload currently has one userspace task, global init.  This module
//! implements the default-action portion of `force_sig`, `get_signal`,
//! `do_group_exit`, and `do_exit` needed by a real architecture fault.  It
//! deliberately returns handler and stop deliveries instead of discarding
//! them: user signal frames, job-control stopping, ptracing, and core-dump
//! generation are separate obligations and are not claimed here.

pub const SIGKILL: u32 = 9;
pub const SIGSEGV: u32 = 11;
pub const SIGSTOP: u32 = 19;

/// `SIGNAL_GROUP_EXIT` and `SIGNAL_UNKILLABLE` from
/// `include/linux/sched/signal.h`.
pub const SIGNAL_GROUP_EXIT: u32 = 0x0000_0004;
pub const SIGNAL_UNKILLABLE: u32 = 0x0000_0040;

/// `PF_EXITING` and `PF_SIGNALED` from `include/linux/sched.h`.
pub const PF_EXITING: u32 = 0x0000_0004;
pub const PF_SIGNALED: u32 = 0x0000_0400;

const SIG_KERNEL_ONLY_MASK: u64 = sigmask(SIGKILL) | sigmask(SIGSTOP);
const SIG_KERNEL_STOP_MASK: u64 = sigmask(SIGSTOP) | sigmask(20) | sigmask(21) | sigmask(22);
const SIG_KERNEL_IGNORE_MASK: u64 = sigmask(18) | sigmask(17) | sigmask(28) | sigmask(23);

const fn sigmask(sig: u32) -> u64 {
    1u64 << (sig - 1)
}

fn valid_signal(sig: u32) -> bool {
    (1..=64).contains(&sig)
}

fn sig_kernel_only(sig: u32) -> bool {
    sigmask(sig) & SIG_KERNEL_ONLY_MASK != 0
}

fn sig_kernel_stop(sig: u32) -> bool {
    sigmask(sig) & SIG_KERNEL_STOP_MASK != 0
}

fn sig_kernel_ignore(sig: u32) -> bool {
    sigmask(sig) & SIG_KERNEL_IGNORE_MASK != 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalError {
    InvalidSignal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalQueue {
    Queued,
    Dropped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalDelivery {
    None,
    /// A userspace handler was selected.  The architecture signal-frame
    /// producer is not implemented; the caller must not silently continue.
    Handler(u32),
    /// The default action is fatal and the group-exit transition is required.
    Fatal(u32),
    /// Job-control stopping needs a scheduler producer not present yet.
    Stop(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitDecision {
    /// The last thread of global init reached `do_exit`; the panic code is
    /// `signal->group_exit_code ?: code` from the pinned exit path.
    GlobalInitPanic(i32),
    /// A non-init task reached the exit decision.  The payload has no general
    /// task reaper yet and must handle this explicitly rather than fake exit.
    TaskExit(i32),
}

/// The signal-related subset of `task_struct` and `signal_struct` state.
/// Signal numbers use the Linux `sigmask(sig) = 1 << (sig - 1)` convention.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignalState {
    pending: u64,
    blocked: u64,
    /// `sighand` actions which are SIG_IGN or a non-default userspace handler.
    /// Default actions are represented by a clear bit.
    ignored: u64,
    custom_handlers: u64,
    /// `signal_struct.flags` and `group_exit_code`.
    flags: u32,
    group_exit_code: i32,
    /// `task_struct.exit_code` for a non-init exit decision.
    exit_code: i32,
}

impl SignalState {
    pub const fn new(global_init: bool) -> Self {
        Self {
            pending: 0,
            blocked: 0,
            ignored: 0,
            custom_handlers: 0,
            flags: if global_init { SIGNAL_UNKILLABLE } else { 0 },
            group_exit_code: 0,
            exit_code: 0,
        }
    }

    pub const fn pending(&self) -> u64 {
        self.pending
    }

    pub const fn blocked(&self) -> u64 {
        self.blocked
    }

    pub const fn flags(&self) -> u32 {
        self.flags
    }

    pub const fn group_exit_code(&self) -> i32 {
        self.group_exit_code
    }

    pub const fn exit_code(&self) -> i32 {
        self.exit_code
    }

    /// Install a bounded action mask for tests and future sigaction producers.
    /// A set bit in `ignored` means SIG_IGN; a set bit in `custom_handlers`
    /// means a non-default handler.  The two sets are disjoint by contract.
    pub fn set_action_masks(&mut self, ignored: u64, custom_handlers: u64) {
        assert_eq!(ignored & custom_handlers, 0);
        self.ignored = ignored;
        self.custom_handlers = custom_handlers;
    }

    pub fn set_blocked(&mut self, mask: u64) {
        self.blocked = mask;
    }

    /// `force_sig_info_to_task` followed by `send_signal_locked` for the
    /// current task.  Forced delivery unblocks and resets ignored actions;
    /// a default action also clears `SIGNAL_UNKILLABLE`, which is what makes
    /// an instruction-generated SIGSEGV fatal to global init.
    pub fn force_sig(&mut self, sig: u32, global_init: bool) -> Result<SignalQueue, SignalError> {
        if !valid_signal(sig) {
            return Err(SignalError::InvalidSignal);
        }
        let mask = sigmask(sig);
        if self.flags & SIGNAL_GROUP_EXIT != 0 {
            return Ok(SignalQueue::Dropped);
        }

        if self.blocked & mask != 0 || self.ignored & mask != 0 {
            self.blocked &= !mask;
            self.ignored &= !mask;
            self.custom_handlers &= !mask;
        }
        if self.custom_handlers & mask == 0 {
            self.flags &= !SIGNAL_UNKILLABLE;
        }

        // Global init cannot receive SIGKILL/SIGSTOP through this path, even
        // when force was requested.  Other signals follow the normal queue.
        if global_init && sig_kernel_only(sig) {
            return Ok(SignalQueue::Dropped);
        }
        self.pending |= mask;
        Ok(SignalQueue::Queued)
    }

    /// Dequeue one ready signal and select its default action.  The lowest
    /// signal number is selected, matching `next_signal` for this bounded
    /// single-threaded state.  `task_flags` receives `PF_SIGNALED` at the same
    /// fatal transition as `get_signal` in the pin.
    pub fn get_signal(&mut self, global_init: bool, task_flags: &mut u32) -> SignalDelivery {
        loop {
            if self.flags & SIGNAL_GROUP_EXIT != 0 {
                *task_flags |= PF_SIGNALED;
                return SignalDelivery::Fatal(SIGKILL);
            }
            let ready = self.pending & !self.blocked;
            if ready == 0 {
                return SignalDelivery::None;
            }
            let sig = ready.trailing_zeros() + 1;
            let mask = sigmask(sig);
            self.pending &= !mask;

            if self.ignored & mask != 0 {
                continue;
            }
            if self.custom_handlers & mask != 0 {
                return SignalDelivery::Handler(sig);
            }
            if global_init && self.flags & SIGNAL_UNKILLABLE != 0 && !sig_kernel_only(sig) {
                continue;
            }
            if sig_kernel_ignore(sig) {
                continue;
            }
            if sig_kernel_stop(sig) {
                return SignalDelivery::Stop(sig);
            }
            *task_flags |= PF_SIGNALED;
            return SignalDelivery::Fatal(sig);
        }
    }

    /// `do_group_exit`: preserve an already-selected group exit code, then
    /// enter `do_exit`.  Fatal signals pass the signal number directly; the
    /// syscall exit wrapper performs the pinned `(error_code & 0xff) << 8`
    /// conversion before calling this operation.
    pub fn do_group_exit(
        &mut self,
        mut code: i32,
        global_init: bool,
        task_flags: &mut u32,
    ) -> ExitDecision {
        if self.flags & SIGNAL_GROUP_EXIT != 0 {
            code = self.group_exit_code;
        } else {
            self.group_exit_code = code;
            self.flags |= SIGNAL_GROUP_EXIT;
        }
        self.do_exit(code, global_init, task_flags)
    }

    fn do_exit(&mut self, code: i32, global_init: bool, task_flags: &mut u32) -> ExitDecision {
        *task_flags |= PF_EXITING;
        if global_init {
            let panic_code = if self.group_exit_code != 0 {
                self.group_exit_code
            } else {
                code
            };
            ExitDecision::GlobalInitPanic(panic_code)
        } else {
            self.exit_code = code;
            ExitDecision::TaskExit(code)
        }
    }
}

/// `SYSCALL_DEFINE1(exit, int error_code)` conversion in `kernel/exit.c`.
pub const fn sys_exit_code(error_code: u64) -> i32 {
    (((error_code & 0xff) << 8) & 0xffff_ffff) as i32
}
