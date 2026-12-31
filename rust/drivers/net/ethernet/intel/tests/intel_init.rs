use drivers_net_intel::*;

/// A register-file ProbeIo mimicking the QEMU 82575 (00:02.0):
/// PCIe cap at 0x70, Link Status width x1 (2.5GT/s), RAR0 MAC
/// 52:54:00:12:34:56.
struct FakeIo {
    caps: [u8; 256],
    regs: [u32; 8192],
    command: u32,
    port_writes: Vec<(u16, u32)>,
    sleeps: Vec<u32>,
}

impl FakeIo {
    fn e1000e() -> Self {
        let mut caps = [0u8; 256];
        // PCI_STATUS_CAP_LIST (0x0010) at offset 0x06.
        caps[0x06] = PCI_STATUS_CAP_LIST as u8;
        // Capabilities list head at 0x34 -> 0x70 (PCIe cap).
        caps[0x34] = 0x70;
        caps[0x70] = PCI_CAP_ID_EXP; // cap ID
        caps[0x71] = 0x00; // next = none
        caps[0x72] = 0x00; // cap version 1
        caps[0x73] = 0x00; // device/port type endpoint
                           // Link Status (cap + 0x12): CLS=1 (2.5GT/s), NLW=1 (x1) => 0x0011.
        caps[0x70 + 0x12] = 0x11;
        caps[0x70 + 0x13] = 0x00;
        let mut regs = [0u32; 8192];
        regs[E1000_RAL as usize / 4] = 0x12005452;
        regs[E1000_RAH as usize / 4] = 0x00005634;
        FakeIo {
            caps,
            regs,
            command: 0,
            port_writes: Vec::new(),
            sleeps: Vec::new(),
        }
    }
}

impl ProbeIo for FakeIo {
    fn cfg_read(&mut self, reg: u32, len: u8) -> (i32, u32) {
        if reg == PCI_COMMAND && len == 2 {
            return (0, self.command);
        }
        match len {
            1 => (0, self.caps.get(reg as usize).copied().unwrap_or(0) as u32),
            2 => {
                let lo = self.caps.get(reg as usize).copied().unwrap_or(0) as u32;
                let hi = self.caps.get(reg as usize + 1).copied().unwrap_or(0) as u32;
                (0, lo | (hi << 8))
            }
            4 => {
                let mut v = 0u32;
                for i in 0..4 {
                    v |= (self.caps.get(reg as usize + i).copied().unwrap_or(0) as u32) << (i * 8);
                }
                (0, v)
            }
            _ => (0, 0),
        }
    }
    fn cfg_write(&mut self, reg: u32, _len: u8, val: u32) -> i32 {
        if reg == PCI_COMMAND {
            self.command = val;
        }
        0
    }
    fn mmio_read(&self, off: u32) -> u32 {
        self.regs.get((off / 4) as usize).copied().unwrap_or(0)
    }
    fn mmio_write(&mut self, off: u32, val: u32) {
        if off == E1000_CTRL && val & E1000_CTRL_RST != 0 {
            // QEMU self-clears RST on the next read.
            if let Some(slot) = self.regs.get_mut((off / 4) as usize) {
                *slot &= !E1000_CTRL_RST;
            }
        }
    }
}

impl LegacyProbeIo for FakeIo {
    fn port_write(&mut self, port: u16, val: u32) {
        self.port_writes.push((port, val));
    }

    fn sleep_ms(&mut self, ms: u32) {
        self.sleeps.push(ms);
    }
}

