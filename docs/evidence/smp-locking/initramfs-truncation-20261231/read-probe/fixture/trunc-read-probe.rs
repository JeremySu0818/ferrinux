#![no_std]
#![no_main]
use core::arch::asm;

const SYS_READ: u64 = 0;
const SYS_WRITE: u64 = 1;
const SYS_OPEN: u64 = 2;
const SYS_CLOSE: u64 = 3;
const SYS_STAT: u64 = 4;
const SYS_IOPL: u64 = 172;
const SYS_REBOOT: u64 = 169;
const RESTART: u64 = 0x4321fedc;

#[repr(C)]
struct Stat {
    dev: u64,
    ino: u64,
    nlink: u64,
    mode: u32,
    uid: u32,
    gid: u32,
    pad0: u32,
    rdev: u64,
    size: i64,
    blksize: i64,
    blocks: i64,
    atim: [u64; 2],
    mtim: [u64; 2],
    ctim: [u64; 2],
    reserved: [u64; 3],
}

impl Stat {
    const fn new() -> Self {
        Self {
            dev: 0, ino: 0, nlink: 0, mode: 0, uid: 0, gid: 0, pad0: 0,
            rdev: 0, size: 0, blksize: 0, blocks: 0,
            atim: [0; 2], mtim: [0; 2], ctim: [0; 2], reserved: [0; 3],
        }
    }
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
fn result(label: &str, value: i64) {
    ws(label);
    pi(value);
    ws("\n");
}
fn hex(bytes: &[u8]) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = [0u8; 10];
    for (index, byte) in bytes.iter().enumerate() {
        encoded[index * 2] = DIGITS[(byte >> 4) as usize];
        encoded[index * 2 + 1] = DIGITS[(byte & 15) as usize];
    }
    wb(&encoded[..bytes.len() * 2]);
}

fn probe() {
    let path = b"/a\0";
    let mut st = Stat::new();
    let rc = unsafe { sc3(SYS_STAT, path.as_ptr() as u64, &mut st as *mut Stat as u64, 0) };
    result("STAT_RC:", rc);
    if rc == 0 {
        result("SIZE:", st.size);
        result("BLOCKS:", st.blocks);
    }
    let fd = unsafe { sc3(SYS_OPEN, path.as_ptr() as u64, 0, 0) };
    result("OPEN_RC:", fd);
    if fd >= 0 {
        let mut buffer = [0u8; 5];
        let n = unsafe { sc3(SYS_READ, fd as u64, buffer.as_mut_ptr() as u64, buffer.len() as u64) };
        result("READ_RC:", n);
        if n > 0 {
            ws("READ_HEX:");
            hex(&buffer[..n as usize]);
            ws("\n");
        }
        unsafe { sc3(SYS_CLOSE, fd as u64, 0, 0); }
    }
}

fn shutdown() -> ! {
    unsafe { sc3(SYS_IOPL, 3, 0, 0); }
    unsafe { sc3(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    probe();
    ws("FERRINUX-INIT: done, requesting orderly shutdown\n");
    shutdown()
}

#[no_mangle]
extern "C" fn memset(dest: *mut u8, value: i32, count: usize) -> *mut u8 {
    let mut i = 0;
    while i < count {
        unsafe { *dest.add(i) = value as u8; }
        i += 1;
    }
    dest
}

#[no_mangle]
extern "C" fn rust_eh_personality() {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
