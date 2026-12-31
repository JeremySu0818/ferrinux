use fs_binfmt_elf::*;

fn make_elf(entry: u64, phdr_vaddr: u64) -> Vec<u8> {
    let mut b = vec![0u8; 0x200];
    b[0..4].copy_from_slice(b"\x7fELF");
    b[4] = 2; // ELFCLASS64
    b[5] = 1; // LSB
    b[16..18].copy_from_slice(&2u16.to_le_bytes()); // ET_EXEC
    b[18..20].copy_from_slice(&62u16.to_le_bytes()); // EM_X86_64
    b[24..32].copy_from_slice(&entry.to_le_bytes());
    b[32..40].copy_from_slice(&64u64.to_le_bytes()); // e_phoff
    b[54..56].copy_from_slice(&56u16.to_le_bytes()); // phentsize
    b[56..58].copy_from_slice(&2u16.to_le_bytes()); // phnum
                                                    // phdr 0: PT_LOAD at file offset 0 -> vaddr phdr_vaddr
    b[64..68].copy_from_slice(&1u32.to_le_bytes());
    b[64 + 8..64 + 16].copy_from_slice(&0u64.to_le_bytes());
    b[64 + 16..64 + 24].copy_from_slice(&phdr_vaddr.to_le_bytes());
    b[64 + 32..64 + 40].copy_from_slice(&0x100u64.to_le_bytes());
    b[64 + 40..64 + 48].copy_from_slice(&0x200u64.to_le_bytes());
    // phdr 1: PT_PHDR
    b[120..124].copy_from_slice(&6u32.to_le_bytes());
    b[120 + 16..120 + 24].copy_from_slice(&(phdr_vaddr + 64).to_le_bytes());
    b
}

fn whole<'a>(items: &[&'a [u8]]) -> Vec<StackString<'a>> {
    items.iter().map(|item| StackString::whole(item)).collect()
}

#[test]
fn parses_exec_and_phdr_addr() {
    let b = make_elf(0x2013b0, 0x200000);
    let plan = parse_elf(&b).unwrap();
    assert_eq!(plan.entry, 0x2013b0);
    assert_eq!(plan.phdr_addr, 0x200040);
    assert_eq!(plan.phnum, 2);
    assert_eq!(plan.n_segments, 1);
    let seg = plan.segments().next().unwrap();
    assert_eq!(seg.vaddr, 0x200000);
    assert_eq!(seg.mem_size, 0x200);
}

fn make_vma_elf() -> Vec<u8> {
    let mut b = make_elf(0x201f02, 0x200000);
    b.resize(0x2000, 0);
    b[56..58].copy_from_slice(&3u16.to_le_bytes());
    // The text PT_LOAD has a non-zero page offset.  Its file mapping is
    // [0x201000, 0x203000), with file offset zero at the VMA start.
    let text = 64;
    b[text..text + 4].copy_from_slice(&1u32.to_le_bytes());
    b[text + 4..text + 8].copy_from_slice(&5u32.to_le_bytes());
    b[text + 8..text + 16].copy_from_slice(&0x370u64.to_le_bytes());
    b[text + 16..text + 24].copy_from_slice(&0x201370u64.to_le_bytes());
    b[text + 32..text + 40].copy_from_slice(&0x14d5u64.to_le_bytes());
    b[text + 40..text + 48].copy_from_slice(&0x14d5u64.to_le_bytes());
    // A separate read-only PT_LOAD starts in the next page and has pgoff=1.
    let rodata = 120;
    b[rodata..rodata + 4].copy_from_slice(&1u32.to_le_bytes());
    b[rodata + 4..rodata + 8].copy_from_slice(&4u32.to_le_bytes());
    b[rodata + 8..rodata + 16].copy_from_slice(&0x1848u64.to_le_bytes());
    b[rodata + 16..rodata + 24].copy_from_slice(&0x203848u64.to_le_bytes());
    b[rodata + 32..rodata + 40].copy_from_slice(&0x1ccu64.to_le_bytes());
    b[rodata + 40..rodata + 48].copy_from_slice(&0x1ccu64.to_le_bytes());
    b
}

