// SPDX-License-Identifier: GPL-2.0-only
#![no_std]
#![no_main]
use core::arch::global_asm;

// Leaf code checks that a syscall preserves all four red-zone words.
// Check getpid with a nonzero high half separately from the ordinary call.
global_asm!(r#"
.global _start
_start:
    mov qword ptr [rsp - 8], 11
    mov qword ptr [rsp - 16], 12
    mov qword ptr [rsp - 24], 13
    mov qword ptr [rsp - 32], 14
    mov eax, 39
    syscall
    cmp rax, 1
    jne 3f
    cmp qword ptr [rsp - 8], 11
    jne 1f
    cmp qword ptr [rsp - 16], 12
    jne 1f
    cmp qword ptr [rsp - 24], 13
    jne 1f
    cmp qword ptr [rsp - 32], 14
    jne 1f
    lea rsi, [rip + good]
    jmp 2f
1:
    lea rsi, [rip + bad]
2:
    mov edx, 9
    mov edi, 1
    mov eax, 1
    syscall
    mov rax, 0x100000027
    syscall
    cmp rax, 1
    jne 3f
    lea rsi, [rip + wide]
    jmp 4f
3:
    lea rsi, [rip + fail]
4:
    mov edx, 9
    mov edi, 1
    mov eax, 1
    syscall
    mov edi, 298
    mov eax, {nr}
    syscall
    ud2
good: .ascii "STACK=OK\n"
bad:  .ascii "STACK=NO\n"
wide: .ascii "WIDTH=OK\n"
fail: .ascii "WIDTH=NO\n"
"#, nr = const if cfg!(group) {231} else {60});

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop { core::hint::spin_loop() }
}
