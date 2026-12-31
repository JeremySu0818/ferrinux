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

unsafe fn iopl(level: u64) -> i64 {
    let rc: i64;
    asm!(
        "syscall",
        inlateout("rax") 172u64 => rc,
        in("rdi") level,
        lateout("rcx") _, lateout("r11") _,
        options(nostack),
    );
    rc
}

unsafe fn ioperm(from: u64, num: u64, turn_on: u64) -> i64 {
    let rc: i64;
    asm!(
        "syscall",
        inlateout("rax") 173u64 => rc,
        in("rdi") from,
        in("rsi") num,
        in("rdx") turn_on,
        lateout("rcx") _, lateout("r11") _,
        options(nostack),
    );
    rc
}

#[no_mangle]
pub extern "C" fn probe_main(rsp: *const u64) -> ! {
    unsafe {
        let argc = *rsp as usize;
        let mut p = rsp.add(1 + argc + 1);
        while *p != 0 { p = p.add(1); }
        let aux = p.add(1);
        write_str("RAW ");
        for j in 0..24usize {
            write_hex(*rsp.add(j));
            write_str(if j == 23 { "\n" } else { "," });
        }
        write_str("AUXPTR ");
        write_hex(aux as u64);
        write_str(" KEY0=");
        write_hex(*aux);
        write_str(" VALUE0=");
        write_hex(*aux.add(1));
        write_str(" RAW6=");
        write_hex(*rsp.add(6));
        write_str("\n");
        write_str("PROBE argc=");
        write_hex(argc as u64);
        write_str(" rsp=");
        write_hex(rsp as u64);
        write_str("\n");
        let mut i = 0usize;
        loop {
            let key = *aux.add(i * 2);
            let value = *aux.add(i * 2 + 1);
            if key == 0 { break; }
            if i >= 64 { break; }
            write_str("AUX ");
            write_hex(key);
            write_str(" ");
            write_hex(value);
            write_str("\n");
            if key == 15 || key == 31 {
                write_str(if key == 15 { "PLATFORM=" } else { "EXECFN=" });
                write_cstr(value as *const u8);
                write_str("\n");
            } else if key == 25 {
                write_str("RANDOM=");
                for j in 0..16 {
                    write_byte_hex(core::ptr::read_volatile((value as *const u8).add(j)));
                }
                write_str("\n");
            }
            i += 1;
        }
        write_str("AUX_NULL\n");
        // Record range validation, lazy enable/disable/re-enable, the last
        // port, and unprivileged denial before attempting the I/O instruction.
        let zero = ioperm(0, 0, 1);
        write_str("IOPERM_ZERO=");
        write_hex(zero as u64);
        write_str("\n");
        let first = ioperm(0, 1, 1);
        write_str("IOPERM_RAISE=");
        write_hex(first as u64);
        write_str("\n");
        let same = ioperm(0, 1, 1);
        write_str("IOPERM_SAME=");
        write_hex(same as u64);
        write_str("\n");
        let lower = ioperm(0, 1, 0);
        write_str("IOPERM_LOWER=");
        write_hex(lower as u64);
        write_str("\n");
        let invalid = ioperm(65_536, 1, 1);
        write_str("IOPERM_INVALID=");
        write_hex(invalid as u64);
        write_str("\n");
        let last = ioperm(65_535, 1, 1);
        write_str("IOPERM_LAST=");
        write_hex(last as u64);
        write_str("\n");
        let port = ioperm(0x501, 1, 1);
        write_str("IOPERM_PORT=");
        write_hex(port as u64);
        write_str("\n");
        let restore = iopl(0);
        write_str("IOPL_RESTORE=");
        write_hex(restore as u64);
        write_str("\n");
        let flags: u64;
        asm!("pushfq", "pop {}", out(reg) flags, options(nostack));
        write_str("IOPL_RFLAGS=");
        write_hex((flags >> 12) & 3);
        write_str("\n");
        if first == 0 {
            asm!("mov dx, 0x501", "mov ax, 0x31", "out dx, al", options(nostack));
        }
        loop { asm!("pause", options(nomem, nostack)); }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        unsafe { asm!("cli", "hlt", options(noreturn)); }
    }
}
