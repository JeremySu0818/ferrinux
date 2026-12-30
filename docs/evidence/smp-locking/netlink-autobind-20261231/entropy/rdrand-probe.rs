#![no_std]
#![no_main]

use core::arch::asm;

const SYS_WRITE: u64 = 1;
const SYS_IOPL: u64 = 172;
const SYS_REBOOT: u64 = 169;
const RESTART: u64 = 0x4321fedc;

unsafe fn syscall1(nr: u64, a1: u64) -> i64 {
    let ret: i64;
    asm!("syscall", inlateout("rax") nr as i64 => ret, in("rdi") a1, lateout("rcx") _, lateout("r11") _, options(nostack));
    ret
}
unsafe fn syscall3(nr: u64, a1: u64, a2: u64, a3: u64) -> i64 {
    let ret: i64;
    asm!("syscall", inlateout("rax") nr as i64 => ret, in("rdi") a1, in("rsi") a2, in("rdx") a3, lateout("rcx") _, lateout("r11") _, options(nostack));
    ret
}
unsafe fn syscall6(nr: u64, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64, a6: u64) -> i64 {
    let ret: i64;
    asm!("syscall", inlateout("rax") nr as i64 => ret, in("rdi") a1, in("rsi") a2, in("rdx") a3, inlateout("rcx") a4 => _, in("r8") a5, in("r9") a6, lateout("r11") _, options(nostack));
    ret
}
fn write_bytes(bytes: &[u8]) {
    let mut off = 0;
    while off < bytes.len() {
        let n = unsafe { syscall3(SYS_WRITE, 1, bytes.as_ptr().add(off) as u64, (bytes.len() - off) as u64) };
        if n <= 0 { break; }
        off += n as usize;
    }
}
fn write_str(s: &str) { write_bytes(s.as_bytes()); }
fn print_u32(value: u32) {
    let mut buf = [0u8; 16];
    let mut n = 0;
    let mut v = value;
    let mut digits = [0u8; 10];
    let mut d = 0;
    loop {
        digits[d] = b'0' + (v % 10) as u8;
        d += 1;
        v /= 10;
        if v == 0 { break; }
    }
    while d != 0 {
        d -= 1;
        buf[n] = digits[d];
        n += 1;
    }
    write_bytes(&buf[..n]);
}
fn shutdown() -> ! {
    unsafe { syscall1(SYS_IOPL, 3); }
    unsafe { syscall6(SYS_REBOOT, 0xfee1dead, 0x28121969, RESTART, 0, 0, 0); }
    loop { unsafe { asm!("cli", "hlt", options(noreturn)); } }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    write_str("RDRAND-PROBE:start\n");
    let mut value = 0u32;
    let mut carry = 0u32;
    unsafe {
        asm!("rdrand eax", "setc cl", inlateout("eax") 0u32 => value, inlateout("ecx") 0u32 => carry, options(nostack));
    }
    write_str("RDRAND_CARRY=");
    print_u32(carry as u32);
    write_str(" VALUE=");
    print_u32(value);
    write_str("\n");
    write_str("RDRAND-PROBE:done\n");
    shutdown()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
