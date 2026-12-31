//! `fs/binfmt_elf.c` `load_elf_binary` subset (pinned
//! v7.3.9), ELF64 only: header validation, program-header
//! walk, `PT_LOAD` segment collection, and the initial
//! user-stack layout (`create_elf_tables` shape: argv,
//! envp, auxv with AT_PHDR/AT_PHENT/AT_PHNUM/AT_ENTRY).
//!
//! `ET_DYN` (PIE) relocation is not modeled — the fixture
//! `/init` is `ET_EXEC`. `PT_INTERP` is rejected (no
//! dynamic loader yet). Segment copying is left to the
//! caller (the payload copies into the identity-mapped
//! user address space); this crate produces the plan.

#![no_std]

pub const EINVAL: i32 = 22;
pub const ENOEXEC: i32 = 8;
pub const E2BIG: i32 = 7;
pub const ENOMEM: i32 = 12;

pub const ELFCLASS64: u8 = 2;
pub const ELFDATA2LSB: u8 = 1;
pub const ET_EXEC: u16 = 2;
pub const EM_X86_64: u16 = 62;
pub const PT_LOAD: u32 = 1;
pub const PT_INTERP: u32 = 3;
pub const PT_PHDR: u32 = 6;

pub const PF_X: u32 = 1;
pub const PF_W: u32 = 2;
pub const PF_R: u32 = 4;

pub const AT_NULL: u64 = 0;
pub const AT_EXECFD: u64 = 2;
pub const AT_PHDR: u64 = 3;
pub const AT_PHENT: u64 = 4;
pub const AT_PHNUM: u64 = 5;
pub const AT_PAGESZ: u64 = 6;
pub const AT_BASE: u64 = 7;
pub const AT_FLAGS: u64 = 8;
pub const AT_ENTRY: u64 = 9;
pub const AT_UID: u64 = 11;
pub const AT_EUID: u64 = 12;
pub const AT_GID: u64 = 13;
pub const AT_EGID: u64 = 14;
pub const AT_PLATFORM: u64 = 15;
pub const AT_HWCAP: u64 = 16;
pub const AT_CLKTCK: u64 = 17;
pub const AT_SECURE: u64 = 23;
pub const AT_BASE_PLATFORM: u64 = 24;
pub const AT_RANDOM: u64 = 25;
pub const AT_HWCAP2: u64 = 26;
pub const AT_RSEQ_FEATURE_SIZE: u64 = 27;
pub const AT_RSEQ_ALIGN: u64 = 28;
pub const AT_EXECFN: u64 = 31;
pub const AT_SYSINFO_EHDR: u64 = 33;
pub const AT_MINSIGSTKSZ: u64 = 51;

/// `CLOCKS_PER_SEC` from `include/asm-generic/param.h` (USER_HZ), not the
/// kernel's internal CONFIG_HZ timer frequency.
pub const CLOCKS_PER_SEC: u64 = 100;

/// One initial-stack C string.  `param` and the optional `value` are the
/// two non-contiguous pieces produced by the boot-command-line tokenizer;
/// a valued option is rendered as `param=value`.  Keeping the pieces separate
/// lets the stack builder copy them directly without a temporary allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackString<'a> {
    param: &'a [u8],
    value: Option<&'a [u8]>,
}

impl<'a> StackString<'a> {
    /// A complete C string, including any bytes which happen to be `=`.
    pub const fn whole(bytes: &'a [u8]) -> Self {
        Self {
            param: bytes,
            value: None,
        }
    }

    /// A boot option whose logical representation is `param=value` when
    /// `value` is present, and `param` otherwise.
    pub const fn new(param: &'a [u8], value: Option<&'a [u8]>) -> Self {
        Self { param, value }
    }

    /// Length excluding the terminating NUL.
    fn len(&self) -> Result<usize, i32> {
        let value_len = match self.value {
            Some(value) => value.len().checked_add(1).ok_or(E2BIG)?,
            None => 0,
        };
        self.param.len().checked_add(value_len).ok_or(E2BIG)
    }

    fn contains_nul(&self) -> bool {
        self.param.contains(&0) || self.value.is_some_and(|value| value.contains(&0))
    }
}

