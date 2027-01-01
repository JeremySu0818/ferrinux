#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE: u64 = 1;
const SYS_CLOCK_GETTIME: u64 = 228;
const SYS_CLOCK_NANOSLEEP: u64 = 230;
const SYS_REBOOT: u64 = 169;
const SYS_IOPL: u64 = 172;
const RESTART: u64 = 0x4321fedc;
#[inline(never)]
unsafe fn sc1(n: u64, a: u64) -> i64 {
    let r: i64;
    asm!("syscall", inlateout("rax") n as i64 => r, in("rdi") a, lateout("rcx") _, lateout("r11") _, options(nostack));
    r
}
#[inline(never)]
unsafe fn sc3(n: u64, a: u64, b: u64, c: u64) -> i64 {
    let r: i64;
    asm!("syscall", inlateout("rax") n as i64 => r, in("rdi") a, in("rsi") b, in("rdx") c, lateout("rcx") _, lateout("r11") _, options(nostack));
    r
}
#[inline(never)]
unsafe fn sc6(n: u64, a: u64, b: u64, c: u64, d: u64, e: u64, f: u64) -> i64 {
    let r: i64;
    asm!("syscall", inlateout("rax") n as i64 => r, in("rdi") a, in("rsi") b, in("rdx") c, in("r10") d, in("r8") e, in("r9") f, lateout("rcx") _, lateout("r11") _, options(nostack));
    r
}
fn wb(b: &[u8]) {
    let mut o = 0;
    while o < b.len() {
        let n = unsafe { sc3(SYS_WRITE, 1, b.as_ptr().add(o) as u64, (b.len() - o) as u64) };
        if n <= 0 { break; }
        o += n as usize;
    }
}
fn ws(s: &str) { wb(s.as_bytes()); }
fn pi(mut v: i64) {
    let mut b = [0u8; 32];
    let mut n = 0;
    if v < 0 { b[0] = b'-'; n = 1; v = -v; }
    let mut d = [0u8; 24];
    let mut k = 0;
    loop {
        d[k] = b'0' + (v % 10) as u8;
        k += 1;
        v /= 10;
        if v == 0 { break; }
    }
    while k != 0 { k -= 1; b[n] = d[k]; n += 1; }
    wb(&b[..n]);
}
fn field(n: &str, v: i64) { ws(n); ws("="); pi(v); ws("\n"); }
fn cg(clock: u64, tp: *mut i64) -> i64 { unsafe { sc3(SYS_CLOCK_GETTIME, clock, tp as u64, 0) } }
fn cn(clock: u64, flags: u64, req: *const i64) -> i64 { unsafe { sc6(SYS_CLOCK_NANOSLEEP, clock, flags, req as u64, 0, 0, 0) } }
fn shutdown() -> ! {
    unsafe { sc1(SYS_IOPL, 3); }
    unsafe { sc6(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART, 0, 0, 0); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}
#[no_mangle]
pub extern "C" fn _start() -> ! {
    ws("CPU_ACCOUNTING:start\n");
    let mut before = [-1i64; 2];
    let before_rc = cg(2, before.as_mut_ptr());
    field("BEFORE_PROCESS_RC", before_rc);
    field("BEFORE_PROCESS_SEC", before[0]);
    field("BEFORE_PROCESS_NSEC", before[1]);
    let mut thread_before = [-1i64; 2];
    let thread_before_rc = cg(3, thread_before.as_mut_ptr());
    field("BEFORE_THREAD_RC", thread_before_rc);
    field("BEFORE_THREAD_SEC", thread_before[0]);
    field("BEFORE_THREAD_NSEC", thread_before[1]);
    let mut mono = [-1i64; 2];
    let mono_rc = cg(1, mono.as_mut_ptr());
    field("MONO_RC", mono_rc);
    if mono_rc == 0 {
        let total = mono[0] as i128 * 1_000_000_000 + mono[1] as i128 + 5_000_000;
        let deadline = [(total / 1_000_000_000) as i64, (total % 1_000_000_000) as i64];
        let sleep_rc = cn(1, 1, deadline.as_ptr());
        field("SLEEP_RC", sleep_rc);
    } else {
        field("SLEEP_RC", -999);
    }
    let mut after = [-1i64; 2];
    let after_rc = cg(2, after.as_mut_ptr());
    field("AFTER_PROCESS_RC", after_rc);
    field("AFTER_PROCESS_SEC", after[0]);
    field("AFTER_PROCESS_NSEC", after[1]);
    let mut thread_after = [-1i64; 2];
    let thread_after_rc = cg(3, thread_after.as_mut_ptr());
    field("AFTER_THREAD_RC", thread_after_rc);
    field("AFTER_THREAD_SEC", thread_after[0]);
    field("AFTER_THREAD_NSEC", thread_after[1]);
    ws("CPU_ACCOUNTING:done\n");
    ws("FERRINUX-INIT: done, requesting orderly shutdown\n");
    shutdown()
}
#[no_mangle]
extern "C" fn rust_eh_personality() {}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
