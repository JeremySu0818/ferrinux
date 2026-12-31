#![no_std]
#![no_main]

use core::arch::{asm, global_asm};

global_asm!(
    ".global _start\n",
    "_start:\n",
    "  call probe_main\n"
);

unsafe fn write_bytes(ptr: *const u8, len: usize) {
    let mut off = 0usize;
    while off < len {
        let ret: i64;
        asm!(
            "syscall",
            inlateout("rax") 1u64 => ret,
            inlateout("rdi") 1u64 => _,
            inlateout("rsi") ptr.add(off) as u64 => _,
            inlateout("rdx") (len - off) as u64 => _,
            inlateout("r10") 0u64 => _,
            inlateout("r8") 0u64 => _,
            inlateout("r9") 0u64 => _,
            lateout("rcx") _, lateout("r11") _,
            options(nostack),
        );
        if ret <= 0 { break; }
        off += ret as usize;
    }
}

unsafe fn put_hex(buf: &mut [u8], at: &mut usize, mut value: u64) {
    for i in (0..16).rev() {
        let digit = (value & 0xf) as u8;
        buf[*at + i] = if digit < 10 { b'0' + digit } else { b'a' + digit - 10 };
        value >>= 4;
    }
    *at += 16;
}

unsafe fn put_str(buf: &mut [u8], at: &mut usize, s: &str) {
    buf[*at..*at + s.len()].copy_from_slice(s.as_bytes());
    *at += s.len();
}

#[no_mangle]
pub extern "C" fn probe_main() -> ! {
    unsafe {
        let byte = b'X';
        let expected_rsi = (&byte as *const u8) as u64;
        let mut ret = 0u64;
        let mut rdi = 0u64;
        let mut rsi = 0u64;
        let mut rdx = 0u64;
        let mut r10 = 0u64;
        let mut r8 = 0u64;
        let mut r9 = 0u64;
        asm!(
            "syscall",
            inlateout("rax") 1u64 => ret,
            inlateout("rdi") 1u64 => rdi,
            inlateout("rsi") (&byte as *const u8) as u64 => rsi,
            inlateout("rdx") 1u64 => rdx,
            inlateout("r10") 0x4444444444444444u64 => r10,
            inlateout("r8") 0x5555555555555555u64 => r8,
            inlateout("r9") 0x6666666666666666u64 => r9,
            lateout("rcx") _, lateout("r11") _,
            options(nostack),
        );
        let values = [expected_rsi, rdi, rsi, rdx, r10, r8, r9, ret];
        let names = ["EXP=", "RDI=", "RSI=", "RDX=", "R10=", "R8=", "R9=", "RET="];
        let mut buf = [b' '; 8 * 21];
        let mut at = 0usize;
        for i in 0..8 {
            put_str(&mut buf, &mut at, names[i]);
            put_hex(&mut buf, &mut at, values[i]);
            buf[at] = b'\n';
            at += 1;
        }
        write_bytes(buf.as_ptr(), at);
        // iopl(3), then isa-debug-exit(0x501, 0x31).
        asm!("syscall", in("rax") 172u64, in("rdi") 3u64,
             lateout("rax") _, lateout("rcx") _, lateout("r11") _, options(nostack));
        asm!("mov dx, 0x501", "mov ax, 0x31", "out dx, al", options(nostack));
        loop { asm!("cli", "hlt", options(noreturn)); }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        unsafe { asm!("cli", "hlt", options(noreturn)); }
    }
}
