#![no_std]
#![no_main]

use core::arch::asm;

unsafe fn write_stdout(s: &[u8]) {
    let mut off = 0;
    while off < s.len() {
        let ret: i64;
        asm!(
            "syscall",
            inlateout("rax") 1u64 as i64 => ret,
            in("rdi") 1u64,
            in("rsi") s.as_ptr().add(off) as u64,
            in("rdx") (s.len() - off) as u64,
            lateout("rcx") _, lateout("r11") _,
            options(nostack),
        );
        if ret <= 0 {
            break;
        }
        off += ret as usize;
    }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    unsafe { write_stdout(b"HALT-INIT: ready\n") };
    loop {
        unsafe {
            asm!("pause", options(nostack, preserves_flags));
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {
        unsafe {
            asm!("pause", options(nostack, preserves_flags));
        }
    }
}
