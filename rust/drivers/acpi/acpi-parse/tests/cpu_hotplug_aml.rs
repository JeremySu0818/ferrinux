//! QEMU CPU-hotplug AML execution over a host PRES register model.
//!
//! The fixture is the live DSDT, not a hand-written CSCN lookalike. The
//! model implements QEMU's selector/command/data and event-bit semantics;
//! notifications are recorded so the test can verify deferred dispatch.

use acpi_parse::aml::{self, Namespace};
use acpi_parse::exec::{self, ArgVal, RegionOps, SysIoField};
use acpi_parse::{AcpiErr, AcpiResult};

const BASE: u64 = 0xcd8;

#[derive(Clone, Copy)]
struct Cpu {
    present: bool,
    inserting: bool,
    removing: bool,
    fw_remove: bool,
    arch_id: u64,
    ost_event: u32,
    ost_status: u32,
}

struct Pres {
    cpus: [Cpu; 4],
    selector: usize,
    command: u8,
    locked: bool,
    expire_loop: bool,
    notes: Vec<(String, u64)>,
    ost: Vec<(usize, u32, u32)>,
}

impl Pres {
    fn new() -> Self {
        Self {
            cpus: [Cpu {
                present: true,
                inserting: false,
                removing: false,
                fw_remove: false,
                arch_id: 0,
                ost_event: 0,
                ost_status: 0,
            }; 4],
            selector: 0,
            command: 0,
            locked: false,
            expire_loop: false,
            notes: Vec::new(),
            ost: Vec::new(),
        }
    }

    fn flags(&self) -> u64 {
        let c = &self.cpus[self.selector];
        u64::from(c.present)
            | if c.inserting { 2 } else { 0 }
            | if c.removing { 4 } else { 0 }
            | if c.fw_remove { 16 } else { 0 }
    }

    fn raw(&self, offset: u64) -> u64 {
        match offset {
            0 => self.selector as u64,
            4 => self.flags(),
            8 => match self.command {
                0 => self.selector as u64,
                3 => self.cpus[self.selector].arch_id,
                _ => 0,
            },
            _ => 0,
        }
    }

    fn select_next(&mut self) {
        let start = self.selector;
        let mut iter = start;
        loop {
            let c = &self.cpus[iter];
            if c.inserting || c.removing || c.fw_remove {
                self.selector = iter;
                return;
            }
            iter = if iter + 1 < self.cpus.len() {
                iter + 1
            } else {
                0
            };
            if iter == start {
                return;
            }
        }
    }

    fn check_addr(field: SysIoField) -> AcpiResult<usize> {
        if field.addr < BASE || field.addr + u64::from(field.access_bits) / 8 > BASE + 12 {
            return Err(AcpiErr::AmlUnsupportedRegion);
        }
        if !matches!(field.access_bits, 8 | 16 | 32)
            || field.bits == 0
            || field.bits > field.access_bits
        {
            return Err(AcpiErr::AmlUnsupportedRegion);
        }
        Ok((field.addr - BASE) as usize)
    }
}

impl RegionOps for Pres {
    fn pci_cfg_read(&mut self, _: &[u32], _: u64, _: u8) -> AcpiResult<u64> {
        Err(AcpiErr::AmlUnsupportedRegion)
    }

    fn pci_cfg_write(&mut self, _: &[u32], _: u64, _: u8, _: u64) -> AcpiResult<()> {
        Err(AcpiErr::AmlUnsupportedRegion)
    }

    fn sys_io_read(&mut self, field: SysIoField) -> AcpiResult<u64> {
        let offset = Self::check_addr(field)?;
        let raw = self.raw(offset as u64);
        let mask = if field.bits == 64 {
            u64::MAX
        } else {
            (1u64 << field.bits) - 1
        };
        Ok((raw >> field.bit_offset) & mask)
    }

    fn sys_io_write(&mut self, field: SysIoField, value: u64) -> AcpiResult<()> {
        let offset = Self::check_addr(field)?;
        let old = self.raw(offset as u64);
        let mask = if field.bits == 64 {
            u64::MAX
        } else {
            (1u64 << field.bits) - 1
        };
        let new = if field.bit_offset == 0 && field.bits == field.access_bits {
            value
        } else {
            (old & !(mask << field.bit_offset)) | ((value & mask) << field.bit_offset)
        };
        match offset {
            0 => self.selector = new as usize,
            4 => {
                let c = &mut self.cpus[self.selector];
                if new & 2 != 0 {
                    c.inserting = false;
                } else if new & 4 != 0 {
                    c.removing = false;
                } else if new & 8 != 0 {
                    // Online eject is deliberately unsupported here. The
                    // payload permits it only after a real offline walk.
                    return Err(AcpiErr::AmlUnsupportedRegion);
                } else if new & 16 != 0 {
                    c.fw_remove = true;
                }
            }
            5 => {
                if new < 4 {
                    self.command = new as u8;
                    if self.command == 0 {
                        self.select_next();
                    }
                }
            }
            8 => match self.command {
                1 => self.cpus[self.selector].ost_event = new as u32,
                2 => {
                    self.cpus[self.selector].ost_status = new as u32;
                    self.ost.push((
                        self.selector,
                        self.cpus[self.selector].ost_event,
                        new as u32,
                    ));
                }
                _ => {}
            },
            _ => return Err(AcpiErr::AmlUnsupportedRegion),
        }
        Ok(())
    }

