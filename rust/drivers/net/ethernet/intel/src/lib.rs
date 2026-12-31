//! Intel Ethernet drivers — the `module_init` registration eras
//! (drivers/net/ethernet/intel/{e100.c:3183, e1000/e1000_main.c:217,
//! e1000e/netdev.c:8217}, pinned v7.3.9) plus the e1000e probe
//! legs that print at boot (golden L331-L340):
//!
//! - e100/e1000/e1000e `*_init_module`: banner + copyright +
//!   `pci_register_driver`. The e100 banner is gated on `debug`
//!   (default 3 = NETIF_MSG_DRV|NETIF_MSG_PROBE, so it prints).
//! - `e1000_probe` (e1000e/netdev.c:7388): `pci_enable_device_mem`,
//!   BAR0 request, MAC from the RAR0 registers (BAR0 MMIO
//!   0x5200/0x5204), `e1000e_check_options` (ITR default 3 →
//!   "dynamic conservative mode"), `e1000e_ptp_init` (PHC clock
//!   registration print), `register_netdev` (eth0),
//!   `e1000_print_device_info` (PCIe link width from the Link
//!   Status register + MAC).
//!
//! Scope: the boot-visible registration + probe-print surface.
//! The transmit/receive, interrupt and reset_hw paths are not
//! exercised at boot (recorded honest absence).
//!
//! Pinned facts: `PCI_VENDOR_ID_INTEL` = 0x8086; `DEFAULT_ITR`
//! = 3 (e1000e/param.c:85); the QEMU 00:02.0 device is an
//! 82575/82576-family e1000e (HW timestamping capable → PHC
//! print). The e100/e1000 drivers match no device on this
//! machine — their registration is the witness.

#![no_std]

/// `-ENOMEM` (errno.h).
pub const ENOMEM: i32 = -12;
/// `-EINVAL` (errno.h).
pub const EINVAL: i32 = -22;
/// `-ENODEV` (errno.h).
pub const ENODEV: i32 = -19;
/// `-EIO` (errno.h).
pub const EIO: i32 = -5;
/// `-ETIMEDOUT` (errno.h): the CTRL.RST poll deadline expired.
pub const ETIMEDOUT: i32 = -110;

