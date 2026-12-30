
/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux:     file format elf64-x86-64


Disassembly of section .text:

Disassembly of section .data:

Disassembly of section .init.text:

ffffffff835ec7b0 <enable_IO_APIC>:
ffffffff835ec7b0:	f3 0f 1e fa          	endbr64
ffffffff835ec7b4:	80 3d a9 d7 73 ff 00 	cmpb   $0x0,-0x8c2857(%rip)        # ffffffff82d29f64 <ioapic_is_disabled>
ffffffff835ec7bb:	74 08                	je     ffffffff835ec7c5 <enable_IO_APIC+0x15>
ffffffff835ec7bd:	31 c0                	xor    %eax,%eax
ffffffff835ec7bf:	89 05 1f a8 2c 00    	mov    %eax,0x2ca81f(%rip)        # ffffffff838b6fe4 <nr_ioapics>
ffffffff835ec7c5:	48 8b 05 74 de 84 ff 	mov    -0x7b218c(%rip),%rax        # ffffffff82e3a640 <legacy_pic>
ffffffff835ec7cc:	83 38 00             	cmpl   $0x0,(%rax)
ffffffff835ec7cf:	0f 84 d6 00 00 00    	je     ffffffff835ec8ab <enable_IO_APIC+0xfb>
ffffffff835ec7d5:	83 3d 08 a8 2c 00 00 	cmpl   $0x0,0x2ca808(%rip)        # ffffffff838b6fe4 <nr_ioapics>
ffffffff835ec7dc:	0f 84 c9 00 00 00    	je     ffffffff835ec8ab <enable_IO_APIC+0xfb>
ffffffff835ec7e2:	41 55                	push   %r13
ffffffff835ec7e4:	41 54                	push   %r12
ffffffff835ec7e6:	55                   	push   %rbp
ffffffff835ec7e7:	53                   	push   %rbx
ffffffff835ec7e8:	31 db                	xor    %ebx,%ebx
ffffffff835ec7ea:	39 1d f4 a7 2c 00    	cmp    %ebx,0x2ca7f4(%rip)        # ffffffff838b6fe4 <nr_ioapics>
ffffffff835ec7f0:	41 89 dc             	mov    %ebx,%r12d
ffffffff835ec7f3:	7e 40                	jle    ffffffff835ec835 <enable_IO_APIC+0x85>
ffffffff835ec7f5:	4c 6b eb 48          	imul   $0x48,%rbx,%r13
ffffffff835ec7f9:	31 ed                	xor    %ebp,%ebp
ffffffff835ec7fb:	41 39 ad 00 70 8b 83 	cmp    %ebp,-0x7c749000(%r13)
ffffffff835ec802:	7e 2c                	jle    ffffffff835ec830 <enable_IO_APIC+0x80>
ffffffff835ec804:	89 ee                	mov    %ebp,%esi
ffffffff835ec806:	44 89 e7             	mov    %r12d,%edi
ffffffff835ec809:	e8 82 a8 cf fd       	call   ffffffff812e7090 <ioapic_read_entry>
ffffffff835ec80e:	0f ba e0 10          	bt     $0x10,%eax
ffffffff835ec812:	72 18                	jb     ffffffff835ec82c <enable_IO_APIC+0x7c>
ffffffff835ec814:	0f b6 c4             	movzbl %ah,%eax
ffffffff835ec817:	f7 d0                	not    %eax
ffffffff835ec819:	a8 07                	test   $0x7,%al
ffffffff835ec81b:	75 0f                	jne    ffffffff835ec82c <enable_IO_APIC+0x7c>
ffffffff835ec81d:	44 89 25 60 1f 85 ff 	mov    %r12d,-0x7ae0a0(%rip)        # ffffffff82e3e784 <ioapic_i8259+0x4>
ffffffff835ec824:	89 2d 56 1f 85 ff    	mov    %ebp,-0x7ae0aa(%rip)        # ffffffff82e3e780 <ioapic_i8259>
ffffffff835ec82a:	eb 04                	jmp    ffffffff835ec830 <enable_IO_APIC+0x80>
ffffffff835ec82c:	ff c5                	inc    %ebp
ffffffff835ec82e:	eb cb                	jmp    ffffffff835ec7fb <enable_IO_APIC+0x4b>
ffffffff835ec830:	48 ff c3             	inc    %rbx
ffffffff835ec833:	eb b5                	jmp    ffffffff835ec7ea <enable_IO_APIC+0x3a>
ffffffff835ec835:	be 03 00 00 00       	mov    $0x3,%esi
ffffffff835ec83a:	31 ff                	xor    %edi,%edi
ffffffff835ec83c:	e8 5f f8 ff ff       	call   ffffffff835ec0a0 <find_isa_irq_pin>
ffffffff835ec841:	be 03 00 00 00       	mov    $0x3,%esi
ffffffff835ec846:	31 ff                	xor    %edi,%edi
ffffffff835ec848:	89 c3                	mov    %eax,%ebx
ffffffff835ec84a:	e8 c1 f8 ff ff       	call   ffffffff835ec110 <find_isa_irq_apic>
ffffffff835ec84f:	89 c5                	mov    %eax,%ebp
ffffffff835ec851:	8b 05 29 1f 85 ff    	mov    -0x7ae0d7(%rip),%eax        # ffffffff82e3e780 <ioapic_i8259>
ffffffff835ec857:	83 f8 ff             	cmp    $0xffffffff,%eax
ffffffff835ec85a:	75 1f                	jne    ffffffff835ec87b <enable_IO_APIC+0xcb>
ffffffff835ec85c:	83 fb ff             	cmp    $0xffffffff,%ebx
ffffffff835ec85f:	74 1a                	je     ffffffff835ec87b <enable_IO_APIC+0xcb>
ffffffff835ec861:	48 c7 c7 18 4c bd 82 	mov    $0xffffffff82bd4c18,%rdi
ffffffff835ec868:	e8 63 0f c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ec86d:	89 1d 0d 1f 85 ff    	mov    %ebx,-0x7ae0f3(%rip)        # ffffffff82e3e780 <ioapic_i8259>
ffffffff835ec873:	89 2d 0b 1f 85 ff    	mov    %ebp,-0x7ae0f5(%rip)        # ffffffff82e3e784 <ioapic_i8259+0x4>
ffffffff835ec879:	eb 25                	jmp    ffffffff835ec8a0 <enable_IO_APIC+0xf0>
ffffffff835ec87b:	39 2d 03 1f 85 ff    	cmp    %ebp,-0x7ae0fd(%rip)        # ffffffff82e3e784 <ioapic_i8259+0x4>
ffffffff835ec881:	75 04                	jne    ffffffff835ec887 <enable_IO_APIC+0xd7>
ffffffff835ec883:	39 d8                	cmp    %ebx,%eax
ffffffff835ec885:	74 19                	je     ffffffff835ec8a0 <enable_IO_APIC+0xf0>
ffffffff835ec887:	ff c3                	inc    %ebx
ffffffff835ec889:	74 15                	je     ffffffff835ec8a0 <enable_IO_APIC+0xf0>
ffffffff835ec88b:	83 3d ee 1e 85 ff 00 	cmpl   $0x0,-0x7ae112(%rip)        # ffffffff82e3e780 <ioapic_i8259>
ffffffff835ec892:	78 0c                	js     ffffffff835ec8a0 <enable_IO_APIC+0xf0>
ffffffff835ec894:	48 c7 c7 58 4c bd 82 	mov    $0xffffffff82bd4c58,%rdi
ffffffff835ec89b:	e8 30 0f c2 fd       	call   ffffffff8120d7d0 <_printk>
ffffffff835ec8a0:	5b                   	pop    %rbx
ffffffff835ec8a1:	5d                   	pop    %rbp
ffffffff835ec8a2:	41 5c                	pop    %r12
ffffffff835ec8a4:	41 5d                	pop    %r13
ffffffff835ec8a6:	e9 75 bc cf fd       	jmp    ffffffff812e8520 <clear_IO_APIC>
ffffffff835ec8ab:	e9 40 1b e8 fe       	jmp    ffffffff8246e3f0 <__pi___x86_return_thunk>

Disassembly of section .altinstr_aux:

Disassembly of section .altinstr_replacement:

Disassembly of section .exit.text:
