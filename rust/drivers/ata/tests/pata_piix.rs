use drivers_ata::*;

const PRIMARY: u16 = 0x1f0;
const SECONDARY: u16 = 0x170;

struct Channel {
    selected: usize,
    shadow: [[u8; 8]; 2],
    present: [bool; 2],
    identify: [[u8; 512]; 2],
    data: Vec<u8>,
    data_pos: usize,
    identify_active: bool,
    packet_active: bool,
    expect_cdb: bool,
    cdb: Vec<u8>,
}

impl Channel {
    fn new(present: [bool; 2]) -> Self {
        Self {
            selected: 0,
            shadow: [[0; 8]; 2],
            present,
            identify: [[0; 512]; 2],
            data: Vec::new(),
            data_pos: 0,
            identify_active: false,
            packet_active: false,
            expect_cdb: false,
            cdb: Vec::new(),
        }
    }

    fn reset(&mut self) {
        for device in 0..2 {
            if self.present[device] {
                self.shadow[device][1] = 1;
                self.shadow[device][4] = 0x14;
                self.shadow[device][5] = 0xeb;
                self.shadow[device][7] = 0x40;
            } else {
                self.shadow[device][1] = 1;
                // The empty primary reports an ATA/no-status signature;
                // the empty secondary slave has an unknown signature.
                if self.present[0] {
                    self.shadow[device][4] = 0x55;
                    self.shadow[device][5] = 0xaa;
                } else {
                    self.shadow[device][4] = 0;
                    self.shadow[device][5] = 0;
                }
                self.shadow[device][7] = 0;
            }
        }
        self.selected = 0;
        self.identify_active = false;
        self.packet_active = false;
        self.expect_cdb = false;
        self.data.clear();
        self.data_pos = 0;
    }

    fn finish_if_done(&mut self) {
        if self.identify_active && self.data_pos >= 512 {
            self.identify_active = false;
            self.shadow[self.selected][7] = 0x40;
            self.shadow[self.selected][1] = 0;
        }
        if self.packet_active && self.data_pos >= self.data.len() {
            self.packet_active = false;
            self.shadow[self.selected][7] = 0x40;
            self.shadow[self.selected][1] = 0;
        }
    }

    fn start_packet(&mut self) {
        let inquiry = self.cdb.first() == Some(&SCSI_OP_INQUIRY);
        let mode_sense = self.cdb.first() == Some(&SCSI_OP_MODE_SENSE_10);
        self.data = if inquiry {
            inquiry_response()
        } else if mode_sense {
            mode_sense_response()
        } else {
            self.shadow[self.selected][1] = 0x04;
            self.shadow[self.selected][7] = ATA_ERR;
            return;
        };
        self.data_pos = 0;
        self.packet_active = true;
        self.shadow[self.selected][7] = 0x48;
        self.shadow[self.selected][1] = 0;
    }
}

struct FakePata {
    command: u32,
    iocfg: u32,
    channels: [Channel; 2],
}

impl FakePata {
    fn new() -> Self {
        let mut secondary = Channel::new([true, false]);
        secondary.identify[0] = identify_response();
        Self {
            command: 0,
            iocfg: 0,
            channels: [Channel::new([false, false]), secondary],
        }
    }

    fn channel_mut(&mut self, port: u16) -> Option<&mut Channel> {
        match port {
            PRIMARY..=0x1f7 => Some(&mut self.channels[0]),
            SECONDARY..=0x177 => Some(&mut self.channels[1]),
            _ => None,
        }
    }
}

impl PataIo for FakePata {
    fn cfg_read(&mut self, reg: u32, _len: u8) -> (i32, u32) {
        match reg {
            PCI_COMMAND => (0, self.command),
            PIIX_IOCFG => (0, self.iocfg),
            _ => (0, 0),
        }
    }

    fn cfg_write(&mut self, reg: u32, _len: u8, val: u32) -> i32 {
        if reg == PCI_COMMAND {
            self.command = val;
        }
        0
    }