/// Producers for the optional initial-auxv entries and their stack strings.
/// `None` means that the corresponding producer is not connected; it is not
/// permission to invent a value. The legacy constructor preserves the original
/// bounded subset for existing callers and tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackAux<'a> {
    pub exec_fn: Option<StackString<'a>>,
    pub base_platform: Option<StackString<'a>>,
    pub platform: Option<StackString<'a>>,
    pub random: Option<[u8; 16]>,
    pub sysinfo_ehdr: Option<u64>,
    pub min_sigstksz: Option<u64>,
    pub hwcap: Option<u64>,
    pub hwcap2: Option<u64>,
    pub clk_tck: Option<u64>,
    pub base: Option<u64>,
    pub flags: Option<u64>,
    pub uid: Option<u64>,
    pub euid: Option<u64>,
    pub gid: Option<u64>,
    pub egid: Option<u64>,
    pub secure: Option<u64>,
    pub rseq: Option<(u64, u64)>,
    pub execfd: Option<u64>,
    /// `arch_align_stack`'s random offset, in bytes, before 16-byte alignment.
    /// The production value remains zero until a real randomization producer
    /// exists; tests can exercise the layout rule with explicit offsets.
    pub stack_random_offset: u64,
}

impl<'a> StackAux<'a> {
    pub const fn legacy() -> Self {
        Self {
            exec_fn: None,
            base_platform: None,
            platform: None,
            random: None,
            sysinfo_ehdr: None,
            min_sigstksz: None,
            hwcap: None,
            hwcap2: None,
            clk_tck: None,
            base: None,
            flags: None,
            uid: Some(0),
            euid: Some(0),
            gid: Some(0),
            egid: Some(0),
            secure: None,
            rseq: None,
            execfd: None,
            stack_random_offset: 0,
        }
    }
}

/// The UAPI `struct rseq` prefix through its flexible `end` member. Keeping
/// the layout here makes the feature-size and allocation-alignment values
/// derived from the ABI instead of copied from a boot log.
#[repr(C, align(32))]
struct RseqLayout {
    cpu_id_start: u32,
    cpu_id: u32,
    rseq_cs: u64,
    flags: u32,
    node_id: u32,
    mm_cid: u32,
    slice_ctrl: u32,
    __reserved: u8,
    end: [u8; 0],
}

/// `AT_RSEQ_FEATURE_SIZE` and `AT_RSEQ_ALIGN` for the pinned UAPI layout.
/// `rseq_alloc_align` is `1U << get_count_order(offsetof(struct rseq, end))`.
pub fn rseq_aux() -> (u64, u64) {
    let feature_size = core::mem::offset_of!(RseqLayout, end) as u64;
    let order = 64 - (feature_size - 1).leading_zeros();
    (feature_size, 1u64 << order)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadSegment {
    pub vaddr: u64,
    pub file_offset: u64,
    pub file_size: u64,
    pub mem_size: u64,
    pub flags: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElfPlan {
    pub entry: u64,
    pub phdr_addr: u64,
    pub phentsize: u64,
    pub phnum: u64,
    pub segments: [Option<LoadSegment>; 8],
    pub n_segments: usize,
}

fn rd16(b: &[u8], off: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(off..off + 2)?.try_into().ok()?))
}
fn rd32(b: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(off..off + 4)?.try_into().ok()?))
}
fn rd64(b: &[u8], off: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(off..off + 8)?.try_into().ok()?))
}

/// `load_elf_binary` header + program-header walk.
pub fn parse_elf(bytes: &[u8]) -> Result<ElfPlan, i32> {
    if bytes.len() < 64 || &bytes[0..4] != b"\x7fELF" {
        return Err(ENOEXEC);
    }
    if bytes[4] != ELFCLASS64 || bytes[5] != ELFDATA2LSB {
        return Err(ENOEXEC);
    }
    let etype = rd16(bytes, 16).ok_or(ENOEXEC)?;
    let machine = rd16(bytes, 18).ok_or(ENOEXEC)?;
    if etype != ET_EXEC || machine != EM_X86_64 {
        return Err(ENOEXEC);
    }
    let entry = rd64(bytes, 24).ok_or(ENOEXEC)?;
    let phoff = rd64(bytes, 32).ok_or(ENOEXEC)?;
    let phentsize = rd16(bytes, 54).ok_or(ENOEXEC)? as u64;
    let phnum = rd16(bytes, 56).ok_or(ENOEXEC)? as u64;
    if phentsize < 56 || phnum == 0 || phnum > 64 {
        return Err(ENOEXEC);
    }
    let mut plan = ElfPlan {
        entry,
        phdr_addr: 0,
        phentsize,
        phnum,
        segments: [const { None }; 8],
        n_segments: 0,
    };
    // AT_PHDR: the phdr table's runtime address — the
    // vaddr of the PT_LOAD containing e_phoff, plus the
    // offset within that segment.
    let mut load_base: Option<(u64, u64)> = None; // (vaddr, file_offset)
    for i in 0..phnum as usize {
        let off = (phoff as usize)
            .checked_add(i * phentsize as usize)
            .ok_or(ENOEXEC)?;
        let p_type = rd32(bytes, off).ok_or(ENOEXEC)?;
        if p_type == PT_INTERP {
            return Err(ENOEXEC); // no dynamic loader yet
        }
        if p_type != PT_LOAD {
            continue;
        }
        let p_offset = rd64(bytes, off + 8).ok_or(ENOEXEC)?;
        let p_vaddr = rd64(bytes, off + 16).ok_or(ENOEXEC)?;
        let p_filesz = rd64(bytes, off + 32).ok_or(ENOEXEC)?;
        let p_memsz = rd64(bytes, off + 40).ok_or(ENOEXEC)?;
        let p_flags = rd32(bytes, off + 4).ok_or(ENOEXEC)?;
        if p_memsz < p_filesz
            || p_offset
                .checked_add(p_filesz)
                .is_none_or(|e| e > bytes.len() as u64)
        {
            return Err(ENOEXEC);
        }
        if load_base.is_none() && p_offset <= phoff && phoff < p_offset + p_filesz {
            load_base = Some((p_vaddr, p_offset));
        }
        if plan.n_segments >= plan.segments.len() {
            return Err(ENOEXEC);
        }
        plan.segments[plan.n_segments] = Some(LoadSegment {
            vaddr: p_vaddr,
            file_offset: p_offset,
            file_size: p_filesz,
            mem_size: p_memsz,
            flags: p_flags,
        });
        plan.n_segments += 1;
    }
    if plan.n_segments == 0 {
        return Err(ENOEXEC);
    }
    let (base_vaddr, base_off) = load_base.ok_or(ENOEXEC)?;
    plan.phdr_addr = base_vaddr + (phoff - base_off);
    Ok(plan)
}

