//! Intel PIIX/ICH PATA host probing over the legacy SFF taskfile.
//!
//! This is the counterpart of `drivers/ata/ata_piix.c` and the PATA
//! portion of `libata-sff.c`.  PCI resources are supplied by the caller;
//! all taskfile and data transfers go through [`PataIo`].  In particular,
//! no device identity or IDENTIFY payload is synthesized here.

use crate::{
    AtaPortDesc, IdentifyData, ProbeLine, ScsiHostRegistry, ATA_CMD_ID_ATA, ATA_CMD_ID_ATAPI,
    ATA_CMD_PACKET, EINVAL, EIO, ENOMEM, ETIMEDOUT, IORESOURCE_IO,
};

/// `-ENODEV`: no usable PATA port was present.
pub const ENODEV: i32 = -19;
/// `-EOPNOTSUPP`: a recognized controller variant is not implemented by
/// this Rust port yet.  The live caller must treat this as a loud gap,
/// not as a successful or absent-device probe.
pub const PATA_EOPNOTSUPP: i32 = -95;

pub const PCI_COMMAND: u32 = 0x04;
pub const PCI_COMMAND_IO: u32 = 1;
pub const PCI_COMMAND_MEMORY: u32 = 1 << 1;
pub const PCI_COMMAND_MASTER: u32 = 1 << 2;
pub const PCI_CLASS_PROG: u32 = 0x09;
pub const PIIX_IOCFG: u32 = 0x54;

pub const ATA_DEVCTL_OBS: u8 = 1 << 3;
pub const ATA_SRST: u8 = 1 << 2;
pub const ATA_NIEN: u8 = 1 << 1;
pub const ATA_DEVICE_OBS: u8 = (1 << 7) | (1 << 5);
pub const ATA_DEV1: u8 = 1 << 4;
pub const ATA_BUSY: u8 = 1 << 7;
pub const ATA_DF: u8 = 1 << 5;
pub const ATA_DRQ: u8 = 1 << 3;
pub const ATA_ERR: u8 = 1;

pub const ATA_REG_DATA: u16 = 0;
pub const ATA_REG_ERROR: u16 = 1;
pub const ATA_REG_NSECT: u16 = 2;
pub const ATA_REG_LBAL: u16 = 3;
pub const ATA_REG_LBAM: u16 = 4;
pub const ATA_REG_LBAH: u16 = 5;
pub const ATA_REG_DEVICE: u16 = 6;
pub const ATA_REG_STATUS: u16 = 7;
pub const ATA_REG_COMMAND: u16 = 7;

pub const ATA_PRIMARY_IRQ: u32 = 14;
pub const ATA_SECONDARY_IRQ: u32 = 15;
pub const ATA_PCI_CTL_OFS: u16 = 2;

pub const ATA_PIO4: u32 = 0x1f;
pub const ATA_MWDMA12_ONLY: u32 = (1 << 1) | (1 << 2);
pub const ATA_MWDMA2_ONLY: u32 = 1 << 2;
pub const ATA_UDMA2: u32 = 0x7;
pub const ATA_UDMA4: u32 = 0xf;
pub const ATA_UDMA5: u32 = 0x3f;
pub const ATA_UDMA_MASK_40C: u32 = ATA_UDMA2;

/// One PCI resource as seen by the PATA host preparation code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PataBar {
    pub start: u64,
    pub len: u64,
    pub flags: u64,
}

impl PataBar {
    pub const ZERO: Self = Self {
        start: 0,
        len: 0,
        flags: 0,
    };

    pub const fn new(start: u64, len: u64, flags: u64) -> Self {
        Self { start, len, flags }
    }

    pub fn present(&self) -> bool {
        self.start != 0 && self.len != 0
    }
}

/// The PCI identity and resources needed by `piix_init_one` and the
/// libata SFF preparation helpers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PiiXDevice {
    pub vendor: u16,
    pub device: u16,
    /// The upper three bytes of the PCI class register (for example
    /// `0x0101` for an IDE controller).
    pub class: u16,
    pub prog_if: u8,
    pub bus: u8,
    pub devfn: u8,
    /// PCI interrupt line, used only for native-mode hosts.  Legacy
    /// PIIX channels use the fixed primary/secondary IRQs instead.
    pub irq: u32,
    pub bars: [PataBar; 5],
}

/// Port-I/O and configuration operations used by the SFF implementation.
/// The payload implements these with the real conf1 and x86 port
/// instructions; host tests implement a device model.
pub trait PataIo {
    fn cfg_read(&mut self, reg: u32, len: u8) -> (i32, u32);
    fn cfg_write(&mut self, reg: u32, len: u8, val: u32) -> i32;
    fn in8(&mut self, port: u16) -> u8;
    fn out8(&mut self, port: u16, val: u8);
    fn in16(&mut self, port: u16) -> u16;
    fn out16(&mut self, port: u16, val: u16);
    fn in32(&mut self, port: u16) -> u32;
    fn out32(&mut self, port: u16, val: u32);
    fn udelay(&mut self, us: u32);
    fn ndelay(&mut self, ns: u32);
    fn sleep_ms(&mut self, ms: u32);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CablePolicy {
    /// `piix_pata_ops`: `ata_cable_40wire`.
    FortyWire,
    /// `ich_pata_ops`: the saved IOCFG cable-detect bits.
    Ich,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Controller {
    pio_mask: u32,
    mwdma_mask: u32,
    udma_mask: u32,
    cable: CablePolicy,
}

fn controller(dev: &PiiXDevice) -> Result<Controller, i32> {
    if dev.vendor != 0x8086 {
        return Err(PATA_EOPNOTSUPP);
    }
    let c = match dev.device {
        // PIIX3: MWDMA only, with the piix_pata_ops 40-wire policy.
        0x7010 => Controller {
            pio_mask: ATA_PIO4,
            mwdma_mask: ATA_MWDMA12_ONLY,
            udma_mask: 0,
            cable: CablePolicy::FortyWire,
        },
        // PIIX4 and the other explicitly supported PIIX PATA IDs.
        0x7111 | 0x7199 | 0x7601 | 0x84ca => Controller {
            pio_mask: ATA_PIO4,
            mwdma_mask: ATA_MWDMA12_ONLY,
            udma_mask: ATA_UDMA2,
            cable: CablePolicy::FortyWire,
        },
        // ICH PATA controllers.  Their cable policy is read from IOCFG.
        0x2421 => Controller {
            pio_mask: ATA_PIO4,
            mwdma_mask: ATA_MWDMA12_ONLY,
            udma_mask: ATA_UDMA2,
            cable: CablePolicy::Ich,
        },
        0x2411 => Controller {
            pio_mask: ATA_PIO4,
            mwdma_mask: ATA_MWDMA12_ONLY,
            udma_mask: ATA_UDMA4,
            cable: CablePolicy::Ich,
        },
        0x244a | 0x244b | 0x248a | 0x248b | 0x24c1 | 0x24ca | 0x24cb | 0x24db | 0x245b | 0x25a2
        | 0x266f => Controller {
            pio_mask: ATA_PIO4,
            mwdma_mask: ATA_MWDMA12_ONLY,
            udma_mask: ATA_UDMA5,
            cable: CablePolicy::Ich,
        },
        0x27df | 0x269e => Controller {
            pio_mask: ATA_PIO4,
            mwdma_mask: ATA_MWDMA2_ONLY,
            udma_mask: ATA_UDMA5,
            cable: CablePolicy::Ich,
        },
        // The SATA map/SIDPR variants need a separate implementation.
        // Do not silently turn them into a two-port PATA success.
        0x2650 | 0x2652 | 0x2653 | 0x2920 | 0x294b | 0x2922 | 0x2923 | 0x2924 | 0x2925 | 0x3b20
        | 0x3b21 | 0x3b22 | 0x3b23 | 0x3b24 | 0x3b25 => {
            return Err(PATA_EOPNOTSUPP);
        }
        _ => return Err(PATA_EOPNOTSUPP),
    };
    Ok(c)
}

/// A prepared PATA channel.  `dummy` is the libata dummy-port state;
/// `host_no` is the SCSI host number assigned during registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PiiXPort {
    pub port_no: u32,
    pub cmd: u16,
    pub ctl: u16,
    pub bmdma: u16,
    pub irq: u32,
    pub irq_registered: bool,
    pub host_no: u32,
    pub pio_mask: u32,
    pub mwdma_mask: u32,
    pub udma_mask: u32,
    pub cable_40: bool,
    pub dummy: bool,
}

impl PiiXPort {
    const fn dummy(port_no: u32) -> Self {
        Self {
            port_no,
            cmd: 0,
            ctl: 0,
            bmdma: 0,
            irq: 0,
            irq_registered: false,
            host_no: u32::MAX,
            pio_mask: 0,
            mwdma_mask: 0,
            udma_mask: 0,
            cable_40: true,
            dummy: true,
        }
    }
}

/// Registration output and the prepared channel state consumed by the
/// later asynchronous port probe.
pub struct PiiXProbeOutput {
    pub lines: [Option<ProbeLine>; 16],
    pub n_lines: usize,
    pub ports: [PiiXPort; 2],
    pub saved_iocfg: u32,
}

impl PiiXProbeOutput {
    pub const fn new() -> Self {
        Self {
            lines: [None; 16],
            n_lines: 0,
            ports: [PiiXPort::dummy(0), PiiXPort::dummy(1)],
            saved_iocfg: 0,
        }
    }