    fn in8(&mut self, port: u16) -> u8 {
        if port == 0x3f6 || port == 0x376 {
            return 0;
        }
        let Some(channel) = self.channel_mut(port) else {
            return 0xff;
        };
        let base = if (PRIMARY..=0x1f7).contains(&port) {
            PRIMARY
        } else {
            SECONDARY
        };
        let offset = (port - base) as usize;
        if offset > 7 {
            return 0xff;
        }
        if !channel.present[channel.selected] && (offset == 2 || offset == 3) {
            return 0xff;
        }
        channel.finish_if_done();
        if channel.packet_active && (offset == 2 || offset == 4 || offset == 5) {
            let remaining = channel.data.len() - channel.data_pos;
            return match offset {
                2 => 2, // ATAPI_IO=1, COD=0: data to host
                4 => remaining as u8,
                5 => (remaining >> 8) as u8,
                _ => unreachable!(),
            };
        }
        channel.shadow[channel.selected][offset]
    }

    fn out8(&mut self, port: u16, val: u8) {
        if port == 0x3f6 || port == 0x376 {
            if val & ATA_SRST != 0 {
                let channel = if port == 0x3f6 {
                    &mut self.channels[0]
                } else {
                    &mut self.channels[1]
                };
                channel.reset();
            }
            return;
        }
        let Some(channel) = self.channel_mut(port) else {
            return;
        };
        let base = if (PRIMARY..=0x1f7).contains(&port) {
            PRIMARY
        } else {
            SECONDARY
        };
        let offset = (port - base) as usize;
        if offset > 7 {
            return;
        }
        if offset == 6 {
            channel.selected = usize::from(val & ATA_DEV1 != 0);
        }
        channel.shadow[channel.selected][offset] = val;
        if offset == 7 {
            match val {
                ATA_CMD_ID_ATA | ATA_CMD_ID_ATAPI => {
                    channel.data = channel.identify[channel.selected].to_vec();
                    channel.data_pos = 0;
                    channel.identify_active = true;
                    channel.shadow[channel.selected][7] = 0x48;
                    channel.shadow[channel.selected][1] = 0;
                }
                ATA_CMD_PACKET => {
                    channel.cdb.clear();
                    channel.expect_cdb = true;
                    channel.shadow[channel.selected][7] = 0x48;
                }
                _ => {
                    channel.shadow[channel.selected][1] = 0x04;
                    channel.shadow[channel.selected][7] = ATA_ERR;
                }
            }
        }
    }

    fn in16(&mut self, port: u16) -> u16 {
        let Some(channel) = self.channel_mut(port) else {
            return 0xffff;
        };
        if !channel.identify_active && !channel.packet_active {
            return 0;
        }
        let mut bytes = [0u8; 2];
        for (i, byte) in bytes.iter_mut().enumerate() {
            if channel.data_pos + i < channel.data.len() {
                *byte = channel.data[channel.data_pos + i];
            }
        }
        channel.data_pos = (channel.data_pos + 2).min(channel.data.len());
        channel.finish_if_done();
        u16::from_le_bytes(bytes)
    }

    fn out16(&mut self, port: u16, val: u16) {
        let Some(channel) = self.channel_mut(port) else {
            return;
        };
        if !channel.expect_cdb {
            return;
        }
        channel.cdb.extend_from_slice(&val.to_le_bytes());
        if channel.cdb.len() == 12 {
            channel.expect_cdb = false;
            channel.start_packet();
        }
    }

    fn in32(&mut self, port: u16) -> u32 {
        let Some(channel) = self.channel_mut(port) else {
            return 0xffff_ffff;
        };
        if !channel.identify_active && !channel.packet_active {
            return 0;
        }
        let mut bytes = [0u8; 4];
        for (i, byte) in bytes.iter_mut().enumerate() {
            if channel.data_pos + i < channel.data.len() {
                *byte = channel.data[channel.data_pos + i];
            }
        }
        channel.data_pos = (channel.data_pos + 4).min(channel.data.len());
        channel.finish_if_done();
        u32::from_le_bytes(bytes)
    }

    fn out32(&mut self, port: u16, val: u32) {
        let Some(channel) = self.channel_mut(port) else {
            return;
        };
        if !channel.expect_cdb {
            return;
        }
        channel.cdb.extend_from_slice(&val.to_le_bytes());
        if channel.cdb.len() == 12 {
            channel.expect_cdb = false;
            channel.start_packet();
        }
    }

    fn udelay(&mut self, _us: u32) {}
    fn ndelay(&mut self, _ns: u32) {}
    fn sleep_ms(&mut self, _ms: u32) {}
}

fn piix_device() -> PiiXDevice {
    PiiXDevice {
        vendor: 0x8086,
        device: 0x7010,
        class: 0x0101,
        prog_if: 0x80,
        bus: 0,
        devfn: 0x09,
        irq: 0,
        bars: [
            PataBar::new(0x1f0, 8, 0x0000_0100),
            PataBar::new(0x3f6, 1, 0x0000_0100),
            PataBar::new(0x170, 8, 0x0000_0100),
            PataBar::new(0x376, 1, 0x0000_0100),
            PataBar::new(0xc040, 16, 0x0000_0100),
        ],
    }
}

fn put_word(data: &mut [u8; 512], index: usize, value: u16) {
    data[index * 2..index * 2 + 2].copy_from_slice(&value.to_le_bytes());
}

fn identify_response() -> [u8; 512] {
    let mut data = [0u8; 512];
    put_word(&mut data, 0, 0x0080);
    let mut model = [b' '; 40];
    model[..12].copy_from_slice(b"QEMU DVD-ROM");
    for i in 0..20 {
        put_word(
            &mut data,
            27 + i,
            u16::from_be_bytes([model[i * 2], model[i * 2 + 1]]),
        );
    }
    let firmware = *b"2.5+    ";
    for i in 0..4 {
        put_word(
            &mut data,
            23 + i,
            u16::from_be_bytes([firmware[i * 2], firmware[i * 2 + 1]]),
        );
    }
    put_word(&mut data, 53, 0b110);
    put_word(&mut data, 64, 0);
    put_word(&mut data, 88, 1 << 5);
    data
}

fn inquiry_response() -> Vec<u8> {
    let mut data = vec![0u8; 36];
    data[0] = 5;
    data[1] = 0x80;
    data[2] = 0;
    data[3] = 0x21;
    data[4] = 0x1f;
    data[8..16].copy_from_slice(b"QEMU    ");
    data[16..32].copy_from_slice(b"QEMU DVD-ROM    ");
    data[32..36].copy_from_slice(b"2.5+");
    data
}

fn mode_sense_response() -> Vec<u8> {
    let mut data = [0u8; 128];
    data[1] = 28;
    data[8 + 2] = 0x3b;
    data[8 + 4] = 0x71;
    data[8 + 6] = 0x21;
    data[8 + 8] = 0x02;
    data[8 + 9] = 0xc0;
    data[8 + 14] = 0x02;
    data[8 + 15] = 0xc0;
    data[..30].to_vec()
}

fn lines(output: &PiiXProbeOutput) -> Vec<Vec<u8>> {
    (0..output.n_lines)
        .map(|i| output.line(i).unwrap().as_slice().to_vec())
        .collect()
}

#[test]
fn piix3_registration_uses_live_bars_and_legacy_irqs() {
    let mut io = FakePata::new();
    let mut scsi = ScsiHostRegistry::new();
    let output = piix_probe(&mut io, &piix_device(), &mut scsi).unwrap();
    assert_eq!(
        io.command & (PCI_COMMAND_IO | PCI_COMMAND_MEMORY | PCI_COMMAND_MASTER),
        7
    );
    assert_eq!(output.n_lines, 4);
    assert_eq!(
        lines(&output),
        vec![
            b"scsi host0: ata_piix".to_vec(),
            b"scsi host1: ata_piix".to_vec(),
            b"ata1: PATA max MWDMA2 cmd 0x1f0 ctl 0x3f6 bmdma 0xc040 irq 14 lpm-pol 0".to_vec(),
            b"ata2: PATA max MWDMA2 cmd 0x170 ctl 0x376 bmdma 0xc048 irq 15 lpm-pol 0".to_vec(),
        ]
    );
    assert_eq!(output.ports[0].cmd, PRIMARY);
    assert_eq!(output.ports[0].ctl, 0x3f6);
    assert_eq!(output.ports[0].bmdma, 0xc040);
    assert_eq!(output.ports[0].irq, 14);
    assert_eq!(output.ports[1].cmd, SECONDARY);
    assert_eq!(output.ports[1].ctl, 0x376);
    assert_eq!(output.ports[1].bmdma, 0xc048);
    assert_eq!(output.ports[1].irq, 15);
    assert_eq!(output.ports[0].host_no, 0);
    assert_eq!(output.ports[1].host_no, 1);
}

#[test]
fn piix3_identify_and_packet_are_device_driven() {
    let mut io = FakePata::new();
    let mut scsi = ScsiHostRegistry::new();
    let registration = piix_probe(&mut io, &piix_device(), &mut scsi).unwrap();
    let probe = piix_probe_ports(&mut io, &registration.ports, 100).unwrap();
    assert_eq!(probe.devices[0][0].class, PataDeviceClass::None);
    assert_eq!(probe.devices[1][0].class, PataDeviceClass::Atapi);
    assert_eq!(probe.devices[1][1].class, PataDeviceClass::None);
    assert_eq!(probe.devices[1][0].identify, identify_response());
    assert_eq!(probe.n_lines, 2);
    assert_eq!(
        probe.line(0).unwrap().as_slice(),
        b"ata2: found unknown device (class 0)"
    );
    assert_eq!(
        probe.line(1).unwrap().as_slice(),
        b"ata2.00: ATAPI: QEMU DVD-ROM, 2.5+, max UDMA/100"
    );

    let mut cdb = [0u8; 12];
    cdb[0] = SCSI_OP_INQUIRY;
    cdb[4] = 36;
    let response = piix_atapi_command(&mut io, &registration.ports[1], 0, &cdb, 36, 100).unwrap();
    let mut response = response;
    atapi_fixup_inquiry(&mut response[..36], &cdb);
    let mut expected = inquiry_response();
    expected[2] = 5;
    expected[3] = 0x32;
    assert_eq!(&response[..36], expected.as_slice());
    let parsed = parse_inquiry(&response).unwrap();
    assert_eq!(parsed.ansi, 5);
    assert!(!parsed.ccs);

    let mut cdb = [0u8; 12];
    cdb[0] = SCSI_OP_MODE_SENSE_10;
    cdb[2] = 0x2a;
    cdb[8] = 128;
    let response = piix_atapi_command(&mut io, &registration.ports[1], 0, &cdb, 128, 100).unwrap();
    let expected = mode_sense_response();
    assert_eq!(&response[..expected.len()], expected.as_slice());
    assert!(response[expected.len()..].iter().all(|&byte| byte == 0));
    let line = sr_drive_status_line(1, 0, 0, 0, &response).unwrap();
    assert_eq!(
        line.as_slice(),
        b"sr 1:0:0:0: [sr0] scsi3-mmc drive: 4x/4x cd/rw xa/form2 tray"
    );
}

#[test]
fn unsupported_controller_fails_before_pci_mutation() {
    let mut io = FakePata::new();
    let mut dev = piix_device();
    dev.device = 0x2652;
    let mut scsi = ScsiHostRegistry::new();
    assert_eq!(
        piix_probe(&mut io, &dev, &mut scsi).err(),
        Some(PATA_EOPNOTSUPP)
    );
    assert_eq!(io.command, 0);
    assert_eq!(scsi.count, 0);
}

#[test]
fn missing_bars_are_not_a_successful_host() {
    let mut io = FakePata::new();
    let mut dev = piix_device();
    dev.bars = [PataBar::ZERO; 5];
    let mut scsi = ScsiHostRegistry::new();
    assert_eq!(piix_probe(&mut io, &dev, &mut scsi).err(), Some(ENODEV));
    assert_eq!(io.command, 0);
}
