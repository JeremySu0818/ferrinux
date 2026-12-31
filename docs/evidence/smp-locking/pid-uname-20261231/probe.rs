// SPDX-License-Identifier: GPL-2.0-only
#![no_std]
#![no_main]

core::arch::global_asm!(r#"
.global _start
_start:
    sub rsp, 512
    mov rbx, rsp
    mov dword ptr [rbx], 0x3d444950
    add rbx, 4

    .macro do_call nr, a0
        mov rdi, \a0
        mov eax, \nr
        syscall
        call record
    .endm

    // getsid (124): pid=0, 1, 0x1_0000_0000, 0x1_0000_0001, 9999, -1
    do_call 124, 0
    do_call 124, 1
    do_call 124, 0x100000000
    do_call 124, 0x100000001
    do_call 124, 9999
    do_call 124, -1

    // getpgid (121): pid=0, 1, 0x1_0000_0000, 0x1_0000_0001, 9999, -1
    do_call 121, 0
    do_call 121, 1
    do_call 121, 0x100000000
    do_call 121, 0x100000001
    do_call 121, 9999
    do_call 121, -1

    // uname (63): NULL, -1, valid buffer
    do_call 63, 0
    do_call 63, -1
    lea r13, [rsp+64]
    do_call 63, r13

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
    mov dl, 'S'
    cmp rax, -3
    je store
    mov dl, 'F'
    cmp rax, -14
    je store
    mov dl, 'I'
    cmp rax, -22
    je store
    mov dl, '?'
store:
    mov [rbx], dl
    inc rbx
    ret
"#);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop { core::hint::spin_loop() }
}