    fn acquire(&mut self, path: &str, _: u64) -> AcpiResult<()> {
        if path != "_SB_.PCI0.PRES.CPLK" || self.locked {
            return Err(AcpiErr::AmlBadParameter);
        }
        self.locked = true;
        Ok(())
    }

    fn release(&mut self, path: &str) -> AcpiResult<()> {
        if path != "_SB_.PCI0.PRES.CPLK" || !self.locked {
            return Err(AcpiErr::AmlBadParameter);
        }
        self.locked = false;
        Ok(())
    }

    fn notify(&mut self, path: &str, value: u64) -> AcpiResult<()> {
        self.notes.push((path.to_string(), value));
        Ok(())
    }

    fn release_all(&mut self) -> AcpiResult<()> {
        self.locked = false;
        Ok(())
    }

    fn loop_start(&mut self) -> Option<u64> {
        Some(0)
    }

    fn loop_expired(&mut self, _start: Option<u64>) -> bool {
        self.expire_loop
    }
}

fn fixture_ns() -> Namespace<'static> {
    let t: &'static [u8] = Box::leak(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../../tests/fixtures/acpi/dsdt-2048.aml"
        ))
        .to_vec()
        .into_boxed_slice(),
    );
    let mut ns = Namespace::new();
    aml::parse_namespace(&t[36..], t[8], &mut ns).expect("parse");
    ns
}

fn eval_sta_image(image: &[u8], out: &mut [u8]) -> AcpiResult<exec::OutVal> {
    let mut ns = Namespace::new();
    aml::parse_namespace(image, 1, &mut ns).unwrap();
    let method = ns.find("_STA").unwrap();
    exec::eval_method_with(method, &mut [], &ns, &mut exec::NoRegionOps, out)
}

#[test]
fn cpu_scan_reads_pres_and_defers_notification() {
    let ns = fixture_ns();
    let method = ns.find("_GPE._E02").unwrap();
    let mut pres = Pres::new();
    pres.cpus[1].removing = true;

    assert!(exec::eval_method_gpe(method, &ns, &mut pres).is_ok());
    assert!(!pres.locked);
    assert!(!pres.cpus[1].removing);
    assert!(pres
        .notes
        .iter()
        .any(|(path, value)| path == "_SB_.CPUS.C001" && *value == 3));
}

#[test]
fn ost_writes_event_and_status_with_empty_buffer() {
    let ns = fixture_ns();
    let method = ns.find("_SB_.CPUS.C001._OST").unwrap();
    let mut pres = Pres::new();
    let mut empty = [];
    let mut args = [ArgVal::Int(3), ArgVal::Int(132), ArgVal::Buf(&mut empty)];

    assert!(exec::eval_method_invoke(method, &mut args, &ns, &mut pres).is_ok());
    assert!(!pres.locked);
    assert!(pres
        .ost
        .iter()
        .any(|(_, event, status)| *event == 3 && *status == 132));
}

#[test]
fn hotplug_sta_outcomes_are_not_guessed() {
    use acpi_parse::{HotplugStaError, HotplugStaOutcome};

    assert_eq!(
        acpi_parse::hotplug_sta_outcome(Err(HotplugStaError::NotFound)),
        HotplugStaOutcome::Warning(0x0005)
    );
    assert_eq!(
        acpi_parse::hotplug_sta_outcome(Err(HotplugStaError::Aml(AcpiErr::AmlOperandType,))),
        HotplugStaOutcome::Warning(0x3003)
    );
    assert_eq!(
        acpi_parse::hotplug_sta_outcome(Err(HotplugStaError::Aml(AcpiErr::AmlBadBufferSize,))),
        HotplugStaOutcome::Warning(0x3003)
    );
    assert_eq!(
        acpi_parse::hotplug_sta_outcome(Err(HotplugStaError::Aml(
            AcpiErr::AmlReturnBufferOverflow,
        ))),
        HotplugStaOutcome::Warning(0x000b)
    );
    assert_eq!(
        acpi_parse::hotplug_sta_outcome(Err(HotplugStaError::Aml(AcpiErr::AmlBadName))),
        HotplugStaOutcome::Warning(0x300d)
    );
    assert_eq!(
        acpi_parse::hotplug_sta_outcome(Err(HotplugStaError::Aml(AcpiErr::AmlPackageLimit,))),
        HotplugStaOutcome::Warning(0x300b)
    );
    assert_eq!(
        acpi_parse::hotplug_sta_outcome(Err(HotplugStaError::Aml(AcpiErr::AmlNotInit))),
        HotplugStaOutcome::Failure(AcpiErr::AmlNotInit)
    );
    assert_eq!(
        acpi_parse::hotplug_sta_outcome(Err(HotplugStaError::Aml(AcpiErr::AmlUnsupportedRegion,))),
        HotplugStaOutcome::Failure(AcpiErr::AmlUnsupportedRegion)
    );
    assert_eq!(
        acpi_parse::hotplug_sta_outcome(Ok(1)),
        HotplugStaOutcome::Status(1)
    );
}

