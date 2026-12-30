
/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux:     file format elf64-x86-64


Disassembly of section .text:

Disassembly of section .data:

Disassembly of section .init.text:

ffffffff835ec930 <setup_IO_APIC>:
ffffffff835ec930:	f3 0f 1e fa          	endbr64
ffffffff835ec934:	41 57                	push   %r15
ffffffff835ec936:	41 56                	push   %r14
ffffffff835ec938:	41 55                	push   %r13
ffffffff835ec93a:	41 54                	push   %r12
ffffffff835ec93c:	55                   	push   %rbp
ffffffff835ec93d:	53                   	push   %rbx
ffffffff835ec93e:	48 83 ec 68          	sub    $0x68,%rsp
ffffffff835ec942:	65 48 8b 05 be 46 2a 	mov    %gs:0x2a46be(%rip),%rax        # ffffffff83891008 <__stack_chk_guard>
ffffffff835ec949:	00 
ffffffff835ec94a:	48 89 44 24 60       	mov    %rax,0x60(%rsp)
ffffffff835ec94f:	31 c0                	xor    %eax,%eax
ffffffff835ec951:	80 3d 0c d6 73 ff 00 	cmpb   $0x0,-0x8c29f4(%rip)        # ffffffff82d29f64 <ioapic_is_disabled>
ffffffff835ec958:	0f 85 99 07 00 00    	jne    ffffffff835ed0f7 <setup_IO_APIC+0x7c7>
ffffffff835ec95e:	83 3d 7f a6 2c 00 00 	cmpl   $0x0,0x2ca67f(%rip)        # ffffffff838b6fe4 <nr_ioapics>
ffffffff835ec965:	0f 84 8c 07 00 00    	je     ffffffff835ed0f7 <setup_IO_APIC+0x7c7>
ffffffff835ec96b:	48 8b 05 ce dc 84 ff 	mov    -0x7b2332(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835ec972:	83 38 01             	cmpl   $0x1,(%rax)
ffffffff835ec975:	48 19 c0             	sbb    %rax,%rax
ffffffff835ec978:	48 83 c8 fb          	or     $0xfffffffffffffffb,%rax
ffffffff835ec97c:	83 3d c9 d4 73 ff 00 	cmpl   $0x0,-0x8c2b37(%rip)        # ffffffff82d29e4c <apic_verbosity>
ffffffff835ec983:	48 89 05 c6 32 2c 00 	mov    %rax,0x2c32c6(%rip)        # ffffffff838afc50 <io_apic_irqs>
ffffffff835ec98a:	7e 0c                	jle    ffffffff835ec998 <setup_IO_APIC+0x68>
ffffffff835ec98c:	48 c7 c7 69 2e cb 82 	mov    $0xffffffff82cb2e69,%rdi
ffffffff835ec993:	e8 38 0e c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ec998:	31 db                	xor    %ebx,%ebx
ffffffff835ec99a:	39 1d 44 a6 2c 00    	cmp    %ebx,0x2ca644(%rip)        # ffffffff838b6fe4 <nr_ioapics>
ffffffff835ec9a0:	7e 12                	jle    ffffffff835ec9b4 <setup_IO_APIC+0x84>
ffffffff835ec9a2:	89 df                	mov    %ebx,%edi
ffffffff835ec9a4:	e8 07 af cf fd       	call   ffffffff812e78b0 <mp_irqdomain_create>
ffffffff835ec9a9:	85 c0                	test   %eax,%eax
ffffffff835ec9ab:	74 03                	je     ffffffff835ec9b0 <setup_IO_APIC+0x80>
ffffffff835ec9ad:	90                   	nop
ffffffff835ec9ae:	0f 0b                	ud2
ffffffff835ec9b0:	ff c3                	inc    %ebx
ffffffff835ec9b2:	eb e6                	jmp    ffffffff835ec99a <setup_IO_APIC+0x6a>
ffffffff835ec9b4:	48 8b 05 8d be 0a 00 	mov    0xabe8d(%rip),%rax        # ffffffff83698848 <x86_init+0x28>
ffffffff835ec9bb:	e8 00 0e e8 fe       	call   ffffffff8246d7c0 <__x86_indirect_thunk_array>
ffffffff835ec9c0:	e8 9b e6 ff ff       	call   ffffffff835eb060 <sync_Arb_IDs>
ffffffff835ec9c5:	83 3d 80 d4 73 ff 00 	cmpl   $0x0,-0x8c2b80(%rip)        # ffffffff82d29e4c <apic_verbosity>
ffffffff835ec9cc:	7e 0c                	jle    ffffffff835ec9da <setup_IO_APIC+0xaa>
ffffffff835ec9ce:	48 c7 c7 82 2e cb 82 	mov    $0xffffffff82cb2e82,%rdi
ffffffff835ec9d5:	e8 f6 0d c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ec9da:	49 c7 c4 00 70 8b 83 	mov    $0xffffffff838b7000,%r12
ffffffff835ec9e1:	31 ed                	xor    %ebp,%ebp
ffffffff835ec9e3:	3b 2d fb a5 2c 00    	cmp    0x2ca5fb(%rip),%ebp        # ffffffff838b6fe4 <nr_ioapics>
ffffffff835ec9e9:	0f 83 87 00 00 00    	jae    ffffffff835eca76 <setup_IO_APIC+0x146>
ffffffff835ec9ef:	45 31 f6             	xor    %r14d,%r14d
ffffffff835ec9f2:	85 ed                	test   %ebp,%ebp
ffffffff835ec9f4:	41 0f 94 c6          	sete   %r14b
ffffffff835ec9f8:	31 db                	xor    %ebx,%ebx
ffffffff835ec9fa:	41 3b 1c 24          	cmp    (%r12),%ebx
ffffffff835ec9fe:	73 6b                	jae    ffffffff835eca6b <setup_IO_APIC+0x13b>
ffffffff835eca00:	89 de                	mov    %ebx,%esi
ffffffff835eca02:	89 ef                	mov    %ebp,%edi
ffffffff835eca04:	e8 47 ad cf fd       	call   ffffffff812e7750 <find_irq_entry.constprop.0>
ffffffff835eca09:	41 89 c5             	mov    %eax,%r13d
ffffffff835eca0c:	83 f8 ff             	cmp    $0xffffffff,%eax
ffffffff835eca0f:	75 1f                	jne    ffffffff835eca30 <setup_IO_APIC+0x100>
ffffffff835eca11:	83 3d 34 d4 73 ff 00 	cmpl   $0x0,-0x8c2bcc(%rip)        # ffffffff82d29e4c <apic_verbosity>
ffffffff835eca18:	7e 4d                	jle    ffffffff835eca67 <setup_IO_APIC+0x137>
ffffffff835eca1a:	41 0f b6 74 24 11    	movzbl 0x11(%r12),%esi
ffffffff835eca20:	89 da                	mov    %ebx,%edx
ffffffff835eca22:	48 c7 c7 48 4d bd 82 	mov    $0xffffffff82bd4d48,%rdi
ffffffff835eca29:	e8 a2 0d c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835eca2e:	eb 37                	jmp    ffffffff835eca67 <setup_IO_APIC+0x137>
ffffffff835eca30:	89 c0                	mov    %eax,%eax
ffffffff835eca32:	45 8b 7c 24 18       	mov    0x18(%r12),%r15d
ffffffff835eca37:	0f b6 04 c5 e7 4f 8b 	movzbl -0x7c74b019(,%rax,8),%eax
ffffffff835eca3e:	83 
ffffffff835eca3f:	41 01 df             	add    %ebx,%r15d
ffffffff835eca42:	39 c3                	cmp    %eax,%ebx
ffffffff835eca44:	74 0c                	je     ffffffff835eca52 <setup_IO_APIC+0x122>
ffffffff835eca46:	48 c7 c7 68 4d bd 82 	mov    $0xffffffff82bd4d68,%rdi
ffffffff835eca4d:	e8 7e 0d c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835eca52:	45 31 c9             	xor    %r9d,%r9d
ffffffff835eca55:	45 89 f0             	mov    %r14d,%r8d
ffffffff835eca58:	89 d9                	mov    %ebx,%ecx
ffffffff835eca5a:	89 ea                	mov    %ebp,%edx
ffffffff835eca5c:	44 89 ee             	mov    %r13d,%esi
ffffffff835eca5f:	44 89 ff             	mov    %r15d,%edi
ffffffff835eca62:	e8 a9 c3 cf fd       	call   ffffffff812e8e10 <mp_map_pin_to_irq>
ffffffff835eca67:	ff c3                	inc    %ebx
ffffffff835eca69:	eb 8f                	jmp    ffffffff835ec9fa <setup_IO_APIC+0xca>
ffffffff835eca6b:	ff c5                	inc    %ebp
ffffffff835eca6d:	49 83 c4 48          	add    $0x48,%r12
ffffffff835eca71:	e9 6d ff ff ff       	jmp    ffffffff835ec9e3 <setup_IO_APIC+0xb3>
ffffffff835eca76:	e8 d5 78 db fd       	call   ffffffff813a4350 <irq_get_nr_irqs>
ffffffff835eca7b:	89 c5                	mov    %eax,%ebp
ffffffff835eca7d:	85 c0                	test   %eax,%eax
ffffffff835eca7f:	74 6a                	je     ffffffff835ecaeb <setup_IO_APIC+0x1bb>
ffffffff835eca81:	31 ff                	xor    %edi,%edi
ffffffff835eca83:	e8 d8 84 db fd       	call   ffffffff813a4f60 <irq_get_next_irq>
ffffffff835eca88:	89 c3                	mov    %eax,%ebx
ffffffff835eca8a:	39 e8                	cmp    %ebp,%eax
ffffffff835eca8c:	73 5d                	jae    ffffffff835ecaeb <setup_IO_APIC+0x1bb>
ffffffff835eca8e:	89 df                	mov    %ebx,%edi
ffffffff835eca90:	e8 2b a1 cf fd       	call   ffffffff812e6bc0 <irq_cfg>
ffffffff835eca95:	83 fb 0f             	cmp    $0xf,%ebx
ffffffff835eca98:	77 12                	ja     ffffffff835ecaac <setup_IO_APIC+0x17c>
ffffffff835eca9a:	ba 01 00 00 00       	mov    $0x1,%edx
ffffffff835eca9f:	89 d9                	mov    %ebx,%ecx
ffffffff835ecaa1:	d3 e2                	shl    %cl,%edx
ffffffff835ecaa3:	48 85 15 a6 31 2c 00 	test   %rdx,0x2c31a6(%rip)        # ffffffff838afc50 <io_apic_irqs>
ffffffff835ecaaa:	74 31                	je     ffffffff835ecadd <setup_IO_APIC+0x1ad>
ffffffff835ecaac:	48 85 c0             	test   %rax,%rax
ffffffff835ecaaf:	74 2c                	je     ffffffff835ecadd <setup_IO_APIC+0x1ad>
ffffffff835ecab1:	83 78 04 00          	cmpl   $0x0,0x4(%rax)
ffffffff835ecab5:	75 26                	jne    ffffffff835ecadd <setup_IO_APIC+0x1ad>
ffffffff835ecab7:	48 8b 05 82 db 84 ff 	mov    -0x7b247e(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835ecabe:	3b 18                	cmp    (%rax),%ebx
ffffffff835ecac0:	73 0d                	jae    ffffffff835ecacf <setup_IO_APIC+0x19f>
ffffffff835ecac2:	48 8b 40 48          	mov    0x48(%rax),%rax
ffffffff835ecac6:	89 df                	mov    %ebx,%edi
ffffffff835ecac8:	e8 f3 0c e8 fe       	call   ffffffff8246d7c0 <__x86_indirect_thunk_array>
ffffffff835ecacd:	eb 0e                	jmp    ffffffff835ecadd <setup_IO_APIC+0x1ad>
ffffffff835ecacf:	48 c7 c6 00 d3 f3 82 	mov    $0xffffffff82f3d300,%rsi
ffffffff835ecad6:	89 df                	mov    %ebx,%edi
ffffffff835ecad8:	e8 a3 dd db fd       	call   ffffffff813aa880 <irq_set_chip>
ffffffff835ecadd:	8d 7b 01             	lea    0x1(%rbx),%edi
ffffffff835ecae0:	e8 7b 84 db fd       	call   ffffffff813a4f60 <irq_get_next_irq>
ffffffff835ecae5:	89 c3                	mov    %eax,%ebx
ffffffff835ecae7:	39 e8                	cmp    %ebp,%eax
ffffffff835ecae9:	72 a3                	jb     ffffffff835eca8e <setup_IO_APIC+0x15e>
ffffffff835ecaeb:	48 8b 05 4e db 84 ff 	mov    -0x7b24b2(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835ecaf2:	83 38 00             	cmpl   $0x0,(%rax)
ffffffff835ecaf5:	0f 84 d9 05 00 00    	je     ffffffff835ed0d4 <setup_IO_APIC+0x7a4>
ffffffff835ecafb:	31 ff                	xor    %edi,%edi
ffffffff835ecafd:	e8 fe d5 db fd       	call   ffffffff813aa100 <irq_get_irq_data>
ffffffff835ecb02:	49 89 c4             	mov    %rax,%r12
ffffffff835ecb05:	48 8b 40 30          	mov    0x30(%rax),%rax
ffffffff835ecb09:	4c 89 e7             	mov    %r12,%rdi
ffffffff835ecb0c:	48 89 44 24 08       	mov    %rax,0x8(%rsp)
ffffffff835ecb11:	e8 3a 87 cf fd       	call   ffffffff812e5250 <irqd_cfg>
ffffffff835ecb16:	49 89 c7             	mov    %rax,%r15
ffffffff835ecb19:	48 c7 c0 80 30 8a 83 	mov    $0xffffffff838a3080,%rax
ffffffff835ecb20:	48 83 3d f8 41 2c 00 	cmpq   $0x0,0x2c41f8(%rip)        # ffffffff838b0d20 <global_clock_event>
ffffffff835ecb27:	00 
ffffffff835ecb28:	0f 84 a6 05 00 00    	je     ffffffff835ed0d4 <setup_IO_APIC+0x7a4>
ffffffff835ecb2e:	48 8b 15 0b d1 73 ff 	mov    -0x8c2ef5(%rip),%rdx        # ffffffff82d29c40 <__per_cpu_offset>
ffffffff835ecb35:	8b 04 02             	mov    (%rdx,%rax,1),%eax
ffffffff835ecb38:	89 44 24 14          	mov    %eax,0x14(%rsp)
ffffffff835ecb3c:	fa                   	cli
ffffffff835ecb3d:	48 8b 05 fc da 84 ff 	mov    -0x7b2504(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835ecb44:	31 ff                	xor    %edi,%edi
ffffffff835ecb46:	48 8b 40 10          	mov    0x10(%rax),%rax
ffffffff835ecb4a:	e8 71 0c e8 fe       	call   ffffffff8246d7c0 <__x86_indirect_thunk_array>
ffffffff835ecb4f:	be 00 07 01 00       	mov    $0x10700,%esi
ffffffff835ecb54:	bf 50 03 00 00       	mov    $0x350,%edi
ffffffff835ecb59:	e8 d2 1b e8 fe       	call   ffffffff8246e730 <__SCT__apic_call_write>
ffffffff835ecb5e:	48 8b 05 db da 84 ff 	mov    -0x7b2525(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835ecb65:	bf 01 00 00 00       	mov    $0x1,%edi
ffffffff835ecb6a:	48 8b 40 30          	mov    0x30(%rax),%rax
ffffffff835ecb6e:	e8 4d 0c e8 fe       	call   ffffffff8246d7c0 <__x86_indirect_thunk_array>
ffffffff835ecb73:	31 f6                	xor    %esi,%esi
ffffffff835ecb75:	31 ff                	xor    %edi,%edi
ffffffff835ecb77:	e8 24 f5 ff ff       	call   ffffffff835ec0a0 <find_isa_irq_pin>
ffffffff835ecb7c:	31 f6                	xor    %esi,%esi
ffffffff835ecb7e:	31 ff                	xor    %edi,%edi
ffffffff835ecb80:	89 04 24             	mov    %eax,(%rsp)
ffffffff835ecb83:	e8 88 f5 ff ff       	call   ffffffff835ec110 <find_isa_irq_apic>
ffffffff835ecb88:	8b 1d f2 1b 85 ff    	mov    -0x7ae40e(%rip),%ebx        # ffffffff82e3e780 <ioapic_i8259>
ffffffff835ecb8e:	8b 2d f0 1b 85 ff    	mov    -0x7ae410(%rip),%ebp        # ffffffff82e3e784 <ioapic_i8259+0x4>
ffffffff835ecb94:	48 c7 c7 98 4d bd 82 	mov    $0xffffffff82bd4d98,%rdi
ffffffff835ecb9b:	41 8b 77 04          	mov    0x4(%r15),%esi
ffffffff835ecb9f:	8b 0c 24             	mov    (%rsp),%ecx
ffffffff835ecba2:	89 c2                	mov    %eax,%edx
ffffffff835ecba4:	89 44 24 10          	mov    %eax,0x10(%rsp)
ffffffff835ecba8:	41 89 d9             	mov    %ebx,%r9d
ffffffff835ecbab:	41 89 e8             	mov    %ebp,%r8d
ffffffff835ecbae:	e8 1d 0c c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ecbb3:	83 3c 24 ff          	cmpl   $0xffffffff,(%rsp)
ffffffff835ecbb7:	75 16                	jne    ffffffff835ecbcf <setup_IO_APIC+0x29f>
ffffffff835ecbb9:	48 c7 c7 d8 4d bd 82 	mov    $0xffffffff82bd4dd8,%rdi
ffffffff835ecbc0:	e8 8b 26 4b fe       	call   ffffffff81a9f250 <panic_if_irq_remap>
ffffffff835ecbc5:	83 fb ff             	cmp    $0xffffffff,%ebx
ffffffff835ecbc8:	75 2b                	jne    ffffffff835ecbf5 <setup_IO_APIC+0x2c5>
ffffffff835ecbca:	e9 00 02 00 00       	jmp    ffffffff835ecdcf <setup_IO_APIC+0x49f>
ffffffff835ecbcf:	8b 34 24             	mov    (%rsp),%esi
ffffffff835ecbd2:	8b 7c 24 10          	mov    0x10(%rsp),%edi
ffffffff835ecbd6:	83 fb ff             	cmp    $0xffffffff,%ebx
ffffffff835ecbd9:	0f 44 1c 24          	cmove  (%rsp),%ebx
ffffffff835ecbdd:	0f 44 6c 24 10       	cmove  0x10(%rsp),%ebp
ffffffff835ecbe2:	e8 69 ab cf fd       	call   ffffffff812e7750 <find_irq_entry.constprop.0>
ffffffff835ecbe7:	83 f8 ff             	cmp    $0xffffffff,%eax
ffffffff835ecbea:	0f 85 96 00 00 00    	jne    ffffffff835ecc86 <setup_IO_APIC+0x356>
ffffffff835ecbf0:	e9 eb 04 00 00       	jmp    ffffffff835ed0e0 <setup_IO_APIC+0x7b0>
ffffffff835ecbf5:	48 63 d5             	movslq %ebp,%rdx
ffffffff835ecbf8:	48 6b d2 48          	imul   $0x48,%rdx,%rdx
ffffffff835ecbfc:	4c 8b b2 38 70 8b 83 	mov    -0x7c748fc8(%rdx),%r14
ffffffff835ecc03:	4d 85 f6             	test   %r14,%r14
ffffffff835ecc06:	0f 84 9d 00 00 00    	je     ffffffff835ecca9 <setup_IO_APIC+0x379>
ffffffff835ecc0c:	31 c0                	xor    %eax,%eax
ffffffff835ecc0e:	48 8d 7c 24 18       	lea    0x18(%rsp),%rdi
ffffffff835ecc13:	b9 12 00 00 00       	mov    $0x12,%ecx
ffffffff835ecc18:	31 f6                	xor    %esi,%esi
ffffffff835ecc1a:	f3 ab                	rep stos %eax,(%rdi)
ffffffff835ecc1c:	48 8d 7c 24 18       	lea    0x18(%rsp),%rdi
ffffffff835ecc21:	48 89 14 24          	mov    %rdx,(%rsp)
ffffffff835ecc25:	e8 86 9e cf fd       	call   ffffffff812e6ab0 <init_irq_alloc_info>
ffffffff835ecc2a:	8a 44 24 50          	mov    0x50(%rsp),%al
ffffffff835ecc2e:	48 8b 14 24          	mov    (%rsp),%rdx
ffffffff835ecc32:	48 c7 c7 10 94 8b 83 	mov    $0xffffffff838b9410,%rdi
ffffffff835ecc39:	89 5c 24 48          	mov    %ebx,0x48(%rsp)
ffffffff835ecc3d:	83 e0 f8             	and    $0xfffffff8,%eax
ffffffff835ecc40:	c7 44 24 18 01 00 00 	movl   $0x1,0x18(%rsp)
ffffffff835ecc47:	00 
ffffffff835ecc48:	83 c8 04             	or     $0x4,%eax
ffffffff835ecc4b:	c7 44 24 4c ff ff ff 	movl   $0xffffffff,0x4c(%rsp)
ffffffff835ecc52:	ff 
ffffffff835ecc53:	88 44 24 50          	mov    %al,0x50(%rsp)
ffffffff835ecc57:	0f b6 82 11 70 8b 83 	movzbl -0x7c748fef(%rdx),%eax
ffffffff835ecc5e:	89 44 24 20          	mov    %eax,0x20(%rsp)
ffffffff835ecc62:	e8 a9 b1 e7 fe       	call   ffffffff82467e10 <mutex_lock>
ffffffff835ecc67:	4c 89 f7             	mov    %r14,%rdi
ffffffff835ecc6a:	89 ea                	mov    %ebp,%edx
ffffffff835ecc6c:	31 f6                	xor    %esi,%esi
ffffffff835ecc6e:	48 8d 4c 24 18       	lea    0x18(%rsp),%rcx
ffffffff835ecc73:	e8 58 ae cf fd       	call   ffffffff812e7ad0 <alloc_isa_irq_from_domain.isra.0>
ffffffff835ecc78:	48 c7 c7 10 94 8b 83 	mov    $0xffffffff838b9410,%rdi
ffffffff835ecc7f:	e8 ac 93 e7 fe       	call   ffffffff82466030 <mutex_unlock>
ffffffff835ecc84:	eb 23                	jmp    ffffffff835ecca9 <setup_IO_APIC+0x379>
ffffffff835ecc86:	89 c7                	mov    %eax,%edi
ffffffff835ecc88:	e8 63 a6 cf fd       	call   ffffffff812e72f0 <irq_is_level>
ffffffff835ecc8d:	84 c0                	test   %al,%al
ffffffff835ecc8f:	0f 84 4b 04 00 00    	je     ffffffff835ed0e0 <setup_IO_APIC+0x7b0>
ffffffff835ecc95:	31 ff                	xor    %edi,%edi
ffffffff835ecc97:	e8 64 d4 db fd       	call   ffffffff813aa100 <irq_get_irq_data>
ffffffff835ecc9c:	48 89 c7             	mov    %rax,%rdi
ffffffff835ecc9f:	e8 2c b1 cf fd       	call   ffffffff812e7dd0 <unmask_ioapic_irq>
ffffffff835ecca4:	e9 37 04 00 00       	jmp    ffffffff835ed0e0 <setup_IO_APIC+0x7b0>
ffffffff835ecca9:	c7 04 24 01 00 00 00 	movl   $0x1,(%rsp)
ffffffff835eccb0:	41 89 de             	mov    %ebx,%r14d
ffffffff835eccb3:	41 89 ed             	mov    %ebp,%r13d
ffffffff835eccb6:	4c 89 e7             	mov    %r12,%rdi
ffffffff835eccb9:	e8 e2 27 dc fd       	call   ffffffff813af4a0 <irq_domain_deactivate_irq>
ffffffff835eccbe:	31 f6                	xor    %esi,%esi
ffffffff835eccc0:	4c 89 e7             	mov    %r12,%rdi
ffffffff835eccc3:	e8 78 27 dc fd       	call   ffffffff813af440 <irq_domain_activate_irq>
ffffffff835eccc8:	e8 d3 f4 ff ff       	call   ffffffff835ec1a0 <timer_irq_works>
ffffffff835ecccd:	85 c0                	test   %eax,%eax
ffffffff835ecccf:	74 1b                	je     ffffffff835eccec <setup_IO_APIC+0x3bc>
ffffffff835eccd1:	83 3d 38 e6 0b 00 00 	cmpl   $0x0,0xbe638(%rip)        # ffffffff836ab310 <disable_timer_pin_1>
ffffffff835eccd8:	0f 8e f5 03 00 00    	jle    ffffffff835ed0d3 <setup_IO_APIC+0x7a3>
ffffffff835eccde:	89 de                	mov    %ebx,%esi
ffffffff835ecce0:	31 ff                	xor    %edi,%edi
ffffffff835ecce2:	e8 99 b4 cf fd       	call   ffffffff812e8180 <clear_IO_APIC_pin>
ffffffff835ecce7:	e9 e7 03 00 00       	jmp    ffffffff835ed0d3 <setup_IO_APIC+0x7a3>
ffffffff835eccec:	48 c7 c7 08 4e bd 82 	mov    $0xffffffff82bd4e08,%rdi
ffffffff835eccf3:	e8 58 25 4b fe       	call   ffffffff81a9f250 <panic_if_irq_remap>
ffffffff835eccf8:	89 de                	mov    %ebx,%esi
ffffffff835eccfa:	89 ef                	mov    %ebp,%edi
ffffffff835eccfc:	e8 7f b4 cf fd       	call   ffffffff812e8180 <clear_IO_APIC_pin>
ffffffff835ecd01:	83 3c 24 00          	cmpl   $0x0,(%rsp)
ffffffff835ecd05:	75 0c                	jne    ffffffff835ecd13 <setup_IO_APIC+0x3e3>
ffffffff835ecd07:	48 c7 c7 40 4e bd 82 	mov    $0xffffffff82bd4e40,%rdi
ffffffff835ecd0e:	e8 bd 0a c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ecd13:	48 c7 c7 78 4e bd 82 	mov    $0xffffffff82bd4e78,%rdi
ffffffff835ecd1a:	e8 b1 0a c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ecd1f:	44 89 f2             	mov    %r14d,%edx
ffffffff835ecd22:	44 89 ee             	mov    %r13d,%esi
ffffffff835ecd25:	48 c7 c7 b8 4e bd 82 	mov    $0xffffffff82bd4eb8,%rdi
ffffffff835ecd2c:	e8 9f 0a c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ecd31:	48 8b 44 24 08       	mov    0x8(%rsp),%rax
ffffffff835ecd36:	48 8b 00             	mov    (%rax),%rax
ffffffff835ecd39:	48 39 44 24 08       	cmp    %rax,0x8(%rsp)
ffffffff835ecd3e:	74 14                	je     ffffffff835ecd54 <setup_IO_APIC+0x424>
ffffffff835ecd40:	39 68 10             	cmp    %ebp,0x10(%rax)
ffffffff835ecd43:	75 f1                	jne    ffffffff835ecd36 <setup_IO_APIC+0x406>
ffffffff835ecd45:	3b 58 14             	cmp    0x14(%rax),%ebx
ffffffff835ecd48:	75 ec                	jne    ffffffff835ecd36 <setup_IO_APIC+0x406>
ffffffff835ecd4a:	44 89 68 10          	mov    %r13d,0x10(%rax)
ffffffff835ecd4e:	44 89 70 14          	mov    %r14d,0x14(%rax)
ffffffff835ecd52:	eb 14                	jmp    ffffffff835ecd68 <setup_IO_APIC+0x438>
ffffffff835ecd54:	8b 74 24 14          	mov    0x14(%rsp),%esi
ffffffff835ecd58:	48 8b 7c 24 08       	mov    0x8(%rsp),%rdi
ffffffff835ecd5d:	44 89 f1             	mov    %r14d,%ecx
ffffffff835ecd60:	44 89 ea             	mov    %r13d,%edx
ffffffff835ecd63:	e8 d8 a6 cf fd       	call   ffffffff812e7440 <add_pin_to_irq_node>
ffffffff835ecd68:	4c 89 e7             	mov    %r12,%rdi
ffffffff835ecd6b:	e8 30 27 dc fd       	call   ffffffff813af4a0 <irq_domain_deactivate_irq>
ffffffff835ecd70:	31 f6                	xor    %esi,%esi
ffffffff835ecd72:	4c 89 e7             	mov    %r12,%rdi
ffffffff835ecd75:	e8 c6 26 dc fd       	call   ffffffff813af440 <irq_domain_activate_irq>
ffffffff835ecd7a:	48 8b 05 bf d8 84 ff 	mov    -0x7b2741(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835ecd81:	31 ff                	xor    %edi,%edi
ffffffff835ecd83:	48 8b 40 18          	mov    0x18(%rax),%rax
ffffffff835ecd87:	e8 34 0a e8 fe       	call   ffffffff8246d7c0 <__x86_indirect_thunk_array>
ffffffff835ecd8c:	e8 0f f4 ff ff       	call   ffffffff835ec1a0 <timer_irq_works>
ffffffff835ecd91:	85 c0                	test   %eax,%eax
ffffffff835ecd93:	74 11                	je     ffffffff835ecda6 <setup_IO_APIC+0x476>
ffffffff835ecd95:	48 c7 c7 97 2e cb 82 	mov    $0xffffffff82cb2e97,%rdi
ffffffff835ecd9c:	e8 2f 0a c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ecda1:	e9 2d 03 00 00       	jmp    ffffffff835ed0d3 <setup_IO_APIC+0x7a3>
ffffffff835ecda6:	48 8b 05 93 d8 84 ff 	mov    -0x7b276d(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835ecdad:	31 ff                	xor    %edi,%edi
ffffffff835ecdaf:	48 8b 40 10          	mov    0x10(%rax),%rax
ffffffff835ecdb3:	e8 08 0a e8 fe       	call   ffffffff8246d7c0 <__x86_indirect_thunk_array>
ffffffff835ecdb8:	44 89 ef             	mov    %r13d,%edi
ffffffff835ecdbb:	44 89 f6             	mov    %r14d,%esi
ffffffff835ecdbe:	e8 bd b3 cf fd       	call   ffffffff812e8180 <clear_IO_APIC_pin>
ffffffff835ecdc3:	48 c7 c7 a9 2e cb 82 	mov    $0xffffffff82cb2ea9,%rdi
ffffffff835ecdca:	e8 01 0a c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ecdcf:	48 c7 c7 e0 4e bd 82 	mov    $0xffffffff82bd4ee0,%rdi
ffffffff835ecdd6:	e8 f5 09 c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ecddb:	31 d2                	xor    %edx,%edx
ffffffff835ecddd:	31 ff                	xor    %edi,%edi
ffffffff835ecddf:	be 00 01 00 00       	mov    $0x100,%esi
ffffffff835ecde4:	e8 37 d4 db fd       	call   ffffffff813aa220 <irq_modify_status>
ffffffff835ecde9:	48 c7 c1 dc 0d d0 82 	mov    $0xffffffff82d00ddc,%rcx
ffffffff835ecdf0:	31 ff                	xor    %edi,%edi
ffffffff835ecdf2:	48 c7 c2 a0 ad 3a 81 	mov    $0xffffffff813aada0,%rdx
ffffffff835ecdf9:	48 c7 c6 20 3f 0e 83 	mov    $0xffffffff830e3f20,%rsi
ffffffff835ece00:	e8 ab f0 db fd       	call   ffffffff813abeb0 <irq_set_chip_and_handler_name>
ffffffff835ece05:	41 8b 77 04          	mov    0x4(%r15),%esi
ffffffff835ece09:	bf 50 03 00 00       	mov    $0x350,%edi
ffffffff835ece0e:	e8 1d 19 e8 fe       	call   ffffffff8246e730 <__SCT__apic_call_write>
ffffffff835ece13:	48 8b 05 26 d8 84 ff 	mov    -0x7b27da(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835ece1a:	31 ff                	xor    %edi,%edi
ffffffff835ece1c:	48 8b 40 18          	mov    0x18(%rax),%rax
ffffffff835ece20:	e8 9b 09 e8 fe       	call   ffffffff8246d7c0 <__x86_indirect_thunk_array>
ffffffff835ece25:	e8 76 f3 ff ff       	call   ffffffff835ec1a0 <timer_irq_works>
ffffffff835ece2a:	85 c0                	test   %eax,%eax
ffffffff835ece2c:	74 11                	je     ffffffff835ece3f <setup_IO_APIC+0x50f>
ffffffff835ece2e:	48 c7 c7 bc 2e cb 82 	mov    $0xffffffff82cb2ebc,%rdi
ffffffff835ece35:	e8 96 09 c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ece3a:	e9 94 02 00 00       	jmp    ffffffff835ed0d3 <setup_IO_APIC+0x7a3>
ffffffff835ece3f:	48 8b 05 fa d7 84 ff 	mov    -0x7b2806(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835ece46:	31 ff                	xor    %edi,%edi
ffffffff835ece48:	48 8b 40 10          	mov    0x10(%rax),%rax
ffffffff835ece4c:	e8 6f 09 e8 fe       	call   ffffffff8246d7c0 <__x86_indirect_thunk_array>
ffffffff835ece51:	41 8b 77 04          	mov    0x4(%r15),%esi
ffffffff835ece55:	bf 50 03 00 00       	mov    $0x350,%edi
ffffffff835ece5a:	81 ce 00 00 01 00    	or     $0x10000,%esi
ffffffff835ece60:	e8 cb 18 e8 fe       	call   ffffffff8246e730 <__SCT__apic_call_write>
ffffffff835ece65:	48 c7 c7 cc 2e cb 82 	mov    $0xffffffff82cb2ecc,%rdi
ffffffff835ece6c:	e8 5f 09 c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ece71:	48 c7 c7 18 4f bd 82 	mov    $0xffffffff82bd4f18,%rdi
ffffffff835ece78:	e8 53 09 c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ece7d:	48 8b 05 bc d7 84 ff 	mov    -0x7b2844(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835ece84:	31 ff                	xor    %edi,%edi
ffffffff835ece86:	48 8b 40 30          	mov    0x30(%rax),%rax
ffffffff835ece8a:	e8 31 09 e8 fe       	call   ffffffff8246d7c0 <__x86_indirect_thunk_array>
ffffffff835ece8f:	48 8b 05 aa d7 84 ff 	mov    -0x7b2856(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835ece96:	31 ff                	xor    %edi,%edi
ffffffff835ece98:	48 8b 40 48          	mov    0x48(%rax),%rax
ffffffff835ece9c:	e8 1f 09 e8 fe       	call   ffffffff8246d7c0 <__x86_indirect_thunk_array>
ffffffff835ecea1:	be 00 07 00 00       	mov    $0x700,%esi
ffffffff835ecea6:	bf 50 03 00 00       	mov    $0x350,%edi
ffffffff835eceab:	e8 80 18 e8 fe       	call   ffffffff8246e730 <__SCT__apic_call_write>
ffffffff835eceb0:	48 8b 05 89 d7 84 ff 	mov    -0x7b2877(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835eceb7:	31 ff                	xor    %edi,%edi
ffffffff835eceb9:	48 8b 40 18          	mov    0x18(%rax),%rax
ffffffff835ecebd:	e8 fe 08 e8 fe       	call   ffffffff8246d7c0 <__x86_indirect_thunk_array>
ffffffff835ecec2:	31 c9                	xor    %ecx,%ecx
ffffffff835ecec4:	31 f6                	xor    %esi,%esi
ffffffff835ecec6:	bf 08 00 00 00       	mov    $0x8,%edi
ffffffff835ececb:	48 89 4c 24 18       	mov    %rcx,0x18(%rsp)
ffffffff835eced0:	e8 cb f1 ff ff       	call   ffffffff835ec0a0 <find_isa_irq_pin>
ffffffff835eced5:	41 89 c4             	mov    %eax,%r12d
ffffffff835eced8:	83 f8 ff             	cmp    $0xffffffff,%eax
ffffffff835ecedb:	75 09                	jne    ffffffff835ecee6 <setup_IO_APIC+0x5b6>
ffffffff835ecedd:	90                   	nop
ffffffff835ecede:	0f 0b                	ud2
ffffffff835ecee0:	90                   	nop
ffffffff835ecee1:	e9 8c 01 00 00       	jmp    ffffffff835ed072 <setup_IO_APIC+0x742>
ffffffff835ecee6:	31 f6                	xor    %esi,%esi
ffffffff835ecee8:	bf 08 00 00 00       	mov    $0x8,%edi
ffffffff835eceed:	e8 1e f2 ff ff       	call   ffffffff835ec110 <find_isa_irq_apic>
ffffffff835ecef2:	89 c5                	mov    %eax,%ebp
ffffffff835ecef4:	83 f8 ff             	cmp    $0xffffffff,%eax
ffffffff835ecef7:	75 09                	jne    ffffffff835ecf02 <setup_IO_APIC+0x5d2>
ffffffff835ecef9:	90                   	nop
ffffffff835ecefa:	0f 0b                	ud2
ffffffff835ecefc:	90                   	nop
ffffffff835ecefd:	e9 70 01 00 00       	jmp    ffffffff835ed072 <setup_IO_APIC+0x742>
ffffffff835ecf02:	44 89 e6             	mov    %r12d,%esi
ffffffff835ecf05:	89 c7                	mov    %eax,%edi
ffffffff835ecf07:	41 be 63 00 00 00    	mov    $0x63,%r14d
ffffffff835ecf0d:	41 bf 64 00 00 00    	mov    $0x64,%r15d
ffffffff835ecf13:	e8 78 a1 cf fd       	call   ffffffff812e7090 <ioapic_read_entry>
ffffffff835ecf18:	44 89 e6             	mov    %r12d,%esi
ffffffff835ecf1b:	89 ef                	mov    %ebp,%edi
ffffffff835ecf1d:	48 89 c3             	mov    %rax,%rbx
ffffffff835ecf20:	48 89 04 24          	mov    %rax,(%rsp)
ffffffff835ecf24:	e8 57 b2 cf fd       	call   ffffffff812e8180 <clear_IO_APIC_pin>
ffffffff835ecf29:	bf 20 00 00 00       	mov    $0x20,%edi
ffffffff835ecf2e:	48 c1 eb 0d          	shr    $0xd,%rbx
ffffffff835ecf32:	e8 a9 17 e8 fe       	call   ffffffff8246e6e0 <__SCT__apic_call_read>
ffffffff835ecf37:	83 e3 01             	and    $0x1,%ebx
ffffffff835ecf3a:	89 c7                	mov    %eax,%edi
ffffffff835ecf3c:	48 8b 05 1d d2 73 ff 	mov    -0x8c2de3(%rip),%rax        # ffffffff82d2a160 <apic>
ffffffff835ecf43:	c1 e3 05             	shl    $0x5,%ebx
ffffffff835ecf46:	83 cb 0f             	or     $0xf,%ebx
ffffffff835ecf49:	48 8b 80 b8 00 00 00 	mov    0xb8(%rax),%rax
ffffffff835ecf50:	e8 6b 08 e8 fe       	call   ffffffff8246d7c0 <__x86_indirect_thunk_array>
ffffffff835ecf55:	31 d2                	xor    %edx,%edx
ffffffff835ecf57:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff835ecf5e:	88 44 24 1f          	mov    %al,0x1f(%rsp)
ffffffff835ecf62:	c1 e8 08             	shr    $0x8,%eax
ffffffff835ecf65:	01 c0                	add    %eax,%eax
ffffffff835ecf67:	89 54 24 18          	mov    %edx,0x18(%rsp)
ffffffff835ecf6b:	89 54 24 1b          	mov    %edx,0x1b(%rsp)
ffffffff835ecf6f:	88 5c 24 19          	mov    %bl,0x19(%rsp)
ffffffff835ecf73:	88 44 24 1e          	mov    %al,0x1e(%rsp)
ffffffff835ecf77:	4c 8b 6c 24 18       	mov    0x18(%rsp),%r13
ffffffff835ecf7c:	e8 6f 02 e8 fe       	call   ffffffff8246d1f0 <_raw_spin_lock_irqsave>
ffffffff835ecf81:	44 89 e6             	mov    %r12d,%esi
ffffffff835ecf84:	89 ef                	mov    %ebp,%edi
ffffffff835ecf86:	4c 89 ea             	mov    %r13,%rdx
ffffffff835ecf89:	48 89 c3             	mov    %rax,%rbx
ffffffff835ecf8c:	e8 5f a1 cf fd       	call   ffffffff812e70f0 <__ioapic_write_entry>
ffffffff835ecf91:	48 89 de             	mov    %rbx,%rsi
ffffffff835ecf94:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff835ecf9b:	e8 90 00 e8 fe       	call   ffffffff8246d030 <_raw_spin_unlock_irqrestore>
ffffffff835ecfa0:	bf 0b 00 00 00       	mov    $0xb,%edi
ffffffff835ecfa5:	e8 96 04 cd fd       	call   ffffffff812bd440 <rtc_cmos_read>
ffffffff835ecfaa:	bf 0a 00 00 00       	mov    $0xa,%edi
ffffffff835ecfaf:	41 89 c5             	mov    %eax,%r13d
ffffffff835ecfb2:	e8 89 04 cd fd       	call   ffffffff812bd440 <rtc_cmos_read>
ffffffff835ecfb7:	be 0a 00 00 00       	mov    $0xa,%esi
ffffffff835ecfbc:	89 c3                	mov    %eax,%ebx
ffffffff835ecfbe:	89 df                	mov    %ebx,%edi
ffffffff835ecfc0:	81 e7 f0 00 00 00    	and    $0xf0,%edi
ffffffff835ecfc6:	83 cf 06             	or     $0x6,%edi
ffffffff835ecfc9:	e8 92 04 cd fd       	call   ffffffff812bd460 <rtc_cmos_write>
ffffffff835ecfce:	44 89 ef             	mov    %r13d,%edi
ffffffff835ecfd1:	be 0b 00 00 00       	mov    $0xb,%esi
ffffffff835ecfd6:	83 cf 40             	or     $0x40,%edi
ffffffff835ecfd9:	40 0f b6 ff          	movzbl %dil,%edi
ffffffff835ecfdd:	e8 7e 04 cd fd       	call   ffffffff812bd460 <rtc_cmos_write>
ffffffff835ecfe2:	b8 0a 00 00 00       	mov    $0xa,%eax
ffffffff835ecfe7:	bf 58 89 41 00       	mov    $0x418958,%edi
ffffffff835ecfec:	48 89 44 24 08       	mov    %rax,0x8(%rsp)
ffffffff835ecff1:	e8 6a 93 e6 fe       	call   ffffffff82456360 <__const_udelay>
ffffffff835ecff6:	48 8b 44 24 08       	mov    0x8(%rsp),%rax
ffffffff835ecffb:	48 ff c8             	dec    %rax
ffffffff835ecffe:	75 e7                	jne    ffffffff835ecfe7 <setup_IO_APIC+0x6b7>
ffffffff835ed000:	bf 0c 00 00 00       	mov    $0xc,%edi
ffffffff835ed005:	41 83 ef 0b          	sub    $0xb,%r15d
ffffffff835ed009:	e8 32 04 cd fd       	call   ffffffff812bd440 <rtc_cmos_read>
ffffffff835ed00e:	a8 40                	test   $0x40,%al
ffffffff835ed010:	45 0f 45 f7          	cmovne %r15d,%r14d
ffffffff835ed014:	45 85 f6             	test   %r14d,%r14d
ffffffff835ed017:	7e 08                	jle    ffffffff835ed021 <setup_IO_APIC+0x6f1>
ffffffff835ed019:	45 89 f7             	mov    %r14d,%r15d
ffffffff835ed01c:	41 ff ce             	dec    %r14d
ffffffff835ed01f:	eb c1                	jmp    ffffffff835ecfe2 <setup_IO_APIC+0x6b2>
ffffffff835ed021:	41 0f b6 fd          	movzbl %r13b,%edi
ffffffff835ed025:	be 0b 00 00 00       	mov    $0xb,%esi
ffffffff835ed02a:	e8 31 04 cd fd       	call   ffffffff812bd460 <rtc_cmos_write>
ffffffff835ed02f:	0f b6 fb             	movzbl %bl,%edi
ffffffff835ed032:	be 0a 00 00 00       	mov    $0xa,%esi
ffffffff835ed037:	e8 24 04 cd fd       	call   ffffffff812bd460 <rtc_cmos_write>
ffffffff835ed03c:	44 89 e6             	mov    %r12d,%esi
ffffffff835ed03f:	89 ef                	mov    %ebp,%edi
ffffffff835ed041:	e8 3a b1 cf fd       	call   ffffffff812e8180 <clear_IO_APIC_pin>
ffffffff835ed046:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff835ed04d:	e8 9e 01 e8 fe       	call   ffffffff8246d1f0 <_raw_spin_lock_irqsave>
ffffffff835ed052:	48 8b 14 24          	mov    (%rsp),%rdx
ffffffff835ed056:	44 89 e6             	mov    %r12d,%esi
ffffffff835ed059:	89 ef                	mov    %ebp,%edi
ffffffff835ed05b:	48 89 c3             	mov    %rax,%rbx
ffffffff835ed05e:	e8 8d a0 cf fd       	call   ffffffff812e70f0 <__ioapic_write_entry>
ffffffff835ed063:	48 89 de             	mov    %rbx,%rsi
ffffffff835ed066:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff835ed06d:	e8 be ff e7 fe       	call   ffffffff8246d030 <_raw_spin_unlock_irqrestore>
ffffffff835ed072:	e8 29 f1 ff ff       	call   ffffffff835ec1a0 <timer_irq_works>
ffffffff835ed077:	85 c0                	test   %eax,%eax
ffffffff835ed079:	0f 85 af fd ff ff    	jne    ffffffff835ece2e <setup_IO_APIC+0x4fe>
ffffffff835ed07f:	48 c7 c7 dd 2e cb 82 	mov    $0xffffffff82cb2edd,%rdi
ffffffff835ed086:	e8 45 07 c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ed08b:	b9 1b 00 00 00       	mov    $0x1b,%ecx
ffffffff835ed090:	0f 32                	rdmsr
ffffffff835ed092:	31 db                	xor    %ebx,%ebx
ffffffff835ed094:	48 89 c5             	mov    %rax,%rbp
ffffffff835ed097:	66 90                	xchg   %ax,%ax
ffffffff835ed099:	eb 16                	jmp    ffffffff835ed0b1 <setup_IO_APIC+0x781>
ffffffff835ed09b:	48 c1 e2 20          	shl    $0x20,%rdx
ffffffff835ed09f:	bf 1b 00 00 00       	mov    $0x1b,%edi
ffffffff835ed0a4:	48 89 d6             	mov    %rdx,%rsi
ffffffff835ed0a7:	89 da                	mov    %ebx,%edx
ffffffff835ed0a9:	48 09 c6             	or     %rax,%rsi
ffffffff835ed0ac:	e8 6f 56 35 fe       	call   ffffffff81942720 <do_trace_read_msr>
ffffffff835ed0b1:	85 db                	test   %ebx,%ebx
ffffffff835ed0b3:	75 12                	jne    ffffffff835ed0c7 <setup_IO_APIC+0x797>
ffffffff835ed0b5:	0f ba e5 0a          	bt     $0xa,%ebp
ffffffff835ed0b9:	73 0c                	jae    ffffffff835ed0c7 <setup_IO_APIC+0x797>
ffffffff835ed0bb:	48 c7 c7 48 4f bd 82 	mov    $0xffffffff82bd4f48,%rdi
ffffffff835ed0c2:	e8 09 07 c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ed0c7:	48 c7 c7 c8 4f bd 82 	mov    $0xffffffff82bd4fc8,%rdi
ffffffff835ed0ce:	e8 4d a5 c1 fd       	call   ffffffff81207620 <panic>
ffffffff835ed0d3:	fb                   	sti
ffffffff835ed0d4:	c7 05 22 c3 2c 00 01 	movl   $0x1,0x2cc322(%rip)        # ffffffff838b9400 <ioapic_initialized>
ffffffff835ed0db:	00 00 00 
ffffffff835ed0de:	eb 17                	jmp    ffffffff835ed0f7 <setup_IO_APIC+0x7c7>
ffffffff835ed0e0:	31 c0                	xor    %eax,%eax
ffffffff835ed0e2:	41 89 de             	mov    %ebx,%r14d
ffffffff835ed0e5:	41 89 ed             	mov    %ebp,%r13d
ffffffff835ed0e8:	8b 1c 24             	mov    (%rsp),%ebx
ffffffff835ed0eb:	8b 6c 24 10          	mov    0x10(%rsp),%ebp
ffffffff835ed0ef:	89 04 24             	mov    %eax,(%rsp)
ffffffff835ed0f2:	e9 bf fb ff ff       	jmp    ffffffff835eccb6 <setup_IO_APIC+0x386>
ffffffff835ed0f7:	48 8b 44 24 60       	mov    0x60(%rsp),%rax
ffffffff835ed0fc:	65 48 2b 05 04 3f 2a 	sub    %gs:0x2a3f04(%rip),%rax        # ffffffff83891008 <__stack_chk_guard>
ffffffff835ed103:	00 
ffffffff835ed104:	74 05                	je     ffffffff835ed10b <setup_IO_APIC+0x7db>
ffffffff835ed106:	e8 75 24 e7 fe       	call   ffffffff8245f580 <__stack_chk_fail>
ffffffff835ed10b:	48 83 c4 68          	add    $0x68,%rsp
ffffffff835ed10f:	5b                   	pop    %rbx
ffffffff835ed110:	5d                   	pop    %rbp
ffffffff835ed111:	41 5c                	pop    %r12
ffffffff835ed113:	41 5d                	pop    %r13
ffffffff835ed115:	41 5e                	pop    %r14
ffffffff835ed117:	41 5f                	pop    %r15
ffffffff835ed119:	e9 d2 12 e8 fe       	jmp    ffffffff8246e3f0 <__pi___x86_return_thunk>

Disassembly of section .altinstr_aux:

Disassembly of section .altinstr_replacement:

Disassembly of section .exit.text:
