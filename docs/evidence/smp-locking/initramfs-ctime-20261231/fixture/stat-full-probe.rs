#![no_std]
#![no_main]
use core::arch::asm;

const SYS_READ: u64 = 0;
const SYS_WRITE: u64 = 1;
const SYS_OPEN: u64 = 2;
const SYS_CLOSE: u64 = 3;
const SYS_STAT: u64 = 4;
const SYS_SOCKET: u64 = 41;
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
        Stat {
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

fn print_file(path: &'static [u8]) {
    let mut st = Stat::new();
    let rc = unsafe { sc3(SYS_STAT, path.as_ptr() as u64, &mut st as *mut Stat as u64, 0) };
    wb(&path[..path.len() - 1]);
    if rc != 0 { ws(" ERROR\n"); return; }
    ws(" ino="); pi(st.ino as i64);
    ws(" nlink="); pi(st.nlink as i64);
    ws(" size="); pi(st.size);
    ws("\n");
    let fd = unsafe { sc3(SYS_OPEN, path.as_ptr() as u64, 0, 0) };
    if fd >= 0 {
        let mut buf = [0u8; 64];
        let n = unsafe { sc3(SYS_READ, fd as u64, buf.as_mut_ptr() as u64, buf.len() as u64) };
        if n > 0 { ws("data="); wb(&buf[..n as usize]); ws("\n"); }
        unsafe { sc3(SYS_CLOSE, fd as u64, 0, 0); }
    }
}

fn print_full_stat() {
    let path = b"/a\0";
    let mut st = Stat::new();
    let rc = unsafe { sc3(SYS_STAT, path.as_ptr() as u64, &mut st as *mut Stat as u64, 0) };
    ws("FULL_STAT:");
    pi(rc);
    ws("\n");
    if rc == 0 {
        ws("dev="); pi(st.dev as i64); ws("\n");
        ws("ino="); pi(st.ino as i64); ws("\n");
        ws("nlink="); pi(st.nlink as i64); ws("\n");
        ws("mode="); pi(st.mode as i64); ws("\n");
        ws("uid="); pi(st.uid as i64); ws("\n");
        ws("gid="); pi(st.gid as i64); ws("\n");
        ws("rdev="); pi(st.rdev as i64); ws("\n");
        ws("size="); pi(st.size); ws("\n");
        ws("blksize="); pi(st.blksize); ws("\n");
        ws("blocks="); pi(st.blocks); ws("\n");
        ws("atim_sec="); pi(st.atim[0] as i64); ws("\n");
        ws("atim_nsec="); pi(st.atim[1] as i64); ws("\n");
        ws("mtim_sec="); pi(st.mtim[0] as i64); ws("\n");
        ws("mtim_nsec="); pi(st.mtim[1] as i64); ws("\n");
        ws("ctim_sec="); pi(st.ctim[0] as i64); ws("\n");
        ws("ctim_nsec="); pi(st.ctim[1] as i64); ws("\n");
    }
}

fn shutdown() -> ! {
    unsafe { sc3(SYS_IOPL, 3, 0, 0); }
    unsafe { sc3(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}

fn socket_probe() {
    ws("FD:start\n");
    let file_fd = unsafe { sc3(SYS_OPEN, b"/a\0".as_ptr() as u64, 0, 0) };
    ws("file_fd=");
    pi(file_fd);
    ws("\n");
    let socket_fd = unsafe { sc3(SYS_SOCKET, 16, 3, 15) };
    ws("socket_fd=");
    pi(socket_fd);
    ws("\n");
    ws("distinct=");
    pi((file_fd >= 0 && socket_fd >= 0 && file_fd != socket_fd) as i64);
    ws("\n");
    let mut buf = [0u8; 64];
    if file_fd >= 0 {
        let n = unsafe { sc3(SYS_READ, file_fd as u64, buf.as_mut_ptr() as u64, buf.len() as u64) };
        ws("read=");
        pi(n);
        ws(" data=");
        if n > 0 {
            wb(&buf[..n as usize]);
        }
        ws("\n");
        unsafe { sc3(SYS_CLOSE, file_fd as u64, 0, 0) };
    }
    if socket_fd >= 0 {
        unsafe { sc3(SYS_CLOSE, socket_fd as u64, 0, 0) };
    }
    ws("FD:done\n");
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    print_full_stat();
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