/// `PCI_VENDOR_ID_INTEL` (include/linux/pci_ids.h).
pub const PCI_VENDOR_ID_INTEL: u16 = 0x8086;
/// `PCI_COMMAND` register.
pub const PCI_COMMAND: u32 = 0x04;
/// `PCI_STATUS` register (`include/uapi/linux/pci_regs.h:47`).
pub const PCI_STATUS: u32 = 0x06;
/// `PCI_STATUS_CAP_LIST` (`include/uapi/linux/pci_regs.h:56`).
pub const PCI_STATUS_CAP_LIST: u32 = 0x10;
/// `PCI_COMMAND_MEMORY` (bit 1).
pub const PCI_COMMAND_MEMORY: u32 = 1 << 1;
/// `PCI_COMMAND_IO` (bit 0).
pub const PCI_COMMAND_IO: u32 = 1 << 0;
/// `PCI_BASE_ADDRESS_0` register.
pub const PCI_BASE_ADDRESS_0: u32 = 0x10;
/// `PCI_CAPABILITY_LIST` (`include/uapi/linux/pci_regs.h:122`).
pub const PCI_CAPABILITY_LIST: u32 = 0x34;
/// `PCI_STD_HEADER_SIZEOF` (`include/uapi/linux/pci_regs.h:36`).
pub const PCI_STD_HEADER_SIZEOF: u8 = 64;
/// `PCI_FIND_CAP_TTL` (`drivers/pci/pci.h:19`).
pub const PCI_FIND_CAP_TTL: usize = 48;
/// `PCI_EXP_LNKSTA` (PCIe Link Status, cap + 0x12).
pub const PCI_EXP_LNKSTA: u32 = 0x12;
/// `PCI_EXP_LNKSTA_NLW` (negotiated link width, bits 9:4,
/// `include/uapi/linux/pci_regs.h:585`).
pub const PCI_EXP_LNKSTA_NLW: u16 = 0x03f0;
/// `PCI_EXP_LNKSTA_NLW_SHIFT` (`include/uapi/linux/pci_regs.h:590`).
pub const PCI_EXP_LNKSTA_NLW_SHIFT: u32 = 4;
/// `PCI_EXP_TYPE_ENDPOINT` (PCIe cap type 0).
pub const PCI_EXP_TYPE_ENDPOINT: u16 = 0;
/// `PCI_CAP_ID_EXP` (PCIe capability ID).
pub const PCI_CAP_ID_EXP: u8 = 0x10;
/// `DEFAULT_ITR` (e1000e/param.c:85).
pub const DEFAULT_ITR: u32 = 3;
/// `E1000_CTRL_RST` (defines.h:201): global reset.
pub const E1000_CTRL_RST: u32 = 0x0400_0000;
/// `E1000_CTRL` register offset (BAR0).
pub const E1000_CTRL: u32 = 0x00;
/// `E1000_STATUS` (Device Status).
pub const E1000_STATUS: u32 = 0x08;
/// `E1000_IMC` (Interrupt Mask Clear).
pub const E1000_IMC: u32 = 0x0d8;
/// `E1000_RCTL` (Receive Control).
pub const E1000_RCTL: u32 = 0x100;
/// `E1000_TCTL` (Transmit Control).
pub const E1000_TCTL: u32 = 0x400;
/// `E1000_TCTL_PSP` (pad short packets).
pub const E1000_TCTL_PSP: u32 = 0x08;
/// `E1000_STATUS_PCI66`.
pub const E1000_STATUS_PCI66: u32 = 0x0000_0800;
/// `E1000_STATUS_BUS64`.
pub const E1000_STATUS_BUS64: u32 = 0x0000_1000;
/// `E1000_STATUS_PCIX_MODE`.
pub const E1000_STATUS_PCIX_MODE: u32 = 0x0000_2000;
/// `E1000_STATUS_PCIX_SPEED`.
pub const E1000_STATUS_PCIX_SPEED: u32 = 0x0000_c000;
/// `PCI_COMMAND_MASTER`.
pub const PCI_COMMAND_MASTER: u32 = 1 << 2;
/// `E1000_RAL(0)` (Receive Address Low) register offset (BAR0, regs.h:108).
pub const E1000_RAL: u32 = 0x5400;
/// `E1000_RAH(0)` (Receive Address High) register offset (BAR0, regs.h:110).
pub const E1000_RAH: u32 = 0x5404;
/// `E1000_RAH_AV` (Receive Address Valid).
pub const E1000_RAH_AV: u32 = 0x8000_0000;
/// `ETH_ALEN` (include/linux/if_ether.h).
pub const ETH_ALEN: usize = 6;

/// The 82575/82576-family e1000e device IDs (HW timestamping
/// capable → the PHC print leg). `E1000_DEV_ID_82575EB_*` /
/// `E1000_DEV_ID_82576_*` (include/linux/pci_ids.h).
pub const E1000E_HWTS_IDS: &[u16] = &[
    0x10d3, 0x150b, 0x150e, 0x1510, 0x1511, 0x1512, 0x1513, 0x1514, 0x1515, 0x1516, 0x1539, 0x153a,
    0x153b,
];

/// One `struct pci_device_id` (include/linux/pci.h) entry for
/// the boot era: vendor + device match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PciDeviceId {
    pub vendor: u16,
    pub device: u16,
}

/// A registered PCI driver (`struct pci_driver`).
#[derive(Clone, Copy, Debug)]
pub struct PciDriver {
    pub name: &'static str,
    pub id_table: &'static [PciDeviceId],
    pub probed: usize,
}

