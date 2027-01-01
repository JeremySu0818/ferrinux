// SPDX-License-Identifier: GPL-2.0-only
use kernel_syscall::*;

struct Sink {
    masks: (u64, u64),
    input: u64,
    read_rc: i64,
    change_rc: Option<i64>,
    mask_reads: usize,
    reads: Vec<usize>,
    changes: Vec<(i32, u64)>,
}

impl Sink {
    fn new(masks: (u64, u64), input: u64) -> Self {
        Self {
            masks,
            input,
            read_rc: 0,
            change_rc: None,
            mask_reads: 0,
            reads: Vec::new(),
            changes: Vec::new(),
        }
    }
}

impl SyscallSink for Sink {
    fn write(&mut self, _fd: u64, _buf: *const u8, _count: usize) -> i64 {
        0
    }

    fn user_read(&mut self, ptr: *const u8, out: &mut [u8]) -> i64 {
        self.reads.push(ptr as usize);
        if self.read_rc != 0 {
            return self.read_rc;
        }
        out.copy_from_slice(&self.input.to_le_bytes());
        0
    }

    fn signal_masks(&mut self) -> Result<(u64, u64), i64> {
        self.mask_reads += 1;
        Ok(self.masks)
    }

    fn change_signal_mask(&mut self, how: i32, set: u64) -> Result<(), i64> {
        self.changes.push((how, set));
        if let Some(rc) = self.change_rc {
            return Err(rc);
        }
        let blocked = self.masks.1;
        self.masks.1 = match how {
            0 => blocked | set,
            1 => blocked & !set,
            2 => set,
            _ => return Err(-(EINVAL as i64)),
        };
        Ok(())
    }

    fn shutdown(&mut self) -> ! {
        panic!("shutdown requested")
    }

    fn iopl(&mut self, _level: u64, _iopl_out: &mut u32) -> i64 {
        0
    }

    fn exit(&mut self, _code: u64) -> ! {
        panic!("exit requested")
    }
}

fn run(
    nr: u64,
    args: [u64; 6],
    sink: &mut Sink,
    write_rc: i64,
    writes: &mut Vec<(usize, Vec<u8>)>,
) -> i64 {
    let mut iopl_out = u32::MAX;
    dispatch_with_fallible_user_write(
        nr,
        args,
        sink,
        &mut |ptr, bytes| {
            writes.push((ptr as usize, bytes.to_vec()));
            write_rc
        },
        &mut iopl_out,
    )
}

#[test]
fn pending_honors_size_and_copies_only_the_requested_prefix() {
    let pending = 0x0102_0304_0506_0708u64;
    for (size, expected_rc) in [
        (0, 0),
        (1, 0),
        (7, 0),
        (8, 0),
        (9, -(EINVAL as i64)),
        (u64::MAX, -(EINVAL as i64)),
    ] {
        let mut sink = Sink::new((pending, 0), 0);
        let mut writes = Vec::new();
        let rc = run(
            SYS_RT_SIGPENDING,
            [0x1000, size, 0, 0, 0, 0],
            &mut sink,
            0,
            &mut writes,
        );
        assert_eq!(rc, expected_rc, "size {size}");
        if size <= SIGSET_SIZE as u64 {
            assert_eq!(sink.mask_reads, 1);
            assert_eq!(writes.len(), 1);
            assert_eq!(writes[0].1, pending.to_le_bytes()[..size as usize]);
        } else {
            assert_eq!(sink.mask_reads, 0);
            assert!(writes.is_empty());
        }
    }
}

#[test]
fn null_new_mask_ignores_how_and_returns_the_snapshot() {
    let old = 0x1122_3344_5566_7788u64;
    let mut sink = Sink::new((0x99, old), 0);
    let mut writes = Vec::new();
    let rc = run(
        SYS_RT_SIGPROCMASK,
        [99, 0, 0x2000, SIGSET_SIZE as u64, 0, 0],
        &mut sink,
        0,
        &mut writes,
    );
    assert_eq!(rc, 0);
    assert!(sink.changes.is_empty());
    assert_eq!(writes, vec![(0x2000, old.to_le_bytes().to_vec())]);
}

#[test]
fn input_fault_precedes_mask_change_and_old_output() {
    let mut sink = Sink::new((0, 0x10), 0x20);
    sink.read_rc = -(EFAULT as i64);
    let mut writes = Vec::new();
    let rc = run(
        SYS_RT_SIGPROCMASK,
        [2, 0x1000, 0x2000, SIGSET_SIZE as u64, 0, 0],
        &mut sink,
        0,
        &mut writes,
    );
    assert_eq!(rc, -(EFAULT as i64));
    assert_eq!(sink.reads, [0x1000]);
    assert!(sink.changes.is_empty());
    assert!(writes.is_empty());
    assert_eq!(sink.masks.1, 0x10);
}

#[test]
fn invalid_how_after_input_has_no_output_or_mask_change() {
    let mut sink = Sink::new((0, 0x10), 0x20);
    let mut writes = Vec::new();
    let rc = run(
        SYS_RT_SIGPROCMASK,
        [99, 0x1000, 0x2000, SIGSET_SIZE as u64, 0, 0],
        &mut sink,
        0,
        &mut writes,
    );
    assert_eq!(rc, -(EINVAL as i64));
    assert_eq!(sink.changes, [(99, 0x20)]);
    assert!(writes.is_empty());
    assert_eq!(sink.masks.1, 0x10);
}

#[test]
fn old_output_fault_preserves_the_committed_mask_change() {
    let old = 0x10u64;
    let new = 0x20u64;
    let mut sink = Sink::new((0, old), new);
    let mut writes = Vec::new();
    let rc = run(
        SYS_RT_SIGPROCMASK,
        [2, 0x1000, 0x2000, SIGSET_SIZE as u64, 0, 0],
        &mut sink,
        -(EFAULT as i64),
        &mut writes,
    );
    assert_eq!(rc, -(EFAULT as i64));
    assert_eq!(sink.changes, [(2, new)]);
    assert_eq!(sink.masks.1, new);
    assert_eq!(writes, vec![(0x2000, old.to_le_bytes().to_vec())]);
}

#[test]
fn wrong_procmask_size_fails_before_state_or_user_copies() {
    for size in [0, 7, 9, u64::MAX] {
        let mut sink = Sink::new((0, 0x10), 0x20);
        let mut writes = Vec::new();
        let rc = run(
            SYS_RT_SIGPROCMASK,
            [2, 0x1000, 0x2000, size, 0, 0],
            &mut sink,
            0,
            &mut writes,
        );
        assert_eq!(rc, -(EINVAL as i64), "size {size}");
        assert_eq!(sink.mask_reads, 0);
        assert!(sink.reads.is_empty());
        assert!(sink.changes.is_empty());
        assert!(writes.is_empty());
    }
}