#[test]
fn hotplug_sta_return_objects_follow_acpica_copy_rules() {
    // Return(Package()) has no integer repair and needs more than the
    // 24-byte external union on the pinned ABI.
    let package = [
        0x14, 0x0a, b'_', b'S', b'T', b'A', 0x00, 0xa4, 0x12, 0x02, 0x00,
    ];
    let mut out = [0u8; 24];
    let evaluated = eval_sta_image(&package, &mut out);
    assert!(matches!(&evaluated, Ok(exec::OutVal::Pkg)));
    assert_eq!(
        acpi_parse::hotplug_sta_value(evaluated, &out),
        Err(AcpiErr::AmlReturnBufferOverflow)
    );

    // A nonempty package follows the same externalization rule and exposes
    // no interpreter-slot index to the caller.
    let nonempty_package = [
        0x14, 0x0c, b'_', b'S', b'T', b'A', 0x00, 0xa4, 0x12, 0x03, 0x01, 0x01, 0x00,
    ];
    let evaluated = eval_sta_image(&nonempty_package, &mut out);
    assert!(matches!(&evaluated, Ok(exec::OutVal::Pkg)));
    assert_eq!(
        acpi_parse::hotplug_sta_value(evaluated, &out),
        Err(AcpiErr::AmlReturnBufferOverflow)
    );

    // ACPICA's predefined _STA repair converts both empty and short buffers
    // to little-endian integers before the external type check.
    let empty_buffer = [
        0x14, 0x0a, b'_', b'S', b'T', b'A', 0x00, 0xa4, 0x11, 0x02, 0x00,
    ];
    let evaluated = eval_sta_image(&empty_buffer, &mut out);
    assert_eq!(acpi_parse::hotplug_sta_value(evaluated, &out), Ok(0));

    let one_byte_buffer = [
        0x14, 0x0b, b'_', b'S', b'T', b'A', 0x00, 0xa4, 0x11, 0x03, 0x01, 0x17,
    ];
    let evaluated = eval_sta_image(&one_byte_buffer, &mut out);
    assert_eq!(acpi_parse::hotplug_sta_value(evaluated, &out), Ok(0x17));

    // Nine bytes cannot be repaired to an integer and cannot fit the
    // external object plus its payload in 24 bytes.
    let mut long_buffer = vec![
        0x14, 0x14, b'_', b'S', b'T', b'A', 0x00, 0xa4, 0x11, 0x0c, 0x0a, 0x09,
    ];
    long_buffer.extend_from_slice(&[0x5a; 9]);
    let evaluated = eval_sta_image(&long_buffer, &mut out);
    assert_eq!(
        acpi_parse::hotplug_sta_value(evaluated, &out),
        Err(AcpiErr::AmlReturnBufferOverflow)
    );
    let mut small_out = [0u8; 8];
    assert_eq!(
        eval_sta_image(&long_buffer, &mut small_out).err(),
        Some(AcpiErr::AmlReturnBufferOverflow)
    );

    // A malformed BufferOp is not an external return-buffer overflow.
    let malformed = [
        0x14, 0x0a, b'_', b'S', b'T', b'A', 0x00, 0xa4, 0x11, 0x02, 0x01,
    ];
    assert_eq!(
        eval_sta_image(&malformed, &mut out).err(),
        Some(AcpiErr::AmlBadBufferSize)
    );
}

#[test]
fn call_rejects_arguments_beyond_declared_count() {
    // INNR returns Arg7 despite declaring zero arguments. OUTR returns
    // INNR, forcing the invalid read through the nested call frame.
    let image = [
        0x14, 0x08, b'I', b'N', b'N', b'R', 0x00, 0xa4, 0x6f, 0x14, 0x0b, b'O', b'U', b'T', b'R',
        0x00, 0xa4, b'I', b'N', b'N', b'R',
    ];
    let mut ns = Namespace::new();
    aml::parse_namespace(&image, 1, &mut ns).unwrap();
    let entry = ns.find("OUTR").unwrap();
    let mut regs = exec::NoRegionOps;
    let mut out = [0u8; 8];
    let mut args = [];
    assert_eq!(
        exec::eval_method_with(entry, &mut args, &ns, &mut regs, &mut out).err(),
        Some(AcpiErr::AmlOperandType)
    );
}

