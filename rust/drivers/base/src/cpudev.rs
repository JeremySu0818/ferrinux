// Ferrinux — drivers/base/cpu.c cpu devices (pinned v7.3.9).
// ≙ cpu_dev_init (cpu.c:689-697) + cpu_dev_register_generic
// (:580-592) + arch_register_cpu (weak, :560-568) + register_cpu
// (:416-444) + cpu_register_vulnerabilities (:673-683) +
// per_cpu(cpu_sys_devices) + arch_cpu_is_hotpluggable (x86 setup.c
// :1323-1326: `cpu > 0`, CONFIG_HOTPLUG_CPU=y).
//
// Recorded legs: cpu_subsys_match's acpi_driver_match_device (F.10
// era); the attribute groups (sysfs §4); register_cpu_under_node's
// sysfs link pair; dev_pm_qos_expose_latency_limit (PM QoS era);
// of_node (CONFIG_OF unset — honest absence); cpu hotplug
// online/offline machinery.
//
// Design derivation: docs/design/f8c-system-buses-notes.md §6.

use crate::devcore::DeviceInit;
use crate::model::*;
use crate::subsys::subsys_system_register;
use buddy::BuddyObjModel;
use core::sync::atomic::AtomicU64;
use kobject::KobjectTable;
use slub::cpuhp::{
    cpuhp_offline_with_owner_and_mask, RcuOfflineOwner, RcuOfflineProgress, CPUHP_OFFLINE,
    CPUHP_ONLINE,
};
use slub::sheaf::SlubState;
use slub::slab::SlabError;

/// The x86 MODALIAS capability layout (`NCAPINTS` in the pinned
/// `cpufeatures.h`).  Bug words are deliberately not part of this record:
/// `print_cpu_modalias` iterates only the capability words.
pub const CPU_MODALIAS_WORDS: usize = 22;

/// Canonical boot-CPU data consumed by `cpu_uevent`.  Registration requires
/// this value so a CPU device cannot be published with a missing producer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuUeventData {
    pub vendor: u8,
    pub family: u8,
    pub model: u8,
    pub capabilities: [u32; CPU_MODALIAS_WORDS],
}

impl CpuUeventData {
    pub const ZERO: Self = Self {
        vendor: 0,
        family: 0,
        model: 0,
        capabilities: [0; CPU_MODALIAS_WORDS],
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuModaliasError {
    Overflow,
}

fn put_modalias_bytes(
    out: &mut [u8],
    len: &mut usize,
    bytes: &[u8],
) -> Result<(), CpuModaliasError> {
    if bytes.len() > out.len().saturating_sub(*len) {
        return Err(CpuModaliasError::Overflow);
    }
    out[*len..*len + bytes.len()].copy_from_slice(bytes);
    *len += bytes.len();
    Ok(())
}

fn put_modalias_hex(
    out: &mut [u8],
    len: &mut usize,
    value: u32,
    width: usize,
) -> Result<(), CpuModaliasError> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    if width > out.len().saturating_sub(*len) {
        return Err(CpuModaliasError::Overflow);
    }
    for shift in (0..width).rev() {
        out[*len] = HEX[((value >> (shift * 4)) & 0xf) as usize];
        *len += 1;
    }
    Ok(())
}

/// `print_cpu_modalias` over the canonical boot-CPU record.  The final
/// newline is part of the string passed to `add_uevent_var`.
pub fn format_cpu_modalias(
    data: &CpuUeventData,
    out: &mut [u8],
) -> Result<usize, CpuModaliasError> {
    let mut len = 0usize;
    put_modalias_bytes(out, &mut len, b"cpu:type:x86,ven")?;
    put_modalias_hex(out, &mut len, data.vendor as u32, 4)?;
    put_modalias_bytes(out, &mut len, b"fam")?;
    put_modalias_hex(out, &mut len, data.family as u32, 4)?;
    put_modalias_bytes(out, &mut len, b"mod")?;
    put_modalias_hex(out, &mut len, data.model as u32, 4)?;
    put_modalias_bytes(out, &mut len, b":feature:")?;
    for index in 0..CPU_MODALIAS_WORDS * 32 {
        if data.capabilities[index / 32] & (1u32 << (index % 32)) == 0 {
            continue;
        }
        if len + 7 >= out.len() {
            return Err(CpuModaliasError::Overflow);
        }
        put_modalias_bytes(out, &mut len, b",")?;
        put_modalias_hex(out, &mut len, index as u32, 4)?;
    }
    put_modalias_bytes(out, &mut len, b"\n")?;
    Ok(len)
}

/// `cpu_subsys_match`: ACPI style match is the only successful leg.
fn cpu_match(model: &DeviceModel, did: Did, vid: Vid) -> i32 {
    let Some(device) = model.dev(did) else {
        return 0;
    };
    let Some(driver) = model.drv(vid).and_then(|driver| driver.ty) else {
        return 0;
    };
    let Some(ids) = driver.acpi_ids else {
        return 0; // CONFIG_OF is unset; there is no OF fallback.
    };
    if !device.acpi_companion || device.acpi_hid_len == 0 {
        return 0;
    }
    let hid = &device.acpi_hid[..device.acpi_hid_len as usize];
    if ids.iter().any(|id| !id.is_empty() && name_eq(id, hid)) {
        1
    } else {
        0
    }
}

/// `cpu_uevent`: format the canonical boot record and append it as one
/// NUL-terminated MODALIAS variable.  The newline before that NUL is
/// observable in the raw netlink environment.
fn cpu_uevent(
    model: &DeviceModel,
    _tab: &KobjectTable,
    did: Did,
    env: &mut kobject::UeventEnv,
) -> i32 {
    let Some(data) = model.dev(did).and_then(|device| device.cpu_uevent) else {
        return ENODEV;
    };
    let mut buf = [0u8; 4096];
    let Ok(len) = format_cpu_modalias(&data, &mut buf) else {
        return ENOMEM;
    };
    // The upstream callback ignores add_uevent_var's return value.
    let _ = env.add_parts(&[b"MODALIAS=", &buf[..len]]);
    0
}

/// ≙ `const struct bus_type cpu_subsys` (cpu.c:394-402).
/// .match = cpu_subsys_match — acpi_driver_match_device ONLY
/// (:29-37; the ACPI leg is the recorded F.10 obligation — no cpu
/// driver exists at boot, so the match never runs in this window).
pub static CPU_SUBSYS: BusType = BusType {
    name: b"cpu",
    dev_name: Some(b"cpu"),
    match_fn: Some(cpu_match),
    probe: None,
    remove: None,
    driver_override: false,
    offline_fn: true,
    online_fn: true,
    uevent: Some(cpu_uevent),
};

/// ≙ `struct cpu` (include/linux/cpu.h) — modeled fields (syscore,
/// cdev unmodeled legs).
#[derive(Clone, Copy)]
pub struct CpuRec {
    pub used: bool,
    pub dev: Did,
    pub hotpluggable: bool,
    pub node_id: i32,
    /// ≙ set_cpu_enabled(num, true) — the cpu enabled map bit.
    pub enabled: bool,
}

pub const ZERO_CPU: CpuRec = CpuRec {
    used: false,
    dev: NONE,
    hotpluggable: false,
    node_id: -1,
    enabled: false,
};

/// ≙ `register_cpu()` (cpu.c:416-444) minus recorded legs.
/// (cpu_device_release is an EMPTY function upstream (:339-346) —
/// warning-silencer; our release-owner bridge frees the slot
/// (never executed in this window: cpu devices are never deleted
/// at boot) — recorded micro-deviation.)
pub fn register_cpu(
    model: &mut DeviceModel,
    tab: &mut KobjectTable,
    num: u32,
    hotpluggable: bool,
    online: bool,
    node_id: i32,
    modalias: CpuUeventData,
) -> (Did, i32) {
    // :420-430 node_id, dev.id/bus/release, offline_disabled =
    // !hotpluggable, offline = !cpu_online.
    let (did, e) = model.device_register_cpu(
        tab,
        &DeviceInit {
            name: None, // "cpu<num>" via bus->dev_name enumeration
            parent: NONE,
            bus: Some(&CPU_SUBSYS),
            class: None,
            platform: None,
            has_release: true, // cpu_device_release (empty upstream — recorded)
            id: num,
            kobj_parent: kobject::NIL,
            offline: !online,
            offline_disabled: !hotpluggable,
        },
        modalias,
    );
    if e != 0 {
        return (NONE, e); // :432-435 put_device already done
    }
    let ci = num as usize;
    model.cpus[ci] = CpuRec {
        used: true,
        dev: did,
        hotpluggable,
        node_id,
        enabled: true, // :441 set_cpu_enabled(num, true)
    };
    // :437 per_cpu(cpu_sys_devices, num) = &cpu->dev — modelled by
    // cpus[num].dev; :438 register_cpu_under_node (sysfs pair —
    // §4); :439 dev_pm_qos (recorded).
    (did, 0)
}

/// ≙ `cpu_dev_register_generic()` (cpu.c:580-592) + the weak
/// `arch_register_cpu` (:560-568) with the x86
/// arch_cpu_is_hotpluggable (setup.c:1323-1326 `cpu > 0`).
/// `is_present` ≙ the payload's live cpu_possible/present map;
/// `is_online` the live online map; `cpu_to_node` the live
/// per-cpu nid.
pub fn cpu_dev_register_generic(
    model: &mut DeviceModel,
    tab: &mut KobjectTable,
    nr_cpus: u32,
    is_present: impl Fn(u32) -> bool,
    is_online: impl Fn(u32) -> bool,
    cpu_to_node: impl Fn(u32) -> i32,
    modalias: CpuUeventData,
) -> i32 {
    for i in 0..nr_cpus {
        if !is_present(i) {
            continue;
        }
        let hotplug = i > 0; // ≙ arch_cpu_is_hotpluggable
        let (_d, ret) = register_cpu(
            model,
            tab,
            i,
            hotplug,
            is_online(i),
            cpu_to_node(i),
            modalias,
        );
        // :587-589 pr_warn "register_cpu %d failed (%d)\n" unless
        // -EPROBE_DEFER (no defer source here).
        if ret != 0 && ret != -EPROBE_DEFER {
            model.record_print(
                PRINT_CPU_WARN_REGISTER,
                b"cpu",
                b"",
                (i as i32) * 1000 + ret,
            );
        }
    }
    0
}

/// ≙ `cpu_register_vulnerabilities()` (cpu.c:673-683,
/// CONFIG_GENERIC_CPU_VULNERABILITIES=y): bus_get_dev_root
/// (+1/-1 REAL device refcount churn on the "cpu" root device,
/// gate-visible), then sysfs_create_group(vulnerabilities) — §4
/// sysfs absence (success silent; the pr_err leg is unreachable in
/// this model).
pub fn cpu_register_vulnerabilities(model: &mut DeviceModel, tab: &mut KobjectTable) {
    let bid = match model.bus_to_subsys_ty(tab, &CPU_SUBSYS) {
        Some(b) => b,
        None => return, // bus_get_dev_root's !sp NULL
    };
    let root = model.buses[bid as usize].dev_root;
    if root == NONE {
        return; // !dev -> skip
    }
    model.get_device(tab, root); // get_device(sp->dev_root)
                                 // sysfs_create_group — §4 absence (silent).
    model.put_device(tab, root); // put_device(dev)
}

/// ≙ `cpu_dev_init()` (cpu.c:689-697). The subsys-system panic is
/// a print record + nonzero return (payload halts).
#[allow(clippy::too_many_arguments)] // the pinned init signature plus its required producer record
pub fn cpu_dev_init(
    model: &mut DeviceModel,
    tab: &mut KobjectTable,
    system_kobj: kobject::Kid,
    nr_cpus: u32,
    is_present: impl Fn(u32) -> bool,
    is_online: impl Fn(u32) -> bool,
    cpu_to_node: impl Fn(u32) -> i32,
    modalias: CpuUeventData,
) -> i32 {
    let (root, e) = subsys_system_register(model, tab, &CPU_SUBSYS, system_kobj);
    if e != 0 || root == NONE {
        model.record_print(PRINT_CPU_PANIC_SUBSYS, b"cpu", b"", 0);
        return e;
    }
    let e = cpu_dev_register_generic(
        model,
        tab,
        nr_cpus,
        is_present,
        is_online,
        cpu_to_node,
        modalias,
    );
    if e != 0 {
        return e;
    }
    cpu_register_vulnerabilities(model, tab);
    0
}

/// CPU-hotplug failure classes visible to the ACPI hotplug caller.  The
/// original SLUB error remains attached for diagnostics and retry decisions;
/// the class is the negative-errno distinction used by `acpi_device_hotplug`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuHotplugError {
    /// `-EBUSY`: another online CPU is required or hotplug is temporarily busy.
    Busy(SlabError),
    /// `-EPERM`/`-EOPNOTSUPP`: the CPU or hotplug operation is not supported.
    NotSupported(SlabError),
    /// `-EINVAL`: the requested CPU/state is invalid.
    Invalid(SlabError),
    /// Any other model, callback, or I/O failure (`-EIO`/`-ENODEV` family).
    Failure(SlabError),
}