#[test]
fn file_vma_lookup_uses_elf_map_extents_and_rejects_overlap() {
    let b = make_vma_elf();
    let plan = parse_elf(&b).unwrap();
    assert_eq!(
        plan.file_vma_at(0x201f02).unwrap(),
        Some(FileVma {
            start: 0x201000,
            size: 0x2000,
            offset: 0xf02,
        })
    );
    assert_eq!(
        plan.file_vma_at(0x203904).unwrap(),
        Some(FileVma {
            start: 0x203000,
            size: 0x1000,
            offset: 0x1904,
        })
    );
    assert_eq!(plan.file_vma_at(0x200000).unwrap(), None);

    let mut overlap = make_vma_elf();
    let third = 176;
    overlap[third..third + 4].copy_from_slice(&1u32.to_le_bytes());
    overlap[third + 4..third + 8].copy_from_slice(&5u32.to_le_bytes());
    overlap[third + 8..third + 16].copy_from_slice(&0x370u64.to_le_bytes());
    overlap[third + 16..third + 24].copy_from_slice(&0x201370u64.to_le_bytes());
    overlap[third + 32..third + 40].copy_from_slice(&0x14d5u64.to_le_bytes());
    overlap[third + 40..third + 48].copy_from_slice(&0x14d5u64.to_le_bytes());
    let plan = parse_elf(&overlap).unwrap();
    assert_eq!(plan.file_vma_at(0x201f02), Err(VmaLookupError::Ambiguous));
}

#[test]
fn file_vma_lookup_rejects_unrepresentable_roundup() {
    let segment = LoadSegment {
        vaddr: 4095,
        file_offset: 0,
        file_size: u64::MAX - 4095,
        mem_size: u64::MAX - 4095,
        flags: PF_R,
    };
    assert_eq!(segment.file_vma_at(4095), Err(VmaLookupError::Overflow));
}

#[test]
fn rejects_bad_magic_and_dyn() {
    assert_eq!(parse_elf(&[0u8; 64]), Err(ENOEXEC));
    let mut b = make_elf(0x1000, 0x200000);
    b[16..18].copy_from_slice(&3u16.to_le_bytes()); // ET_DYN
    assert_eq!(parse_elf(&b), Err(ENOEXEC));
}

#[test]
fn initial_stack_layout() {
    let b = make_elf(0x2013b0, 0x200000);
    let plan = parse_elf(&b).unwrap();
    let top: u64 = 0x10000000;
    let mut stack = vec![0u8; 4096];
    let rsp = build_initial_stack(&mut stack, top, &plan, &whole(&[b"/init"]), &[]).unwrap();
    assert_eq!(rsp & 0xf, 0);
    let off = (rsp - (top - 4096)) as usize;
    let rd = |o: usize| u64::from_le_bytes(stack[o..o + 8].try_into().unwrap());
    assert_eq!(rd(off), 1); // argc
    let str_ptr = rd(off + 8);
    assert_eq!(rd(off + 16), 0); // argv NULL
    assert_eq!(rd(off + 24), 0); // empty envp NULL
    let str_off = (str_ptr - (top - 4096)) as usize;
    assert_eq!(&stack[str_off..str_off + 6], b"/init\0");
    // auxv starts after the argv and envp NULL entries.
    let aux_off = off + 32;
    assert_eq!(rd(aux_off), AT_PHDR);
    assert_eq!(rd(aux_off + 8), plan.phdr_addr);
    // last pair is AT_NULL.
    let last = rd(aux_off + 9 * 16);
    assert_eq!(last, AT_NULL);
}

#[test]
fn initial_stack_carries_argv_and_envp_vectors() {
    let b = make_elf(0x2013b0, 0x200000);
    let plan = parse_elf(&b).unwrap();
    let top: u64 = 0x10000000;
    let mut stack = vec![0u8; 4096];
    let argv = whole(&[b"/init", b"after=value"]);
    let envp = [
        StackString::whole(b"HOME=/"),
        StackString::whole(b"TERM=linux"),
        StackString::new(b"zz_unknown", Some(b"value")),
    ];
    let rsp = build_initial_stack(&mut stack, top, &plan, &argv, &envp).unwrap();
    assert_eq!(rsp & 0xf, 0);
    let off = (rsp - (top - 4096)) as usize;
    let rd = |o: usize| u64::from_le_bytes(stack[o..o + 8].try_into().unwrap());
    let string = |ptr: u64| {
        let start = (ptr - (top - 4096)) as usize;
        let len = stack[start..].iter().position(|b| *b == 0).unwrap();
        &stack[start..start + len]
    };
    assert_eq!(rd(off), 2);
    assert_eq!(string(rd(off + 8)), b"/init");
    assert_eq!(string(rd(off + 16)), b"after=value");
    assert_eq!(rd(off + 24), 0);
    assert_eq!(string(rd(off + 32)), b"HOME=/");
    assert_eq!(string(rd(off + 40)), b"TERM=linux");
    assert_eq!(string(rd(off + 48)), b"zz_unknown=value");
    assert_eq!(rd(off + 56), 0);
    assert_eq!(rd(off + 64), AT_PHDR);
}

#[test]
fn initial_stack_has_no_eight_argument_bound() {
    let b = make_elf(0x2013b0, 0x200000);
    let plan = parse_elf(&b).unwrap();
    let top: u64 = 0x10000000;
    let mut stack = vec![0u8; 4096];
    let argv = whole(&[
        b"a0", b"a1", b"a2", b"a3", b"a4", b"a5", b"a6", b"a7", b"a8",
    ]);
    let rsp = build_initial_stack(&mut stack, top, &plan, &argv, &[]).unwrap();
    assert_eq!(rsp & 0xf, 0);
    let off = (rsp - (top - 4096)) as usize;
    let rd = |o: usize| u64::from_le_bytes(stack[o..o + 8].try_into().unwrap());
    assert_eq!(rd(off), 9);
    for i in 0..9 {
        let ptr = rd(off + 8 + i * 8);
        let start = (ptr - (top - 4096)) as usize;
        assert_eq!(&stack[start..start + 3], [b'a', b'0' + i as u8, 0]);
    }
    assert_eq!(rd(off + 8 + 9 * 8), 0);
}

#[test]
fn initial_stack_enforces_the_nul_inclusive_string_limit() {
    let b = make_elf(0x2013b0, 0x200000);
    let plan = parse_elf(&b).unwrap();
    let top: u64 = 0x10000000;
    let max = vec![b'a'; 131071];
    let argv = [StackString::whole(max.as_slice())];
    let mut stack = vec![0u8; 131072 + 1024];
    let rsp = build_initial_stack(&mut stack, top, &plan, &argv, &[]).unwrap();
    assert_eq!(rsp & 0xf, 0);

    let too_long = vec![b'a'; 131072];
    let argv = [StackString::whole(too_long.as_slice())];
    let mut stack = [0xa5u8; 1024];
    assert_eq!(
        build_initial_stack(&mut stack, top, &plan, &argv, &[]),
        Err(E2BIG)
    );
    assert_eq!(stack, [0xa5u8; 1024]);
}

#[test]
fn initial_stack_rejects_embedded_nul_and_overflow() {
    let b = make_elf(0x2013b0, 0x200000);
    let plan = parse_elf(&b).unwrap();
    let top: u64 = 0x10000000;
    let mut stack = vec![0u8; 4096];
    assert_eq!(
        build_initial_stack(&mut stack, top, &plan, &whole(&[b"a\0b"]), &[]),
        Err(EINVAL)
    );
    let mut tiny = [0xa5u8; 8];
    assert_eq!(
        build_initial_stack(&mut tiny, top, &plan, &whole(&[b"/init"]), &[]),
        Err(E2BIG)
    );
    assert_eq!(tiny, [0xa5u8; 8]);
}

fn read_word(stack: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(stack[offset..offset + 8].try_into().unwrap())
}

fn read_auxv(
    stack: &[u8],
    rsp: u64,
    top: u64,
    argv_count: usize,
    envp_count: usize,
) -> Vec<(u64, u64)> {
    let base = top - stack.len() as u64;
    let off = (rsp - base) as usize;
    let aux_off = off + (argv_count + envp_count + 3) * 8;
    let mut pairs = Vec::new();
    for index in 0..32 {
        let key = read_word(stack, aux_off + index * 16);
        if key == AT_NULL {
            return pairs;
        }
        pairs.push((key, read_word(stack, aux_off + index * 16 + 8)));
    }
    panic!("missing AT_NULL");
}

fn c_string(stack: &[u8], top: u64, pointer: u64) -> &[u8] {
    let start = (pointer - (top - stack.len() as u64)) as usize;
    let len = stack[start..].iter().position(|byte| *byte == 0).unwrap();
    &stack[start..start + len]
}

#[test]
fn initial_stack_full_auxv_metadata_and_string_order() {
    let b = make_elf(0x2013b0, 0x200000);
    let plan = parse_elf(&b).unwrap();
    let top = 0x10000000u64;
    let mut stack = vec![0u8; 8192];
    let argv = whole(&[b"/init", b"after=value"]);
    let envp = whole(&[b"HOME=/", b"TERM=linux"]);
    let random = [0x11u8; 16];
    let aux = StackAux {
        exec_fn: Some(StackString::whole(b"/custom")),
        base_platform: Some(StackString::whole(b"base")),
        platform: Some(StackString::whole(b"x86_64")),
        random: Some(random),
        sysinfo_ehdr: Some(0x5000),
        min_sigstksz: Some(1440),
        hwcap: Some(0x1234),
        hwcap2: Some(2),
        clk_tck: Some(CLOCKS_PER_SEC),
        base: Some(0),
        flags: Some(0),
        uid: Some(1),
        euid: Some(2),
        gid: Some(3),
        egid: Some(4),
        secure: Some(1),
        rseq: Some(rseq_aux()),
        execfd: Some(7),
        stack_random_offset: 0,
    };
    let rsp = build_initial_stack_with_aux(&mut stack, top, &plan, &argv, &envp, &aux).unwrap();
    assert_eq!(rsp & 0xf, 0);
    let pairs = read_auxv(&stack, rsp, top, argv.len(), envp.len());
    let keys: Vec<u64> = pairs.iter().map(|pair| pair.0).collect();
    assert_eq!(
        keys,
        vec![
            AT_SYSINFO_EHDR,
            AT_MINSIGSTKSZ,
            AT_HWCAP,
            AT_PAGESZ,
            AT_CLKTCK,
            AT_PHDR,
            AT_PHENT,
            AT_PHNUM,
            AT_BASE,
            AT_FLAGS,
            AT_ENTRY,
            AT_UID,
            AT_EUID,
            AT_GID,
            AT_EGID,
            AT_SECURE,
            AT_RANDOM,
            AT_HWCAP2,
            AT_EXECFN,
            AT_PLATFORM,
            AT_BASE_PLATFORM,
            AT_EXECFD,
            AT_RSEQ_FEATURE_SIZE,
            AT_RSEQ_ALIGN,
        ]
    );
    let value = |key| pairs.iter().find(|pair| pair.0 == key).unwrap().1;
    assert_eq!(value(AT_SYSINFO_EHDR), 0x5000);
    assert_eq!(value(AT_MINSIGSTKSZ), 1440);
    assert_eq!(value(AT_HWCAP), 0x1234);
    assert_eq!(value(AT_CLKTCK), CLOCKS_PER_SEC);
    assert_eq!(value(AT_UID), 1);
    assert_eq!(value(AT_EUID), 2);
    assert_eq!(value(AT_GID), 3);
    assert_eq!(value(AT_EGID), 4);
    assert_eq!(value(AT_SECURE), 1);
    assert_eq!(value(AT_HWCAP2), 2);
    assert_eq!(value(AT_EXECFD), 7);
    assert_eq!(value(AT_RSEQ_FEATURE_SIZE), 33);
    assert_eq!(value(AT_RSEQ_ALIGN), 64);
    assert_eq!(rseq_aux(), (33, 64));

    let exec_ptr = value(AT_EXECFN);
    let platform_ptr = value(AT_PLATFORM);
    let base_ptr = value(AT_BASE_PLATFORM);
    let random_ptr = value(AT_RANDOM);
    assert_eq!(c_string(&stack, top, exec_ptr), b"/custom");
    assert_eq!(c_string(&stack, top, platform_ptr), b"x86_64");
    assert_eq!(c_string(&stack, top, base_ptr), b"base");
    let random_start = (random_ptr - (top - stack.len() as u64)) as usize;
    assert_eq!(&stack[random_start..random_start + 16], &random);

    let base = top - stack.len() as u64;
    let off = (rsp - base) as usize;
    let argv_ptr = read_word(&stack, off + 8);
    let envp_ptr = read_word(&stack, off + 8 * (argv.len() + 2));
    assert!(random_ptr < base_ptr);
    assert!(base_ptr < platform_ptr);
    assert!(platform_ptr < argv_ptr);
    assert!(argv_ptr < envp_ptr);
    assert!(envp_ptr < exec_ptr);
}

