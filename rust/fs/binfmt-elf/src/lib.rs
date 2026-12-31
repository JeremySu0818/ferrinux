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
pub const AT_PHDR: u64 = 3;
pub const AT_PHENT: u64 = 4;
pub const AT_PHNUM: u64 = 5;
pub const AT_PAGESZ: u64 = 6;
pub const AT_ENTRY: u64 = 9;
pub const AT_UID: u64 = 11;
pub const AT_EUID: u64 = 12;
pub const AT_GID: u64 = 13;
pub const AT_EGID: u64 = 14;
pub const AT_HWCAP: u64 = 16;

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

/// Build the initial user stack in `stack` (the region
/// `[stack_base, stack_top)`), growing downward from
/// `stack_top`. Layout (binfmt_elf create_elf_tables):
/// strings, then (argv, envp, auxv) pointers, argc at the
/// final rsp. Returns the new rsp (absolute address).
/// `stack_top` is the absolute address of `stack`'s end.
///
/// The pointer table is 16-byte aligned as required by
/// `STACK_ROUND`. All input and capacity checks happen before the first
/// write; the caller treats the temporary stack as private until this
/// function returns successfully.
pub fn build_initial_stack(
    stack: &mut [u8],
    stack_top: u64,
    plan: &ElfPlan,
    argv: &[StackString<'_>],
    envp: &[StackString<'_>],
) -> Result<u64, i32> {
    const MAX_ARG_STRLEN: usize = 131072;

    fn validate(items: &[StackString<'_>]) -> Result<(), i32> {
        for item in items {
            let len = item.len()?;
            if item.contains_nul() {
                return Err(EINVAL);
            }
            // copy_string_kernel() includes the NUL in MAX_ARG_STRLEN.
            if len >= MAX_ARG_STRLEN {
                return Err(E2BIG);
            }
        }
        Ok(())
    }
    fn vector_len(items: &[StackString<'_>]) -> Result<u64, i32> {
        let mut total = 0u64;
        for item in items {
            let len = u64::try_from(item.len()?).map_err(|_| E2BIG)?;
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
            let len = u64::try_from(item.len()?).map_err(|_| E2BIG)?;
            suffix = suffix
                .checked_add(len.checked_add(1).ok_or(E2BIG)?)
                .ok_or(E2BIG)?;
            let ptr = string_top.checked_sub(suffix).ok_or(E2BIG)?;
            push_u64(stack, sp, ptr)?;
        }
        Ok(())
    }

    let stack_base = stack_top.checked_sub(stack.len() as u64).ok_or(E2BIG)?;
    validate(argv)?;
    validate(envp)?;
    let envp_bytes = vector_len(envp)?;
    let argv_bytes = vector_len(argv)?;
    let string_bytes = envp_bytes.checked_add(argv_bytes).ok_or(E2BIG)?;
    let reserve_count = argv
        .len()
        .checked_add(envp.len())
        .and_then(|count| count.checked_add(3))
        .ok_or(E2BIG)?;
    let reserve_bytes = u64::try_from(reserve_count)
        .map_err(|_| E2BIG)?
        .checked_mul(8)
        .ok_or(E2BIG)?;

    // auxv pairs, pushed in reverse so AT_NULL is first.
    let auxv: [(u64, u64); 9] = [
        (AT_PHDR, plan.phdr_addr),
        (AT_PHENT, plan.phentsize),
        (AT_PHNUM, plan.phnum),
        (AT_PAGESZ, 4096),
        (AT_ENTRY, plan.entry),
        (AT_UID, 0),
        (AT_EUID, 0),
        (AT_GID, 0),
        (AT_EGID, 0),
    ];
    let auxv_bytes = ((auxv.len() + 1) * 16) as u64;
    let strings_bottom = stack_top.checked_sub(string_bytes).ok_or(E2BIG)?;
    let unaligned_rsp = strings_bottom
        .checked_sub(auxv_bytes)
        .and_then(|value| value.checked_sub(reserve_bytes))
        .ok_or(E2BIG)?;
    // STACK_ROUND aligns the final pointer-table/argc address down to 16.
    // The padding therefore belongs between auxv and the string area.
    let padding = (unaligned_rsp & 0xf) as usize;
    let total_bytes = string_bytes
        .checked_add(padding as u64)
        .and_then(|value| value.checked_add(auxv_bytes))
        .and_then(|value| value.checked_add(reserve_bytes))
        .ok_or(E2BIG)?;
    if total_bytes > stack.len() as u64 {
        return Err(E2BIG);
    }

    let mut sp = stack.len();
    // kernel_execve copies envp strings first, then argv strings, both
    // backwards. The separate filename/platform/random auxv strings remain
    // outside this crate's current subset.
    copy_vector(stack, &mut sp, envp)?;
    copy_vector(stack, &mut sp, argv)?;
    push_bytes(stack, &mut sp, &[0u8; 15][..padding])?;

    push_u64(stack, &mut sp, 0)?;
    push_u64(stack, &mut sp, AT_NULL)?;
    for (k, v) in auxv.iter().rev() {
        push_u64(stack, &mut sp, *v)?;
        push_u64(stack, &mut sp, *k)?;
    }

    // The initial stack is argc, argv pointers/NULL, envp pointers/NULL,
    // auxv, padding, then strings. Push in the reverse order to obtain it.
    push_vector(stack, &mut sp, envp, stack_top)?;
    let argv_string_top = stack_top.checked_sub(envp_bytes).ok_or(E2BIG)?;
    push_vector(stack, &mut sp, argv, argv_string_top)?;
    push_u64(stack, &mut sp, argv.len() as u64)?;
    let rsp = stack_base.checked_add(sp as u64).ok_or(E2BIG)?;
    debug_assert_eq!(rsp & 0xf, 0);
    Ok(rsp)
}
