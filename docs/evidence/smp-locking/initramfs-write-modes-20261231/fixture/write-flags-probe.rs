#![no_std]
#![no_main]
use core::arch::asm;
const SYS_READ: u64 = 0;
const SYS_WRITE: u64 = 1;
const SYS_OPEN: u64 = 2;
const SYS_CLOSE: u64 = 3;
const SYS_IOPL: u64 = 172;
const SYS_REBOOT: u64 = 169;
const RESTART: u64 = 0x4321fedc;
#[inline(never)]
unsafe fn sc3(n: u64, a: u64, b: u64, c: u64) -> i64 {
    let r: i64;
    asm!("syscall", inlateout("rax") n as i64 => r, in("rdi") a, in("rsi") b, in("rdx") c, lateout("rcx") _, lateout("r11") _, options(nostack));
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
    if value < 0 { bytes[0] = b'-'; n = 1; value = -value; }
    let mut digits = [0u8; 24];
    let mut k = 0usize;
    loop {
        digits[k] = b'0' + (value % 10) as u8;
        k += 1;
        value /= 10;
        if value == 0 { break; }
    }
    while k != 0 { k -= 1; bytes[n] = digits[k]; n += 1; }
    wb(&bytes[..n]);
}
fn shutdown() -> ! {
    unsafe { sc3(SYS_IOPL, 3, 0, 0); }
    unsafe { sc3(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}
#[no_mangle]
pub extern "C" fn _start() -> ! {
    let path = b"/a\0";
    for &flags in [0u64, 1, 2, 3, 0x200, 0x201, 0x202, 0x400, 0x401, 0x402, 0x8000, 0x8001].iter() {
        let rc = unsafe { sc3(SYS_OPEN, path.as_ptr() as u64, flags, 0) };
        ws("OPEN:"); pi(flags as i64); ws("="); pi(rc); ws("\n");
        if rc >= 0 { unsafe { sc3(SYS_CLOSE, rc as u64, 0, 0); } }
    }
    ws("WRITE_FLAGS_DONE\n");
    shutdown()
}
#[no_mangle]
extern "C" fn memset(dest: *mut u8, value: i32, count: usize) -> *mut u8 {
    let mut i = 0;
    while i < count { unsafe { *dest.add(i) = value as u8; } i += 1; }
    dest
}
#[no_mangle]
extern "C" fn rust_eh_personality() {}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
