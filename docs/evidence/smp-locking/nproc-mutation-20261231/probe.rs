#![no_std]
#![no_main]
use core::arch::asm;

const SYS_WRITE: u64 = 1;
const SYS_GETRLIMIT: u64 = 97;
const SYS_SETRESUID: u64 = 117;
const SYS_SETRLIMIT: u64 = 160;
const SYS_PRLIMIT64: u64 = 302;
const SYS_IOPL: u64 = 172;
const SYS_REBOOT: u64 = 169;
const RESTART: u64 = 0x4321fedc;
const NPROC: u64 = 6;
const NLIMITS: u64 = 16;

#[repr(C)]
struct Rlimit { cur: u64, max: u64 }

#[inline(never)]
unsafe fn sc3(n: u64, a: u64, b: u64, c: u64) -> i64 {
    let r: i64;
    asm!("syscall", inlateout("rax") n as i64 => r, in("rdi") a, in("rsi") b, in("rdx") c,
        lateout("rcx") _, lateout("r11") _, options(nostack));
    r
}

#[inline(never)]
unsafe fn sc4(n: u64, a: u64, b: u64, c: u64, d: u64) -> i64 {
    let r: i64;
    asm!("syscall", inlateout("rax") n as i64 => r, in("rdi") a, in("rsi") b, in("rdx") c,
        in("r10") d, lateout("rcx") _, lateout("r11") _, options(nostack));
    r
}

fn wb(bytes: &[u8]) {
    let mut offset = 0usize;
    while offset < bytes.len() {
        let n = unsafe { sc3(SYS_WRITE, 1, bytes.as_ptr().add(offset) as u64, (bytes.len() - offset) as u64) };
        if n <= 0 { break; }
        offset += n as usize;
    }
}
fn ws(text: &str) { wb(text.as_bytes()); }
fn pi(mut value: i64) {
    let mut bytes = [0u8; 32]; let mut n = 0usize;
    if value < 0 { bytes[0] = b'-'; n = 1; value = -value; }
    let mut digits = [0u8; 24]; let mut k = 0usize;
    loop { digits[k] = b'0' + (value % 10) as u8; k += 1; value /= 10; if value == 0 { break; } }
    while k != 0 { k -= 1; bytes[n] = digits[k]; n += 1; }
    wb(&bytes[..n]);
}
fn field(name: &str, value: i64) { ws(name); ws("="); pi(value); ws("\n"); }
fn get(tag: &str) {
    let mut limit = Rlimit { cur: 0, max: 0 };
    let rc = unsafe { sc3(SYS_GETRLIMIT, NPROC, &mut limit as *mut Rlimit as u64, 0) };
    field(tag, rc); field("CUR", limit.cur as i64); field("MAX", limit.max as i64);
}
fn set(cur: u64, max: u64) -> i64 {
    let mut limit = Rlimit { cur, max };
    unsafe { sc3(SYS_SETRLIMIT, NPROC, &mut limit as *mut Rlimit as u64, 0) }
}
fn pr(pid: i64, resource: u64, new: *mut Rlimit, old: *mut Rlimit) -> i64 {
    unsafe { sc4(SYS_PRLIMIT64, pid as u64, resource, new as u64, old as u64) }
}
fn shutdown() -> ! {
    unsafe { sc3(SYS_IOPL, 3, 0, 0); }
    unsafe { sc3(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    ws("MUT:start\n");
    get("INIT");
    field("LOWRC", set(100, 100)); get("LOW");
    field("BADPAIRRC", set(200, 100)); get("BADPAIR");
    let mut new = Rlimit { cur: 50, max: 200 };
    let mut old = Rlimit { cur: 0, max: 0 };
    field("PRRC", pr(0, NPROC, &mut new, &mut old));
    field("OLDCUR", old.cur as i64); field("OLDMAX", old.max as i64); get("PR");
    field("BADPIDRC", pr(4095, NPROC, core::ptr::null_mut(), &mut old));
    let mut invalid = Rlimit { cur: 1, max: 1 };
    field("BADRESRC", pr(0, NLIMITS, &mut invalid, core::ptr::null_mut()));
    let mut fault_new = Rlimit { cur: 25, max: 25 };
    field("OLDFAULTRC", pr(0, NPROC, &mut fault_new, 1 as *mut Rlimit)); get("OLDFAULT");
    field("DROPRC", unsafe { sc3(SYS_SETRESUID, 1000, 1000, 0) });
    field("DENYRC", set(10, 200)); get("DENY");
    field("LOWUNPRIVRC", set(10, 20)); get("LOWUNPRIV");
    field("RESTORERC", unsafe { sc3(SYS_SETRESUID, 0, 0, 0) });
    ws("MUT:done\n"); shutdown()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