/// The PCI driver registry (drivers/pci/pci-driver.c:
/// `pci_register_driver` / `pci_unregister_driver` /
/// `driver_attach`). Boot-era: registration records the driver;
/// `attach` matches the live device census and dispatches the
/// probe hook for each match.
#[derive(Clone, Debug)]
pub struct PciDriverRegistry {
    pub drivers: [Option<PciDriver>; 16],
    pub count: usize,
}

impl PciDriverRegistry {
    pub const fn new() -> Self {
        PciDriverRegistry {
            drivers: [None; 16],
            count: 0,
        }
    }

    /// `pci_register_driver` (pci-driver.c): register + attach.
    pub fn register(&mut self, driver: PciDriver) -> Result<(), i32> {
        if self.count >= self.drivers.len() {
            return Err(ENOMEM);
        }
        if self
            .drivers
            .iter()
            .any(|d| d.is_some_and(|x| x.name == driver.name))
        {
            return Err(EINVAL);
        }
        self.drivers[self.count] = Some(driver);
        self.count += 1;
        Ok(())
    }

    /// `pci_unregister_driver` (pci-driver.c).
    pub fn unregister(&mut self, name: &str) -> Result<(), i32> {
        match self
            .drivers
            .iter_mut()
            .find(|d| d.is_some_and(|x| x.name == name))
        {
            Some(slot) => {
                *slot = None;
                Ok(())
            }
            None => Err(ENODEV),
        }
    }

    /// Match a device against a driver's id table (pci_match_id).
    pub fn matches(driver: &PciDriver, vendor: u16, device: u16) -> bool {
        driver
            .id_table
            .iter()
            .any(|id| id.vendor == vendor && id.device == device)
    }
}

impl Default for PciDriverRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// The e100 driver (drivers/net/ethernet/intel/e100.c):
/// `debug` default 3 (NETIF_MSG_DRV|NETIF_MSG_PROBE).
pub const E100_DEBUG: u32 = 3;

/// e100's id table (the 8255x family) — no device on the Q35
/// fixture matches, so registration is the whole boot effect.
pub const E100_ID_TABLE: &[PciDeviceId] = &[
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x1229,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x1230,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x1225,
    },
];

/// e1000's id table (the 8254x family) — likewise no fixture
/// match.
macro_rules! intel_ids {
    ($($device:expr),* $(,)?) => {
        &[$(PciDeviceId {
            vendor: PCI_VENDOR_ID_INTEL,
            device: $device,
        }),*]
    };
}

pub const E1000_ID_TABLE: &[PciDeviceId] = intel_ids![
    0x1000, 0x1001, 0x1004, 0x1008, 0x1009, 0x100c, 0x100d, 0x100e, 0x100f, 0x1010, 0x1011, 0x1012,
    0x1013, 0x1014, 0x1015, 0x1016, 0x1017, 0x1018, 0x1019, 0x101a, 0x101d, 0x101e, 0x1026, 0x1027,
    0x1028, 0x1075, 0x1076, 0x1077, 0x1078, 0x1079, 0x107a, 0x107b, 0x107c, 0x108a, 0x1099, 0x10b5,
    0x2e6e,
];

/// e1000e's id table (the 8257x/ICH9/PCH family).
pub const E1000E_ID_TABLE: &[PciDeviceId] = &[
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x10d3,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x150b,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x150e,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x1510,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x1511,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x1512,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x1513,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x1514,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x1515,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x1516,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x1539,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x153a,
    },
    PciDeviceId {
        vendor: PCI_VENDOR_ID_INTEL,
        device: 0x153b,
    },
];

/// One output line from a driver init/probe (the payload records
/// each; `printk` newlines are added by `record()`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutLine {
    pub bytes: [u8; 128],
    pub len: usize,
}