/// Build the original bounded initial user stack. This compatibility entry
/// point retains the old auxv subset; new producers use
/// [`build_initial_stack_with_aux`].
pub fn build_initial_stack(
    stack: &mut [u8],
    stack_top: u64,
    plan: &ElfPlan,
    argv: &[StackString<'_>],
    envp: &[StackString<'_>],
) -> Result<u64, i32> {
    build_initial_stack_impl(
        stack,
        stack_top,
        plan,
        argv,
        envp,
        &StackAux::legacy(),
        true,
    )
}

/// Build the initial user stack in `stack` (the region
/// `[stack_base, stack_top)`), growing downward from `stack_top`.
///
/// The copy order is filename, envp, argv, `arch_align_stack`, platform,
/// base-platform, and random bytes. The pointer table contains argc, argv and
/// envp pointers/NULLs, then the selected auxv pairs and AT_NULL. All input,
/// offset, auxv-capacity, and stack-capacity checks happen before the first
/// write. `stack_random_offset` is the byte offset used by
/// `arch_align_stack`; it is zero until a real randomization producer exists.
pub fn build_initial_stack_with_aux(
    stack: &mut [u8],
    stack_top: u64,
    plan: &ElfPlan,
    argv: &[StackString<'_>],
    envp: &[StackString<'_>],
    aux: &StackAux<'_>,
) -> Result<u64, i32> {
    build_initial_stack_impl(stack, stack_top, plan, argv, envp, aux, false)
}

fn build_initial_stack_impl(
    stack: &mut [u8],
    stack_top: u64,
    plan: &ElfPlan,
    argv: &[StackString<'_>],
    envp: &[StackString<'_>],
    aux: &StackAux<'_>,
    legacy_order: bool,
) -> Result<u64, i32> {
    const MAX_ARG_STRLEN: usize = 131072;
    const MAX_AUXV_PAIRS: usize = 32;

    fn validate_one(item: &StackString<'_>, limited: bool) -> Result<(), i32> {
        let len = item.len()?;
        if item.contains_nul() {
            return Err(EINVAL);
        }
        // copy_string_kernel() includes the NUL in MAX_ARG_STRLEN. Platform
        // strings use strlen and are instead bounded by stack capacity.
        if limited && len >= MAX_ARG_STRLEN {
            return Err(E2BIG);
        }
        Ok(())
    }
    fn validate(items: &[StackString<'_>]) -> Result<(), i32> {
        for item in items {
            validate_one(item, true)?;
        }
        Ok(())
    }
    fn validate_optional(item: Option<StackString<'_>>, limited: bool) -> Result<(), i32> {
        if let Some(item) = item {
            validate_one(&item, limited)?;
        }
        Ok(())
    }
    fn string_len(item: &StackString<'_>) -> Result<u64, i32> {
        u64::try_from(item.len()?).map_err(|_| E2BIG)
    }
    fn optional_len(item: Option<StackString<'_>>) -> Result<u64, i32> {
        match item {
            Some(item) => string_len(&item)?.checked_add(1).ok_or(E2BIG),
            None => Ok(0),
        }
    }
    fn vector_len(items: &[StackString<'_>]) -> Result<u64, i32> {
        let mut total = 0u64;
        for item in items {
            let len = string_len(item)?;
            total = total
                .checked_add(len.checked_add(1).ok_or(E2BIG)?)
                .ok_or(E2BIG)?;
        }
        Ok(total)
    }
    fn push_bytes(stack: &mut [u8], sp: &mut usize, data: &[u8]) -> Result<(), i32> {
        if data.len() > *sp {
            return Err(E2BIG);
        }
        *sp -= data.len();
        stack[*sp..*sp + data.len()].copy_from_slice(data);
        Ok(())
    }
    fn push_zeroes(stack: &mut [u8], sp: &mut usize, count: usize) -> Result<(), i32> {
        if count > *sp {
            return Err(E2BIG);
        }
        *sp -= count;
        stack[*sp..*sp + count].fill(0);
        Ok(())
    }
    fn push_u64(stack: &mut [u8], sp: &mut usize, v: u64) -> Result<(), i32> {
        if 8 > *sp {
            return Err(E2BIG);
        }
        *sp -= 8;
        stack[*sp..*sp + 8].copy_from_slice(&v.to_le_bytes());
        Ok(())
    }
    fn push_c_string(stack: &mut [u8], sp: &mut usize, item: &StackString<'_>) -> Result<(), i32> {
        // Push backwards so the final bytes are param, '=', value, NUL.
        push_bytes(stack, sp, &[0])?;
        if let Some(value) = item.value {
            push_bytes(stack, sp, value)?;
            push_bytes(stack, sp, b"=")?;
        }
        push_bytes(stack, sp, item.param)
    }
    fn copy_vector(stack: &mut [u8], sp: &mut usize, items: &[StackString<'_>]) -> Result<(), i32> {
        for item in items.iter().rev() {
            push_c_string(stack, sp, item)?;
        }
        Ok(())
    }
    fn push_vector(
        stack: &mut [u8],
        sp: &mut usize,
        items: &[StackString<'_>],
        string_top: u64,
    ) -> Result<(), i32> {
        push_u64(stack, sp, 0)?;
        let mut suffix = 0u64;
        for item in items.iter().rev() {
            let len = string_len(item)?;
            suffix = suffix
                .checked_add(len.checked_add(1).ok_or(E2BIG)?)
                .ok_or(E2BIG)?;
            let ptr = string_top.checked_sub(suffix).ok_or(E2BIG)?;
            push_u64(stack, sp, ptr)?;
        }
        Ok(())
    }
    fn push_aux(
        pairs: &mut [(u64, u64); MAX_AUXV_PAIRS],
        count: &mut usize,
        key: u64,
        value: u64,
    ) -> Result<(), i32> {
        let slot = pairs.get_mut(*count).ok_or(ENOMEM)?;
        *slot = (key, value);
        *count += 1;
        Ok(())
    }

    let stack_base = stack_top.checked_sub(stack.len() as u64).ok_or(E2BIG)?;
    if aux.stack_random_offset >= 8192 {
        return Err(EINVAL);
    }
    validate(argv)?;
    validate(envp)?;
    validate_optional(aux.exec_fn, true)?;
    validate_optional(aux.platform, false)?;
    validate_optional(aux.base_platform, false)?;

    let exec_fn_bytes = optional_len(aux.exec_fn)?;
    let platform_bytes = optional_len(aux.platform)?;
    let base_platform_bytes = optional_len(aux.base_platform)?;
    let random_bytes = if aux.random.is_some() { 16 } else { 0 };
    let envp_bytes = vector_len(envp)?;
    let argv_bytes = vector_len(argv)?;
    let kernel_string_bytes = exec_fn_bytes
        .checked_add(envp_bytes)
        .and_then(|value| value.checked_add(argv_bytes))
        .ok_or(E2BIG)?;
    let post_argv_top = stack_top.checked_sub(kernel_string_bytes).ok_or(E2BIG)?;
    let aligned_post_argv = post_argv_top
        .checked_sub(aux.stack_random_offset)
        .ok_or(E2BIG)?
        & !0xf;
    let arch_padding = post_argv_top - aligned_post_argv;
    let extra_string_bytes = platform_bytes
        .checked_add(base_platform_bytes)
        .and_then(|value| value.checked_add(random_bytes))
        .ok_or(E2BIG)?;
    let strings_bottom = aligned_post_argv
        .checked_sub(extra_string_bytes)
        .ok_or(E2BIG)?;

    let exec_fn_ptr = if aux.exec_fn.is_some() {
        Some(stack_top.checked_sub(exec_fn_bytes).ok_or(E2BIG)?)
    } else {
        None
    };
    let platform_start = aligned_post_argv.checked_sub(platform_bytes).ok_or(E2BIG)?;
    let platform_ptr = if aux.platform.is_some() {
        Some(platform_start)
    } else {
        None
    };
    let base_platform_start = platform_start
        .checked_sub(base_platform_bytes)
        .ok_or(E2BIG)?;
    let base_platform_ptr = if aux.base_platform.is_some() {
        Some(base_platform_start)
    } else {
        None
    };
    let random_start = base_platform_start.checked_sub(random_bytes).ok_or(E2BIG)?;
    let random_ptr = if aux.random.is_some() {
        Some(random_start)
    } else {
        None
    };
    let envp_string_top = stack_top.checked_sub(exec_fn_bytes).ok_or(E2BIG)?;
    let argv_string_top = envp_string_top.checked_sub(envp_bytes).ok_or(E2BIG)?;

    let reserve_count = argv
        .len()
        .checked_add(envp.len())
        .and_then(|count| count.checked_add(3))
        .ok_or(E2BIG)?;
    let reserve_bytes = u64::try_from(reserve_count)
        .map_err(|_| E2BIG)?
        .checked_mul(8)
        .ok_or(E2BIG)?;

    // Build the vector before touching the stack. Pointer values for strings
    // are computed from the same preflight geometry. The compatibility wrapper
    // retains its historical order; the metadata path follows the pin.
    let mut pairs = [(0u64, 0u64); MAX_AUXV_PAIRS];
    let mut pair_count = 0usize;
    if legacy_order {
        push_aux(&mut pairs, &mut pair_count, AT_PHDR, plan.phdr_addr)?;
        push_aux(&mut pairs, &mut pair_count, AT_PHENT, plan.phentsize)?;
        push_aux(&mut pairs, &mut pair_count, AT_PHNUM, plan.phnum)?;
        push_aux(&mut pairs, &mut pair_count, AT_PAGESZ, 4096)?;
        push_aux(&mut pairs, &mut pair_count, AT_ENTRY, plan.entry)?;
        if let Some(value) = aux.uid {
            push_aux(&mut pairs, &mut pair_count, AT_UID, value)?;
        }
        if let Some(value) = aux.euid {
            push_aux(&mut pairs, &mut pair_count, AT_EUID, value)?;
        }
        if let Some(value) = aux.gid {
            push_aux(&mut pairs, &mut pair_count, AT_GID, value)?;
        }
        if let Some(value) = aux.egid {
            push_aux(&mut pairs, &mut pair_count, AT_EGID, value)?;
        }
    } else {
        if let Some(value) = aux.sysinfo_ehdr {
            push_aux(&mut pairs, &mut pair_count, AT_SYSINFO_EHDR, value)?;
        }
        if let Some(value) = aux.min_sigstksz {
            push_aux(&mut pairs, &mut pair_count, AT_MINSIGSTKSZ, value)?;
        }
        if let Some(value) = aux.hwcap {
            push_aux(&mut pairs, &mut pair_count, AT_HWCAP, value)?;
        }
        push_aux(&mut pairs, &mut pair_count, AT_PAGESZ, 4096)?;
        if let Some(value) = aux.clk_tck {
            push_aux(&mut pairs, &mut pair_count, AT_CLKTCK, value)?;
        }
        push_aux(&mut pairs, &mut pair_count, AT_PHDR, plan.phdr_addr)?;
        push_aux(&mut pairs, &mut pair_count, AT_PHENT, plan.phentsize)?;
        push_aux(&mut pairs, &mut pair_count, AT_PHNUM, plan.phnum)?;
        if let Some(value) = aux.base {
            push_aux(&mut pairs, &mut pair_count, AT_BASE, value)?;
        }
        if let Some(value) = aux.flags {
            push_aux(&mut pairs, &mut pair_count, AT_FLAGS, value)?;
        }
        push_aux(&mut pairs, &mut pair_count, AT_ENTRY, plan.entry)?;
        if let Some(value) = aux.uid {
            push_aux(&mut pairs, &mut pair_count, AT_UID, value)?;
        }
        if let Some(value) = aux.euid {
            push_aux(&mut pairs, &mut pair_count, AT_EUID, value)?;
        }
        if let Some(value) = aux.gid {
            push_aux(&mut pairs, &mut pair_count, AT_GID, value)?;
        }
        if let Some(value) = aux.egid {
            push_aux(&mut pairs, &mut pair_count, AT_EGID, value)?;
        }
        if let Some(value) = aux.secure {
            push_aux(&mut pairs, &mut pair_count, AT_SECURE, value)?;
        }
        if let Some(pointer) = random_ptr {
            push_aux(&mut pairs, &mut pair_count, AT_RANDOM, pointer)?;
        }
        if let Some(value) = aux.hwcap2 {
            push_aux(&mut pairs, &mut pair_count, AT_HWCAP2, value)?;
        }
        if let Some(pointer) = exec_fn_ptr {
            push_aux(&mut pairs, &mut pair_count, AT_EXECFN, pointer)?;
        }
        if let Some(pointer) = platform_ptr {
            push_aux(&mut pairs, &mut pair_count, AT_PLATFORM, pointer)?;
        }
        if let Some(pointer) = base_platform_ptr {
            push_aux(&mut pairs, &mut pair_count, AT_BASE_PLATFORM, pointer)?;
        }
        if let Some(value) = aux.execfd {
            push_aux(&mut pairs, &mut pair_count, AT_EXECFD, value)?;
        }
        if let Some((feature_size, alignment)) = aux.rseq {
            push_aux(
                &mut pairs,
                &mut pair_count,
                AT_RSEQ_FEATURE_SIZE,
                feature_size,
            )?;
            push_aux(&mut pairs, &mut pair_count, AT_RSEQ_ALIGN, alignment)?;
        }
    }
    let auxv_bytes = u64::try_from(pair_count + 1)
        .map_err(|_| E2BIG)?
        .checked_mul(16)
        .ok_or(E2BIG)?;
    let unaligned_rsp = strings_bottom
        .checked_sub(auxv_bytes)
        .and_then(|value| value.checked_sub(reserve_bytes))
        .ok_or(E2BIG)?;
    let padding = (unaligned_rsp & 0xf) as usize;
    let string_area_bytes = stack_top.checked_sub(strings_bottom).ok_or(E2BIG)?;
    let total_bytes = string_area_bytes
        .checked_add(padding as u64)
        .and_then(|value| value.checked_add(auxv_bytes))
        .and_then(|value| value.checked_add(reserve_bytes))
        .ok_or(E2BIG)?;
    if total_bytes > stack.len() as u64 {
        return Err(E2BIG);
    }
    let arch_padding = usize::try_from(arch_padding).map_err(|_| E2BIG)?;

    let mut sp = stack.len();
    if let Some(item) = aux.exec_fn {
        push_c_string(stack, &mut sp, &item)?;
    }
    copy_vector(stack, &mut sp, envp)?;
    copy_vector(stack, &mut sp, argv)?;
    push_zeroes(stack, &mut sp, arch_padding)?;
    if let Some(item) = aux.platform {
        push_c_string(stack, &mut sp, &item)?;
    }
    if let Some(item) = aux.base_platform {
        push_c_string(stack, &mut sp, &item)?;
    }
    if let Some(random) = aux.random {
        push_bytes(stack, &mut sp, &random)?;
    }
    push_zeroes(stack, &mut sp, padding)?;

    push_u64(stack, &mut sp, 0)?;
    push_u64(stack, &mut sp, AT_NULL)?;
    for (key, value) in pairs[..pair_count].iter().rev() {
        push_u64(stack, &mut sp, *value)?;
        push_u64(stack, &mut sp, *key)?;
    }

    push_vector(stack, &mut sp, envp, envp_string_top)?;
    push_vector(stack, &mut sp, argv, argv_string_top)?;
    push_u64(stack, &mut sp, argv.len() as u64)?;
    let rsp = stack_base.checked_add(sp as u64).ok_or(E2BIG)?;
    debug_assert_eq!(rsp & 0xf, 0);
    Ok(rsp)
}
