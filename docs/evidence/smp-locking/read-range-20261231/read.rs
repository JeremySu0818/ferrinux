// SPDX-License-Identifier: GPL-2.0-only
#![no_std]
#![no_main]

core::arch::global_asm!(r#"
.global _start
_start:
    sub rsp, 64
    mov rbx, rsp
    mov dword ptr [rbx], 0x3d524452
    add rbx, 4
    .macro check fd, ptr, size
        mov rdi, \fd
        mov rsi, \ptr
        mov rdx, \size
        xor eax, eax
        syscall
        call record
    .endm
    check -1, -1, 0
    mov eax, 2
    lea rdi, [rip+path]
    mov esi, 1
    syscall
    test rax, rax
    js fail
    check rax, -1, 1
    mov eax, 2
    lea rdi, [rip+path]
    xor esi, esi
    syscall
    test rax, rax
    js fail
    mov r12, 0x100000000
    or r12, rax
    check r12, 0, 0
    check r12, -1, 0
    check r12, 0x7ffffffff000, 0
    check r12, 0, 1
    lea r13, [rsp+48]
    mov dword ptr [r13], 0
    check r12, r13, -1
    check r12, r13, 1
    check r12, r13, 1
    check r12, r13, 1
    cmp byte ptr [r13], 'c'
    je 1f
    cmp dword ptr [r13], 0x636261
    jne fail
1:
    check r12, 0, 1
    check r12, -1, 1
    check r12, 0x7ffffffff000, 1
    check r12, 0x7fffffffefff, 1
    check r12, r13, 1
    mov byte ptr [rbx], 10
    lea rdx, [rbx+1]
    sub rdx, rsp
    mov rsi, rsp
    mov edi, 1
    mov eax, 1
    syscall
    mov qword ptr [rsp], 0
    mov qword ptr [rsp+8], 100000000
    mov rdi, rsp
    xor esi, esi
    mov eax, 35
    syscall
    mov edi, 42
    jmp done
fail:
    mov edi, 1
done:
    mov eax, 60
    syscall
    ud2
record:
    mov dl, '0'
    test rax, rax
    jz store
    mov dl, '1'
    cmp rax, 1
    je store
    mov dl, '3'
    cmp rax, 3
    je store
    mov dl, 'B'
    cmp rax, -9
    je store
    mov dl, 'F'
    cmp rax, -14
    jne fail
store:
    mov [rbx], dl
    inc rbx
    ret
path: .asciz "/data"
"#);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop { core::hint::spin_loop() }
}
