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
pub const SIGCONT: u32 = 18;
pub const SIGSTOP: u32 = 19;

/// `SIG_BLOCK`, `SIG_UNBLOCK`, and `SIG_SETMASK` from
/// `include/uapi/asm-generic/signal-defs.h`.
pub const SIG_BLOCK: i32 = 0;
pub const SIG_UNBLOCK: i32 = 1;
pub const SIG_SETMASK: i32 = 2;

/// `SIGNAL_GROUP_EXIT` and `SIGNAL_UNKILLABLE` from
/// `include/linux/sched/signal.h`.
pub const SIGNAL_GROUP_EXIT: u32 = 0x0000_0004;
pub const SIGNAL_UNKILLABLE: u32 = 0x0000_0040;

/// `PF_EXITING` and `PF_SIGNALED` from `include/linux/sched.h`.
pub const PF_EXITING: u32 = 0x0000_0004;
pub const PF_POSTCOREDUMP: u32 = 0x0000_0008;
pub const PF_SIGNALED: u32 = 0x0000_0400;

const SIG_KERNEL_ONLY_MASK: u64 = sigmask(SIGKILL) | sigmask(SIGSTOP);
const SIG_KERNEL_STOP_MASK: u64 = sigmask(SIGSTOP) | sigmask(20) | sigmask(21) | sigmask(22);
const SIG_KERNEL_IGNORE_MASK: u64 = sigmask(SIGCONT) | sigmask(17) | sigmask(28) | sigmask(23);

// kernel/signal.c SYNCHRONOUS_MASK and include/linux/signal.h on x86.
const SYNCHRONOUS_MASK: u64 =
    sigmask(SIGSEGV) | sigmask(7) | sigmask(4) | sigmask(5) | sigmask(8) | sigmask(31);
const SIG_KERNEL_COREDUMP_MASK: u64 =
    SYNCHRONOUS_MASK | sigmask(3) | sigmask(6) | sigmask(24) | sigmask(25);
const NSYNC: usize = SYNCHRONOUS_MASK.count_ones() as usize;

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
    InvalidMaskOperation,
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
    // force_sig supplies positive SI_KERNEL. Each synchronous signal is
    // non-RT, so at most one entry per number can be pending. Zero marks
    // an unused tail. Other ready signals use next_signal's bit order.
    sync_order: [u8; NSYNC],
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
            sync_order: [0; NSYNC],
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

    /// `do_sigpending` for the bounded private queue: only signals which are
    /// pending and currently blocked are reported.  The process/shared pending
    /// queue has no producer in this model and remains an explicit obligation.
    pub const fn pending_blocked(&self) -> u64 {
        self.pending & self.blocked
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
        self.ignored = ignored & !SIG_KERNEL_ONLY_MASK;
        self.custom_handlers = custom_handlers & !SIG_KERNEL_ONLY_MASK;
    }

    pub fn set_blocked(&mut self, mask: u64) {
        self.set_blocked_raw(mask & !SIG_KERNEL_ONLY_MASK);
    }

    fn set_blocked_raw(&mut self, mask: u64) {
        self.blocked = mask;
    }

    /// Apply the user `sigprocmask` set operation, removing SIGKILL and
    /// SIGSTOP from the imported set.  The raw setter deliberately does not
    /// strip those bits from an already-existing mask; this preserves the
    /// pinned `__set_current_blocked` distinction.
    pub fn sigprocmask(&mut self, how: i32, set: u64) -> Result<(), SignalError> {
        let set = set & !SIG_KERNEL_ONLY_MASK;
        let new_set = match how {
            SIG_BLOCK => self.blocked | set,
            SIG_UNBLOCK => self.blocked & !set,
            SIG_SETMASK => set,
            _ => return Err(SignalError::InvalidMaskOperation),
        };
        self.set_blocked_raw(new_set);
        Ok(())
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
        if self.blocked & mask != 0 || self.ignored & mask != 0 {
            self.blocked &= !mask;
            self.ignored &= !mask;
            self.custom_handlers &= !mask;
        }
        if self.custom_handlers & mask == 0 {
            self.flags &= !SIGNAL_UNKILLABLE;
        }

        // prepare_signal flushes opposite pending signals even when the
        // incoming signal will be ignored. Only the private queue exists here.
        if self.flags & SIGNAL_GROUP_EXIT != 0 {
            return Ok(SignalQueue::Dropped);
        }
        if sig_kernel_stop(sig) {
            self.pending &= !sigmask(SIGCONT);
        } else if sig == SIGCONT {
            self.pending &= !SIG_KERNEL_STOP_MASK;
        }
        let default = self.custom_handlers & mask == 0;
        if (global_init && sig_kernel_only(sig)) || (default && sig_kernel_ignore(sig)) {
            return Ok(SignalQueue::Dropped);
        }
        if self.pending & mask != 0 && sig < 32 {
            return Ok(SignalQueue::Dropped);
        }
        if mask & SYNCHRONOUS_MASK != 0 {
            let index = (self.pending & SYNCHRONOUS_MASK).count_ones() as usize;
            self.sync_order[index] = sig as u8;
        }
        self.pending |= mask;

        // complete_signal starts group exit immediately for a default
        // fatal non-core signal. Keep the original code across the SIGKILL
        // delivery, including for PID 1 after force_sig cleared unkillable.
        if default && !sig_kernel_stop(sig) && mask & SIG_KERNEL_COREDUMP_MASK == 0 {
            self.flags = SIGNAL_GROUP_EXIT;
            self.group_exit_code = sig as i32;
            self.pending |= sigmask(SIGKILL);
        }
        Ok(SignalQueue::Queued)
    }

    fn dequeue_ready(&mut self, ready: u64) -> u32 {
        let sig = if let Some(i) = self
            .sync_order
            .iter()
            .position(|&sig| sig != 0 && ready & sigmask(u32::from(sig)) != 0)
        {
            let sig = self.sync_order[i];
            self.sync_order.copy_within(i + 1.., i);
            self.sync_order[NSYNC - 1] = 0;
            u32::from(sig)
        } else {
            ready.trailing_zeros() + 1
        };
        self.pending &= !sigmask(sig);
        sig
    }

    /// Select the first unblocked synchronous siginfo before trying
    /// next_signal. Fatal delivery sets PF_SIGNALED on the receiving task.
    pub fn get_signal(&mut self, global_init: bool, task_flags: &mut u32) -> SignalDelivery {
        loop {
            if self.flags & SIGNAL_GROUP_EXIT != 0 {
                self.pending &= !sigmask(SIGKILL);
                *task_flags |= PF_SIGNALED;
                return SignalDelivery::Fatal(SIGKILL);
            }
            let ready = self.pending & !self.blocked;
            if ready == 0 {
                return SignalDelivery::None;
            }
            let sig = self.dequeue_ready(ready);
            let mask = sigmask(sig);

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
            self.flags = SIGNAL_GROUP_EXIT;
        }
        self.do_exit(code, global_init, task_flags)
    }

    pub(crate) fn do_exit(
        &mut self,
        code: i32,
        global_init: bool,
        task_flags: &mut u32,
    ) -> ExitDecision {
        // synchronize_group_exit precedes exit_signals. The sole thread
        // always reaches quick_threads == 0, including direct sys_exit.
        if self.flags & SIGNAL_GROUP_EXIT == 0 {
            self.flags = SIGNAL_GROUP_EXIT;
            self.group_exit_code = code;
        }
        *task_flags |= PF_POSTCOREDUMP;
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
