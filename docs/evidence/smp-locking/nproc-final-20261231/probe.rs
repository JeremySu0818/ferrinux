#![no_std]
#![no_main]
use core::arch::asm;

const SYS_WRITE: u64 = 1;
const SYS_GETRLIMIT: u64 = 97;
const SYS_IOPL: u64 = 172;
const SYS_REBOOT: u64 = 169;
const RESTART: u64 = 0x4321fedc;

#[repr(C)]
struct Rlimit {
    cur: u64,
    max: u64,
}

#[inline(never)]
unsafe fn sc3(n: u64, a: u64, b: u64, c: u64) -> i64 {
    let r: i64;
    asm!("syscall",
        inlateout("rax") n as i64 => r,
        in("rdi") a,
        in("rsi") b,
        in("rdx") c,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack));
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
    let mut bytes = [0u8; 32];
    let mut n = 0usize;
    if value < 0 {
        bytes[0] = b'-';
        n = 1;
        value = -value;
    }
    let mut digits = [0u8; 24];
    let mut k = 0usize;
    loop {
        digits[k] = b'0' + (value % 10) as u8;
        k += 1;
        value /= 10;
        if value == 0 { break; }
    }
    while k != 0 {
        k -= 1;
        bytes[n] = digits[k];
        n += 1;
    }
    wb(&bytes[..n]);
}

fn field(name: &str, value: i64) {
    ws(name);
    ws("=");
    pi(value);
    ws("\n");
}

fn shutdown() -> ! {
    unsafe { sc3(SYS_IOPL, 3, 0, 0); }
    unsafe { sc3(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    ws("NPROC:start\n");
    let mut limit = Rlimit { cur: 0, max: 0 };
    let rc = unsafe { sc3(SYS_GETRLIMIT, 6, &mut limit as *mut Rlimit as u64, 0) };
    field("RC", rc);
    field("CUR", limit.cur as i64);
    field("MAX", limit.max as i64);
    let mut invalid = Rlimit { cur: 0, max: 0 };
    let rc = unsafe { sc3(SYS_GETRLIMIT, 16, &mut invalid as *mut Rlimit as u64, 0) };
    field("BADRC", rc);
    let rc = unsafe { sc3(SYS_GETRLIMIT, 6, 0, 0) };
    field("NULLRC", rc);
    ws("NPROC:done\n");
    shutdown()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