#[test]
fn initial_stack_applies_arch_alignment_before_aux_strings() {
    let b = make_elf(0x2013b0, 0x200000);
    let plan = parse_elf(&b).unwrap();
    let top = 0x10000000u64;
    let mut stack = vec![0u8; 4096];
    let argv = whole(&[b"/init"]);
    let aux = StackAux {
        exec_fn: Some(StackString::whole(b"/custom")),
        platform: Some(StackString::whole(b"x86_64")),
        random: Some([0x22; 16]),
        stack_random_offset: 5,
        ..StackAux::legacy()
    };
    let rsp = build_initial_stack_with_aux(&mut stack, top, &plan, &argv, &[], &aux).unwrap();
    let pairs = read_auxv(&stack, rsp, top, argv.len(), 0);
    let value = |key| pairs.iter().find(|pair| pair.0 == key).unwrap().1;
    let exec_ptr = value(AT_EXECFN);
    let platform_ptr = value(AT_PLATFORM);
    let random_ptr = value(AT_RANDOM);
    let post_argv_top = top - (8 + 6);
    let aligned = (post_argv_top - 5) & !0xf;
    assert_eq!(exec_ptr, top - 8);
    assert_eq!(platform_ptr + 7, aligned);
    assert_eq!(random_ptr + 16, platform_ptr);
    let base = top - stack.len() as u64;
    let off = (rsp - base) as usize;
    assert_eq!(read_word(&stack, off + 8), post_argv_top);
    assert_eq!(rsp & 0xf, 0);
}

#[test]
fn initial_stack_full_aux_preflight_is_atomic() {
    let b = make_elf(0x2013b0, 0x200000);
    let plan = parse_elf(&b).unwrap();
    let top = 0x10000000u64;
    let argv = whole(&[b"/init"]);
    let bad = StackAux {
        exec_fn: Some(StackString::whole(b"bad\0name")),
        ..StackAux::legacy()
    };
    let mut stack = [0xa5u8; 256];
    assert_eq!(
        build_initial_stack_with_aux(&mut stack, top, &plan, &argv, &[], &bad),
        Err(EINVAL)
    );
    assert_eq!(stack, [0xa5u8; 256]);

    let bad_offset = StackAux {
        stack_random_offset: 8192,
        ..StackAux::legacy()
    };
    assert_eq!(
        build_initial_stack_with_aux(&mut stack, top, &plan, &argv, &[], &bad_offset),
        Err(EINVAL)
    );
    assert_eq!(stack, [0xa5u8; 256]);

    let full = StackAux {
        exec_fn: Some(StackString::whole(b"/custom")),
        platform: Some(StackString::whole(b"x86_64")),
        random: Some([0x33; 16]),
        ..StackAux::legacy()
    };
    let mut tiny = [0xa5u8; 8];
    assert_eq!(
        build_initial_stack_with_aux(&mut tiny, top, &plan, &argv, &[], &full),
        Err(E2BIG)
    );
    assert_eq!(tiny, [0xa5u8; 8]);
}

#[test]
fn legacy_stack_wrapper_preserves_the_original_subset() {
    let b = make_elf(0x2013b0, 0x200000);
    let plan = parse_elf(&b).unwrap();
    let top = 0x10000000u64;
    let argv = whole(&[b"/init", b"after=value"]);
    let envp = whole(&[b"HOME=/"]);
    let mut legacy = vec![0u8; 4096];
    let mut metadata = vec![0u8; 4096];
    let legacy_rsp = build_initial_stack(&mut legacy, top, &plan, &argv, &envp).unwrap();
    let metadata_rsp =
        build_initial_stack_with_aux(&mut metadata, top, &plan, &argv, &envp, &StackAux::legacy())
            .unwrap();
    assert_eq!(legacy_rsp, metadata_rsp);
    let legacy_keys: Vec<u64> = read_auxv(&legacy, legacy_rsp, top, argv.len(), envp.len())
        .into_iter()
        .map(|pair| pair.0)
        .collect();
    let metadata_keys: Vec<u64> = read_auxv(&metadata, metadata_rsp, top, argv.len(), envp.len())
        .into_iter()
        .map(|pair| pair.0)
        .collect();
    assert_eq!(
        legacy_keys,
        vec![AT_PHDR, AT_PHENT, AT_PHNUM, AT_PAGESZ, AT_ENTRY, AT_UID, AT_EUID, AT_GID, AT_EGID,]
    );
    assert_eq!(
        metadata_keys,
        vec![AT_PAGESZ, AT_PHDR, AT_PHENT, AT_PHNUM, AT_ENTRY, AT_UID, AT_EUID, AT_GID, AT_EGID,]
    );
}

