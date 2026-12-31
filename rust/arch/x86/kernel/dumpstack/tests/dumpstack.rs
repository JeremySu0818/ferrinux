use dumpstack::{
    opcode_prologue, write_opcodes, write_register_line, write_rip, PtRegs, RegisterLine,
    SHORT_REGISTER_LINES,
};

// Keep the fixture independent of the formatter: these are the values and
// bytes observed in the pinned reference set-ID probe.
const REFERENCE_OPCODES: [u8; 64] = [
    0x49, 0x83, 0xc1, 0x08, 0x49, 0x83, 0xfe, 0x3e, 0x49, 0x89, 0xc6, 0x0f, 0x86, 0x37, 0xfc, 0xff,
    0xff, 0xe8, 0x32, 0xf5, 0xff, 0xff, 0xb8, 0xac, 0x00, 0x00, 0x00, 0xbf, 0x03, 0x00, 0x00, 0x00,
    0x0f, 0x05, 0x66, 0xba, 0x01, 0x05, 0x66, 0xb8, 0x31, 0x00, 0xee, 0xfa, 0xf4, 0x0f, 0x0b, 0xbe,
    0x10, 0x00, 0x00, 0x00, 0x48, 0xc7, 0xc2, 0xa0, 0x38, 0x20, 0x00, 0xe8, 0x9c, 0x03, 0x00, 0x00,
];

fn reference_regs() -> PtRegs {
    let mut regs = [0; 21];
    regs[0] = 0x9; // r15
    regs[1] = 0x15; // r14
    regs[2] = 0x1; // r13
    regs[3] = 0x2038db; // r12
    regs[4] = 0x57; // rbp
    regs[5] = 0x7fffffffee40; // rbx
    regs[6] = 0x246; // r11
    regs[7] = 0x0; // r10
    regs[8] = 0x1; // r9
    regs[9] = 0x9; // r8
    regs[10] = 0xffffffffffff0031; // rax
    regs[11] = 0x201efa; // rcx
    regs[12] = 0x501; // rdx
    regs[13] = 0x203904; // rsi
    regs[14] = 0x3; // rdi
    regs[15] = u64::MAX; // exception entry: no syscall to restart
    regs[16] = 0x201f02; // ip
    regs[17] = 0x33; // cs
    regs[18] = 0x10246; // flags
    regs[19] = 0x7fffffffedc0; // sp
    regs[20] = 0x2b; // ss
    regs
}

#[test]
fn pinned_user_frame_has_exact_short_register_records() {
    let regs = reference_regs();
    let mut actual = String::new();
    write_rip(&mut actual, &regs).unwrap();
    actual.push('\n');
    write_opcodes(&mut actual, Ok(REFERENCE_OPCODES)).unwrap();
    for line in SHORT_REGISTER_LINES {
        actual.push('\n');
        write_register_line(&mut actual, &regs, line).unwrap();
    }

    assert_eq!(
        actual,
        concat!(
            "RIP: 0033:0x201f02\n",
            "Code: 49 83 c1 08 49 83 fe 3e 49 89 c6 0f 86 37 fc ff ff e8 32 f5 ff ff b8 ac 00 00 00 bf 03 00 00 00 0f 05 66 ba 01 05 66 b8 31 00 <ee> fa f4 0f 0b be 10 00 00 00 48 c7 c2 a0 38 20 00 e8 9c 03 00 00\n",
            "RSP: 002b:00007fffffffedc0 EFLAGS: 00010246\n",
            "RAX: ffffffffffff0031 RBX: 00007fffffffee40 RCX: 0000000000201efa\n",
            "RDX: 0000000000000501 RSI: 0000000000203904 RDI: 0000000000000003\n",
            "RBP: 0000000000000057 R08: 0000000000000009 R09: 0000000000000001\n",
            "R10: 0000000000000000 R11: 0000000000000246 R12: 00000000002038db\n",
            "R13: 0000000000000001 R14: 0000000000000015 R15: 0000000000000009",
        )
    );
}

#[test]
fn orig_ax_is_printed_only_for_a_real_saved_value() {
    let mut regs = reference_regs();
    regs[15] = 0x1234;
    let mut actual = String::new();
    write_register_line(&mut actual, &regs, RegisterLine::Rsp).unwrap();
    assert_eq!(
        actual,
        "RSP: 002b:00007fffffffedc0 EFLAGS: 00010246 ORIG_RAX: 0000000000001234"
    );

    regs[15] = u64::MAX;
    actual.clear();
    write_register_line(&mut actual, &regs, RegisterLine::Rsp).unwrap();
    assert!(!actual.contains("ORIG_RAX"));
}

#[test]
fn opcode_failure_and_prologue_wrap_use_the_pinned_address() {
    assert_eq!(opcode_prologue(0x201f02), 0x201ed8);
    assert_eq!(opcode_prologue(0), 0xffffffffffffffd6);

    let mut actual = String::new();
    write_opcodes(&mut actual, Err(0x201ed8)).unwrap();
    assert_eq!(actual, "Code: Unable to access opcode bytes at 0x201ed8.");
}
