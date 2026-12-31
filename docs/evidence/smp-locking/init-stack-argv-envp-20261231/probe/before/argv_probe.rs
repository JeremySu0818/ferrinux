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

unsafe fn write_cstr(ptr: *const u8) {
    let mut len = 0usize;
    while len < 4096 && *ptr.add(len) != 0 { len += 1; }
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

#[no_mangle]
pub extern "C" fn probe_main(rsp: *const u64) -> ! {
    unsafe {
        let argc = *rsp;
        let mut argp = rsp.add(1);
        write_str("PROBE argc=");
        write_num(argc);
        for _ in 0..argc {
            write_str(" argv=");
            write_cstr(*argp as *const u8);
            argp = argp.add(1);
        }
        if *argp == 0 { argp = argp.add(1); }
        let mut p = argp;
        while *p != 0 {
            write_str(" env=");
            write_cstr(*p as *const u8);
            p = p.add(1);
        }
        write_str("\n");
        // iopl(3), then isa-debug-exit(0x501, 0x31).
        asm!("syscall", in("rax") 172u64, in("rdi") 3u64,
             lateout("rax") _, lateout("rcx") _, lateout("r11") _,
             options(nostack));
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