#[test]
fn while_loop_timeout_is_explicit() {
    let ns = fixture_ns();
    let method = ns.find("_GPE._E02").unwrap();
    let mut pres = Pres::new();
    pres.cpus[1].removing = true;
    pres.expire_loop = true;

    let result = exec::eval_method_gpe(method, &ns, &mut pres);
    let cleanup = pres.release_all();
    assert_eq!(result.err(), Some(AcpiErr::AmlLoopTimeout));
    assert!(cleanup.is_ok());
    assert!(!pres.locked);
}

#[test]
fn cpu_status_tracks_pres_presence() {
    let ns = fixture_ns();
    let method = ns.find("_SB_.CPUS.C001._STA").unwrap();
    let mut pres = Pres::new();
    let mut out = [0u8; 8];
    let mut args = [];
    assert!(matches!(
        exec::eval_method_with(method, &mut args, &ns, &mut pres, &mut out),
        Ok(exec::OutVal::Int(0x0f))
    ));

    pres.cpus[1].present = false;
    assert!(matches!(
        exec::eval_method_with(method, &mut args, &ns, &mut pres, &mut out),
        Ok(exec::OutVal::Int(0))
    ));
}

#[test]
fn online_eject_is_an_explicit_error() {
    let ns = fixture_ns();
    let method = ns.find("_SB_.CPUS.C001._EJ0").unwrap();
    let mut pres = Pres::new();
    let mut args = [ArgVal::Int(1)];

    assert_eq!(
        exec::eval_method_invoke(method, &mut args, &ns, &mut pres).err(),
        Some(AcpiErr::AmlUnsupportedRegion)
    );
}

#[test]
fn index_checks_declared_package_length_and_stores_local_target() {
    let mut out = [0u8; 8];

    // Out-of-bounds Index against Package(2) must fail with AmlPackageLimit,
    // not write and read up to PACKAGE_ELEMENTS (255).
    let oob = [
        0x14, 0x27, b'_', b'S', b'T', b'A', 0x00, // Method(_STA, 0)
        0x08, b'P', b'K', b'G', b'0', 0x12, 0x06, 0x02, 0x0a, 11, 0x0a,
        22, // Name(PKG0, Package(2){11,22})
        0x70, 0x0a, 99, 0x88, b'P', b'K', b'G', b'0', 0x0a, 0x02,
        0x00, // Store(99, Index(PKG0, 2, Null))
        0xa4, 0x83, 0x88, b'P', b'K', b'G', b'0', 0x0a, 0x02,
        0x00, // Return(DerefOf(Index(PKG0, 2, Null)))
    ];
    assert_eq!(
        eval_sta_image(&oob, &mut out).err(),
        Some(AcpiErr::AmlPackageLimit)
    );

    // Index(PKG0, 1, Local0) must consume and store the reference in Local0,
    // so subsequent mutations to PKG0[1] are visible through DerefOf(Local0).
    let local_target = [
        0x14, 0x26, b'_', b'S', b'T', b'A', 0x00, // Method(_STA, 0)
        0x08, b'P', b'K', b'G', b'0', 0x12, 0x06, 0x02, 0x0a, 11, 0x0a,
        22, // Name(PKG0, Package(2){11,22})
        0x88, b'P', b'K', b'G', b'0', 0x01, 0x60, // Index(PKG0, 1, Local0)
        0x70, 0x0a, 33, 0x88, b'P', b'K', b'G', b'0', 0x01,
        0x00, // Store(33, Index(PKG0, 1, Null))
        0xa4, 0x83, 0x60, // Return(DerefOf(Local0))
    ];
    assert!(matches!(
        eval_sta_image(&local_target, &mut out),
        Ok(exec::OutVal::Int(33))
    ));

    // Missing mandatory third Target operand on Index must fail truncated.
    let missing_target = [
        0x14, 0x1a, b'_', b'S', b'T', b'A', 0x00, // Method(_STA, 0)
        0x08, b'P', b'K', b'G', b'0', 0x12, 0x06, 0x02, 0x0a, 11, 0x0a,
        22, // Name(PKG0, Package(2){11,22})
        0xa4, 0x83, 0x88, b'P', b'K', b'G', b'0',
        0x00, // Return(DerefOf(Index(PKG0, 0))) [missing Target]
    ];
    assert_eq!(
        eval_sta_image(&missing_target, &mut out).err(),
        Some(AcpiErr::AmlTruncated)
    );
}