impl CpuHotplugError {
    pub fn source(self) -> SlabError {
        match self {
            Self::Busy(error)
            | Self::NotSupported(error)
            | Self::Invalid(error)
            | Self::Failure(error) => error,
        }
    }

    /// `acpi_device_hotplug`'s `_OST` status for this negative-errno class
    /// (`include/linux/acpi.h`: 0x82 busy, 0x80 not supported, 0x01 generic).
    pub fn acpi_ost_status(&self) -> u32 {
        match self {
            Self::Busy(_) => 0x82,
            Self::NotSupported(_) => 0x80,
            Self::Invalid(_) | Self::Failure(_) => 0x01,
        }
    }
}

impl From<SlabError> for CpuHotplugError {
    fn from(error: SlabError) -> Self {
        match error {
            SlabError::RcuBarrierStall
            | SlabError::RcuGracePending
            | SlabError::CpuMigrationBlocked(_)
            | SlabError::CpuhpBusy(_)
            | SlabError::CpuhpTransitionActive
            | SlabError::CpuhpRegistrationDuringTransition => Self::Busy(error),
            SlabError::CpuhpInvalidState(_)
            | SlabError::CpuhpInvalidName
            | SlabError::CpuOutOfRange(_) => Self::Invalid(error),
            SlabError::DeviceHotplug(-1) => Self::NotSupported(error),
            SlabError::DeviceHotplug(-16) => Self::Busy(error),
            SlabError::DeviceHotplug(-19) | SlabError::DeviceHotplug(-22) => Self::Invalid(error),
            SlabError::DeviceHotplug(_) => Self::Failure(error),
            _ => Self::Failure(error),
        }
    }
}

/// PRES register offsets from QEMU's `hw/acpi/cpu.c`.
pub const CPU_SELECTOR_OFFSET_WR: usize = 0;
pub const CPU_FLAGS_OFFSET_RW: usize = 4;
pub const CPU_CMD_OFFSET_WR: usize = 5;
pub const CPU_CMD_DATA_OFFSET_RW: usize = 8;
pub const CPU_CMD_DATA2_OFFSET_R: usize = 0;

/// One possible CPU's hotplug state. `present` and `online` are distinct:
/// a possible CPU can be absent from the presenter mask while its device
/// object remains registered.
#[derive(Clone, Copy)]
pub struct CpuHotplugRec {
    pub present: bool,
    pub online: bool,
    pub hotpluggable: bool,
    pub arch_id: u64,
    pub inserting: bool,
    pub removing: bool,
    pub fw_remove: bool,
    pub ost_event: u32,
    pub ost_status: u32,
}

pub const ZERO_HOTPLUG_CPU: CpuHotplugRec = CpuHotplugRec {
    present: false,
    online: false,
    hotpluggable: false,
    arch_id: 0,
    inserting: false,
    removing: false,
    fw_remove: false,
    ost_event: 0,
    ost_status: 0,
};

/// Progress and identity of an interrupted offline request.  Keeping this
/// separate from the PRES register file avoids inventing hardware registers;
/// the flags live in the SLUB owner model and are restored on the next call.
struct RcuTransition {
    cpu: usize,
    destination: usize,
    task_id: usize,
    progress: RcuOfflineProgress,
}

/// The CPU hotplug controller and its PRES register file. The register
/// operations mirror QEMU's selector/command/data semantics; the offline
/// operation itself is owned by the SLUB/RCU transition, not by this model.
pub struct CpuHotplugState {
    pub cpus: [CpuHotplugRec; NCPUS],
    pub nr_cpus: usize,
    pub selector: usize,
    pub command: u8,
    transition: Option<RcuTransition>,
}

impl CpuHotplugState {
    pub const fn new() -> Self {
        Self {
            cpus: [ZERO_HOTPLUG_CPU; NCPUS],
            nr_cpus: 0,
            selector: 0,
            command: 0,
            transition: None,
        }
    }

    /// Initialize possible/present/online state from the live topology.
    pub fn init(
        &mut self,
        nr_cpus: usize,
        present: impl Fn(usize) -> bool,
        online: impl Fn(usize) -> bool,
        arch_id: impl Fn(usize) -> u64,
    ) {
        assert!(
            nr_cpus <= NCPUS,
            "CPU hotplug topology exceeds model capacity"
        );
        self.nr_cpus = nr_cpus;
        self.selector = 0;
        self.command = 0;
        self.transition = None;
        for cpu in 0..NCPUS {
            self.cpus[cpu] = ZERO_HOTPLUG_CPU;
            if cpu < nr_cpus {
                self.cpus[cpu].present = present(cpu);
                self.cpus[cpu].online = online(cpu);
                self.cpus[cpu].hotpluggable = cpu > 0;
                self.cpus[cpu].arch_id = arch_id(cpu);
            }
        }
    }

    pub fn online_count(&self) -> usize {
        self.cpus[..self.nr_cpus]
            .iter()
            .filter(|cpu| cpu.online)
            .count()
    }

    pub fn destination_for(&self, cpu: usize) -> Option<usize> {
        (0..self.nr_cpus).find(|&candidate| candidate != cpu && self.cpus[candidate].online)
    }

    fn select_next_event(&mut self) {
        if self.nr_cpus == 0 {
            return;
        }
        let start = self.selector;
        let mut iter = start;
        loop {
            let rec = &self.cpus[iter];
            if rec.inserting || rec.removing || rec.fw_remove {
                self.selector = iter;
                return;
            }
            iter = if iter + 1 < self.nr_cpus { iter + 1 } else { 0 };
            if iter == start {
                return;
            }
        }
    }

    /// Read a PRES register using the QEMU selector/command conventions.
    pub fn read(&self, offset: usize, width: u8) -> u64 {
        let mask = match width {
            8 => 0xff,
            16 => 0xffff,
            32 => 0xffff_ffff,
            64 => u64::MAX,
            _ => panic!("unsupported PRES read width {width}"),
        };
        if self.selector >= self.nr_cpus {
            return 0;
        }
        let rec = &self.cpus[self.selector];
        let value = match offset {
            CPU_FLAGS_OFFSET_RW => {
                u64::from(rec.present)
                    | if rec.inserting { 2 } else { 0 }
                    | if rec.removing { 4 } else { 0 }
                    | if rec.fw_remove { 16 } else { 0 }
            }
            CPU_CMD_DATA_OFFSET_RW => match self.command {
                0 => self.selector as u64,
                3 => rec.arch_id & 0xffff_ffff,
                _ => 0,
            },
            CPU_CMD_DATA2_OFFSET_R => match self.command {
                3 => rec.arch_id >> 32,
                _ => 0,
            },
            _ => 0,
        };
        value & mask
    }

    /// Write a PRES register in the host model. Insertion/eject operations
    /// are deliberately rejected until their online/hot-unplug transitions
    /// are implemented; event clearing and OST data remain live operations.
    pub fn write(&mut self, offset: usize, width: u8, value: u64) -> Result<(), SlabError> {
        self.write_inner(offset, width, value, false)
    }

    /// Mirror a register value read from the hardware into the model. The
    /// payload still performs the real port access; this only keeps the
    /// offline owner's view synchronized with QEMU.
    pub fn sync_read(&mut self, offset: usize, value: u64) {
        match offset {
            CPU_SELECTOR_OFFSET_WR => self.selector = value as usize,
            CPU_FLAGS_OFFSET_RW => {
                // A DSDT may name a firmware hotplug slot outside the
                // native possible-CPU range.  It is not a topology record;
                // raw PRES reads still serve AML, but do not grow this model.
                let selector = self.selector;
                let nr_cpus = self.nr_cpus;
                if let Some(rec) = self.cpus.get_mut(selector).filter(|_| selector < nr_cpus) {
                    rec.present = value & 1 != 0;
                    rec.inserting = value & 2 != 0;
                    rec.removing = value & 4 != 0;
                    rec.fw_remove = value & 16 != 0;
                }
            }
            _ => {}
        }
    }

    /// Validate a hardware PRES flags write (`CPU_FLAGS_OFFSET_RW`) before
    /// emitting port I/O. Evaluates each control bit independently so
    /// combining event-clear bits (`2`/`4`) with `fw_remove` (`16`) or
    /// `eject` (`8`) cannot bypass firmware-eject or online-CPU guards.
    /// Returns `Ok(allow_eject)` for `sync_write`.
    pub fn authorize_pres_flags_write(&self, value: u64) -> Result<bool, CpuHotplugError> {
        if value & 16 != 0 {
            return Err(CpuHotplugError::NotSupported(SlabError::DeviceHotplug(-1)));
        }
        let eject = value & 8 != 0;
        if eject
            && (self.selector >= self.nr_cpus
                || !self.cpus[self.selector].present
                || self.cpus[self.selector].online)
        {
            return Err(CpuHotplugError::NotSupported(SlabError::DeviceHotplug(-1)));
        }
        Ok(eject)
    }

    /// Commit a hardware write after the real port operation. `allow_eject`
    /// is granted only by the payload after the CPU offline walk succeeds;
    /// the model-only `write` entry point never grants it.
    pub fn sync_write(
        &mut self,
        offset: usize,
        width: u8,
        value: u64,
        allow_eject: bool,
    ) -> Result<(), SlabError> {
        self.write_inner(offset, width, value, allow_eject)
    }