#[test]
fn banners_register_all_three() {
    let mut reg = PciDriverRegistry::new();
    let e100 = e100_init_module(&mut reg).unwrap();
    assert_eq!(e100[0].as_slice(), b"e100: Intel(R) PRO/100 Network Driver");
    assert_eq!(
        e100[1].as_slice(),
        b"e100: Copyright(c) 1999-2006 Intel Corporation"
    );
    let e1000 = e1000_init_module(&mut reg).unwrap();
    assert_eq!(
        e1000[0].as_slice(),
        b"e1000: Intel(R) PRO/1000 Network Driver"
    );
    assert_eq!(
        e1000[1].as_slice(),
        b"e1000: Copyright (c) 1999-2006 Intel Corporation."
    );
    let e1000e = e1000e_init_module(&mut reg).unwrap();
    assert_eq!(
        e1000e[0].as_slice(),
        b"e1000e: Intel(R) PRO/1000 Network Driver"
    );
    assert_eq!(
        e1000e[1].as_slice(),
        b"e1000e: Copyright(c) 1999 - 2015 Intel Corporation."
    );
    assert_eq!(reg.count, 3);
    // The PC's 82540EM is an e1000 device; the Q35 82575 is e1000e.
    let d = reg
        .drivers
        .iter()
        .flatten()
        .find(|d| d.name == "e100")
        .unwrap();
    assert!(!PciDriverRegistry::matches(d, PCI_VENDOR_ID_INTEL, 0x10d3));
    let d = reg
        .drivers
        .iter()
        .flatten()
        .find(|d| d.name == "e1000")
        .unwrap();
    assert!(PciDriverRegistry::matches(d, PCI_VENDOR_ID_INTEL, 0x100e));
    assert!(!PciDriverRegistry::matches(d, PCI_VENDOR_ID_INTEL, 0x10d3));
    let d = reg
        .drivers
        .iter()
        .flatten()
        .find(|d| d.name == "e1000e")
        .unwrap();
    assert!(PciDriverRegistry::matches(d, PCI_VENDOR_ID_INTEL, 0x10d3));
    assert!(!PciDriverRegistry::matches(d, PCI_VENDOR_ID_INTEL, 0x2449));
}

#[test]
fn e1000e_probe_golden_cluster() {
    let mut io = FakeIo::e1000e();
    let lines = e1000e_probe_lines(&mut io, PCI_VENDOR_ID_INTEL, 0x10d3, "0000:00:02.0").unwrap();
    assert_eq!(
        lines[0].as_slice(),
        b"e1000e 0000:00:02.0: Interrupt Throttling Rate (ints/sec) set to dynamic conservative mode"
    );
    assert_eq!(
        lines[1].as_slice(),
        b"e1000e 0000:00:02.0 0000:00:02.0 (uninitialized): registered PHC clock"
    );
    assert_eq!(
        lines[2].as_slice(),
        b"e1000e 0000:00:02.0 eth0: (PCI Express:2.5GT/s:Width x1) 52:54:00:12:34:56"
    );
    assert_eq!(
        lines[3].as_slice(),
        b"e1000e 0000:00:02.0 eth0: Intel(R) PRO/1000 Network Connection"
    );
    assert_eq!(
        lines[4].as_slice(),
        b"e1000e 0000:00:02.0 eth0: MAC: 3, PHY: 8, PBA No: 000000-000"
    );
}

#[test]
fn e1000e_probe_rejects_non_hwts() {
    let mut io = FakeIo::e1000e();
    assert_eq!(
        e1000e_probe_lines(&mut io, PCI_VENDOR_ID_INTEL, 0x2449, "0000:00:02.0"),
        Err(ENODEV)
    );
    assert_eq!(
        e1000e_probe_lines(&mut io, 0x1234, 0x10d3, "0000:00:02.0"),
        Err(ENODEV)
    );
}

#[test]
fn e1000_legacy_probe_uses_io_reset_and_rar0() {
    let mut io = FakeIo::e1000e();
    let lines = e1000_probe_lines(
        &mut io,
        PCI_VENDOR_ID_INTEL,
        0x100e,
        "0000:00:03.0",
        Some(0xc000),
        100,
    )
    .unwrap();
    assert_eq!(
        lines[0].as_slice(),
        b"e1000 0000:00:03.0 eth0: (PCI:33MHz:32-bit) 52:54:00:12:34:56"
    );
    assert_eq!(
        lines[1].as_slice(),
        b"e1000 0000:00:03.0 eth0: Intel(R) PRO/1000 Network Connection"
    );
    assert_eq!(
        io.command & (PCI_COMMAND_IO | PCI_COMMAND_MEMORY | PCI_COMMAND_MASTER),
        7
    );
    assert_eq!(io.sleeps, vec![10, 10]);
    assert_eq!(io.port_writes.len(), 4);
    assert_eq!(io.port_writes[0], (0xc000, E1000_CTRL));
    assert_eq!(io.port_writes[1], (0xc004, E1000_CTRL_RST));
    assert_eq!(io.port_writes[2], (0xc000, E1000_CTRL));
    assert_eq!(io.port_writes[3], (0xc004, E1000_CTRL_RST));
}

#[test]
fn e1000_legacy_probe_requires_io_window_before_mutation() {
    let mut io = FakeIo::e1000e();
    assert_eq!(
        e1000_probe_lines(
            &mut io,
            PCI_VENDOR_ID_INTEL,
            0x100e,
            "0000:00:03.0",
            None,
            100,
        )
        .err(),
        Some(EINVAL)
    );
    assert_eq!(io.command, 0);
    assert!(io.port_writes.is_empty());
}

struct GuardedCapIo {
    caps: [u8; 256],
    fail_reg: Option<u32>,
    reads: usize,
    max_reads: usize,
}

impl GuardedCapIo {
    fn new(max_reads: usize) -> Self {
        let mut caps = [0u8; 256];
        // Set PCI_STATUS_CAP_LIST (0x0010) at offset 0x06.
        caps[0x06] = 0x10;
        Self {
            caps,
            fail_reg: None,
            reads: 0,
            max_reads,
        }
    }
}

impl ProbeIo for GuardedCapIo {
    fn cfg_read(&mut self, reg: u32, len: u8) -> (i32, u32) {
        self.reads += 1;
        assert!(
            self.reads <= self.max_reads,
            "capability walk exceeded bound ({} reads) at reg {:#x}",
            self.reads,
            reg
        );
        if self.fail_reg == Some(reg) {
            return (EIO, 0x70);
        }
        match len {
            1 => (0, self.caps.get(reg as usize).copied().unwrap_or(0) as u32),
            2 => {
                let lo = self.caps.get(reg as usize).copied().unwrap_or(0) as u32;
                let hi = self.caps.get(reg as usize + 1).copied().unwrap_or(0) as u32;
                (0, lo | (hi << 8))
            }
            _ => (0, 0),
        }
    }
    fn cfg_write(&mut self, _reg: u32, _len: u8, _val: u32) -> i32 {
        0
    }
    fn mmio_read(&self, _off: u32) -> u32 {
        0
    }
    fn mmio_write(&mut self, _off: u32, _val: u32) {}
}

