// SPDX-License-Identifier: GPL-2.0-only
#![no_std]
#![no_main]

core::arch::global_asm!(r#"
.global _start
_start:
    sub rsp, 64
    mov rbx, rsp
    mov dword ptr [rbx], 0x3d434341
    add rbx, 4
    lea r13, [rsp+48]
    mov byte ptr [r13], 'Z'

    .macro do_read fd, ptr, size
        mov rdi, \fd
        mov rsi, \ptr
        mov rdx, \size
        xor eax, eax
        syscall
        call record
    .endm
    .macro do_write fd, ptr, size
        mov rdi, \fd
        mov rsi, \ptr
        mov rdx, \size
        mov eax, 1
        syscall
        call record
    .endm

    // Open /data with flags = 3 (O_ACCMODE: OPEN_FMODE(3) == 0).
    mov eax, 2
    lea rdi, [rip+path]
    mov esi, 3
    xor edx, edx
    syscall
    test rax, rax
    js fail
    mov r12, rax
    do_read r12, r13, 1
    do_read r12, 0, 0
    do_read r12, -1, 1
    do_write r12, r13, 1
    do_write r12, -1, 1

    // Neighboring control: O_RDONLY (0) reads 'a', rejects write with EBADF.
    mov eax, 2
    lea rdi, [rip+path]
    xor esi, esi
    xor edx, edx
    syscall
    test rax, rax
    js fail
    mov r14, rax
    do_read r14, r13, 1
    cmp byte ptr [r13], 'a'
    jne fail
    do_write r14, r13, 1

    // Neighboring control: O_WRONLY (1) rejects read with EBADF, writes 1 byte.
    mov eax, 2
    lea rdi, [rip+path]
    mov esi, 1
    xor edx, edx
    syscall
    test rax, rax
    js fail
    mov r15, rax
    do_read r15, r13, 1
    mov byte ptr [r13], 'x'
    do_write r15, r13, 1

    // Neighboring control: O_RDWR (2) reads 'x' and writes 1 byte.
    mov eax, 2
    lea rdi, [rip+path]
    mov esi, 2
    xor edx, edx
    syscall
    test rax, rax
    js fail
    mov r12, rax
    do_read r12, r13, 1
    cmp byte ptr [r13], 'x'
    jne fail
    mov byte ptr [r13], 'y'
    do_write r12, r13, 1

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
