// SPDX-License-Identifier: GPL-2.0-only
#![no_std]
#![no_main]

core::arch::global_asm!(r#"
.global _start
_start:
    sub rsp, 64
    mov rbx, rsp
    mov dword ptr [rbx], 0x3d544252
    add rbx, 4

    .macro do_reboot m1, m2, cmd
        mov rdi, \m1
        mov rsi, \m2
        mov rdx, \cmd
        xor r10d, r10d
        mov eax, 169
        syscall
        call record
    .endm

    // Root (CAP_SYS_BOOT held):
    // 1. bad magic -> -EINVAL
    do_reboot 0, 0, 0
    // 2. unknown cmd -> -EINVAL (pre-fix returned -EPERM)
    do_reboot 0xfee1dead, 0x28121969, 0x11111111
    // 3. CAD_OFF with MAGIC2 -> 0
    do_reboot 0xfee1dead, 0x28121969, 0x00000000
    // 4. CAD_ON with MAGIC2A -> 0
    do_reboot 0xfee1dead, 0x05121996, 0x89abcdef
    // 5. CAD_OFF with MAGIC2B -> 0
    do_reboot 0xfee1dead, 0x16041998, 0x00000000
    // 6. CAD_ON with MAGIC2C -> 0
    do_reboot 0xfee1dead, 0x20112000, 0x89abcdef
    // 7. high 32-bit garbage in magic1/magic2/cmd -> 0 (32-bit narrowing)
    do_reboot 0x1fee1dead, 0x228121969, 0x300000000
    // 8. restore CAD_ON -> 0
    do_reboot 0xfee1dead, 0x28121969, 0x89abcdef

    // Drop root & CAP_SYS_BOOT via setuid(1000).
    mov edi, 1000
    mov eax, 105
    syscall
    test rax, rax
    jnz fail

    // Unprivileged (no CAP_SYS_BOOT):
    // 9. bad magic -> -EPERM (CAP_SYS_BOOT precedes magic check)
    do_reboot 0, 0, 0
    // 10. unknown cmd -> -EPERM
    do_reboot 0xfee1dead, 0x28121969, 0x11111111
    // 11. CAD_OFF -> -EPERM
    do_reboot 0xfee1dead, 0x28121969, 0x00000000
    // 12. POWER_OFF -> -EPERM (pre-fix improperly shuts down the machine!)
    do_reboot 0xfee1dead, 0x28121969, 0x4321fedc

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
    mov dl, 'P'
    cmp rax, -1
    je store
    mov dl, 'I'
    cmp rax, -22
    jne fail
store:
    mov [rbx], dl
    inc rbx
    ret
"#);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop { core::hint::spin_loop() }
}
