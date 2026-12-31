#![no_std]
#![no_main]

use core::arch::{asm, global_asm};

global_asm!(
    ".global _start\n",
    "_start:\n",
    "  mov rdi, rsp\n",
    "  call probe_main\n"
);

unsafe fn write_bytes(ptr: *const u8, len: usize) {
    let mut off = 0usize;
    while off < len {
        let ret: i64;
        asm!(
            "syscall",
            inlateout("rax") 1u64 => ret,
            in("rdi") 1u64,
            in("rsi") ptr.add(off) as u64,
            in("rdx") (len - off) as u64,
            lateout("rcx") _, lateout("r11") _,
            options(nostack),
        );
        if ret <= 0 { break; }
        off += ret as usize;
    }
}

unsafe fn write_str(s: &str) { write_bytes(s.as_ptr(), s.len()); }

#[inline(never)]
unsafe fn write_cstr(ptr: *const u8) {
    let mut len = 0usize;
    while len < 256 && core::ptr::read_volatile(ptr.add(len)) != 0 { len += 1; }
    write_bytes(ptr, len);
}

unsafe fn write_num(mut value: u64) {
    let mut buf = [0u8; 20];
    let mut at = buf.len();
    if value == 0 { at -= 1; buf[at] = b'0'; }
    while value != 0 {
        at -= 1;
        buf[at] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    write_bytes(buf.as_ptr().add(at), buf.len() - at);
}

unsafe fn write_hex(mut value: u64) {
    let mut buf = [0u8; 16];
    for i in (0..16).rev() {
        let digit = (value & 0xf) as u8;
        buf[i] = if digit < 10 { b'0' + digit } else { b'a' + digit - 10 };
        value >>= 4;
    }
    write_bytes(buf.as_ptr(), buf.len());
}

unsafe fn write_byte_hex(value: u8) {
    let mut buf = [0u8; 2];
    let high = value >> 4;
    let low = value & 0xf;
    buf[0] = if high < 10 { b'0' + high } else { b'a' + high - 10 };
    buf[1] = if low < 10 { b'0' + low } else { b'a' + low - 10 };
    write_bytes(buf.as_ptr(), buf.len());
}

#[no_mangle]
pub extern "C" fn probe_main(rsp: *const u64) -> ! {
    unsafe {
        let argc = *rsp;
        let count = argc as usize;
        write_str("DEBUG rsp=");
        write_hex(rsp as u64);
        write_str(" raw=");
        for i in 0..8usize {
            write_hex(*rsp.add(i));
            if i != 7 { write_str(","); }
        }
        write_str("\nPROBE argc=");
        write_num(argc);
        if count > 8 {
            write_str(" overflow\n");
        } else {
            for i in 0..count {
                write_str(" argv=");
                write_cstr(*rsp.add(1 + i) as *const u8);
            }
            let argv_null = rsp.add(1 + count);
            let envp = argv_null.add(1);
            for i in 0..8usize {
                let ptr = *envp.add(i);
                if ptr == 0 { break; }
                write_str(" env=");
                write_cstr(ptr as *const u8);
            }
            write_str("\n");
        }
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
