
/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux:     file format elf64-x86-64


Disassembly of section .text:

ffffffff812e8180 <clear_IO_APIC_pin>:
ffffffff812e8180:	41 55                	push   %r13
ffffffff812e8182:	41 54                	push   %r12
ffffffff812e8184:	41 89 f4             	mov    %esi,%r12d
ffffffff812e8187:	55                   	push   %rbp
ffffffff812e8188:	89 fd                	mov    %edi,%ebp
ffffffff812e818a:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff812e8191:	53                   	push   %rbx
ffffffff812e8192:	48 83 ec 08          	sub    $0x8,%rsp
ffffffff812e8196:	e8 55 50 18 01       	call   ffffffff8246d1f0 <_raw_spin_lock_irqsave>
ffffffff812e819b:	44 89 e6             	mov    %r12d,%esi
ffffffff812e819e:	89 ef                	mov    %ebp,%edi
ffffffff812e81a0:	49 89 c5             	mov    %rax,%r13
ffffffff812e81a3:	e8 88 ee ff ff       	call   ffffffff812e7030 <__ioapic_read_entry>
ffffffff812e81a8:	4c 89 ee             	mov    %r13,%rsi
ffffffff812e81ab:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff812e81b2:	48 89 c3             	mov    %rax,%rbx
ffffffff812e81b5:	e8 76 4e 18 01       	call   ffffffff8246d030 <_raw_spin_unlock_irqrestore>
ffffffff812e81ba:	0f b6 c7             	movzbl %bh,%eax
ffffffff812e81bd:	89 c1                	mov    %eax,%ecx
ffffffff812e81bf:	83 e1 07             	and    $0x7,%ecx
ffffffff812e81c2:	80 f9 02             	cmp    $0x2,%cl
ffffffff812e81c5:	0f 84 e5 00 00 00    	je     ffffffff812e82b0 <clear_IO_APIC_pin+0x130>
ffffffff812e81cb:	48 89 da             	mov    %rbx,%rdx
ffffffff812e81ce:	0f b6 db             	movzbl %bl,%ebx
ffffffff812e81d1:	f7 c2 00 00 01 00    	test   $0x10000,%edx
ffffffff812e81d7:	0f 84 e2 00 00 00    	je     ffffffff812e82bf <clear_IO_APIC_pin+0x13f>
ffffffff812e81dd:	a8 40                	test   $0x40,%al
ffffffff812e81df:	0f 84 8d 00 00 00    	je     ffffffff812e8272 <clear_IO_APIC_pin+0xf2>
ffffffff812e81e5:	84 c0                	test   %al,%al
ffffffff812e81e7:	78 35                	js     ffffffff812e821e <clear_IO_APIC_pin+0x9e>
ffffffff812e81e9:	80 ce 80             	or     $0x80,%dh
ffffffff812e81ec:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff812e81f3:	88 da                	mov    %bl,%dl
ffffffff812e81f5:	48 89 14 24          	mov    %rdx,(%rsp)
ffffffff812e81f9:	e8 f2 4f 18 01       	call   ffffffff8246d1f0 <_raw_spin_lock_irqsave>
ffffffff812e81fe:	48 8b 14 24          	mov    (%rsp),%rdx
ffffffff812e8202:	44 89 e6             	mov    %r12d,%esi
ffffffff812e8205:	89 ef                	mov    %ebp,%edi
ffffffff812e8207:	49 89 c5             	mov    %rax,%r13
ffffffff812e820a:	e8 e1 ee ff ff       	call   ffffffff812e70f0 <__ioapic_write_entry>
ffffffff812e820f:	4c 89 ee             	mov    %r13,%rsi
ffffffff812e8212:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff812e8219:	e8 12 4e 18 01       	call   ffffffff8246d030 <_raw_spin_unlock_irqrestore>
ffffffff812e821e:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff812e8225:	e8 c6 4f 18 01       	call   ffffffff8246d1f0 <_raw_spin_lock_irqsave>
ffffffff812e822a:	49 89 c5             	mov    %rax,%r13
ffffffff812e822d:	48 63 c5             	movslq %ebp,%rax
ffffffff812e8230:	48 8d 04 c0          	lea    (%rax,%rax,8),%rax
ffffffff812e8234:	80 3c c5 12 70 8b 83 	cmpb   $0x1f,-0x7c748fee(,%rax,8)
ffffffff812e823b:	1f 
ffffffff812e823c:	0f 86 eb 00 00 00    	jbe    ffffffff812e832d <clear_IO_APIC_pin+0x1ad>
ffffffff812e8242:	8b 04 c5 14 70 8b 83 	mov    -0x7c748fec(,%rax,8),%eax
ffffffff812e8249:	8d 95 04 02 00 00    	lea    0x204(%rbp),%edx
ffffffff812e824f:	c1 e2 0c             	shl    $0xc,%edx
ffffffff812e8252:	25 ff 0f 00 00       	and    $0xfff,%eax
ffffffff812e8257:	48 63 d2             	movslq %edx,%rdx
ffffffff812e825a:	48 29 d0             	sub    %rdx,%rax
ffffffff812e825d:	89 98 40 f0 7f ff    	mov    %ebx,-0x800fc0(%rax)
ffffffff812e8263:	4c 89 ee             	mov    %r13,%rsi
ffffffff812e8266:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff812e826d:	e8 be 4d 18 01       	call   ffffffff8246d030 <_raw_spin_unlock_irqrestore>
ffffffff812e8272:	44 89 e6             	mov    %r12d,%esi
ffffffff812e8275:	89 ef                	mov    %ebp,%edi
ffffffff812e8277:	e8 f4 ee ff ff       	call   ffffffff812e7170 <ioapic_mask_entry>
ffffffff812e827c:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff812e8283:	e8 68 4f 18 01       	call   ffffffff8246d1f0 <_raw_spin_lock_irqsave>
ffffffff812e8288:	44 89 e6             	mov    %r12d,%esi
ffffffff812e828b:	89 ef                	mov    %ebp,%edi
ffffffff812e828d:	49 89 c5             	mov    %rax,%r13
ffffffff812e8290:	e8 9b ed ff ff       	call   ffffffff812e7030 <__ioapic_read_entry>
ffffffff812e8295:	4c 89 ee             	mov    %r13,%rsi
ffffffff812e8298:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff812e829f:	48 89 c3             	mov    %rax,%rbx
ffffffff812e82a2:	e8 89 4d 18 01       	call   ffffffff8246d030 <_raw_spin_unlock_irqrestore>
ffffffff812e82a7:	80 e7 40             	and    $0x40,%bh
ffffffff812e82aa:	0f 85 23 cb f1 ff    	jne    ffffffff81204dd3 <clear_IO_APIC_pin.cold>
ffffffff812e82b0:	48 83 c4 08          	add    $0x8,%rsp
ffffffff812e82b4:	5b                   	pop    %rbx
ffffffff812e82b5:	5d                   	pop    %rbp
ffffffff812e82b6:	41 5c                	pop    %r12
ffffffff812e82b8:	41 5d                	pop    %r13
ffffffff812e82ba:	e9 31 61 18 01       	jmp    ffffffff8246e3f0 <__pi___x86_return_thunk>
ffffffff812e82bf:	48 89 d3             	mov    %rdx,%rbx
ffffffff812e82c2:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff812e82c9:	e8 22 4f 18 01       	call   ffffffff8246d1f0 <_raw_spin_lock_irqsave>
ffffffff812e82ce:	48 81 cb 00 00 01 00 	or     $0x10000,%rbx
ffffffff812e82d5:	44 89 e6             	mov    %r12d,%esi
ffffffff812e82d8:	89 ef                	mov    %ebp,%edi
ffffffff812e82da:	48 89 da             	mov    %rbx,%rdx
ffffffff812e82dd:	49 89 c5             	mov    %rax,%r13
ffffffff812e82e0:	e8 0b ee ff ff       	call   ffffffff812e70f0 <__ioapic_write_entry>
ffffffff812e82e5:	4c 89 ee             	mov    %r13,%rsi
ffffffff812e82e8:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff812e82ef:	e8 3c 4d 18 01       	call   ffffffff8246d030 <_raw_spin_unlock_irqrestore>
ffffffff812e82f4:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff812e82fb:	e8 f0 4e 18 01       	call   ffffffff8246d1f0 <_raw_spin_lock_irqsave>
ffffffff812e8300:	44 89 e6             	mov    %r12d,%esi
ffffffff812e8303:	89 ef                	mov    %ebp,%edi
ffffffff812e8305:	49 89 c5             	mov    %rax,%r13
ffffffff812e8308:	e8 23 ed ff ff       	call   ffffffff812e7030 <__ioapic_read_entry>
ffffffff812e830d:	4c 89 ee             	mov    %r13,%rsi
ffffffff812e8310:	48 c7 c7 28 94 8b 83 	mov    $0xffffffff838b9428,%rdi
ffffffff812e8317:	48 89 c3             	mov    %rax,%rbx
ffffffff812e831a:	e8 11 4d 18 01       	call   ffffffff8246d030 <_raw_spin_unlock_irqrestore>
ffffffff812e831f:	48 89 da             	mov    %rbx,%rdx
ffffffff812e8322:	0f b6 db             	movzbl %bl,%ebx
ffffffff812e8325:	0f b6 c6             	movzbl %dh,%eax
ffffffff812e8328:	e9 b0 fe ff ff       	jmp    ffffffff812e81dd <clear_IO_APIC_pin+0x5d>
ffffffff812e832d:	44 89 e6             	mov    %r12d,%esi
ffffffff812e8330:	89 ef                	mov    %ebp,%edi
ffffffff812e8332:	e8 f9 ec ff ff       	call   ffffffff812e7030 <__ioapic_read_entry>
ffffffff812e8337:	44 89 e6             	mov    %r12d,%esi
ffffffff812e833a:	89 ef                	mov    %ebp,%edi
ffffffff812e833c:	48 89 c2             	mov    %rax,%rdx
ffffffff812e833f:	48 89 c3             	mov    %rax,%rbx
ffffffff812e8342:	80 e6 7f             	and    $0x7f,%dh
ffffffff812e8345:	48 81 ca 00 00 01 00 	or     $0x10000,%rdx
ffffffff812e834c:	e8 9f ed ff ff       	call   ffffffff812e70f0 <__ioapic_write_entry>
ffffffff812e8351:	48 89 da             	mov    %rbx,%rdx
ffffffff812e8354:	44 89 e6             	mov    %r12d,%esi
ffffffff812e8357:	89 ef                	mov    %ebp,%edi
ffffffff812e8359:	e8 92 ed ff ff       	call   ffffffff812e70f0 <__ioapic_write_entry>
ffffffff812e835e:	e9 00 ff ff ff       	jmp    ffffffff812e8263 <clear_IO_APIC_pin+0xe3>

Disassembly of section .data:

Disassembly of section .init.text:

Disassembly of section .altinstr_aux:

Disassembly of section .altinstr_replacement:

Disassembly of section .exit.text:
