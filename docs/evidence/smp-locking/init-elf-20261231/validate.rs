// SPDX-License-Identifier: GPL-2.0-only
#![no_std]
#![no_main]
use core::arch::global_asm;
global_asm!(r#"
.global _start
_start:
    mov al, byte ptr [rip+_start]
    lea rcx, [rip+data]
    and rcx, -4096
    cmp byte ptr [rcx], al
    jne 1f
    cmp byte ptr [rip+data], 0x55
    jne 1f
    cmp byte ptr [rip+data+1], 0
    jne 1f
    cmp byte ptr [rip+tail+5000], 0
    jne 1f
    lea rdi, [rip+tail+4000]
    mov eax, 63
    syscall
    test rax, rax
    jnz 1f
    cmp byte ptr [rip+tail+4000], 'L'
    jne 1f
    lea rdi, [rip+_start]
    mov eax, 63
    syscall
    cmp rax,-14
    jne 1f
    mov edi, 0x300000
    mov eax, 63
    syscall
    cmp rax,-14
    jne 1f
    mov edi,1
    lea rsi,[rip+ok]
    mov edx,9
    mov eax,1
    syscall
    mov edi,42
    jmp 2f
1:  mov edi,1
2:  mov eax,60
    syscall
ok: .ascii "PAGES=OK\n"
.data
data: .byte 0x55
.bss
.balign 4096
tail: .skip 8192
"#);
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {loop { core::hint::spin_loop() }}
