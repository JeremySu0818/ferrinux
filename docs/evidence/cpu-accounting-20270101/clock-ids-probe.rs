#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE: u64 = 1;
const SYS_CLOCK_GETTIME: u64 = 228;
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
fn cg(clock: i32, tp: *mut i64) -> i64 { unsafe { sc3(SYS_CLOCK_GETTIME, clock as u64, tp as u64, 0) } }
fn shutdown() -> ! {
    unsafe { sc1(SYS_IOPL, 3); }
    unsafe { sc6(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART, 0, 0, 0); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}
fn process_clock(pid: u32, kind: i32) -> i32 { ((!pid).wrapping_shl(3)) as i32 | kind }
fn thread_clock(pid: u32, kind: i32) -> i32 { process_clock(pid, kind | 4) }
macro_rules! show {
    ($name:ident, $clock:expr) => {{
        let mut ts = [-1i64, -1i64];
        let rc = cg($clock, ts.as_mut_ptr());
        field(stringify!($name), rc);
        field(concat!(stringify!($name), "_SEC"), ts[0]);
        field(concat!(stringify!($name), "_NSEC"), ts[1]);
    }};
}
#[no_mangle]
pub extern "C" fn _start() -> ! {
    ws("CPU_CLOCK_IDS:start\n");
    show!(NEG_PROF_CURRENT, process_clock(0, 0));
    show!(NEG_VIRT_CURRENT, process_clock(0, 1));
    show!(NEG_SCHED_CURRENT, process_clock(0, 2));
    show!(NEG_PROF_THREAD_CURRENT, thread_clock(0, 0));
    show!(NEG_VIRT_THREAD_CURRENT, thread_clock(0, 1));
    show!(NEG_SCHED_THREAD_CURRENT, thread_clock(0, 2));
    show!(NEG_PROF_PID1, process_clock(1, 0));
    show!(NEG_VIRT_PID1, process_clock(1, 1));
    show!(NEG_SCHED_PID1, process_clock(1, 2));
    show!(NEG_PROF_THREAD_PID1, thread_clock(1, 0));
    show!(NEG_VIRT_THREAD_PID1, thread_clock(1, 1));
    show!(NEG_SCHED_THREAD_PID1, thread_clock(1, 2));
    show!(NEG_FD_CURRENT, process_clock(0, 3));
    show!(NEG_FD_THREAD_CURRENT, thread_clock(0, 3));
    show!(NEG_BAD_PID, process_clock(12345, 2));
    show!(NEG_BAD_PID_THREAD, thread_clock(12345, 2));
    field("NEG_NULL_RC", cg(process_clock(0, 2), core::ptr::null_mut()));
    field("NEG_BAD_OUTPUT_RC", cg(process_clock(0, 3), 1 as *mut i64));
    ws("CPU_CLOCK_IDS:done\n");
    ws("FERRINUX-INIT: done, requesting orderly shutdown\n");
    shutdown()
}
#[no_mangle]
extern "C" fn rust_eh_personality() {}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
