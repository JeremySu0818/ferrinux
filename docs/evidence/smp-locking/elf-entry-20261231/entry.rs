// SPDX-License-Identifier: GPL-2.0-only
#![no_std]
#![no_main]

use core::arch::global_asm;

global_asm!(r#"
.global _start
_start:
    pushfq
    or rax, rbx
    or rax, rcx
    or rax, rdx
    or rax, rbp
    or rax, rsi
    or rax, rdi
    or rax, r8
    or rax, r9
    or rax, r10
    or rax, r11
    or rax, r12
    or rax, r13
    or rax, r14
    or rax, r15
    setnz bl
    pop rax
    cmp rax, 0x202
    jne 1f
    test rsp, 15
    jnz 1f
    cmp qword ptr [rsp], 1
    jne 1f
    mov ax, cs
    cmp ax, 0x33
    jne 1f
    mov ax, ss
    cmp ax, 0x2b
    jne 1f
    mov ax, ds
    mov cx, es
    or ax, cx
    mov cx, fs
    or ax, cx
    mov cx, gs
    or ax, cx
    jnz 1f
    test bl, bl
    jnz 2f
    lea rsi, [rip+ok]
    mov ebx, 42
    jmp 3f
1:  lea rsi, [rip+frame]
    mov ebx, 1
    jmp 3f
2:  lea rsi, [rip+regs]
    mov ebx, 2
3:  mov edx, 12
    mov edi, 1
    mov eax, 1
    syscall
    mov edi, ebx
    mov eax, 60
    syscall
    ud2
ok:    .ascii "ENTRY=clean\n"
frame: .ascii "ENTRY=frame\n"
regs:  .ascii "ENTRY=dirty\n"
"#);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop { core::hint::spin_loop() }
}