#[test]
fn pcie_link_width_enforces_pci_cap_walk_and_nlw_field() {
    // Realistic x4 @ 2.5GT/s: CLS=1 (bits 3:0), NLW=4 (bits 9:4 => 0x0041).
    let mut x4 = GuardedCapIo::new(16);
    x4.caps[0x34] = 0x73; // low 2 bits reserved -> must align down to 0x70
    x4.caps[0x70] = PCI_CAP_ID_EXP;
    x4.caps[0x71] = 0x00;
    x4.caps[0x70 + 0x12] = 0x41;
    x4.caps[0x70 + 0x13] = 0x00;
    assert_eq!(pcie_link_width(&mut x4), Ok(4));

    // Realistic x1 @ 2.5GT/s: LNKSTA = 0x0011 -> width 1 (not 0x11).
    let mut x1 = GuardedCapIo::new(16);
    x1.caps[0x34] = 0x70;
    x1.caps[0x70] = PCI_CAP_ID_EXP;
    x1.caps[0x70 + 0x12] = 0x11;
    assert_eq!(pcie_link_width(&mut x1), Ok(1));

    // x16 @ 5.0GT/s: NLW=16 (0x0100) | CLS=2 => 0x0102 -> width 16.
    let mut x16 = GuardedCapIo::new(16);
    x16.caps[0x34] = 0x70;
    x16.caps[0x70] = PCI_CAP_ID_EXP;
    x16.caps[0x70 + 0x12] = 0x02;
    x16.caps[0x70 + 0x13] = 0x01;
    assert_eq!(pcie_link_width(&mut x16), Ok(16));

    // PCI_STATUS without PCI_STATUS_CAP_LIST -> -ENODEV.
    let mut no_cap_list = GuardedCapIo::new(16);
    no_cap_list.caps[0x06] = 0x00;
    no_cap_list.caps[0x34] = 0x70;
    no_cap_list.caps[0x70] = PCI_CAP_ID_EXP;
    no_cap_list.caps[0x70 + 0x12] = 0x11;
    assert_eq!(pcie_link_width(&mut no_cap_list), Err(ENODEV));

    // Config read error on 0x34 must fail with -EIO instead of using stale val.
    let mut cap_ptr_err = GuardedCapIo::new(16);
    cap_ptr_err.fail_reg = Some(0x34);
    cap_ptr_err.caps[0x70] = PCI_CAP_ID_EXP;
    assert_eq!(pcie_link_width(&mut cap_ptr_err), Err(EIO));

    // Pointer into standard PCI header (< 0x40) stops immediately -> -ENODEV.
    let mut bad_hdr_ptr = GuardedCapIo::new(16);
    bad_hdr_ptr.caps[0x34] = 0x20;
    bad_hdr_ptr.caps[0x20] = PCI_CAP_ID_EXP;
    bad_hdr_ptr.caps[0x20 + 0x12] = 0x41;
    assert_eq!(pcie_link_width(&mut bad_hdr_ptr), Err(ENODEV));

    // Unpopulated 0xff capability ID terminates -> -ENODEV.
    let mut ff_id = GuardedCapIo::new(16);
    ff_id.caps[0x34] = 0x60;
    ff_id.caps[0x60] = 0xff;
    ff_id.caps[0x61] = 0x70;
    ff_id.caps[0x70] = PCI_CAP_ID_EXP;
    assert_eq!(pcie_link_width(&mut ff_id), Err(ENODEV));

    // 2-node cycle 0x40 -> 0x50 -> 0x40 must stop at PCI_FIND_CAP_TTL (48).
    let mut cycle = GuardedCapIo::new(64);
    cycle.caps[0x34] = 0x40;
    cycle.caps[0x40] = 0x01; // PM cap
    cycle.caps[0x41] = 0x50;
    cycle.caps[0x50] = 0x05; // MSI cap
    cycle.caps[0x51] = 0x40;
    assert_eq!(pcie_link_width(&mut cycle), Err(ENODEV));
    assert!(cycle.reads <= 50);

    // Status read error fails with -EIO before walking capabilities.
    let mut status_err = GuardedCapIo::new(16);
    status_err.fail_reg = Some(PCI_STATUS);
    status_err.caps[0x34] = 0x70;
    status_err.caps[0x70] = PCI_CAP_ID_EXP;
    assert_eq!(pcie_link_width(&mut status_err), Err(EIO));

    // Real probe consumer: x4 link (LNKSTA=0x0041) prints Width x4.
    let mut probe_x4 = FakeIo::e1000e();
    probe_x4.caps[0x70 + 0x12] = 0x41;
    let lines =
        e1000e_probe_lines(&mut probe_x4, PCI_VENDOR_ID_INTEL, 0x10d3, "0000:00:02.0").unwrap();
    assert_eq!(
        lines[2].as_slice(),
        b"e1000e 0000:00:02.0 eth0: (PCI Express:2.5GT/s:Width x4) 52:54:00:12:34:56"
    );
}
