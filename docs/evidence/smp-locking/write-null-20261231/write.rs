// SPDX-License-Identifier: GPL-2.0-only
#![no_std]
#![no_main]

core::arch::global_asm!(r#"
.global _start
_start:
    sub rsp, 64
    mov rbx, rsp
    mov dword ptr [rbx], 0x3d525457
    add rbx, 4
    .macro check fd, ptr, size
        mov rdi, \fd
        mov rsi, \ptr
        mov rdx, \size
        mov eax, 1
        syscall
        call record
    .endm
    check 1, 0, 0
    check 2, 0, 1
    check -1, 0, 0
    check -1, -1, 1
    check 1, -1, 0
    check 1, 0x7ffffffff000, 0
    check 1, 0x7ffffffff001, 0
    check 0x100000001, 0, 0
    mov eax, 2
    lea rdi, [rip+path]
    xor esi, esi
    syscall
    test rax, rax
    js fail
    check rax, 0, 1
    mov eax, 2
    lea rdi, [rip+path]
    mov esi, 2
    syscall
    test rax, rax
    js fail
    mov r12, rax
    check r12, 0, 0
    check r12, 0, 1
    check r12, -1, 0
    check r12, 1, -1
    check r12, rsp, 1
    mov rdi, r12
    lea rsi, [rsp+48]
    mov edx, 1
    xor eax, eax
    syscall
    call record
    cmp byte ptr [rsp+48], 'b'
    jne fail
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