#[test]
fn linux_requires_the_whole_native_program_header_table() {
    let mut b = make_elf(0x200000, 0x200000);
    b[96..104].copy_from_slice(&100u64.to_le_bytes());
    assert_eq!(parse_elf(&b[..64 + 56 + 4]), Err(ENOEXEC));
    b[54..56].copy_from_slice(&57u16.to_le_bytes());
    assert_eq!(parse_elf(&b), Err(ENOEXEC));
    b[54..56].copy_from_slice(&56u16.to_le_bytes());
    b[32..40].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(parse_elf(&b), Err(ENOEXEC));
}

#[test]
fn phdr_address_tracks_last_covering_load_or_zero() {
    let mut b = make_elf(0x200000, 0x200000);
    b.copy_within(64..120, 120);
    b[136..144].copy_from_slice(&0x400000u64.to_le_bytes());
    assert_eq!(parse_elf(&b).unwrap().phdr_addr, 0x400040);
    for offset in [64, 120] {
        b[offset + 32..offset + 40].copy_from_slice(&64u64.to_le_bytes());
    }
    assert_eq!(parse_elf(&b).unwrap().phdr_addr, 0);
}

#[test]
fn program_header_limit_is_in_bytes_including_nonloads() {
    let mut b = make_elf(0x200000, 0x200000);
    b.resize(64 + 1171 * 56, 0);
    for i in 1..9 {
        b.copy_within(64..120, 64 + i * 56);
    }
    for count in [9u16, 65, 1170] {
        b[56..58].copy_from_slice(&count.to_le_bytes());
        assert_eq!(parse_elf(&b).unwrap().n_segments, 9);
    }
    b[56..58].copy_from_slice(&1171u16.to_le_bytes());
    assert_eq!(parse_elf(&b), Err(ENOEXEC));
}

#[test]
fn elf_map_includes_prefix_file_tail_and_writable_padzero() {
    let mut b = make_elf(0x401000, 0x200000);
    b.resize(8192, 0xbd);
    b[120..124].copy_from_slice(&PT_LOAD.to_le_bytes());
    b[128..136].copy_from_slice(&0x10d8u64.to_le_bytes());
    b[136..144].copy_from_slice(&0x4020d8u64.to_le_bytes());
    b[152..160].copy_from_slice(&44u64.to_le_bytes());
    for (flags, size, len) in [
        (PF_R, 44, 4096),
        (PF_W, 44, 4096),
        (PF_W, 5000, 260),
        (PF_R, 5000, 4096),
    ] {
        b[124..128].copy_from_slice(&flags.to_le_bytes());
        b[160..168].copy_from_slice(&(size as u64).to_le_bytes());
        let plan = parse_elf(&b).unwrap();
        let mut pages = plan.load_pages().skip(1);
        let page = pages.next().unwrap();
        assert_eq!(page.address, 0x402000);
        assert_eq!(page.bytes, &b[4096..4096 + len]);
        if size > 44 {
            let anon = pages.next().unwrap();
            assert_eq!(anon.address, 0x403000);
            assert!(anon.bytes.is_empty());
            assert_eq!(anon.flags, PF_R | PF_W);
        }
        assert!(pages.next().is_none());
    }
    b[128..136].copy_from_slice(&0x10d9u64.to_le_bytes());
    assert_eq!(parse_elf(&b), Err(EINVAL));
    b[152..160].fill(0);
    assert!(parse_elf(&b)
        .unwrap()
        .load_pages()
        .skip(1)
        .all(|p| p.bytes.is_empty()));
    b[136..144].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(parse_elf(&b), Err(EINVAL));
}