    fn write_inner(
        &mut self,
        offset: usize,
        width: u8,
        value: u64,
        allow_eject: bool,
    ) -> Result<(), SlabError> {
        let mask = match width {
            8 => 0xff,
            16 => 0xffff,
            32 => 0xffff_ffff,
            64 => u64::MAX,
            _ => panic!("unsupported PRES write width {width}"),
        };
        let value = value & mask;
        if offset == CPU_SELECTOR_OFFSET_WR {
            self.selector = value as usize;
            return Ok(());
        }
        if self.selector >= self.nr_cpus {
            return Ok(());
        }
        match offset {
            CPU_FLAGS_OFFSET_RW => {
                if value & 8 != 0 && !allow_eject {
                    return Err(SlabError::RcuCpuUnavailable(self.selector));
                }
                let rec = &mut self.cpus[self.selector];
                if value & 2 != 0 {
                    rec.inserting = false;
                }
                if value & 4 != 0 {
                    rec.removing = false;
                }
                if value & 8 != 0 {
                    rec.fw_remove = false;
                }
                if value & 16 != 0 {
                    rec.fw_remove = true;
                }
            }
            CPU_CMD_OFFSET_WR => {
                if value < 4 {
                    self.command = value as u8;
                    if self.command == 0 {
                        self.select_next_event();
                    }
                }
            }
            CPU_CMD_DATA_OFFSET_RW => {
                let rec = &mut self.cpus[self.selector];
                match self.command {
                    1 => rec.ost_event = value as u32,
                    2 => rec.ost_status = value as u32,
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Offline one present, hotpluggable, online CPU through
    /// `device_offline()` and the production RCU owner.  The device-core
    /// callback is the pinned `cpu_device_down` body; its successful return
    /// is what lets the device core publish `KOBJ_OFFLINE` and set the device
    /// offline flag.  `online_mask` is cleared at the architecture mask
    /// transition inside the walk, before that device-core commit.
    /// Callback-side partial effects remain owned by the walk.
    #[allow(clippy::too_many_arguments)] // the live owner/model/zonelist context
    pub fn remove_cpu(
        &mut self,
        cpu: usize,
        task_id: usize,
        model: &mut DeviceModel,
        tab: &mut KobjectTable,
        online_mask: &AtomicU64,
        state: &mut SlubState,
        buddy: &mut BuddyObjModel<'_>,
        zonelist: &[usize],
    ) -> Result<(), CpuHotplugError> {
        if cpu >= self.nr_cpus {
            return Err(CpuHotplugError::Invalid(SlabError::CpuOutOfRange(cpu)));
        }
        let did = model.cpus[cpu].dev;
        if did == NONE || did as usize >= model.devices.len() {
            return Err(CpuHotplugError::Invalid(SlabError::CpuOutOfRange(cpu)));
        }

        let result = model.device_offline(tab, did, |_model, _tab, _did| {
            let rec = self.cpus[cpu];
            if !rec.hotpluggable {
                return Err(CpuHotplugError::NotSupported(SlabError::CpuhpInvalidState(
                    CPUHP_OFFLINE,
                )));
            }
            let fully_offline =
                state.cpuhp.cpu_state[cpu] == CPUHP_OFFLINE && !state.cpu_online[cpu];
            if fully_offline {
                // A set device flag is handled by device_offline's positive
                // already-offline return.  Reaching the callback with the
                // architecture already offline but without that flag is an
                // inconsistent partial state, not a fresh successful walk.
                return Err(CpuHotplugError::Invalid(SlabError::CpuhpInvalidState(
                    CPUHP_OFFLINE,
                )));
            }
            if !rec.present || !rec.online {
                return Err(CpuHotplugError::Invalid(SlabError::CpuhpInvalidState(
                    CPUHP_OFFLINE,
                )));
            }
            if self.online_count() <= 1 {
                return Err(CpuHotplugError::Busy(SlabError::RcuBarrierStall));
            }
            let destination = self
                .destination_for(cpu)
                .ok_or(CpuHotplugError::Busy(SlabError::RcuBarrierStall))?;

            // A failed walk can leave the architecture mask clear while
            // CPUHP rollback has restored the numeric state.  That is still
            // the same transition, not a fresh online/offline cycle.  An
            // unfinished transition for another CPU must remain serialized
            // rather than being erased by a fresh request for `cpu`.
            if self
                .transition
                .as_ref()
                .is_some_and(|transition| transition.cpu != cpu)
            {
                return Err(CpuHotplugError::Busy(SlabError::CpuhpTransitionActive));
            }
            let fresh = state.cpuhp.cpu_state[cpu] == CPUHP_ONLINE && state.cpu_online[cpu];
            if fresh {
                self.transition = None;
            } else if self.transition.as_ref().is_some_and(|transition| {
                transition.destination != destination || transition.task_id != task_id
            }) {
                return Err(CpuHotplugError::Busy(SlabError::CpuhpTransitionActive));
            }
            let had_transition = self.transition.is_some();
            let progress = self
                .transition
                .as_ref()
                .map(|transition| transition.progress)
                .unwrap_or_default();
            let before_state = state.cpuhp.cpu_state[cpu];
            let mut owner = RcuOfflineOwner::resume(task_id, progress)?;
            let result = cpuhp_offline_with_owner_and_mask(
                state,
                buddy,
                zonelist,
                cpu,
                destination,
                &mut owner,
                online_mask,
            )
            .map_err(CpuHotplugError::from);
            let progress = owner.progress();
            drop(owner);

            if result.is_ok() {
                self.transition = None;
                self.cpus[cpu].online = false;
                // device_offline commits the device flag and its uevent
                // after this callback returns successfully.
            } else if had_transition
                || !state.cpu_online[cpu]
                || state.cpuhp.cpu_state[cpu] != before_state
                || progress != RcuOfflineProgress::default()
            {
                self.transition = Some(RcuTransition {
                    cpu,
                    destination,
                    task_id,
                    progress,
                });
            } else {
                self.transition = None;
            }
            result
        });

        match result {
            Ok(0) => Ok(()),
            Ok(1) => {
                // device_offline returned the positive already-offline
                // result without rerunning the RCU walk.  Accept it only for
                // the matching completely offline architecture state.
                let rec = self.cpus[cpu];
                let fully_offline =
                    state.cpuhp.cpu_state[cpu] == CPUHP_OFFLINE && !state.cpu_online[cpu];
                if !rec.online && fully_offline {
                    self.transition = None;
                    Ok(())
                } else {
                    Err(CpuHotplugError::Invalid(SlabError::CpuhpInvalidState(
                        CPUHP_OFFLINE,
                    )))
                }
            }
            Ok(EPERM) => Err(CpuHotplugError::NotSupported(SlabError::DeviceHotplug(
                EPERM,
            ))),
            Ok(EBUSY) => Err(CpuHotplugError::Busy(SlabError::DeviceHotplug(EBUSY))),
            Ok(ENODEV) => Err(CpuHotplugError::Invalid(SlabError::DeviceHotplug(ENODEV))),
            Ok(code) => Err(CpuHotplugError::Failure(SlabError::DeviceHotplug(code))),
            Err(error) => Err(error),
        }
    }
}

impl Default for CpuHotplugState {
    fn default() -> Self {
        Self::new()
    }
}