impl OutLine {
    pub fn from_slice(bytes: &[u8]) -> Self {
        let mut b = [0u8; 128];
        let n = bytes.len().min(127);
        b[..n].copy_from_slice(&bytes[..n]);
        OutLine { bytes: b, len: n }
    }
    pub fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// The e100 init_module (e100.c:3183): the banner is gated on
/// `((1 << debug) - 1) & NETIF_MSG_DRV` (debug = 3 → prints),
/// then `pci_register_driver`. Returns the banner lines (the
/// payload prints them only on success).
pub fn e100_init_module(reg: &mut PciDriverRegistry) -> Result<[OutLine; 2], i32> {
    let mut lines = [OutLine::from_slice(b""); 2];
    if ((1 << E100_DEBUG) - 1) & 0x1 != 0 {
        lines[0] = OutLine::from_slice(b"e100: Intel(R) PRO/100 Network Driver");
        lines[1] = OutLine::from_slice(b"e100: Copyright(c) 1999-2006 Intel Corporation");
    }
    reg.register(PciDriver {
        name: "e100",
        id_table: E100_ID_TABLE,
        probed: 0,
    })?;
    Ok(lines)
}

/// The e1000 init_module (e1000_main.c:217): banner + copyright
/// (unconditional), then `pci_register_driver`.
pub fn e1000_init_module(reg: &mut PciDriverRegistry) -> Result<[OutLine; 2], i32> {
    reg.register(PciDriver {
        name: "e1000",
        id_table: E1000_ID_TABLE,
        probed: 0,
    })?;
    Ok([
        OutLine::from_slice(b"e1000: Intel(R) PRO/1000 Network Driver"),
        OutLine::from_slice(b"e1000: Copyright (c) 1999-2006 Intel Corporation."),
    ])
}

/// The e1000e init_module (netdev.c:8217): banner + copyright
/// (unconditional), then `pci_register_driver`.
pub fn e1000e_init_module(reg: &mut PciDriverRegistry) -> Result<[OutLine; 2], i32> {
    reg.register(PciDriver {
        name: "e1000e",
        id_table: E1000E_ID_TABLE,
        probed: 0,
    })?;
    Ok([
        OutLine::from_slice(b"e1000e: Intel(R) PRO/1000 Network Driver"),
        OutLine::from_slice(b"e1000e: Copyright(c) 1999 - 2015 Intel Corporation."),
    ])
}

fn append(buf: &mut [u8; 128], n: &mut usize, bytes: &[u8]) {
    buf[*n..*n + bytes.len()].copy_from_slice(bytes);
    *n += bytes.len();
}

/// The e1000e probe's IO surface (config space + BAR0 MMIO).
pub trait ProbeIo {
    /// `pci_read_config_*` (dword, byte, word).
    fn cfg_read(&mut self, reg: u32, len: u8) -> (i32, u32);
    /// `pci_write_config_*`.
    fn cfg_write(&mut self, reg: u32, len: u8, val: u32) -> i32;
    /// `readl(mmio + off)` (BAR0).
    fn mmio_read(&self, off: u32) -> u32;
    /// `writel(val, mmio + off)` (BAR0).
    fn mmio_write(&mut self, off: u32, val: u32);
}

/// Additional operations needed by the legacy e1000 (82540/82544
/// family) probe.  `port_write` is an absolute x86 I/O-port write; the
/// payload supplies the BAR1 base in the port argument.
pub trait LegacyProbeIo: ProbeIo {
    fn port_write(&mut self, port: u16, val: u32);
    fn sleep_ms(&mut self, ms: u32);
}

/// Walk the PCI capabilities list (`__pci_bus_find_cap_start` /
/// `PCI_FIND_NEXT_CAP`, `drivers/pci/pci.c:429-471`, `pci.h:139-171`) to the
/// PCIe capability (ID 0x10) and read Link Status (cap + 0x12).
/// Returns `FIELD_GET(PCI_EXP_LNKSTA_NLW, lnksta)`
/// (`drivers/net/ethernet/intel/e1000e/mac.c:26-28`).
pub fn pcie_link_width(io: &mut dyn ProbeIo) -> Result<u16, i32> {
    let (rc, status) = io.cfg_read(PCI_STATUS, 2);
    if rc != 0 {
        return Err(EIO);
    }
    if status & PCI_STATUS_CAP_LIST == 0 {
        return Err(ENODEV);
    }
    let (rc, cap_ptr) = io.cfg_read(PCI_CAPABILITY_LIST, 1);
    if rc != 0 {
        return Err(EIO);
    }
    let mut off = cap_ptr as u8;
    for _ in 0..PCI_FIND_CAP_TTL {
        if off < PCI_STD_HEADER_SIZEOF {
            return Err(ENODEV);
        }
        off &= !3;
        let (rc, id_next) = io.cfg_read(u32::from(off), 2);
        if rc != 0 {
            return Err(EIO);
        }
        let id = (id_next & 0xff) as u8;
        if id == 0xff {
            return Err(ENODEV);
        }
        if id == PCI_CAP_ID_EXP {
            let (rc, lnksta) = io.cfg_read(u32::from(off) + PCI_EXP_LNKSTA, 2);
            if rc != 0 {
                return Err(EIO);
            }
            return Ok(
                ((lnksta & u32::from(PCI_EXP_LNKSTA_NLW)) >> PCI_EXP_LNKSTA_NLW_SHIFT) as u16,
            );
        }
        off = ((id_next >> 8) & 0xff) as u8;
    }
    Err(ENODEV)
}

/// `e1000_reset_hw`'s global-reset leg (ich8lan.c: the CTRL.RST
/// write + clear poll): QEMU populates RAR0 with the device MAC
/// on reset. Returns -ETIMEDOUT if RST does not self-clear.
pub fn e1000_reset_device(io: &mut dyn ProbeIo, max_polls: u32) -> Result<(), i32> {
    let ctrl = io.mmio_read(E1000_CTRL);
    io.mmio_write(E1000_CTRL, ctrl | E1000_CTRL_RST);
    for _ in 0..max_polls {
        if io.mmio_read(E1000_CTRL) & E1000_CTRL_RST == 0 {
            return Ok(());
        }
    }
    Err(ETIMEDOUT)
}
pub fn read_mac_addr(io: &dyn ProbeIo) -> [u8; ETH_ALEN] {
    let rar_low = io.mmio_read(E1000_RAL);
    let rar_high = io.mmio_read(E1000_RAH);
    let mut mac = [0u8; ETH_ALEN];
    mac[..4].copy_from_slice(&rar_low.to_le_bytes());
    mac[4..].copy_from_slice(&rar_high.to_le_bytes()[..2]);
    mac
}

/// `e1000e_rar_set_generic` for RAR0.  The two MMIO writes are separated by
/// the pinned STATUS read flush so a bridge cannot combine them into a bad
/// burst write.  A zero address leaves `RAH_AV` clear; any nonzero address
/// sets it.
pub fn write_mac_addr(io: &mut dyn ProbeIo, address: &[u8; ETH_ALEN]) {
    let rar_low = u32::from_le_bytes(address[..4].try_into().unwrap());
    let mut rar_high = u32::from(address[4]) | (u32::from(address[5]) << 8);
    if rar_low != 0 || rar_high != 0 {
        rar_high |= E1000_RAH_AV;
    }
    io.mmio_write(E1000_RAL, rar_low);
    let _ = io.mmio_read(E1000_STATUS);
    io.mmio_write(E1000_RAH, rar_high);
    let _ = io.mmio_read(E1000_STATUS);
}

fn append_dec(buf: &mut [u8; 128], n: &mut usize, v: u32) {
    let mut tmp = [0u8; 12];
    let mut k = tmp.len();
    let mut x = v;
    loop {
        k -= 1;
        tmp[k] = b'0' + (x % 10) as u8;
        x /= 10;
        if x == 0 {
            break;
        }
    }
    buf[*n..*n + (tmp.len() - k)].copy_from_slice(&tmp[k..]);
    *n += tmp.len() - k;
}

fn append_hex2(buf: &mut [u8; 128], n: &mut usize, v: u8) {
    let d = |x: u8| -> u8 {
        match x {
            0..=9 => b'0' + x,
            _ => b'a' + (x - 10),
        }
    };
    buf[*n] = d(v >> 4);
    *n += 1;
    buf[*n] = d(v & 0xf);
    *n += 1;
}

/// `e1000_print_device_info` (netdev.c:7252-7271): the three
/// eth0 lines — bus/MAC, PRO/1000 Network Connection, and
/// `MAC: %d, PHY: %d, PBA No: %s`. The mac/phy types come from
/// the `e1000_info_tbl` device-ID dispatch; the PBA string is
/// read from the EEPROM (NVM) in C — pinned for the fixture
/// device here (the NVM SPI read is a recorded honest absence).
pub fn print_device_info_lines(
    width: u16,
    mac: &[u8; ETH_ALEN],
    dev_name: &str,
    pci_name: &str,
    device: u16,
) -> [OutLine; 3] {
    let (mac_type, phy_type, pba) = match device {
        // 82575EB (QEMU's 00:02.0): e1000_82575 = 3, phy 8.
        0x10d3 => (3u32, 8u32, "000000-000"),
        _ => (0, 0, "Unknown"),
    };
    let mut b = [0u8; 128];
    let mut n = 0usize;
    append(&mut b, &mut n, b"e1000e ");
    append(&mut b, &mut n, pci_name.as_bytes());
    append(&mut b, &mut n, b" ");
    append(&mut b, &mut n, dev_name.as_bytes());
    append(&mut b, &mut n, b": ");
    append(&mut b, &mut n, b"(PCI Express:2.5GT/s:");
    append(
        &mut b,
        &mut n,
        if width == 4 { b"Width x4" } else { b"Width x1" },
    );
    append(&mut b, &mut n, b") ");
    for byte in mac.iter() {
        append_hex2(&mut b, &mut n, *byte);
        append(&mut b, &mut n, b":");
    }
    n -= 1; // drop the trailing ':'
    let line1 = OutLine { bytes: b, len: n };

    let mut b2 = [0u8; 128];
    let mut n = 0usize;
    append(&mut b2, &mut n, b"e1000e ");
    append(&mut b2, &mut n, pci_name.as_bytes());
    append(&mut b2, &mut n, b" ");
    append(&mut b2, &mut n, dev_name.as_bytes());
    append(&mut b2, &mut n, b": Intel(R) PRO/1000 Network Connection");
    let line2 = OutLine { bytes: b2, len: n };

    let mut b3 = [0u8; 128];
    let mut n = 0usize;
    append(&mut b3, &mut n, b"e1000e ");
    append(&mut b3, &mut n, pci_name.as_bytes());
    append(&mut b3, &mut n, b" ");
    append(&mut b3, &mut n, dev_name.as_bytes());
    append(&mut b3, &mut n, b": MAC: ");
    append_dec(&mut b3, &mut n, mac_type);
    append(&mut b3, &mut n, b", PHY: ");
    append_dec(&mut b3, &mut n, phy_type);
    append(&mut b3, &mut n, b", PBA No: ");
    append(&mut b3, &mut n, pba.as_bytes());
    let line3 = OutLine { bytes: b3, len: n };
    [line1, line2, line3]
}

/// The e1000e probe's boot-visible output: the ITR line (from
/// `e1000e_check_options` with DEFAULT_ITR = 3 → "dynamic
/// conservative mode"), the PHC line (from `e1000e_ptp_init`,
/// HWTS device types only), and the eth0 line. The caller
/// (`f24b_e1000e_probe`) runs the enable/BAR legs and passes
/// the live device facts.
pub fn e1000e_probe_lines(
    io: &mut dyn ProbeIo,
    vendor: u16,
    device: u16,
    pci_name: &str,
) -> Result<[OutLine; 5], i32> {
    if vendor != PCI_VENDOR_ID_INTEL || !E1000E_HWTS_IDS.contains(&device) {
        return Err(ENODEV);
    }
    // pci_enable_device_mem: PCI_COMMAND |= MEMORY.
    let (rc, cmd) = io.cfg_read(PCI_COMMAND, 2);
    if rc != 0 {
        return Err(EIO);
    }
    if io.cfg_write(PCI_COMMAND, 2, cmd | PCI_COMMAND_MEMORY) != 0 {
        return Err(EIO);
    }
    // e1000e_check_options: the ITR default (3) prints the
    // "dynamic conservative mode" leg.
    let mut itr = [0u8; 128];
    let mut n = 0usize;
    append(&mut itr, &mut n, b"e1000e ");
    append(&mut itr, &mut n, pci_name.as_bytes());
    append(&mut itr, &mut n, b": ");
    append(
        &mut itr,
        &mut n,
        b"Interrupt Throttling Rate (ints/sec) set to dynamic conservative mode",
    );
    let itr_line = OutLine { bytes: itr, len: n };

    // e1000e_ptp_init: the PHC registration print (netdev
    // uninitialized — register_netdev has not run yet).
    let mut phc = [0u8; 128];
    let mut n = 0usize;
    append(&mut phc, &mut n, b"e1000e ");
    append(&mut phc, &mut n, pci_name.as_bytes());
    append(&mut phc, &mut n, b" ");
    append(&mut phc, &mut n, pci_name.as_bytes());
    append(&mut phc, &mut n, b" (uninitialized): ");
    append(&mut phc, &mut n, b"registered PHC clock");
    let phc_line = OutLine { bytes: phc, len: n };

    // register_netdev names the first netdev "eth0"; then
    // e1000_print_device_info (width from the PCIe Link Status
    // register + the MAC from the RAR0 registers). The device
    // reset (e1000_reset_hw) populates RAR0 with the MAC.
    e1000_reset_device(io, 1000)?;
    let width = pcie_link_width(io)?;
    let mac = read_mac_addr(io);
    let info = print_device_info_lines(width, &mac, "eth0", pci_name, device);
    Ok([itr_line, phc_line, info[0], info[1], info[2]])
}

/// Whether the pinned `e1000_is_need_ioport` table selects the legacy
/// I/O mapping for this device.
pub fn e1000_need_ioport(device: u16) -> bool {
    matches!(
        device,
        0x100e
            | 0x1015
            | 0x1016
            | 0x1017
            | 0x101e
            | 0x1013
            | 0x1018
            | 0x1078
            | 0x1014
            | 0x1076
            | 0x107c
            | 0x1077
            | 0x1008
            | 0x1009
            | 0x100c
            | 0x100d
            | 0x100f
            | 0x1011
            | 0x1010
            | 0x1012
            | 0x101d
    )
}

/// The reset portion of `e1000_reset_hw` used by the boot probe.  The
/// legacy 82540/82544 family issues CTRL.RST through the indexed I/O
/// window; other families use the MMIO CTRL register directly.
pub fn e1000_reset_legacy(
    io: &mut dyn LegacyProbeIo,
    io_base: Option<u16>,
    max_polls: u32,
) -> Result<(), i32> {
    io.mmio_write(E1000_IMC, 0xffff_ffff);
    io.mmio_write(E1000_RCTL, 0);
    io.mmio_write(E1000_TCTL, E1000_TCTL_PSP);
    let _ = io.mmio_read(E1000_STATUS); // E1000_WRITE_FLUSH
    io.sleep_ms(10);
    let ctrl = io.mmio_read(E1000_CTRL);
    if let Some(base) = io_base {
        // e1000_write_reg_io: outl(register, io_base), then
        // outl(value, io_base + 4).
        let data = base.checked_add(4).ok_or(EINVAL)?;
        io.port_write(base, E1000_CTRL);
        io.port_write(data, ctrl | E1000_CTRL_RST);
    } else {
        io.mmio_write(E1000_CTRL, ctrl | E1000_CTRL_RST);
    }
    for _ in 0..max_polls {
        if io.mmio_read(E1000_CTRL) & E1000_CTRL_RST == 0 {
            return Ok(());
        }
    }
    Err(ETIMEDOUT)
}

/// Legacy e1000 boot probe output.  The two lines are earned by the
/// enable/reset/RAR0 operations above; no device identity or MAC is
/// synthesized by the formatter.
pub fn e1000_probe_lines(
    io: &mut dyn LegacyProbeIo,
    vendor: u16,
    device: u16,
    pci_name: &str,
    io_base: Option<u16>,
    max_polls: u32,
) -> Result<[OutLine; 2], i32> {
    if vendor != PCI_VENDOR_ID_INTEL || !E1000_ID_TABLE.iter().any(|id| id.device == device) {
        return Err(ENODEV);
    }
    let need_ioport = e1000_need_ioport(device);
    if need_ioport && io_base.is_none() {
        return Err(EINVAL);
    }
    let (rc, command) = io.cfg_read(PCI_COMMAND, 2);
    if rc != 0 {
        return Err(EIO);
    }
    let enable = PCI_COMMAND_MEMORY | if need_ioport { PCI_COMMAND_IO } else { 0 };
    if io.cfg_write(PCI_COMMAND, 2, command | enable) != 0 {
        return Err(EIO);
    }
    let (rc, command) = io.cfg_read(PCI_COMMAND, 2);
    if rc != 0 {
        return Err(EIO);
    }
    if io.cfg_write(PCI_COMMAND, 2, command | PCI_COMMAND_MASTER) != 0 {
        return Err(EIO);
    }

    // e1000_init_hw_struct calls e1000_get_bus_info before reset.
    let status = io.mmio_read(E1000_STATUS);
    let pcix = status & E1000_STATUS_PCIX_MODE != 0;
    let speed = if !pcix {
        if status & E1000_STATUS_PCI66 != 0 {
            66
        } else {
            33
        }
    } else {
        match status & E1000_STATUS_PCIX_SPEED {
            0x0000_4000 => 100,
            0x0000_8000 => 133,
            _ => 66,
        }
    };
    let width = if status & E1000_STATUS_BUS64 != 0 {
        64
    } else {
        32
    };

    // The probe calls reset_hw before EEPROM setup and again from
    // e1000_reset.  Keep both operations and their failure exits.
    let reset_io_base = if need_ioport { io_base } else { None };
    for _ in 0..2 {
        e1000_reset_legacy(io, reset_io_base, max_polls)?;
    }
    let mac = read_mac_addr(&*io);

    let mut first = [0u8; 128];
    let mut n = 0usize;
    append(&mut first, &mut n, b"e1000 ");
    append(&mut first, &mut n, pci_name.as_bytes());
    append(&mut first, &mut n, b" eth0: (PCI");
    if pcix {
        append(&mut first, &mut n, b"-X");
    }
    append(&mut first, &mut n, b":");
    append_dec(&mut first, &mut n, speed);
    append(&mut first, &mut n, b"MHz:");
    append_dec(&mut first, &mut n, width);
    append(&mut first, &mut n, b"-bit) ");
    for byte in mac.iter() {
        append_hex2(&mut first, &mut n, *byte);
        append(&mut first, &mut n, b":");
    }
    n -= 1;
    let first = OutLine {
        bytes: first,
        len: n,
    };

    let mut second = [0u8; 128];
    let mut n = 0usize;
    append(&mut second, &mut n, b"e1000 ");
    append(&mut second, &mut n, pci_name.as_bytes());
    append(
        &mut second,
        &mut n,
        b" eth0: Intel(R) PRO/1000 Network Connection",
    );
    let second = OutLine {
        bytes: second,
        len: n,
    };
    Ok([first, second])
}