    fn push(&mut self, line: ProbeLine) -> Result<(), i32> {
        if self.n_lines >= self.lines.len() {
            return Err(ENOMEM);
        }
        self.lines[self.n_lines] = Some(line);
        self.n_lines += 1;
        Ok(())
    }

    pub fn line(&self, i: usize) -> Option<ProbeLine> {
        self.lines.get(i).copied().flatten()
    }
}

impl Default for PiiXProbeOutput {
    fn default() -> Self {
        Self::new()
    }
}

fn decimal(v: u64, out: &mut [u8; 24]) -> usize {
    let mut n = out.len();
    let mut x = v;
    loop {
        n -= 1;
        out[n] = b'0' + (x % 10) as u8;
        x /= 10;
        if x == 0 {
            break;
        }
    }
    let len = out.len();
    out.copy_within(n..len, 0);
    len - n
}

fn hexadecimal(v: u64, out: &mut [u8; 24]) -> usize {
    let mut digits = [0u8; 16];
    let mut n = 0usize;
    let mut x = v;
    loop {
        digits[n] = match (x & 0xf) as u8 {
            0..=9 => b'0' + (x & 0xf) as u8,
            _ => b'a' + ((x & 0xf) - 10) as u8,
        };
        n += 1;
        x >>= 4;
        if x == 0 {
            break;
        }
    }
    out[0] = b'0';
    out[1] = b'x';
    for (i, d) in digits[..n].iter().rev().enumerate() {
        out[2 + i] = *d;
    }
    n + 2
}

fn append(out: &mut [u8; 192], n: &mut usize, bytes: &[u8]) {
    assert!(bytes.len() <= out.len() - *n, "PATA print buffer overflow");
    out[*n..*n + bytes.len()].copy_from_slice(bytes);
    *n += bytes.len();
}

fn scsi_host_line(host_no: u32) -> ProbeLine {
    let mut b = [0u8; 192];
    let mut n = 0usize;
    append(&mut b, &mut n, b"scsi host");
    let mut tmp = [0u8; 24];
    let len = decimal(u64::from(host_no), &mut tmp);
    append(&mut b, &mut n, &tmp[..len]);
    append(&mut b, &mut n, b": ata_piix");
    ProbeLine::from_slice(&b[..n])
}

fn unknown_device_line(port_no: u32) -> ProbeLine {
    let mut b = [0u8; 192];
    let mut n = 0usize;
    append(&mut b, &mut n, b"ata");
    let mut tmp = [0u8; 24];
    let len = decimal(u64::from(port_no + 1), &mut tmp);
    append(&mut b, &mut n, &tmp[..len]);
    append(&mut b, &mut n, b": found unknown device (class 0)");
    ProbeLine::from_slice(&b[..n])
}

fn port_description(port: &PiiXPort) -> AtaPortDesc {
    let mut d = AtaPortDesc::new(port.port_no);
    let mut tmp = [0u8; 24];
    let mut text = [0u8; 96];
    let mut n = 0usize;
    text[n..n + 4].copy_from_slice(b"cmd ");
    n += 4;
    let len = hexadecimal(u64::from(port.cmd), &mut tmp);
    text[n..n + len].copy_from_slice(&tmp[..len]);
    n += len;
    text[n..n + 5].copy_from_slice(b" ctl ");
    n += 5;
    let len = hexadecimal(u64::from(port.ctl), &mut tmp);
    text[n..n + len].copy_from_slice(&tmp[..len]);
    n += len;
    d.append(&text[..n]);
    if port.bmdma != 0 {
        let mut text = [0u8; 48];
        text[..6].copy_from_slice(b"bmdma ");
        let mut n = 6usize;
        let len = hexadecimal(u64::from(port.bmdma), &mut tmp);
        text[n..n + len].copy_from_slice(&tmp[..len]);
        n += len;
        d.append(&text[..n]);
    }
    if port.irq_registered {
        d.desc_misc(port.irq);
    }
    d
}

fn pack_xfermask(pio: u32, mwdma: u32, udma: u32) -> u32 {
    (pio & 0x7f) | ((mwdma & 0x1f) << 7) | ((udma & 0xff) << 12)
}

fn line_from_array(raw: &[u8; 192]) -> ProbeLine {
    let mut len = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    if len > 0 && raw[len - 1] == b'\n' {
        len -= 1;
    }
    ProbeLine::from_slice(&raw[..len])
}

/// `piix_init_one` through host registration.  The device probe itself
/// is deliberately left to [`piix_probe_ports`], as in libata's async
/// `async_port_probe` path.
pub fn piix_probe(
    io: &mut dyn PataIo,
    dev: &PiiXDevice,
    scsi: &mut ScsiHostRegistry,
) -> Result<PiiXProbeOutput, i32> {
    let ctrl = controller(dev)?;
    let present = [
        dev.bars[0].present() && dev.bars[1].present(),
        dev.bars[2].present() && dev.bars[3].present(),
    ];
    if !present[0] && !present[1] {
        return Err(ENODEV);
    }
    if scsi.count + present[0] as usize + present[1] as usize > scsi.names.len() {
        return Err(ENOMEM);
    }

    let (rc, command) = io.cfg_read(PCI_COMMAND, 2);
    if rc != 0 {
        return Err(rc);
    }
    let rc = io.cfg_write(
        PCI_COMMAND,
        2,
        command | PCI_COMMAND_IO | PCI_COMMAND_MEMORY,
    );
    if rc != 0 {
        return Err(rc);
    }
    let (rc, saved_iocfg) = io.cfg_read(PIIX_IOCFG, 4);
    if rc != 0 {
        return Err(rc);
    }

    // `ata_pci_sff_activate_host` selects legacy mode when the
    // programming-interface bits do not describe all live channels as
    // native.  The mask uses bits 0 and 2, not adjacent bits 0 and 1.
    let mut native_mask = 0u8;
    if present[0] {
        native_mask |= 1;
    }
    if present[1] {
        native_mask |= 1 << 2;
    }
    let legacy = (dev.prog_if & native_mask) != native_mask;

    let mut out = PiiXProbeOutput::new();
    out.saved_iocfg = saved_iocfg;
    for (i, &present) in present.iter().enumerate() {
        if !present {
            continue;
        }
        let cmd_bar = dev.bars[i * 2];
        let ctl_bar = dev.bars[i * 2 + 1];
        if cmd_bar.start > u64::from(u16::MAX)
            || ctl_bar.start > u64::from(u16::MAX)
            || (cmd_bar.flags & IORESOURCE_IO) == 0
            || (ctl_bar.flags & IORESOURCE_IO) == 0
        {
            return Err(EINVAL);
        }
        let cmd = cmd_bar.start as u16;
        // This is a bitwise OR in the pinned helper, not an addition.
        let ctl = ctl_bar.start as u16 | ATA_PCI_CTL_OFS;
        let bmdma = if dev.bars[4].present() {
            let base = dev.bars[4].start + 8 * i as u64;
            if base > u64::from(u16::MAX) {
                return Err(EINVAL);
            }
            base as u16
        } else {
            0
        };
        let irq = if legacy {
            if i == 0 {
                ATA_PRIMARY_IRQ
            } else {
                ATA_SECONDARY_IRQ
            }
        } else {
            dev.irq
        };
        let cable_40 = match ctrl.cable {
            CablePolicy::FortyWire => true,
            CablePolicy::Ich => {
                let mask = if i == 0 {
                    (1 << 5) | (1 << 4)
                } else {
                    (1 << 7) | (1 << 6)
                };
                saved_iocfg & mask == 0
            }
        };
        let udma_mask = if cable_40 {
            ctrl.udma_mask & ATA_UDMA_MASK_40C
        } else {
            ctrl.udma_mask
        };
        let (mwdma_mask, udma_mask) = if bmdma == 0 {
            // `ata_bmdma_nodma`: retain PIO and remove DMA modes.
            (0, 0)
        } else {
            (ctrl.mwdma_mask, udma_mask)
        };
        out.ports[i] = PiiXPort {
            port_no: i as u32,
            cmd,
            ctl,
            bmdma,
            irq,
            irq_registered: irq != 0,
            host_no: u32::MAX,
            pio_mask: ctrl.pio_mask,
            mwdma_mask,
            udma_mask,
            cable_40,
            dummy: false,
        };
    }

    // `pci_set_master` is issued before activation/registration.
    let (rc, command) = io.cfg_read(PCI_COMMAND, 2);
    if rc != 0 {
        return Err(rc);
    }
    let rc = io.cfg_write(PCI_COMMAND, 2, command | PCI_COMMAND_MASTER);
    if rc != 0 {
        return Err(rc);
    }

    // `ata_scsi_add_hosts` precedes the per-port capability reports.
    for i in 0..2usize {
        if out.ports[i].dummy {
            continue;
        }
        let host_no = scsi.add_host(b"ata_piix")?;
        out.ports[i].host_no = host_no;
        out.push(scsi_host_line(host_no))?;
    }
    for i in 0..2usize {
        if out.ports[i].dummy {
            continue;
        }
        let port = out.ports[i];
        let desc = port_description(&port);
        let mode = crate::ata_xfer_mode_string(pack_xfermask(
            port.pio_mask,
            port.mwdma_mask,
            port.udma_mask,
        ));
        let raw = desc.info_line_with_type(mode, "PATA");
        out.push(line_from_array(&raw))?;
    }
    Ok(out)
}

/// ATA/ATAPI class values used by libata's public class numbering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PataDeviceClass {
    Unknown = 0,
    Ata = 1,
    Atapi = 3,
    None = 11,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PiiXDeviceState {
    pub class: PataDeviceClass,
    pub present: bool,
    pub identify: [u8; 512],
}

impl PiiXDeviceState {
    const fn empty() -> Self {
        Self {
            class: PataDeviceClass::None,
            present: false,
            identify: [0; 512],
        }
    }
}

pub struct PiiXDeviceProbe {
    /// Indexed by `[port][device]`.
    pub devices: [[PiiXDeviceState; 2]; 2],
    pub lines: [Option<ProbeLine>; 16],
    pub n_lines: usize,
}

impl PiiXDeviceProbe {
    pub const fn new() -> Self {
        Self {
            devices: [[PiiXDeviceState::empty(); 2]; 2],
            lines: [None; 16],
            n_lines: 0,
        }
    }

    fn push(&mut self, line: ProbeLine) -> Result<(), i32> {
        if self.n_lines >= self.lines.len() {
            return Err(ENOMEM);
        }
        self.lines[self.n_lines] = Some(line);
        self.n_lines += 1;
        Ok(())
    }

    pub fn line(&self, i: usize) -> Option<ProbeLine> {
        self.lines.get(i).copied().flatten()
    }
}

impl Default for PiiXDeviceProbe {
    fn default() -> Self {
        Self::new()
    }
}

fn pause(io: &mut dyn PataIo, port: &PiiXPort) {
    // `ata_sff_sync` reads the alternate-status register; `ata_sff_pause`
    // then waits 400 ns.  The live backend rounds this to a safe delay.
    let _ = io.in8(port.ctl);
    io.ndelay(400);
}

fn select_device(io: &mut dyn PataIo, port: &PiiXPort, device: u8) {
    let value = ATA_DEVICE_OBS | if device == 0 { 0 } else { ATA_DEV1 };
    io.out8(port.cmd + ATA_REG_DEVICE, value);
    pause(io, port);
}

fn wait_not_busy(io: &mut dyn PataIo, port: &PiiXPort, max_polls: u32) -> Result<u8, i32> {
    for _ in 0..max_polls {
        let status = io.in8(port.cmd + ATA_REG_STATUS);
        if status == 0xff {
            return Err(ENODEV);
        }
        if status & ATA_BUSY == 0 {
            return Ok(status);
        }
        io.udelay(1);
    }
    Err(ETIMEDOUT)
}

fn devchk(io: &mut dyn PataIo, port: &PiiXPort, device: u8) -> bool {
    select_device(io, port, device);
    io.out8(port.cmd + ATA_REG_NSECT, 0x55);
    io.out8(port.cmd + ATA_REG_LBAL, 0xaa);
    io.out8(port.cmd + ATA_REG_NSECT, 0xaa);
    io.out8(port.cmd + ATA_REG_LBAL, 0x55);
    io.out8(port.cmd + ATA_REG_NSECT, 0x55);
    io.out8(port.cmd + ATA_REG_LBAL, 0xaa);
    io.in8(port.cmd + ATA_REG_NSECT) == 0x55 && io.in8(port.cmd + ATA_REG_LBAL) == 0xaa
}

fn classify(
    io: &mut dyn PataIo,
    port: &PiiXPort,
    device: u8,
    present: bool,
) -> (PataDeviceClass, u8, bool) {
    select_device(io, port, device);
    let status = io.in8(port.cmd + ATA_REG_STATUS);
    let error = io.in8(port.cmd + ATA_REG_ERROR);
    let _nsect = io.in8(port.cmd + ATA_REG_NSECT);
    let _lbal = io.in8(port.cmd + ATA_REG_LBAL);
    let lbam = io.in8(port.cmd + ATA_REG_LBAM);
    let lbah = io.in8(port.cmd + ATA_REG_LBAH);
    let diagnostic = error == 0;
    if !(error == 0 || error == 1 || (device == 0 && error == 0x81)) {
        return (PataDeviceClass::None, error, false);
    }
    let raw_class = if lbam == 0 && lbah == 0 {
        PataDeviceClass::Ata
    } else if lbam == 0x14 && lbah == 0xeb {
        PataDeviceClass::Atapi
    } else {
        PataDeviceClass::Unknown
    };
    let mut class = raw_class;
    if class == PataDeviceClass::Unknown {
        if present && diagnostic {
            class = PataDeviceClass::Ata;
        } else {
            class = PataDeviceClass::None;
        }
    }
    if class == PataDeviceClass::Ata && status == 0 {
        class = PataDeviceClass::None;
    }
    (class, error, raw_class == PataDeviceClass::Unknown)
}

struct ResetOutcome {
    classes: [PataDeviceClass; 2],
    present: [bool; 2],
    unknown: [bool; 2],
}

fn software_reset(
    io: &mut dyn PataIo,
    port: &PiiXPort,
    max_polls: u32,
) -> Result<ResetOutcome, i32> {
    let present = [devchk(io, port, 0), devchk(io, port, 1)];
    select_device(io, port, 0);
    io.out8(port.ctl, ATA_DEVCTL_OBS);
    io.udelay(20);
    io.out8(port.ctl, ATA_DEVCTL_OBS | ATA_SRST);
    io.udelay(20);
    io.out8(port.ctl, ATA_DEVCTL_OBS);
    io.sleep_ms(150);
    // A missing master is a valid empty PATA channel.  Other readiness
    // failures remain visible to the caller.
    match wait_not_busy(io, port, max_polls) {
        Ok(_) | Err(ENODEV) => {}
        Err(e) => return Err(e),
    }
    let (class0, error0, unknown0) = classify(io, port, 0, present[0]);
    let (class1, unknown1) = if error0 != 0x81 {
        let (class, _, unknown) = classify(io, port, 1, present[1]);
        (class, unknown)
    } else {
        (PataDeviceClass::None, false)
    };
    // Postreset leaves the device control register at its normal value;
    // polling commands below assert NIEN only while they own the channel.
    io.out8(port.ctl, ATA_DEVCTL_OBS);
    Ok(ResetOutcome {
        classes: [class0, class1],
        present,
        unknown: [unknown0, unknown1],
    })
}

fn load_taskfile(
    io: &mut dyn PataIo,
    port: &PiiXPort,
    device: u8,
    command: u8,
    byte_count: Option<(u8, u8)>,
    max_polls: u32,
) -> Result<(), i32> {
    select_device(io, port, device);
    wait_not_busy(io, port, max_polls)?;
    io.out8(port.ctl, ATA_DEVCTL_OBS | ATA_NIEN);
    io.out8(port.cmd + ATA_REG_ERROR, 0); // feature
    io.out8(port.cmd + ATA_REG_NSECT, 0);
    io.out8(port.cmd + ATA_REG_LBAL, 0);
    let (lbam, lbah) = byte_count.unwrap_or((0, 0));
    io.out8(port.cmd + ATA_REG_LBAM, lbam);
    io.out8(port.cmd + ATA_REG_LBAH, lbah);
    io.out8(
        port.cmd + ATA_REG_DEVICE,
        ATA_DEVICE_OBS | if device == 0 { 0 } else { ATA_DEV1 },
    );
    pause(io, port);
    io.out8(port.cmd + ATA_REG_COMMAND, command);
    pause(io, port);
    Ok(())
}

fn read_data32(
    io: &mut dyn PataIo,
    port: &PiiXPort,
    out: &mut [u8],
    offset: &mut usize,
) -> Result<(), i32> {
    let remaining = out.len() - *offset;
    if remaining == 0 {
        return Ok(());
    }
    let count = remaining.min(4);
    match count {
        4 | 3 => {
            let value = io.in32(port.cmd + ATA_REG_DATA);
            out[*offset..*offset + count].copy_from_slice(&value.to_le_bytes()[..count]);
        }
        2 | 1 => {
            let value = io.in16(port.cmd + ATA_REG_DATA);
            out[*offset..*offset + count].copy_from_slice(&value.to_le_bytes()[..count]);
        }
        _ => return Err(EINVAL),
    }
    *offset += count;
    Ok(())
}

fn write_data32(io: &mut dyn PataIo, port: &PiiXPort, data: &[u8]) -> Result<(), i32> {
    let mut offset = 0usize;
    while offset < data.len() {
        let count = (data.len() - offset).min(4);
        let mut padded = [0u8; 4];
        padded[..count].copy_from_slice(&data[offset..offset + count]);
        match count {
            4 | 3 => io.out32(port.cmd + ATA_REG_DATA, u32::from_le_bytes(padded)),
            2 | 1 => io.out16(
                port.cmd + ATA_REG_DATA,
                u16::from_le_bytes([padded[0], padded[1]]),
            ),
            _ => return Err(EINVAL),
        }
        offset += count;
    }
    pause(io, port);
    Ok(())
}

fn identify(
    io: &mut dyn PataIo,
    port: &PiiXPort,
    device: u8,
    class: PataDeviceClass,
    max_polls: u32,
) -> Result<[u8; 512], i32> {
    let command = match class {
        PataDeviceClass::Ata => ATA_CMD_ID_ATA,
        PataDeviceClass::Atapi => ATA_CMD_ID_ATAPI,
        _ => return Err(ENODEV),
    };
    load_taskfile(io, port, device, command, None, max_polls)?;
    let mut out = [0u8; 512];
    let mut offset = 0usize;
    for _ in 0..max_polls {
        let status = io.in8(port.cmd + ATA_REG_STATUS);
        if status & ATA_BUSY != 0 {
            io.udelay(1);
            continue;
        }
        if status & (ATA_ERR | ATA_DF) != 0 {
            return Err(EIO);
        }
        if status & ATA_DRQ != 0 {
            while offset < out.len() {
                read_data32(io, port, &mut out, &mut offset)?;
            }
            let final_status = wait_not_busy(io, port, max_polls)?;
            if final_status & (ATA_ERR | ATA_DF) != 0 {
                return Err(EIO);
            }
            return Ok(out);
        }
        return Err(EIO);
    }
    Err(ETIMEDOUT)
}

fn configure_identify(data: &[u8; 512], port: &PiiXPort) -> IdentifyData {
    let mut id = crate::parse_identify(data);
    // PATA cable types are not SATA bridge cables.  Intersect the
    // device mask with the actual host masks; do not apply the AHCI
    // bridge-limits rule here.
    id.configured_mask =
        id.xfer_mask & pack_xfermask(port.pio_mask, port.mwdma_mask, port.udma_mask);
    id.knobble = false;
    id
}

/// Reset and identify the devices on prepared PIIX channels.  Boot probing
/// is quiet after the initial identification line; a software reset does
/// not set `ATA_EHI_DID_HARDRESET`, so no `configured for` line is emitted.
pub fn piix_probe_ports(
    io: &mut dyn PataIo,
    ports: &[PiiXPort; 2],
    max_polls: u32,
) -> Result<PiiXDeviceProbe, i32> {
    let mut out = PiiXDeviceProbe::new();
    for (port_no, &port) in ports.iter().enumerate() {
        if port.dummy {
            continue;
        }
        let ResetOutcome {
            classes,
            present,
            unknown,
        } = software_reset(io, &port, max_polls)?;
        for &is_unknown in unknown.iter() {
            if is_unknown {
                out.push(unknown_device_line(port.port_no))?;
            }
        }
        for device in 0..2u8 {
            let class = classes[device as usize];
            let mut state = PiiXDeviceState::empty();
            state.class = class;
            state.present = present[device as usize] && class != PataDeviceClass::None;
            if class == PataDeviceClass::Ata || class == PataDeviceClass::Atapi {
                state.identify = identify(io, &port, device, class, max_polls)?;
                let id = configure_identify(&state.identify, &port);
                let lines = crate::ata_dev_info_lines(port.port_no, &id);
                out.push(lines[0])?;
                if id.knobble {
                    out.push(lines[1])?;
                }
                // `ata_dev_set_mode` is quiet for this boot soft reset;
                // lines[2] is intentionally not emitted.
            }
            out.devices[port_no][device as usize] = state;
        }
    }
    Ok(out)
}

/// Issue one ATAPI PACKET command over PIO.  The returned buffer is
/// zero-padded; callers use `transfer_len` bytes (an odd request is rounded
/// up on the wire as required by `atapi_xlat`).
pub fn piix_atapi_command(
    io: &mut dyn PataIo,
    port: &PiiXPort,
    device: u8,
    cdb: &[u8; 12],
    transfer_len: usize,
    max_polls: u32,
) -> Result<[u8; 256], i32> {
    if transfer_len > 256 || device > 1 || port.dummy {
        return Err(EINVAL);
    }
    let wire_len = if transfer_len & 1 != 0 {
        transfer_len + 1
    } else {
        transfer_len
    };
    if wire_len > 256 {
        return Err(EINVAL);
    }
    let byte_count = wire_len as u16;
    load_taskfile(
        io,
        port,
        device,
        ATA_CMD_PACKET,
        Some((byte_count as u8, (byte_count >> 8) as u8)),
        max_polls,
    )?;
    // Wait for the device to request the CDB.
    let mut status = 0u8;
    let mut ready = false;
    for _ in 0..max_polls {
        status = io.in8(port.cmd + ATA_REG_STATUS);
        if status & ATA_BUSY != 0 {
            io.udelay(1);
            continue;
        }
        if status & (ATA_ERR | ATA_DF) != 0 {
            return Err(EIO);
        }
        if status & ATA_DRQ != 0 {
            ready = true;
            break;
        }
        if wire_len == 0 {
            return Ok([0u8; 256]);
        }
        return Err(EIO);
    }
    if !ready {
        return Err(ETIMEDOUT);
    }
    write_data32(io, port, cdb)?;

    let mut out = [0u8; 256];
    let mut transferred = 0usize;
    while transferred < wire_len {
        let mut got_status = false;
        for _ in 0..max_polls {
            status = io.in8(port.cmd + ATA_REG_STATUS);
            if status & ATA_BUSY != 0 {
                io.udelay(1);
                continue;
            }
            got_status = true;
            break;
        }
        if !got_status {
            return Err(ETIMEDOUT);
        }
        if status & (ATA_ERR | ATA_DF) != 0 {
            return Err(EIO);
        }
        if status & ATA_DRQ == 0 {
            if transferred == 0 {
                return Err(EIO);
            }
            // `scsi_execute_cmd` zero-filled the request buffer before
            // PACKET.  A device may return a short response and finish
            // with DRQ clear; the untouched tail remains zero.
            break;
        }
        // Read the ATAPI interrupt-reason and byte-count registers after
        // the status read (which also clears the INTRQ latch).
        let reason = io.in8(port.cmd + ATA_REG_NSECT);
        let count = u16::from(io.in8(port.cmd + ATA_REG_LBAM))
            | (u16::from(io.in8(port.cmd + ATA_REG_LBAH)) << 8);
        if reason & 1 != 0 || count == 0 || count as usize > wire_len - transferred {
            return Err(EIO);
        }
        // ATAPI_IO=0 means device-to-host for a read command.  All
        // callers in this boot path are reads; reject a direction change.
        if reason & 2 == 0 {
            return Err(EIO);
        }
        let mut chunk = [0u8; 256];
        let mut offset = 0usize;
        while offset < count as usize {
            read_data32(io, port, &mut chunk[..count as usize], &mut offset)?;
        }
        let take = count as usize;
        if transferred + take > out.len() {
            return Err(EIO);
        }
        out[transferred..transferred + take].copy_from_slice(&chunk[..take]);
        transferred += take;
        pause(io, port);
    }
    // Drain the final non-data status and preserve device errors.
    let final_status = wait_not_busy(io, port, max_polls)?;
    if final_status & (ATA_ERR | ATA_DF) != 0 {
        return Err(EIO);
    }
    Ok(out)
}
