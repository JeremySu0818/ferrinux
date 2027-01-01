//! F.9b-2: the PCI core objects + scan — `drivers/pci/probe.c`
//! (`pci_create_root_bus`, `pci_register_host_bridge`, the scan
//! machine, `pci_setup_device`, `__pci_read_base`, `pci_size`),
//! `drivers/pci/pci.c` (`pci_find_parent_resource`),
//! `drivers/pci/setup-res.c` (`pci_claim_resource`),
//! `drivers/pci/quirks.c` (`pci_do_fixups`, `quirk_io_region`,
//! `ich6_lpc_acpi_gpio`, `ich7_lpc_generic_decode`,
//! `pci_configure_extended_tags`), `drivers/pci/pci-driver.c`
//! (`pci_driver_init`) and `arch/x86/pci/fixup.c`
//! (`pci_fixup_video`), `arch/x86/pci/i386.c`
//! (`pcibios_resource_survey_bus` family) transcribed leg-by-line.
//! All citations line-verified against pinned v7.3.9 on 2026-12-19
//! (docs/design/f9-pci-notes.md §6).
//!
//! # Representation deviations (recorded)
//!
//! * `struct pci_dev`/`pci_bus`/`pci_host_bridge` are flat slot
//!   tables with fixed capacities. Upstream `kzalloc` + `list_head`
//!   ORDERING is preserved by ordered arrays (`dev_order` ==
//!   `bus->devices` list order == `devnr`-major, scan order).
//! * device/window/BAR resources ARE `ResourceTree` slots from
//!   allocation onward (upstream keeps BARs in `dev->resource[]`
//!   until `request_resource` links them; `parent == NIL` marks
//!   the unlinked state — the `r->parent` guards (:259) read
//!   identically through [`PciObjects::res_parent`]).
//! * `bus->ops` is the `RawOps` selector on `PciTable` (F.9b-1):
//!   conf1/conf2 this era; every config access in this window is
//!   <= reg 0xFF (cap walks included), so the ECAM ext-ops leg is
//!   not reached by probe.c traffic here.
//! * `pci_fixup_device` runs the HEADER section only. The EARLY
//!   section (quirks.c:204-209) has no vendor/device/class match
//!   for this VM's six devices (recorded — the section is other
//!   silicon's errata); the FINAL phase is gated OFF:
//!   `pci_apply_final_quirks` stays false until
//!   `pci_apply_final_quirks()`'s fs_initcall (quirks.c:221-
//!   224/:256/:259) — an honest era absence, never a skip. The
//!   model's fixup table holds exactly the two entries that PRINT
//!   in this window; the upstream sections' other entries cannot
//!   match these six devices' vendor/device/class triples (the
//!   table is matched faithfully — a non-matching device never
//!   sees a hook, exactly as upstream).
//! * `pci_bus_type` `match/probe/remove` (pci-driver.c `.match =
//!   pci_dev_match`): NO PCI driver registers before this window's
//!   device_adds — the bus drivers list is provably empty
//!   (endstate-gated), so those callbacks are never invoked; None
//!   is the recorded representation gap pending the `pci_driver`
//!   object (the F.8 bus-types-without-drivers pattern).
//! * `vga_default_device()` (vgaarb) is NULL this era:
//!   `vga_arb_device_init` is the #18 stream position (AFTER this
//!   window); the fixup's `!vga_default_device()` first leg
//!   therefore always passes (fixup.c:381) — recorded.
//! * `pci_bus_insert_busn_res` (the IORESOURCE_BUS window of #9)
//!   is modelled as a tree slot recorded on the bus; upstream
//!   inserts it under the `bus->parent->self` busn or the root —
//!   no observable effect in this window (silent leg; the payload
//!   gate asserts the recorded state).

use crate::direct;
use crate::{PciIo, PciPrint, PciTable, RawOps};
use base::devcore::DeviceInit;
use base::model::{BusType, ClassType, DeviceModel, Did, PciUeventData, NONE};
use kobject::KobjectTable;
use resource::{ResourceTree, Rid, NIL as RNIL};

// --- pinned constants ------------------------------------------------------

/// include/uapi/linux/pci_regs.h (verified 2026-12-19).
pub const PCI_COMMAND: u8 = 0x04;
pub const PCI_STATUS: u8 = 0x06;
pub const PCI_CLASS_REVISION: u8 = 0x08;
pub const PCI_CLASS_PROG: u8 = 0x09;
pub const PCI_SUBSYSTEM_VENDOR_ID: u8 = 0x2c;
pub const PCI_SUBSYSTEM_ID: u8 = 0x2e;
pub const PCI_CLASS_STORAGE_IDE: u16 = 0x0101;
pub const PCI_HEADER_TYPE: u8 = 0x0e;
pub const PCI_BASE_ADDRESS_0: u8 = 0x10;
pub const PCI_CAPABILITY_LIST: u8 = 0x34;
pub const PCI_ROM_ADDRESS: u8 = 0x30;
pub const PCI_BRIDGE_CONTROL: u8 = 0x3e;
pub const PCI_BRIDGE_CTL_VGA: u16 = 0x0008;
pub const PCI_STATUS_CAP_LIST: u16 = 0x0010;
pub const PCI_COMMAND_IO: u16 = 0x0001;
pub const PCI_COMMAND_MEMORY: u16 = 0x0002;
pub const PCI_COMMAND_DECODE_ENABLE: u16 = PCI_COMMAND_MEMORY | PCI_COMMAND_IO;
pub const PCI_HEADER_TYPE_MULTIFUNCTION: u8 = 0x80;
pub const PCI_HEADER_TYPE_BRIDGE: u8 = 0x01;
pub const PCI_BASE_ADDRESS_IO_MASK: u32 = !0x3;
pub const PCI_BASE_ADDRESS_MEM_MASK: u32 = !0xf;
pub const PCI_ROM_ADDRESS_MASK: u32 = 0xffff_f000;
pub const PCI_ROM_ADDRESS_ENABLE: u32 = 0x1;
/// capability layout: access.c pci_find_capability (ttl 48, pos >
/// PCI_CONFIG_SIZE 0x40); pci_regs.h cap ids + PCIe cap offsets.
pub const PCI_CAP_ID_EXP: u8 = 0x10;
pub const PCI_CONFIG_SIZE: u8 = 0x40;
pub const PCI_EXP_FLAGS: u8 = 2; // cap-relative word offset
pub const PCI_EXP_FLAGS_TYPE: u16 = 0x00f0;
pub const PCI_EXP_DEVCAP: u8 = 4; // cap-relative dword
pub const PCI_EXP_DEVCAP_EXT_TAG: u32 = 0x0000_0020;
pub const PCI_EXP_DEVCTL: u8 = 8; // cap-relative word
pub const PCI_EXP_DEVCTL_EXT_TAG: u16 = 0x0100;
/// quirks.c:862-870 (ICH LPC registers + enables).
pub const ICH_PMBASE: u8 = 0x40;
pub const ICH_ACPI_CNTL: u8 = 0x44;
pub const ICH4_ACPI_EN: u8 = 0x10;
pub const ICH4_GPIOBASE: u8 = 0x58;
pub const ICH4_GPIO_CNTL: u8 = 0x5c;
pub const ICH4_GPIO_EN: u8 = 0x10;
pub const ICH6_ACPI_EN: u8 = 0x80;
pub const ICH6_GPIOBASE: u8 = 0x48;
pub const ICH6_GPIO_CNTL: u8 = 0x4c;
pub const ICH6_GPIO_EN: u8 = 0x10;
/// quirks.c:999-1002 (`ich7_lpc_generic_decode` reg set).
pub const ICH_LPC_DECODES: [u8; 4] = [0x84, 0x88, 0x8c, 0x90];
/// include/linux/pci.h PCI_ANY_ID.
pub const PCI_ANY_ID: u32 = 0xffff_ffff;
/// pci.h resource indices: STD 0..5, ROM 6, BRIDGE 7 with CONFIG_PCI_IOV off.
pub const PCI_STD_RESOURCE_END: usize = 5;
pub const PCI_ROM_RESOURCE: usize = 6;
pub const PCI_BRIDGE_RESOURCES: usize = 7;
pub const PCI_BRIDGE_RESOURCE_NUM: usize = 4;
pub const NRES: usize = PCI_BRIDGE_RESOURCES + PCI_BRIDGE_RESOURCE_NUM;
/// This-VM q35 bus-0 geometry: 6 devices (golden-verified).
pub const NDEV: usize = 16;
pub const NWIN: usize = 16;

/// `pci_type_str` (probe.c:1978-2013): the PCIe device/port-type
/// string table; the conventional legs are the two constants.
pub const PCIE_TYPE_STR: [&[u8]; 11] = [
    b"PCIe Endpoint",
    b"PCIe Legacy Endpoint",
    b"PCIe unknown",
    b"PCIe unknown",
    b"PCIe Root Port",
    b"PCIe Switch Upstream Port",
    b"PCIe Switch Downstream Port",
    b"PCIe to PCI/PCI-X bridge",
    b"PCI/PCI-X to PCIe bridge",
    b"PCIe Root Complex Integrated Endpoint",
    b"PCIe Root Complex Event Collector",
];
pub const CONVENTIONAL_ENDPOINT: &[u8] = b"conventional PCI endpoint";

/// pci-driver.c `struct bus_type pci_bus_type` (the fields the F.8
/// model carries this era; match/probe/remove: recorded gap, see
/// the module docs).
pub static PCI_BUS_TYPE: BusType = BusType {
    name: b"pci",
    dev_name: None, // PCI devices always carry dev_set_name
    match_fn: None,
    probe: None,
    remove: None,
    driver_override: false,
    offline_fn: false,
    online_fn: false,
    uevent: Some(pci_uevent),
};

/// A small no_std formatter for the PCI uevent variables. `%0*X` is a
/// minimum width, so values wider than the requested width are not
/// truncated.
struct PciUeventFmt {
    buf: [u8; 256],
    len: usize,
}

impl PciUeventFmt {
    fn new() -> Self {
        Self {
            buf: [0; 256],
            len: 0,
        }
    }

    fn push(&mut self, bytes: &[u8]) -> Result<(), i32> {
        if self.len + bytes.len() > self.buf.len() {
            return Err(base::model::ENOMEM);
        }
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(())
    }

    fn hex(&mut self, mut value: u32, width: usize) -> Result<(), i32> {
        const HEX: &[u8; 16] = b"0123456789ABCDEF";
        let mut digits = [0u8; 8];
        let mut first = digits.len();
        loop {
            first -= 1;
            digits[first] = HEX[(value & 0xf) as usize];
            value >>= 4;
            if value == 0 {
                break;
            }
        }
        let count = digits.len() - first;
        for _ in 0..width.saturating_sub(count) {
            self.push(b"0")?;
        }
        self.push(&digits[first..])
    }

    fn commit(&mut self, env: &mut kobject::UeventEnv) -> Result<(), i32> {
        let ret = env.add(&self.buf[..self.len]);
        self.len = 0;
        if ret == 0 {
            Ok(())
        } else {
            Err(ret)
        }
    }
}

fn pci_uevent_fill(data: PciUeventData, env: &mut kobject::UeventEnv) -> Result<(), i32> {
    let mut f = PciUeventFmt::new();
    f.push(b"PCI_CLASS=")?;
    f.hex(data.class, 4)?;
    f.commit(env)?;

    f.push(b"PCI_ID=")?;
    f.hex(u32::from(data.vendor), 4)?;
    f.push(b":")?;
    f.hex(u32::from(data.device), 4)?;
    f.commit(env)?;

    f.push(b"PCI_SUBSYS_ID=")?;
    f.hex(u32::from(data.subsystem_vendor), 4)?;
    f.push(b":")?;
    f.hex(u32::from(data.subsystem_device), 4)?;
    f.commit(env)?;

    f.push(b"PCI_SLOT_NAME=")?;
    f.push(&data.slot_name[..data.slot_name_len as usize])?;
    f.commit(env)?;

    f.push(b"MODALIAS=pci:v")?;
    f.hex(u32::from(data.vendor), 8)?;
    f.push(b"d")?;
    f.hex(u32::from(data.device), 8)?;
    f.push(b"sv")?;
    f.hex(u32::from(data.subsystem_vendor), 8)?;
    f.push(b"sd")?;
    f.hex(u32::from(data.subsystem_device), 8)?;
    f.push(b"bc")?;
    f.hex((data.class >> 16) & 0xff, 2)?;
    f.push(b"sc")?;
    f.hex((data.class >> 8) & 0xff, 2)?;
    f.push(b"i")?;
    f.hex(data.class & 0xff, 2)?;
    f.commit(env)?;
    Ok(())
}

/// ≙ `pci_uevent()` (pci-driver.c:1611-1641), over the normal-header
/// record captured by `pci_setup_device` and attached before device_add.
fn pci_uevent(
    model: &DeviceModel,
    _tab: &KobjectTable,
    did: Did,
    env: &mut kobject::UeventEnv,
) -> i32 {
    let Some(data) = model.dev(did).and_then(|d| d.pci_uevent) else {
        return base::model::ENODEV;
    };
    match pci_uevent_fill(data, env) {
        Ok(()) => 0,
        Err(error) => error,
    }
}

/// probe.c:80-84 `struct class pcibus_class` (name "pci_bus" —
/// the dev_printk prefix for the bus device when it has no
/// bus_type: `pci_bus 0000:00: ` in the golden #9 lines).
pub static PCIBUS_CLASS: ClassType = ClassType { name: b"pci_bus" };

/// ≙ `pci_driver_init()` (pci-driver.c:1769-1790,
/// postcore_initcall): `bus_register(&pci_bus_type)` (+ the
/// CONFIG_PCIEPORTBUS pcie_port_bus_type leg recorded absent —
/// no pcie_port service device_adds this era — and
/// dma_debug_add_bus, a recorded no-op field leg).
pub fn pci_driver_init(model: &mut DeviceModel, tab: &mut KobjectTable) -> i32 {
    base::bus::bus_register(model, tab, &PCI_BUS_TYPE)
}

/// ≙ `pcibus_class_init()` (probe.c:89-92, postcore_initcall):
/// `class_register(&pcibus_class)`.
pub fn pcibus_class_init(model: &mut DeviceModel, tab: &mut KobjectTable) -> i32 {
    base::class::class_register(model, tab, &PCIBUS_CLASS)
}

// --- config access ---------------------------------------------------------

const PCIBIOS_BAD_REGISTER_NUMBER: i32 = 0x87;

#[cfg(test)]
std::thread_local! {
    static FAIL_READ: core::cell::Cell<(u32, u8)> =
        const { core::cell::Cell::new((u32::MAX, 0)) };
}

fn config_aligned(reg: u32, len: u8) -> bool {
    matches!(len, 1 | 2 | 4) && reg & (u32::from(len) - 1) == 0
}

/// `pci_bus_read_config_*` via `bus->ops` (drivers/pci/access.c):
/// route to the F.9b-1 raw ops selected on `PciTable`. Another
/// selector is the honest -EINVAL (the caller's endstate gates
/// pin Conf1 before any scan).
pub fn cfg_read(t: &PciTable, io: &PciIo, bus: u32, devfn: u32, reg: u32, len: u8) -> (i32, u32) {
    if !config_aligned(reg, len) {
        // The C wrapper leaves its out parameter untouched in this case.
        return (PCIBIOS_BAD_REGISTER_NUMBER, 0);
    }
    #[cfg(test)]
    if FAIL_READ.with(|fault| fault.get() == (reg, len)) {
        // Test-only fault injection at the same wrapper boundary as the
        // pinned gdb probes. The wrapper publishes the width-specific error
        // response even though the raw operation failed.
        return (
            crate::PCIBIOS_DEVICE_NOT_FOUND,
            u32::MAX >> (32 - u32::from(len) * 8),
        );
    }
    let (rc, data) = match t.raw_pci_ops {
        RawOps::Conf1 => direct::conf1_read(io, 0, bus, devfn, reg, len),
        RawOps::Conf2 => direct::conf2_read(io, 0, bus, devfn, reg, len),
        _ => (-22, 0xffff_ffff),
    };
    // PCI_OP_READ assigns through a pointer of the requested width.
    let mask = u32::MAX >> (32 - u32::from(len) * 8);
    (rc, if rc == 0 { data & mask } else { mask })
}

/// `pci_bus_write_config_*` via `bus->ops->write`.
pub fn cfg_write(
    t: &mut PciTable,
    io: &PciIo,
    bus: u32,
    devfn: u32,
    reg: u32,
    len: u8,
    val: u32,
) -> i32 {
    if !config_aligned(reg, len) {
        return PCIBIOS_BAD_REGISTER_NUMBER;
    }
    match t.raw_pci_ops {
        RawOps::Conf1 => direct::conf1_write(io, 0, bus, devfn, reg, len, val),
        RawOps::Conf2 => direct::conf2_write(io, 0, bus, devfn, reg, len, val),
        _ => -22,
    }
}

/// access.c `pci_bus_read_dev_vendor_id` → the generic leg
/// (:2575-2596, pinned): first read; POSSIBLE_ERROR/0/0xffff/
/// 0xffff0000 bail. The timeout msleep retry loop cannot engage
/// at boot for an instantly-answering q35 (and would print
/// "ready after %dms" — absent from golden); a second failed
/// read inside a would-be retry loop is out of model → false.
pub fn pci_bus_read_dev_vendor_id(t: &PciTable, io: &PciIo, bus: u32, devfn: u32) -> Option<u32> {
    let (rc, l) = cfg_read(t, io, bus, devfn, 0, 4);
    if rc != 0 {
        return None;
    }
    if l == 0xffff_ffff || l == 0x0000_0000 || l == 0x0000_ffff || l == 0xffff_0000 {
        return None;
    }
    Some(l)
}

// --- objects ---------------------------------------------------------------

/// One `struct resource` entry (the tree slot IS the resource;
/// `rid == RNIL` ≙ upstream's all-zero unallocated entry).
/// `flags` mirrors the tree slot's flags and carries upstream's
/// `res->flags` gate semantics: zeroed by `__pci_read_base`'s
/// `fail:` leg, gated by `if (res->flags)` before the print.
#[derive(Clone, Copy)]
pub struct DevRes {
    pub rid: Rid,
    pub flags: u64,
    pub start: u64,
    pub end: u64,
}

pub const DEVRES_ZERO: DevRes = DevRes {
    rid: RNIL,
    flags: 0,
    start: 0,
    end: 0,
};

/// One `struct pci_dev` (the fields this era's legs touch).
#[derive(Clone, Copy)]
pub struct PciDevRec {
    pub used: bool,
    pub devfn: u8,
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
    pub class: u32, // ≙ dev->class (upper 3 bytes), probe.c:2071
    pub revision: u8,
    pub hdr_type: u8, // FIELD_GET(PCI_HEADER_TYPE_MASK) :2038
    pub multifunction: bool,
    pub is_added: bool,
    pub pcie_cap: u8, // ≙ dev->pcie_cap_reg (0 = not PCIe)
    pub pcie_type: u8,
    pub cfg_size: u32,
    pub ext_tag_set: bool, // DEVCTL EXT_TAG after configure
    pub rom_base_reg: u8,  // ≙ dev->rom_base_reg (0 = no ROM leg)
    pub name: [u8; 16],    // ≙ dev_name "%04x:%02x:%02x.%d"
    pub name_len: u8,
    pub res: [DevRes; NRES],
    pub did: Did, // the F.8 driver-model device (NONE pre-add)
}

pub const PCIDEV_ZERO: PciDevRec = PciDevRec {
    used: false,
    devfn: 0,
    vendor: 0,
    device: 0,
    subsystem_vendor: 0,
    subsystem_device: 0,
    class: 0,
    revision: 0,
    hdr_type: 0,
    multifunction: false,
    is_added: false,
    pcie_cap: 0,
    pcie_type: 0,
    cfg_size: 0,
    ext_tag_set: false,
    rom_base_reg: 0,
    name: [0; 16],
    name_len: 0,
    res: [DEVRES_ZERO; NRES],
    did: NONE,
};

/// One root bus + its host bridge (single root this era).
pub struct PciObjects {
    pub ready: bool,
    pub domain: u16,
    pub busnr: u8,
    pub bus_end: u8,
    pub bridge_did: Did,
    pub bus_did: Did,
    /// ≙ `bus->resources` (the `pci_bus_add_resource` list-append,
    /// bus.c:64-76) — the window tree slots in append order
    /// (windows themselves are UNLINKED from the global roots —
    /// verified era fact, i386.c:236-249 touches bridge self-res
    /// only).
    pub wins: [Rid; NWIN],
    pub nwin: usize,
    /// ≙ `bus->busn_res` (the [bus 00-ff] entry of #9).
    pub busn_rid: Rid,
    pub devs: [PciDevRec; NDEV],
    /// The device slots in `bus->devices` order.
    pub dev_order: [usize; NDEV],
    pub ndev: usize,
    /// The `pci_do_fixups` header-phase hook count actually run
    /// across all devices (endstate gate input).
    pub fixups_run: usize,
    /// Final-phase hook count and the global `pci_pci_problems` state.
    pub final_fixups_run: usize,
    pub pci_pci_problems: i32,
    pub apply_final_quirks: bool,
    /// ≙ `struct pci_host_bridge`'s native-control bits — the
    /// OSC_OWNER decode of `root->osc_control_set`
    /// (acpi_pci_root_create, pci_root.c:1070-1082). Set once by
    /// [`PciObjects::host_bridge_osc_owner`] between
    /// `pci_create_root_bus` and the "OS native features" print.
    pub native_shpc_hotplug: bool,
    pub native_pcie_hotplug: bool,
    pub native_pme: bool,
    pub native_aer: bool,
    pub native_ltr: bool,
    pub native_dpc: bool,
}

impl PciObjects {
    pub const NEW: PciObjects = PciObjects {
        ready: false,
        domain: 0,
        busnr: 0,
        bus_end: 0,
        bridge_did: NONE,
        bus_did: NONE,
        wins: [RNIL; NWIN],
        nwin: 0,
        busn_rid: RNIL,
        devs: [PCIDEV_ZERO; NDEV],
        dev_order: [0; NDEV],
        ndev: 0,
        fixups_run: 0,
        final_fixups_run: 0,
        pci_pci_problems: 0,
        apply_final_quirks: false,
        native_shpc_hotplug: false,
        native_pcie_hotplug: false,
        native_pme: false,
        native_aer: false,
        native_ltr: false,
        native_dpc: false,
    };

    /// `≙ res->parent` for a device resource: the tree slot's
    /// parent link (window slot when claimed; RNIL when free).
    pub fn res_parent(&self, tree: &ResourceTree, r: &DevRes) -> Rid {
        if r.rid == RNIL {
            return RNIL;
        }
        tree.parent(r.rid)
    }

    /// ≙ `pci_get_slot(bus, devfn)` (search.c) over the devices
    /// list.
    pub fn get_slot(&self, devfn: u8) -> Option<usize> {
        (0..self.ndev).find(|k| {
            self.devs[self.dev_order[*k]].used && self.devs[self.dev_order[*k]].devfn == devfn
        })
    }

    /// `%04x:%02x` (bus/bridge names; probe.c:1036/:1063).
    pub fn format_busname(domain: u16, bus: u8, out: &mut [u8; 8]) -> usize {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut n = 0usize;
        for k in (0..4u32).rev() {
            out[n] = HEX[((domain >> (4 * k)) & 0xf) as usize];
            n += 1;
        }
        out[n] = b':';
        n += 1;
        for k in (0..2u32).rev() {
            out[n] = HEX[((bus >> (4 * k)) & 0xf) as usize];
            n += 1;
        }
        n
    }

    /// `%04x:%02x:%02x.%d` (dev_set_name, probe.c:2064-2066).
    pub fn format_devname(domain: u16, bus: u8, devfn: u8, out: &mut [u8; 16]) -> usize {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut n = 0usize;
        for k in (0..4u32).rev() {
            out[n] = HEX[((domain >> (4 * k)) & 0xf) as usize];
            n += 1;
        }
        out[n] = b':';
        n += 1;
        for k in (0..2u32).rev() {
            out[n] = HEX[((bus >> (4 * k)) & 0xf) as usize];
            n += 1;
        }
        out[n] = b':';
        n += 1;
        // `%02x` of PCI_SLOT (HEX: 00:1f.0, never 00:31.0).
        let slot = (devfn >> 3) as usize;
        out[n] = HEX[(slot >> 4) & 0xf];
        n += 1;
        out[n] = HEX[slot & 0xf];
        n += 1;
        out[n] = b'.';
        n += 1;
        out[n] = b'0' + (devfn & 7); // `%d` of PCI_FUNC
        n + 1
    }

    /// The OSC_OWNER decode of `acpi_pci_root_create`
    /// (pci_root.c:1064-1070): each native-control bit the platform
    /// did NOT grant is CLEARED — the pinned macro is
    /// `if (!(ctrl & bit)) flag = 0;` (pci_root.c:996-1000), acting
    /// on the all-1 defaults from `pci_init_host_bridge`
    /// (probe.c:672-677). Bit values are the OSC_PCI_* control
    /// constants (include/linux/acpi.h:600-616; the ACPI-side
    /// negotiator in drivers/acpi/acpi-parse/src/osc.rs uses the
    /// same layout).
    pub fn host_bridge_osc_owner(&mut self, ctrl: u32) {
        if ctrl & 0x1 == 0 {
            // OSC_PCI_EXPRESS_NATIVE_HP_CONTROL
            self.native_pcie_hotplug = false;
        }
        if ctrl & 0x2 == 0 {
            // OSC_PCI_SHPC_NATIVE_HP_CONTROL
            self.native_shpc_hotplug = false;
        }
        if ctrl & 0x4 == 0 {
            // OSC_PCI_EXPRESS_PME_CONTROL
            self.native_pme = false;
        }
        if ctrl & 0x8 == 0 {
            // OSC_PCI_EXPRESS_AER_CONTROL
            self.native_aer = false;
        }
        if ctrl & 0x20 == 0 {
            // OSC_PCI_EXPRESS_LTR_CONTROL
            self.native_ltr = false;
        }
        if ctrl & 0x80 == 0 {
            // OSC_PCI_EXPRESS_DPC_CONTROL
            self.native_dpc = false;
        }
    }
}

/// `pci_resource_name` (pci.c:813-828): "BAR 0".."BAR 5", "ROM",
/// and the bridge-window names (the quirk stash index 13 →
/// "Bridge"). Returns the name bytes for a resource index.
pub fn pci_resource_name(idx: usize, out: &mut [u8; 8]) -> &[u8] {
    if idx < 6 {
        out[0] = b'B';
        out[1] = b'A';
        out[2] = b'R';
        out[3] = b' ';
        out[4] = b'0' + idx as u8;
        &out[..5]
    } else if idx == PCI_ROM_RESOURCE {
        b"ROM"
    } else {
        b"Bridge"
    }
}

// --- pci_create_root_bus ---------------------------------------------------

/// A `_CRS`-derived window pre-coalescing (the payload's ACPI leg
/// supplies the flags — kind | `IORESOURCE_WINDOW` iff the _CRS
/// descriptor is producer (acpi Decode=Producer ⇒ WINDOW,
/// acpi.c:acpi_decode_space), and the final `IORESOURCE_BUS` spec
/// from `root->secondary`; the `offset` field of the upstream
/// `resource_list_entry` is always 0 on this firmware — recorded
/// with the identity bus<->resource translation).
#[derive(Clone, Copy)]
pub struct WindowSpec {
    /// The resource flags (kind, maybe WINDOW; BUS for busn).
    pub flags: u64,
    pub start: u64,
    pub end: u64,
}

const WS_DEAD: WindowSpec = WindowSpec {
    flags: 0,
    start: 0,
    end: 0,
};

/// One original ACPI `_CRS` MEM/IO resource before root insertion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcpiRootResource {
    pub start: u64,
    pub end: u64,
    pub flags: u64,
}

/// Original resource identities and their insertion outcomes. `rids` retains
/// even conflict-destroyed identities for diagnostics; `surviving` identifies
/// list entries which remain eligible for the PCI bus list.
#[derive(Clone, Copy, Debug)]
pub struct AcpiRootResourceList {
    pub rids: [Rid; NWIN],
    pub surviving: [bool; NWIN],
    pub conflicts: [bool; NWIN],
    pub conflict_with: [Rid; NWIN],
    pub n: usize,
}

impl Default for AcpiRootResourceList {
    fn default() -> Self {
        Self::new()
    }
}

impl AcpiRootResourceList {
    pub const fn new() -> Self {
        Self {
            rids: [RNIL; NWIN],
            surviving: [false; NWIN],
            conflicts: [false; NWIN],
            conflict_with: [RNIL; NWIN],
            n: 0,
        }
    }

    /// Release records still owned by this list after a later root-creation
    /// failure. Conflict-destroyed and already-coalesced slots are absent and
    /// are skipped; surviving linked records are unlinked before being freed.
    pub fn release(&self, tree: &mut ResourceTree) {
        for index in 0..self.n {
            if !self.surviving[index] {
                continue;
            }
            let rid = self.rids[index];
            if rid == RNIL || tree.slot(rid).is_none() {
                continue;
            }
            if tree.parent(rid) != RNIL {
                let _ = tree.release_resource(rid);
            }
            tree.free_resource(rid);
        }
    }
}

/// `pci_acpi_root_add_resources`: allocate every original `_CRS` object before
/// inserting any of them, then insert in list order with conflict destruction.
/// Earlier successful insertions are retained when a later entry conflicts.
pub fn acpi_root_add_resources(
    tree: &mut ResourceTree,
    iomem_root: Rid,
    ioport_root: Rid,
    resources: &[AcpiRootResource],
    name: &[u8],
) -> Result<AcpiRootResourceList, i32> {
    if resources.len() > NWIN {
        return Err(-28);
    }
    let needs_mem = resources
        .iter()
        .any(|r| r.flags & resource::IORESOURCE_MEM != 0);
    let needs_io = resources
        .iter()
        .any(|r| r.flags & resource::IORESOURCE_IO != 0);
    if (needs_mem && iomem_root == RNIL) || (needs_io && ioport_root == RNIL) {
        return Err(-22);
    }
    if resources.iter().any(|r| {
        r.flags & (resource::IORESOURCE_MEM | resource::IORESOURCE_IO) == 0 || r.end < r.start
    }) {
        return Err(-22);
    }

    let mut list = AcpiRootResourceList::new();
    for (index, resource) in resources.iter().enumerate() {
        let rid = tree.new_resource(resource.start, resource.end, name, resource.flags, 0);
        if rid == RNIL {
            list.release(tree);
            return Err(-12);
        }
        list.rids[index] = rid;
        list.surviving[index] = true;
        list.n += 1;
    }

    for (index, resource) in resources.iter().enumerate().take(list.n) {
        let rid = list.rids[index];
        let flags = resource.flags;
        let root = if flags & resource::IORESOURCE_MEM != 0 {
            iomem_root
        } else {
            ioport_root
        };
        if rid == root {
            continue;
        }
        let conflict = tree.insert_resource_conflict(root, rid);
        if conflict != RNIL {
            tree.free_resource(rid);
            list.surviving[index] = false;
            list.conflicts[index] = true;
            list.conflict_with[index] = conflict;
        }
    }
    Ok(list)
}

/// ≙ `pci_create_root_bus()` (probe.c:1239-1264) +
/// `pci_register_host_bridge()` (:995-1160), single-root era:
/// name the bridge `pci%04x:%02x` (:1036-1037) and `device_add`
/// with parent NULL (:1045, pci_root.c:1045); name the bus
/// `%04x:%02x` (:1063), attach `pcibus_class`, parent = bridge
/// (:1060-1061), `device_register` (:1066); the #8 line from the
/// `!parent` pr_info leg (:1077-1080); the coalesce loop
/// (:1089-1106); per window: `pci_bus_add_resource` list-append
/// (bus.c:64-76) + the #9 `%pR` print (:1141); the bus-number
/// resource last (the payload appended `root->secondary` in
/// `acpi_pci_root_add`, pci_root.c) through
/// `pci_bus_insert_busn_res` (recorded: slot only, silent).
#[allow(clippy::too_many_arguments)]
pub fn pci_create_root_bus(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    model: &mut DeviceModel,
    tab: &mut KobjectTable,
    domain: u16,
    busnr: u8,
    bus_end: u8,
    windows: &[WindowSpec],
) -> i32 {
    pci_create_root_bus_with_resource_ids(
        o,
        t,
        tree,
        model,
        tab,
        domain,
        busnr,
        bus_end,
        windows,
        &[],
        None,
        None,
    )
}

/// ACPI variant which reuses original resource objects and optionally installs
/// the host bridge's ACPI companion between initialization and `device_add`.
#[allow(clippy::too_many_arguments)]
pub fn pci_create_root_bus_with_resource_ids(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    model: &mut DeviceModel,
    tab: &mut KobjectTable,
    domain: u16,
    busnr: u8,
    bus_end: u8,
    windows: &[WindowSpec],
    resource_ids: &[Rid],
    companion: Option<&[u8]>,
    mut root_list: Option<&mut AcpiRootResourceList>,
) -> i32 {
    if !resource_ids.is_empty() && resource_ids.len() != windows.len() {
        return -22;
    }
    if !resource_ids.is_empty() && windows.len() > NWIN {
        return -28;
    }
    for (index, &rid) in resource_ids.iter().enumerate() {
        if rid == RNIL {
            continue;
        }
        if windows[index].flags & resource::IORESOURCE_BUS != 0 {
            return -22;
        }
        let Some(rec) = tree.slot(rid) else {
            return -22;
        };
        if tree.parent(rid) == RNIL
            || rec.start != windows[index].start
            || rec.end != windows[index].end
            || rec.flags != windows[index].flags
        {
            return -22;
        }
        for prior in &resource_ids[..index] {
            if *prior == rid {
                return -22;
            }
        }
    }
    o.ready = true;
    o.domain = domain;
    o.busnr = busnr;
    o.bus_end = bus_end;
    // pci_init_host_bridge :672-677: every native-control bit
    // starts 1; the OSC_OWNER decode in acpi_pci_root_create later
    // CLEARS the ones the platform did not grant (the pinned macro
    // is `if (!(ctrl & bit)) flag = 0;`, pci_root.c:996-1000).
    o.native_shpc_hotplug = true;
    o.native_pcie_hotplug = true;
    o.native_pme = true;
    o.native_aer = true;
    o.native_ltr = true;
    o.native_dpc = true;

    // :1036-1037 dev_set_name(bridge) "pci%04x:%02x"; :1045
    // device_add (parent NULL).
    let mut bname = [0u8; 16];
    bname[0] = b'p';
    bname[1] = b'c';
    bname[2] = b'i';
    let mut nb = 3usize;
    let mut tmp = [0u8; 8];
    let nt = PciObjects::format_busname(domain, busnr, &mut tmp);
    bname[3..3 + nt].copy_from_slice(&tmp[..nt]);
    nb += nt;
    let bridge_init = DeviceInit {
        name: Some(&bname[..nb]),
        parent: NONE,
        bus: None, // host-bridge device: no bus_type
        class: None,
        platform: None,
        has_release: true,
        id: 0,
        kobj_parent: kobject::NIL,
        offline: false,
        offline_disabled: false,
    };
    let (bdid, err) = if let Some(hid) = companion {
        let did = model.device_initialize(tab, &bridge_init);
        if did == NONE {
            return -12;
        }
        model.set_acpi_companion(did, hid);
        let err = model.device_add(tab, did);
        (did, err)
    } else {
        model.device_register(tab, &bridge_init)
    };
    if err != 0 {
        return err; // :1046-1047 goto free
    }
    o.bridge_did = bdid;

    // :1060-1066: class pcibus_class, parent = bridge, name
    // "%04x:%02x", device_register.
    let mut gname = [0u8; 8];
    let ng = PciObjects::format_busname(domain, busnr, &mut gname);
    let (gdid, err) = model.device_register(
        tab,
        &DeviceInit {
            name: Some(&gname[..ng]),
            parent: bdid,
            bus: None, // pcibus is a CLASS here; bus_type-less
            class: Some(&PCIBUS_CLASS),
            platform: None,
            has_release: true, // release_pcibus_dev (probe.c:85)
            id: 0,
            kobj_parent: kobject::NIL,
            offline: false,
            offline_disabled: false,
        },
    );
    if err != 0 {
        return err;
    }
    o.bus_did = gdid;

    // :1077-1080 (parent NULL → pr_info) #8.
    t.push_print(PciPrint::HostBridgeToBus { domain, bus: busnr });

    // :1089-1106 coalesce: single forward pass — each entry
    // compared to its NEXT; full-flags equality (offset equality is
    // trivial, both 0) and adjacency merge `res` INTO `next`
    // (:1102), the merge-marker zeroing kills `res` (:1103-1104);
    // the iterator then stands on the grown `next` so runs of 3+
    // coalesce in the one pass. Operate on a working copy.
    let mut ws = [WS_DEAD; NWIN];
    let n = windows.len();
    if n > NWIN {
        return -28; // -ENOSPC capacity (caller gate: out of model)
    }
    ws[..n].copy_from_slice(&windows[..n]);
    let mut ids = [RNIL; NWIN];
    if !resource_ids.is_empty() {
        ids[..n].copy_from_slice(resource_ids);
    }
    let mut i = 0usize;
    while i + 1 < n {
        if ws[i].flags == ws[i + 1].flags && ws[i].end.checked_add(1) == Some(ws[i + 1].start) {
            let start = ws[i].start;
            ws[i + 1].start = start;
            if ids[i + 1] != RNIL {
                tree.set_range(ids[i + 1], start, ws[i + 1].end);
            }
            if ids[i] != RNIL {
                let old = ids[i];
                tree.set_range(old, 0, 0);
                tree.set_flags(old, 0);
                if tree.parent(old) != RNIL {
                    let rc = tree.release_resource(old);
                    if rc != 0 {
                        return rc;
                    }
                }
                tree.free_resource(old);
                if let Some(list) = root_list.as_mut() {
                    if let Some(index) = list.rids[..list.n].iter().position(|&rid| rid == old) {
                        list.surviving[index] = false;
                    }
                }
                ids[i] = RNIL;
            }
            ws[i] = WS_DEAD;
        }
        i += 1;
    }

    // :1109-1144 initial resources: dead markers released (:1112-
    // 1116), windows appended + printed. The bus resource is
    // appended LAST by the payload's acpi side (root->secondary);
    // the payload passes it as the final `IORESOURCE_BUS` spec —
    // :1127 pci_bus_insert_busn_res for it, else :1130
    // pci_bus_add_resource; #9 print :1141 for every live entry
    // (the PRINT carries the list entry's flags; the busn SLOT
    // carries the busn_res state incl. PCI_FIXED per :3327).
    for (index, w) in ws[..n].iter().enumerate() {
        if w.flags == 0 && w.start == 0 && w.end == 0 {
            continue; // :1112-1116 release_resource + destroy
        }
        if w.flags & resource::IORESOURCE_BUS != 0 {
            // :1127-1128 pci_bus_insert_busn_res(bus, bus->number,
            // res->end): busn_res := [busnr..end]
            // BUS|PCI_FIXED (:3319-3327), requested under the
            // domain busn root (:3326 get_pci_domain_busn_res) —
            // the domain root is unmodelled (its only consumers
            // are bus rescan/hotplug, outside this era), so the
            // slot stands parentless; conflict leg (:3332-3336)
            // cannot fire (single root).
            o.busn_rid = tree.new_resource(
                w.start,
                w.end,
                b"PCI busn",
                resource::IORESOURCE_BUS | resource::IORESOURCE_PCI_FIXED,
                0,
            );
        } else {
            if o.nwin >= NWIN {
                return -28;
            }
            let rid = if ids[index] != RNIL {
                ids[index]
            } else {
                let rid = tree.new_resource(w.start, w.end, b"PCI host bridge window", w.flags, 0);
                if rid == RNIL {
                    return -28;
                }
                rid
            };
            o.wins[o.nwin] = rid;
            o.nwin += 1;
        }
        // :1133-1141: offset == 0 on this firmware → no
        // " (bus address ...)" suffix (the q35 hose offsets are
        // 0, arch/x86/pci/common.c pcibios_resource_to_bus).
        t.push_print(PciPrint::RootBusResource {
            start: w.start,
            end: w.end,
            flags: w.flags,
        });
    }

    // :1148-1150 pci_root_buses list add (single-root static
    // state — `o.ready` above is the model representation).
    0
}

// --- scan machine ----------------------------------------------------------

/// `pci_find_capability` (pci.c:467-476) =
/// `__pci_bus_find_cap_start` (pci.c:428-446: STATUS cap-list bit,
/// the header-type-selected start register) + the
/// `PCI_FIND_NEXT_CAP` walk (pci.h:139-171: ttl 48, break under
/// `PCI_STD_HEADER_SIZEOF` 64, ALIGN_DOWN to 4, break on id 0xff,
/// match id, else follow `PCI_CAP_LIST_NEXT`). Returns the cap
/// register offset, or 0.
pub fn find_cap(t: &PciTable, io: &PciIo, bus: u8, devfn: u8, hdr_type: u8, want: u8) -> u8 {
    let (_, status) = cfg_read(t, io, bus as u32, devfn as u32, PCI_STATUS as u32, 2);
    // The pinned start walk ignores the read result; the wrapper's error
    // response still participates in the CAP_LIST test.
    if status & (PCI_STATUS_CAP_LIST as u32) == 0 {
        return 0;
    }
    let start: u8 = match hdr_type {
        0x00 | 0x01 => PCI_CAPABILITY_LIST, // NORMAL / BRIDGE
        0x02 => 0x14,                       // PCI_CB_CAPABILITY_LIST
        _ => return 0,
    };
    let (_, posw) = cfg_read(t, io, bus as u32, devfn as u32, start as u32, 1);
    // PCI_FIND_NEXT_CAP likewise ignores the byte-read result and starts
    // with the wrapper's 0xff error response when the read fails.
    let mut pos = posw as u8;
    let mut ttl = 48i32; // PCI_FIND_CAP_TTL (pci.h:19)
    let mut found = 0u8;
    while ttl > 0 {
        ttl -= 1;
        if pos < 64 {
            // PCI_STD_HEADER_SIZEOF
            break;
        }
        pos &= !3u8; // ALIGN_DOWN(__pos, 4)
        let (_, ent) = cfg_read(t, io, bus as u32, devfn as u32, pos as u32, 2);
        let id = (ent & 0xff) as u8;
        if id == 0xff {
            break;
        }
        if id == want {
            found = pos;
            break;
        }
        pos = ((ent >> 8) & 0xff) as u8; // PCI_CAP_LIST_NEXT
    }
    found
}

/// ≙ `set_pcie_port_type` (probe.c:2137-2150: pcie_cap_reg/
/// pcie_type reads feeding `pci_is_pcie`/`pci_pcie_type`, which
/// `pci_type_str` and `pci_configure_extended_tags` consume; the
/// pcie_get_readrq/flow-control legs are silent QoS state,
/// recorded absent).
pub fn set_pcie_port_type(o: &mut PciDevRec, t: &PciTable, io: &PciIo, bus: u8, devfn: u8) {
    let cap = find_cap(t, io, bus, devfn, o.hdr_type, PCI_CAP_ID_EXP);
    if cap == 0 {
        return;
    }
    o.pcie_cap = cap;
    let (rc, flags) = cfg_read(
        t,
        io,
        bus as u32,
        devfn as u32,
        cap as u32 + PCI_EXP_FLAGS as u32,
        2,
    );
    if rc == 0 {
        o.pcie_type = ((flags & (PCI_EXP_FLAGS_TYPE as u32)) >> 4) as u8;
    }
}

/// ≙ `pci_type_str` (probe.c:1978-2013).
pub fn pci_type_str(o: &PciDevRec) -> &'static [u8] {
    if o.pcie_cap != 0 {
        let i = o.pcie_type as usize;
        if i < PCIE_TYPE_STR.len() {
            return PCIE_TYPE_STR[i];
        }
        return b"PCIe unknown";
    }
    match o.hdr_type {
        0x00 => CONVENTIONAL_ENDPOINT,
        PCI_HEADER_TYPE_BRIDGE => b"conventional PCI bridge",
        0x02 => b"CardBus bridge",
        _ => b"conventional PCI",
    }
}

/// `pci_size` (probe.c:94-115): `size = mask & maxbase`, its
/// lowest set bit (the decode size), and the all-1s-BAR validity
/// guard (:109-112).
pub fn pci_size(base: u64, maxbase: u64, mask: u64) -> u64 {
    let mut size = mask & maxbase; // the significant bits
    if size == 0 {
        return 0;
    }
    size &= !(size - 1); // lowest set bit = the extent
                         // base == maxbase is only valid if the BAR was programmed
                         // with all 1s across the whole mask:
    if base == maxbase && ((base | (size - 1)) & mask) != mask {
        return 0;
    }
    size
}

/// probe.c `pci_setup_device` (:2025-2115+): header/class/name
/// legs + `set_pcie_port_type` BEFORE the print, the #11
/// `pci_info` ([:%04x:%04x] type %02x class %#08x %s) as a ring
/// event, then `pci_read_bases(dev, 6, PCI_ROM_ADDRESS)` (:2118).
/// `hdr_type != NORMAL` devices reach the bridge legs upstream —
/// the caller's geometry gate pins bus 0 as endpoint-only
/// (golden: no header-1 devices), and this fn reports it.
#[allow(clippy::too_many_arguments)]
pub fn pci_setup_device(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
    l0: u32,
) -> Result<(), i32> {
    let d = &mut o.devs[slot_i];
    d.used = true;
    d.devfn = devfn;
    d.vendor = (l0 & 0xffff) as u16; // :2616
    d.device = ((l0 >> 16) & 0xffff) as u16; // :2617

    // :2032-2040 pci_hdr_type byte read (+ MFD bit).  The pinned wrapper
    // ignores the read error and publishes PCI_ERROR_RESPONSE; preserve that
    // value for the later header-type decision instead of returning -EINVAL.
    let (_, hdw) = cfg_read(t, io, bus as u32, devfn as u32, PCI_HEADER_TYPE as u32, 1);
    d.hdr_type = hdw as u8 & 0x7f;
    d.multifunction = hdw as u8 & PCI_HEADER_TYPE_MULTIFUNCTION != 0;

    // set_pcie_port_type runs BEFORE the device line (probe.c:2041).
    set_pcie_port_type(d, t, io, bus, devfn);

    // :2064-2066 dev_set_name.
    d.name_len = PciObjects::format_devname(o.domain, bus, devfn, &mut d.name) as u8;

    // :2068-2071 class dword (revision + 3-byte class).  pci_class also
    // ignores the read error and returns the wrapper's error response.
    let (_, class) = cfg_read(
        t,
        io,
        bus as u32,
        devfn as u32,
        PCI_CLASS_REVISION as u32,
        4,
    );
    d.revision = (class & 0xff) as u8;
    d.class = class >> 8;

    // :2075 cfg_size: PCIe devices answer 4096 (the ext-space test
    // leg pci_cfg_space_size_ext reads reg 0x100 — pinned: for
    // this VM the aliased/invalid legs never fire; recorded to
    // 256 for conventional, 4096 for PCIe without a live 0x100
    // probe — no model consumer reads it).
    d.cfg_size = if d.pcie_cap != 0 { 4096 } else { 256 };

    // :2088 pci_fixup_device(pci_fixup_early, dev) — recorded
    // no-op legs for these six devices (module docs).

    // :2094-2096 the #11 print (name prefix rides the payload's
    // device-prefix renderer; the ring carries the fields).
    t.push_print(PciPrint::DevAnnounce {
        name: d.name,
        name_len: d.name_len,
        vendor: d.vendor,
        device: d.device,
        hdr_type: d.hdr_type,
        class: d.class,
        type_str: type_str_id(pci_type_str(d)),
    });

    // :2100 re-read class (fixups may change it) — no early fixup
    // matched (recorded), so the print above used the same class.

    // :2118 pci_read_bases(dev, PCI_STD_NUM_BARS, PCI_ROM_ADDRESS)
    // — the header-0 leg only; a header-1 device reaches the
    // bridge-window reads + child scan (out of model per the
    // caller's geometry gate):
    if d.hdr_type != 0 {
        return Err(-5); // EIO: caller fails loud (never on q35)
    }
    pci_read_bases(o, t, tree, io, slot_i, bus, devfn);
    // pci_subsystem_ids keeps PCI_SET_ERROR_RESPONSE on bus failure.
    let read_id = |reg: u8| cfg_read(t, io, bus as u32, devfn as u32, reg as u32, 2).1 as u16;
    o.devs[slot_i].subsystem_vendor = read_id(PCI_SUBSYSTEM_VENDOR_ID);
    o.devs[slot_i].subsystem_device = read_id(PCI_SUBSYSTEM_ID);
    pci_legacy_ide_quirks(o, t, tree, io, slot_i, bus, devfn)
}

/// The `pci_type_str` table id for the ring (the byte-exact text
/// lives crate-side; the renderer maps id → the pinned
/// `PCIE_TYPE_STR` entry / the conventional constant; `Pcie(0xff)`
/// is the "PCIe unknown" marker).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TypeStr {
    Pcie(u8),
    ConventionalEndpoint,
}

pub fn type_str_id(s: &[u8]) -> TypeStr {
    if s == CONVENTIONAL_ENDPOINT {
        return TypeStr::ConventionalEndpoint;
    }
    for (i, v) in PCIE_TYPE_STR.iter().enumerate() {
        if *v == s {
            return TypeStr::Pcie(i as u8);
        }
    }
    TypeStr::Pcie(0xff) // "PCIe unknown" marker
}

/// probe.c `__pci_size_bars` (:166-180, std + ROM variants):
/// read / write-mask / read-size / restore, per BAR, under the
/// caller's decode-disable window.
#[allow(clippy::too_many_arguments)]
pub fn pci_size_bars(
    t: &mut PciTable,
    io: &PciIo,
    bus: u8,
    devfn: u8,
    mut pos: u8,
    count: usize,
    rom: bool,
    sizes: &mut [u32],
) {
    let mask = if rom {
        PCI_ROM_ADDRESS_MASK
    } else {
        0xffff_ffff
    };
    for sz in sizes.iter_mut().take(count) {
        // __pci_size_bars ignores read/write errors and uses the wrapper's
        // width-specific error response throughout mask/read/restore.
        let (_, orig) = cfg_read(t, io, bus as u32, devfn as u32, pos as u32, 4);
        cfg_write(t, io, bus as u32, devfn as u32, pos as u32, 4, mask);
        let (_, v) = cfg_read(t, io, bus as u32, devfn as u32, pos as u32, 4);
        *sz = v;
        cfg_write(t, io, bus as u32, devfn as u32, pos as u32, 4, orig);
        pos += 4;
    }
}

/// ≙ `__pci_read_base` (probe.c:206-327, the pinned 7.3.9 shape
/// `(dev, type, res, pos, sizes)`): `res->name = pci_name(dev)`
/// (:210 — the tree slot takes the DEVICE name, not "BAR n"; the
/// print label is `pci_resource_name`, :208), the config dword
/// read + `PCI_POSSIBLE_ERROR` guards (:212-228), the
/// `decode_bar`/ROM flag legs (:231-251), the MEM_64 upper-half
/// merge (:253-258: read `pos+4`, `l64 |= l<<32`,
/// `sz64 |= sizes[1]<<32`, `mask64 |= ~0<<32`), `pci_size` (:262),
/// the `sizeof`-gated >4GB legs (:270-287 — compiled out on
/// x86-64 where `pci_bus_addr_t`/`resource_size_t` are u64,
/// pinned), the identity bus<->resource round-trip (:291-309 —
/// the q35 hose offsets are 0 (common.c
/// `pcibios_resource_to_bus`), so `resource_to_bus(bus_to_resource
/// (A)) == A` holds by construction and the `IORESOURCE_UNSET`
/// mismatch leg cannot fire; recorded with F.9b-1's identity-map
/// record), the `fail:` zeroing (:316-317) and the `if
/// (res->flags)` print (:319-321). Returns true iff the resource
/// came out 64-bit (the caller's `pos +=` skip, :322).
#[allow(clippy::too_many_arguments)]
fn pci_read_base(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    bus: u8,
    devfn: u8,
    slot_i: usize,
    res_idx: usize,
    pos: u8,
    sz0: u32,
    sz1: u32,
    is_rom: bool,
) -> bool {
    // :209 res->name = pci_name(dev) — snapshot for the slot name
    // (borrow split).
    let mut nm = [0u8; 16];
    let nn = o.devs[slot_i].name_len as usize;
    nm[..nn].copy_from_slice(&o.devs[slot_i].name[..nn]);

    // :212-213 the BAR read (the sizes[] array is the caller's
    // __pci_size_bars pre-read).
    let (rc, l0) = cfg_read(t, io, bus as u32, devfn as u32, pos as u32, 4);
    let mut l = if rc == 0 { l0 } else { 0xffff_ffff };
    let mut sz = sz0;
    // :219-228 the two PCI_POSSIBLE_ERROR guards.
    if sz == 0xffff_ffff {
        sz = 0;
    }
    if l == 0xffff_ffff {
        l = 0;
    }

    let mut flags: u64;
    let (mut l64, mut sz64, mut mask64);
    if !is_rom {
        // :231-240 decode_bar + masks (IO_SPACE_LIMIT = 0xffff).
        flags = if l & 1 != 0 {
            (l & !PCI_BASE_ADDRESS_IO_MASK) as u64 | resource::IORESOURCE_IO
        } else {
            let mut f = (l & !PCI_BASE_ADDRESS_MEM_MASK) as u64 | resource::IORESOURCE_MEM;
            if l & 8 != 0 {
                f |= resource::IORESOURCE_PREFETCH;
            }
            if (l & 6) == 4 {
                f |= resource::IORESOURCE_MEM_64;
            }
            f
        };
        flags |= resource::IORESOURCE_SIZEALIGN; // :232
        if flags & resource::IORESOURCE_IO != 0 {
            l64 = (l & PCI_BASE_ADDRESS_IO_MASK) as u64;
            sz64 = (sz & PCI_BASE_ADDRESS_IO_MASK) as u64;
            mask64 = (PCI_BASE_ADDRESS_IO_MASK & 0xffff) as u64;
        } else {
            l64 = (l & PCI_BASE_ADDRESS_MEM_MASK) as u64;
            sz64 = (sz & PCI_BASE_ADDRESS_MEM_MASK) as u64;
            mask64 = PCI_BASE_ADDRESS_MEM_MASK as u64;
        }
    } else {
        // :241-250 the ROM leg — flags pre-set by the caller
        // (:372-373), |= ROM_ENABLE iff the enable bit, ROM mask.
        flags = o.devs[slot_i].res[res_idx].flags;
        if l & PCI_ROM_ADDRESS_ENABLE != 0 {
            flags |= resource::IORESOURCE_ROM_ENABLE;
        }
        l64 = (l & PCI_ROM_ADDRESS_MASK) as u64;
        sz64 = (sz & PCI_ROM_ADDRESS_MASK) as u64;
        mask64 = PCI_ROM_ADDRESS_MASK as u64;
    }

    // :253-258 MEM_64: merge the upper half (register pos+4,
    // sizes[1]) into the 64-bit computation.
    if flags & resource::IORESOURCE_MEM_64 != 0 {
        let (rc, lhi) = cfg_read(t, io, bus as u32, devfn as u32, pos as u32 + 4, 4);
        let lhi = if rc == 0 { lhi } else { 0xffff_ffff };
        l64 |= (lhi as u64) << 32;
        sz64 |= (sz1 as u64) << 32;
        mask64 |= !0u64 << 32;
    }

    // :260-266 the fail legs (`fail: res->flags = 0`).
    if sz64 == 0 {
        o.devs[slot_i].res[res_idx].flags = 0;
        return false;
    }
    let sz64 = pci_size(l64, sz64, mask64);
    if sz64 == 0 {
        // :263 the FW_BUG "invalid; can't size" print leg is OUT
        // OF MODEL (golden has none; the payload renderer
        // panic-gates such a ring event — the crate never emits
        // one and fails honestly instead).
        o.devs[slot_i].res[res_idx].flags = 0;
        return false;
    }
    // :291-309: identity bus->resource translation (q35 hose
    // offset 0 — the `inverted_region.start != region.start`
    // UNSET leg cannot fire; see the doc note).
    let start = l64;
    let end = l64 + sz64 - 1;

    let r = &mut o.devs[slot_i].res[res_idx];
    r.flags = flags;
    r.start = start;
    r.end = end;
    // The resource's tree slot (unlinked): the CLAIM legs
    // (pcibios_resource_survey_bus) link it. Storage deviation:
    // upstream's resources are inline in pci_dev; here the slot
    // IS the resource (allocated at fill time).
    if r.rid == RNIL {
        r.rid = tree.new_resource(start, end, &nm[..nn], flags, 0);
    } else {
        tree.set_range(r.rid, start, end);
        tree.set_flags(r.rid, flags);
        tree.set_name(r.rid, &nm[..nn]);
    }

    // :319-321 `if (res->flags) pci_info("%s %pR")` — the #12/#13
    // print (label = pci_resource_name).
    let mut nbuf = [0u8; 8];
    let lbl = pci_resource_name(res_idx, &mut nbuf);
    let mut nmarr = [0u8; 8];
    nmarr[..lbl.len()].copy_from_slice(lbl);
    t.push_print(PciPrint::DevResource {
        name: nm,
        name_len: nn as u8,
        res_name: nmarr,
        res_name_len: lbl.len() as u8,
        start,
        end,
        flags,
        legacy_ide: false,
    });
    flags & resource::IORESOURCE_MEM_64 != 0
}

/// ≙ `pci_read_bases` (probe.c:329-378, header-0 call :2118 with
/// howmany=6, rom=PCI_ROM_ADDRESS): the `non_compliant_bars` /
/// `is_virtfn` early outs (never set for this VM's six devices —
/// recorded), the decode-disable wrap (:341-349, "No printks
/// while decoding is disabled"), `__pci_size_stdbars` +
/// `__pci_size_rom` (:166-190/:350-352), the decode restore
/// (:353-356), the BAR loop `pos += __pci_read_base(...)`
/// (:358-367), and the ROM leg with the pre-set flags +
/// `rom_base_reg` (:369-377).
fn pci_read_bases(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    // :341-349 the "No printks while decoding is disabled" wrap.
    let (_, cmd) = cfg_read(t, io, bus as u32, devfn as u32, PCI_COMMAND as u32, 2);
    // pci_read_bases ignores the read result. The wrapper has already
    // published PCI_ERROR_RESPONSE, which must drive both decode writes.
    let cmd = cmd as u16;
    if cmd & PCI_COMMAND_DECODE_ENABLE != 0 {
        cfg_write(
            t,
            io,
            bus as u32,
            devfn as u32,
            PCI_COMMAND as u32,
            2,
            (cmd & !PCI_COMMAND_DECODE_ENABLE) as u32,
        );
    }
    let mut stdbars = [0u32; 6]; // PCI_STD_NUM_BARS
    pci_size_bars(
        t,
        io,
        bus,
        devfn,
        PCI_BASE_ADDRESS_0,
        6,
        false,
        &mut stdbars,
    );
    let mut rombar = [0u32; 1];
    pci_size_bars(t, io, bus, devfn, PCI_ROM_ADDRESS, 1, true, &mut rombar);
    if cmd & PCI_COMMAND_DECODE_ENABLE != 0 {
        cfg_write(
            t,
            io,
            bus as u32,
            devfn as u32,
            PCI_COMMAND as u32,
            2,
            cmd as u32,
        );
    }

    // :358-367: `for (pos = 0; pos < 6; pos++) pos +=
    // __pci_read_base(dev, pci_bar_unknown, res, reg,
    // &stdbars[pos])`.
    let mut pos = 0usize;
    while pos < 6 {
        let reg = PCI_BASE_ADDRESS_0 + (pos as u8) * 4;
        let sz1 = if pos + 1 < 6 { stdbars[pos + 1] } else { 0 };
        let is64 = pci_read_base(
            o,
            t,
            tree,
            io,
            bus,
            devfn,
            slot_i,
            pos,
            reg,
            stdbars[pos],
            sz1,
            false,
        );
        pos += if is64 { 2 } else { 1 };
    }

    // :369-377 the ROM leg: pre-set flags, rom_base_reg.
    o.devs[slot_i].rom_base_reg = PCI_ROM_ADDRESS;
    o.devs[slot_i].res[PCI_ROM_RESOURCE].flags = resource::IORESOURCE_MEM
        | resource::IORESOURCE_PREFETCH
        | resource::IORESOURCE_READONLY
        | resource::IORESOURCE_SIZEALIGN;
    pci_read_base(
        o,
        t,
        tree,
        io,
        bus,
        devfn,
        slot_i,
        PCI_ROM_RESOURCE,
        PCI_ROM_ADDRESS,
        rombar[0],
        0,
        true,
    );
}

/// The legacy-mode ATA override in `pci_setup_device` (probe.c:2122-2163).
/// BAR sizing has already run; the programming-interface bits select the
/// fixed primary/secondary I/O pairs, and each replacement is printed in
/// BAR order.  The bus-to-resource hose offset is zero in the modeled x86
/// root, as in the rest of this probe layer.
fn pci_legacy_ide_quirks(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) -> Result<(), i32> {
    if (o.devs[slot_i].class >> 8) as u16 != PCI_CLASS_STORAGE_IDE {
        return Ok(());
    }
    let (_, progif) = cfg_read(t, io, bus as u32, devfn as u32, PCI_CLASS_PROG as u32, 1);
    // The pinned legacy IDE path ignores the read result. The wrapper's 0xff
    // error response sets both override-disable bits and performs no writes.

    let mut nm = [0u8; 16];
    let nn = o.devs[slot_i].name_len as usize;
    nm[..nn].copy_from_slice(&o.devs[slot_i].name[..nn]);
    let flags = resource::IORESOURCE_IO | resource::IORESOURCE_PCI_FIXED;
    let regions = [
        (0usize, 0x1f0u64, 0x1f7u64),
        (1usize, 0x3f6, 0x3f6),
        (2usize, 0x170, 0x177),
        (3usize, 0x376, 0x376),
    ];
    for (idx, start, end) in regions {
        if (idx < 2 && progif & 1 != 0) || (idx >= 2 && progif & 4 != 0) {
            continue;
        }
        {
            let r = &mut o.devs[slot_i].res[idx];
            r.flags = flags;
            r.start = start;
            r.end = end;
            if r.rid == RNIL {
                r.rid = tree.new_resource(start, end, &nm[..nn], flags, 0);
            } else {
                tree.set_range(r.rid, start, end);
                tree.set_flags(r.rid, flags);
                tree.set_name(r.rid, &nm[..nn]);
            }
        }
        let mut nbuf = [0u8; 8];
        let lbl = pci_resource_name(idx, &mut nbuf);
        let mut nmarr = [0u8; 8];
        nmarr[..lbl.len()].copy_from_slice(lbl);
        t.push_print(PciPrint::DevResource {
            name: nm,
            name_len: nn as u8,
            res_name: nmarr,
            res_name_len: lbl.len() as u8,
            start,
            end,
            flags,
            legacy_ide: true,
        });
    }
    Ok(())
}

// --- pci_device_add: configure + fixups + model registration --------------

/// ≙ `pci_configure_extended_tags` (probe.c:2279-2325, called
/// from pci_configure_device :2458-2461): the `!pci_is_pcie` /
/// DEVCAP-EXT_TAG / host `no_ext_tags` / DEVCTL-read legs return
/// 0 silently; the enable leg PRINTS (:2319) and SETS the bit
/// (a real config word write).
pub fn pci_configure_extended_tags(
    o: &mut PciObjects,
    t: &mut PciTable,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    let cap = o.devs[slot_i].pcie_cap;
    if cap == 0 {
        return; // :2286 !pci_is_pcie
    }
    let (rc, cap_dw) = cfg_read(
        t,
        io,
        bus as u32,
        devfn as u32,
        cap as u32 + PCI_EXP_DEVCAP as u32,
        4,
    );
    if rc != 0 || cap_dw & PCI_EXP_DEVCAP_EXT_TAG == 0 {
        return; // :2291-2299
    }
    // host->no_ext_tags: pci_alloc_host_bridge's false default
    // (quirk_no_ext_tags legs would set it via the host bridge —
    // none match q35; recorded).
    let (rc, ctl) = cfg_read(
        t,
        io,
        bus as u32,
        devfn as u32,
        cap as u32 + PCI_EXP_DEVCTL as u32,
        2,
    );
    if rc != 0 {
        return; // :2301-2303
    }
    if ctl & PCI_EXP_DEVCTL_EXT_TAG as u32 != 0 {
        return; // already enabled
    }
    // :2318-2322 the #15 print + the real set.
    let d = &o.devs[slot_i];
    t.push_print(PciPrint::ExtTagsEnabled {
        name: d.name,
        name_len: d.name_len,
    });
    cfg_write(
        t,
        io,
        bus as u32,
        devfn as u32,
        cap as u32 + PCI_EXP_DEVCTL as u32,
        2,
        ctl | PCI_EXP_DEVCTL_EXT_TAG as u32,
    );
    o.devs[slot_i].ext_tag_set = true;
}

/// The `pci_fixup_device(pci_fixup_header, dev)` section —
/// `struct pci_fixup` entries + `pci_do_fixups` matching
/// (quirks.c:159-164): `class == (dev->class >> class_shift) ||
/// class == PCI_ANY_ID` and the vendor/device wildcards. Class
/// values are the 16-bit codes (PCI_CLASS_DISPLAY_VGA = 0x0300,
/// match shift 8); the phase lives here via the section table.
#[derive(Clone, Copy)]
pub struct Fixup {
    pub vendor: u16,
    pub device: u16,
    pub class: u32,
    pub class_shift: u32,
    pub hook: u8, // 0 = video, 1 = ICH7, 2 = PIIX4, 5 = ICH4, 6 = ICH6, 7 = ALI, 8 = VIA, 9 = VT82C686, 10 = VT8235
}

pub const FIXUP_VIDEO: u8 = 0;
pub const FIXUP_ICH7_LPC: u8 = 1;
pub const FIXUP_PIIX4_ACPI: u8 = 2;
pub const FIXUP_ICH4_LPC: u8 = 5;
pub const FIXUP_ICH6_LPC: u8 = 6;
pub const FIXUP_ALI7101_ACPI: u8 = 7;
pub const FIXUP_VT82C586_ACPI: u8 = 8;
pub const FIXUP_VT82C686_ACPI: u8 = 9;
pub const FIXUP_VT8235_ACPI: u8 = 10;
pub const PCI_VENDOR_ID_AL: u16 = 0x10b9;
pub const PCI_VENDOR_ID_VIA: u16 = 0x1106;
pub const ALI7101_ACPI_DECLARED: [u16; 1] = [0x7101];
pub const VT82C586_ACPI_DECLARED: [u16; 1] = [0x3040];
pub const VT82C686_ACPI_DECLARED: [u16; 1] = [0x3057];
pub const VT8235_ACPI_DECLARED: [u16; 1] = [0x3177];
pub const PIIX4_ACPI_DECLARED: [u16; 2] = [0x7113, 0x719b];
pub const ICH4_LPC_DECLARED: [u16; 10] = [
    0x2410, 0x2420, 0x2440, 0x244c, 0x2480, 0x248c, 0x24c0, 0x24cc, 0x24d0, 0x25a1,
];
pub const ICH6_LPC_DECLARED: [u16; 2] = [0x2640, 0x2641];
/// The `DECLARE_PCI_FIXUP_HEADER(.., quirk_ich7_lpc)` device ids,
/// in upstream declaration order (quirks.c:1005-1017): ICH7_0
/// 0x27b8, ICH7_1 0x27b9, ICH7_31 0x27bd (pci_ids.h:2883-2886);
/// ICH8_0 0x2810, ICH8_2 0x2812, ICH8_3 0x2814, ICH8_1 0x2811,
/// ICH8_4 0x2815 (pci_ids.h:2892-2896); ICH9_2 0x2912, ICH9_4
/// 0x2914, ICH9_7 0x2916, ICH9_8 0x2918 (pci_ids.h:2903-2908 —
/// 0x2918 is THIS VM's LPC); ICH10_1 0x3a16 (pci_ids.h:3011).
pub const ICH7_LPC_DECLARED: [u16; 13] = [
    0x27b8, 0x27b9, 0x27bd, 0x2810, 0x2812, 0x2814, 0x2811, 0x2815, 0x2912, 0x2914, 0x2916, 0x2918,
    0x3a16,
];
/// The model's bounded HEADER section: the video CLASS entry first, then
/// the vendor/device groups in quirks.c declaration order (ALI M7101,
/// PIIX4, ICH4, ICH6, ICH7, VIA VT82C586, VT82C686, VT8235). Other upstream
/// sections remain outside this model; the exact IDs do not overlap in the golden device set.
pub const HEADER_FIXUPS: [Fixup; 32] = {
    let mut tab = [Fixup {
        vendor: 0,
        device: 0,
        class: 0,
        class_shift: 0,
        hook: 0,
    }; 32];
    tab[0] = Fixup {
        vendor: 0xffff, // (u16)PCI_ANY_ID
        device: 0xffff,
        class: 0x0300, // PCI_CLASS_DISPLAY_VGA, matched at >>8
        class_shift: 8,
        hook: 0,
    };
    let mut i = 1usize;
    let mut k = 0usize;
    while k < ALI7101_ACPI_DECLARED.len() {
        tab[i] = Fixup {
            vendor: PCI_VENDOR_ID_AL,
            device: ALI7101_ACPI_DECLARED[k],
            class: 0xffff_ffff,
            class_shift: 0,
            hook: FIXUP_ALI7101_ACPI,
        };
        i += 1;
        k += 1;
    }
    k = 0;
    while k < PIIX4_ACPI_DECLARED.len() {
        tab[i] = Fixup {
            vendor: 0x8086,
            device: PIIX4_ACPI_DECLARED[k],
            class: 0xffff_ffff,
            class_shift: 0,
            hook: FIXUP_PIIX4_ACPI,
        };
        i += 1;
        k += 1;
    }
    k = 0;
    while k < ICH4_LPC_DECLARED.len() {
        tab[i] = Fixup {
            vendor: 0x8086,
            device: ICH4_LPC_DECLARED[k],
            class: 0xffff_ffff,
            class_shift: 0,
            hook: FIXUP_ICH4_LPC,
        };
        i += 1;
        k += 1;
    }
    k = 0;
    while k < ICH6_LPC_DECLARED.len() {
        tab[i] = Fixup {
            vendor: 0x8086,
            device: ICH6_LPC_DECLARED[k],
            class: 0xffff_ffff,
            class_shift: 0,
            hook: FIXUP_ICH6_LPC,
        };
        i += 1;
        k += 1;
    }
    k = 0;
    while k < ICH7_LPC_DECLARED.len() {
        tab[i] = Fixup {
            vendor: 0x8086, // PCI_VENDOR_ID_INTEL
            device: ICH7_LPC_DECLARED[k],
            class: 0xffff_ffff, // (u32)PCI_ANY_ID (non-class DECLARE)
            class_shift: 0,
            hook: FIXUP_ICH7_LPC,
        };
        i += 1;
        k += 1;
    }
    k = 0;
    while k < VT82C586_ACPI_DECLARED.len() {
        tab[i] = Fixup {
            vendor: PCI_VENDOR_ID_VIA,
            device: VT82C586_ACPI_DECLARED[k],
            class: 0xffff_ffff,
            class_shift: 0,
            hook: FIXUP_VT82C586_ACPI,
        };
        i += 1;
        k += 1;
    }
    k = 0;
    while k < VT82C686_ACPI_DECLARED.len() {
        tab[i] = Fixup {
            vendor: PCI_VENDOR_ID_VIA,
            device: VT82C686_ACPI_DECLARED[k],
            class: 0xffff_ffff,
            class_shift: 0,
            hook: FIXUP_VT82C686_ACPI,
        };
        i += 1;
        k += 1;
    }
    k = 0;
    while k < VT8235_ACPI_DECLARED.len() {
        tab[i] = Fixup {
            vendor: PCI_VENDOR_ID_VIA,
            device: VT8235_ACPI_DECLARED[k],
            class: 0xffff_ffff,
            class_shift: 0,
            hook: FIXUP_VT8235_ACPI,
        };
        i += 1;
        k += 1;
    }
    tab
};

pub const FIXUP_PASSIVE_RELEASE: u8 = 3;
pub const FIXUP_NATOMA: u8 = 4;
pub const FIXUP_VT8237_BYPASS: u8 = 11;
pub const PCIPCI_NATOMA: i32 = 4;

/// The modeled final-phase entries, in their pinned declaration order.
/// VT8237 also has a RESUME_EARLY declaration; this table does not claim a
/// resume-early caller, which remains a separate open path.
pub const FINAL_FIXUPS: [Fixup; 8] = [
    Fixup {
        vendor: 0x8086,
        device: 0x1237,
        class: PCI_ANY_ID,
        class_shift: 0,
        hook: FIXUP_PASSIVE_RELEASE,
    },
    Fixup {
        vendor: 0x8086,
        device: 0x1237,
        class: PCI_ANY_ID,
        class_shift: 0,
        hook: FIXUP_NATOMA,
    },
    Fixup {
        vendor: 0x8086,
        device: 0x7180,
        class: PCI_ANY_ID,
        class_shift: 0,
        hook: FIXUP_NATOMA,
    },
    Fixup {
        vendor: 0x8086,
        device: 0x7181,
        class: PCI_ANY_ID,
        class_shift: 0,
        hook: FIXUP_NATOMA,
    },
    Fixup {
        vendor: 0x8086,
        device: 0x7190,
        class: PCI_ANY_ID,
        class_shift: 0,
        hook: FIXUP_NATOMA,
    },
    Fixup {
        vendor: 0x8086,
        device: 0x7191,
        class: PCI_ANY_ID,
        class_shift: 0,
        hook: FIXUP_NATOMA,
    },
    Fixup {
        vendor: 0x8086,
        device: 0x7192,
        class: PCI_ANY_ID,
        class_shift: 0,
        hook: FIXUP_NATOMA,
    },
    Fixup {
        vendor: PCI_VENDOR_ID_VIA,
        device: 0x3227,
        class: PCI_ANY_ID,
        class_shift: 0,
        hook: FIXUP_VT8237_BYPASS,
    },
];

impl Fixup {
    pub fn matches(&self, d: &PciDevRec) -> bool {
        (self.class == d.class >> self.class_shift || self.class == PCI_ANY_ID)
            && (self.vendor == d.vendor || self.vendor == 0xffff)
            && (self.device == d.device || self.device == 0xffff)
    }
}

/// ≙ `pci_fixup_video` (arch/x86/pci/fixup.c:357-400): the
/// bridge-walk leg (bus->self NULL on the root bus → the loop
/// body never reads PCI_BRIDGE_CONTROL, bus->parent NULL); the
/// `vga_default_device()` NULL leg passes (module docs); with
/// PCI_COMMAND IO|MEM set: `pci_disable_rom` (:385 → rom.c:85-97:
/// the ROM_SHADOW early-out cannot apply — the shadow flags are
/// set only below — then the real reg read/modify/write), release
/// the claimed ROM res iff linked (:386-387 — never linked at this
/// point: claims run in survey, era fact), replace the ROM
/// resource with the shadow `[0xC0000, 0xDFFFF]`
/// MEM|ROM_SHADOW|PCI_FIXED (:389-392) and print #14 (:393-394).
fn pci_fixup_video(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    let (_, config) = cfg_read(t, io, bus as u32, devfn as u32, PCI_COMMAND as u32, 2);
    // pci_fixup_video ignores the command read result; the wrapper's error
    // response still enables the IO/MEM leg.
    let config = config as u16;
    if config & (PCI_COMMAND_IO | PCI_COMMAND_MEMORY) == 0 {
        return; // :383
    }
    // :385 pci_disable_rom (rom.c:91-96): the SHADOW guard, then
    // the ROM register clear.
    let rom = &o.devs[slot_i].res[PCI_ROM_RESOURCE];
    if rom.flags & resource::IORESOURCE_ROM_SHADOW == 0 {
        let rom_reg = o.devs[slot_i].rom_base_reg;
        let (_, reg) = cfg_read(t, io, bus as u32, devfn as u32, rom_reg as u32, 4);
        // pci_disable_rom ignores the ROM read result and always writes the
        // cleared-enable value, including the wrapper's 0xffffffff response.
        cfg_write(
            t,
            io,
            bus as u32,
            devfn as u32,
            rom_reg as u32,
            4,
            reg & !PCI_ROM_ADDRESS_ENABLE,
        );
    }
    // :386-387 `if (res->parent) release_resource(res)` — never
    // true at this era (the claims run in pcibios_resource_survey).
    let r = &o.devs[slot_i].res[PCI_ROM_RESOURCE];
    if r.rid != RNIL && tree.parent(r.rid) != RNIL {
        tree.__release_resource(r.rid, false);
    }
    // :389-392 the shadow replacement (name stays pci_name — the
    // slot was named by __pci_read_base, or is created named).
    let mut nm = [0u8; 16];
    let nn = o.devs[slot_i].name_len as usize;
    nm[..nn].copy_from_slice(&o.devs[slot_i].name[..nn]);
    let start = 0x000c_0000u64;
    let end = start + 0x0002_0000 - 1;
    let flags =
        resource::IORESOURCE_MEM | resource::IORESOURCE_ROM_SHADOW | resource::IORESOURCE_PCI_FIXED;
    let r = &mut o.devs[slot_i].res[PCI_ROM_RESOURCE];
    r.start = start;
    r.end = end;
    r.flags = flags;
    if r.rid == RNIL {
        r.rid = tree.new_resource(start, end, &nm[..nn], flags, 0);
    } else {
        tree.set_range(r.rid, start, end);
        tree.set_flags(r.rid, flags);
    }
    // :393-394 the #14 print.
    let d = &o.devs[slot_i];
    t.push_print(PciPrint::VideoRomShadow {
        name: d.name,
        name_len: d.name_len,
        start,
        end,
    });
}

/// ≙ `quirk_io_region` (quirks.c:659-688): word read, the
/// `region &= ~(size - 1)` alignment (:668), the `!region` bail
/// (:670), `res->name = pci_name(dev)` + `res->flags =
/// IORESOURCE_IO` (:674-675), the identity bus->resource
/// conversion (:678-681), then `pci_claim_resource` — on success
/// the `quirk: %pR claimed by %s` print (:686-687, the `name`
/// arg labels only the PRINT).
#[allow(clippy::too_many_arguments)]
fn quirk_io_region(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
    port: u8,
    size: u64,
    res_idx: usize,
    label: &'static [u8],
) {
    let (_, region_w) = cfg_read(t, io, bus as u32, devfn as u32, port as u32, 2);
    // quirk_io_region ignores the read result; the wrapper's error response
    // still participates in the alignment and resource-claim legs.
    let mut region = region_w as u16;
    region &= !(size as u16 - 1); // :668
    if region == 0 {
        return; // :670
    }
    let mut nm = [0u8; 16];
    let nn = o.devs[slot_i].name_len as usize;
    nm[..nn].copy_from_slice(&o.devs[slot_i].name[..nn]);
    let start = region as u64;
    let end = start + size - 1; // :678-681 identity
    let r = &mut o.devs[slot_i].res[res_idx];
    r.start = start;
    r.end = end;
    r.flags = resource::IORESOURCE_IO;
    if r.rid == RNIL {
        r.rid = tree.new_resource(start, end, &nm[..nn], resource::IORESOURCE_IO, 0);
    } else {
        tree.set_range(r.rid, start, end);
        tree.set_flags(r.rid, resource::IORESOURCE_IO);
        tree.set_name(r.rid, &nm[..nn]);
    }
    // :686-687 pci_claim_resource then the print iff 0.
    if pci_claim_resource(o, t, tree, slot_i, res_idx) == 0 {
        let mut lab = [0u8; 32];
        let n = label.len().min(32);
        lab[..n].copy_from_slice(&label[..n]);
        t.push_print(PciPrint::QuirkClaimed {
            name: o.devs[slot_i].name,
            name_len: o.devs[slot_i].name_len,
            start,
            end,
            label: lab,
            label_len: n as u8,
        });
    }
}

fn piix4_resource_print(
    o: &PciObjects,
    t: &mut PciTable,
    slot_i: usize,
    label: &'static [u8],
    start: u64,
    end: u64,
    memory: bool,
) {
    let d = &o.devs[slot_i];
    let mut lab = [0u8; 32];
    let n = label.len();
    lab[..n].copy_from_slice(label);
    t.push_print(PciPrint::Piix4Resource {
        name: d.name,
        name_len: d.name_len,
        label: lab,
        label_len: n as u8,
        start,
        end,
        memory,
    });
}

/// ≙ `quirk_ali7101_acpi` (quirks.c:766-771): the ALI M7101 ACPI and SMB
/// regions are claimed in pinned order through the shared region operation.
#[allow(clippy::too_many_arguments)]
fn quirk_ali7101_acpi(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    quirk_io_region(
        o,
        t,
        tree,
        io,
        slot_i,
        bus,
        devfn,
        0xe0,
        64,
        PCI_BRIDGE_RESOURCES,
        b"ali7101 ACPI",
    );
    quirk_io_region(
        o,
        t,
        tree,
        io,
        slot_i,
        bus,
        devfn,
        0xe2,
        32,
        PCI_BRIDGE_RESOURCES + 1,
        b"ali7101 SMB",
    );
}

/// ≙ `quirk_vt82c586_acpi` (quirks.c:1023-1029): revision bit 0x10 enables
/// the 256-byte ACPI region at 0x48 through the shared region operation.
#[allow(clippy::too_many_arguments)]
fn quirk_vt82c586_acpi(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    if o.devs[slot_i].revision & 0x10 != 0 {
        quirk_io_region(
            o,
            t,
            tree,
            io,
            slot_i,
            bus,
            devfn,
            0x48,
            256,
            PCI_BRIDGE_RESOURCES,
            b"vt82c586 ACPI",
        );
    }
}

/// ≙ `quirk_vt82c686_acpi` (quirks.c:1037-1046): reuse the revision-gated
/// VT82C586 claim, then claim the HW-mon and SMB regions in pinned order.
#[allow(clippy::too_many_arguments)]
fn quirk_vt82c686_acpi(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    quirk_vt82c586_acpi(o, t, tree, io, slot_i, bus, devfn);
    quirk_io_region(
        o,
        t,
        tree,
        io,
        slot_i,
        bus,
        devfn,
        0x70,
        128,
        PCI_BRIDGE_RESOURCES + 1,
        b"vt82c686 HW-mon",
    );
    quirk_io_region(
        o,
        t,
        tree,
        io,
        slot_i,
        bus,
        devfn,
        0x90,
        16,
        PCI_BRIDGE_RESOURCES + 2,
        b"vt82c686 SMB",
    );
}

/// ≙ `quirk_vt8235_acpi` (quirks.c:1053-1058): the VT8235 PM and SMB regions
/// are claimed in pinned order through the shared region operation.
#[allow(clippy::too_many_arguments)]
fn quirk_vt8235_acpi(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    quirk_io_region(
        o,
        t,
        tree,
        io,
        slot_i,
        bus,
        devfn,
        0x88,
        128,
        PCI_BRIDGE_RESOURCES,
        b"vt8235 PM",
    );
    quirk_io_region(
        o,
        t,
        tree,
        io,
        slot_i,
        bus,
        devfn,
        0xd0,
        16,
        PCI_BRIDGE_RESOURCES + 1,
        b"vt8235 SMB",
    );
}

/// ≙ `piix4_io_quirk` (quirks.c:773-797).  This leg prints only; it
/// deliberately does not reserve the described region.
#[allow(clippy::too_many_arguments)]
fn piix4_io_quirk(
    o: &mut PciObjects,
    t: &mut PciTable,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
    label: &'static [u8],
    port: u8,
    enable: u32,
) {
    let (_, devres) = cfg_read(t, io, bus as u32, devfn as u32, port as u32, 4);
    // piix4_io_quirk ignores the read result; the wrapper's error response
    // still enables the device-resource print leg.
    if devres & enable != enable {
        return;
    }
    let mask = (devres >> 16) & 15;
    let mut base = devres & 0xffff;
    let mut size = 16u32;
    loop {
        let bit = size >> 1;
        if bit & mask == bit {
            break;
        }
        size = bit;
    }
    base &= size.wrapping_neg();
    let end = base.wrapping_add(size).wrapping_sub(1);
    piix4_resource_print(o, t, slot_i, label, base as u64, end as u64, false);
}

/// ≙ `piix4_mem_quirk` (quirks.c:799-823), also print-only.
#[allow(clippy::too_many_arguments)]
fn piix4_mem_quirk(
    o: &mut PciObjects,
    t: &mut PciTable,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
    label: &'static [u8],
    port: u8,
    enable: u32,
) {
    let (_, devres) = cfg_read(t, io, bus as u32, devfn as u32, port as u32, 4);
    // piix4_mem_quirk ignores the read result; the wrapper's error response
    // still enables the device-resource print leg.
    if devres & enable != enable {
        return;
    }
    let mut base = devres & 0xffff_0000;
    let mask = (devres & 0x3f) << 16;
    let mut size = 128u32 << 16;
    loop {
        let bit = size >> 1;
        if bit & mask == bit {
            break;
        }
        size = bit;
    }
    base &= size.wrapping_neg();
    let end = base.wrapping_add(size).wrapping_sub(1);
    piix4_resource_print(o, t, slot_i, label, base as u64, end as u64, true);
}

/// ≙ `quirk_piix4_acpi` (quirks.c:831-860): claim the two fixed
/// ACPI/SMB regions, then walk the register-driven devres legs in the
/// pinned order.
#[allow(clippy::too_many_arguments)]
fn quirk_piix4_acpi(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    quirk_io_region(
        o,
        t,
        tree,
        io,
        slot_i,
        bus,
        devfn,
        0x40,
        64,
        PCI_BRIDGE_RESOURCES,
        b"PIIX4 ACPI",
    );
    quirk_io_region(
        o,
        t,
        tree,
        io,
        slot_i,
        bus,
        devfn,
        0x90,
        16,
        PCI_BRIDGE_RESOURCES + 1,
        b"PIIX4 SMB",
    );
    let (_, res_a) = cfg_read(t, io, bus as u32, devfn as u32, 0x5c, 4);
    // quirk_piix4_acpi ignores the read result; the wrapper's all-ones
    // response enables the device-12 and device-13 legs as in the pinned path.
    piix4_io_quirk(
        o,
        t,
        io,
        slot_i,
        bus,
        devfn,
        b"PIIX4 devres B",
        0x60,
        3 << 21,
    );
    piix4_io_quirk(
        o,
        t,
        io,
        slot_i,
        bus,
        devfn,
        b"PIIX4 devres C",
        0x64,
        3 << 21,
    );
    if res_a & (1 << 29) != 0 {
        piix4_io_quirk(
            o,
            t,
            io,
            slot_i,
            bus,
            devfn,
            b"PIIX4 devres E",
            0x68,
            1 << 20,
        );
        piix4_mem_quirk(
            o,
            t,
            io,
            slot_i,
            bus,
            devfn,
            b"PIIX4 devres F",
            0x6c,
            1 << 7,
        );
    }
    if res_a & (1 << 30) != 0 {
        piix4_io_quirk(
            o,
            t,
            io,
            slot_i,
            bus,
            devfn,
            b"PIIX4 devres G",
            0x70,
            1 << 20,
        );
        piix4_mem_quirk(
            o,
            t,
            io,
            slot_i,
            bus,
            devfn,
            b"PIIX4 devres H",
            0x74,
            1 << 7,
        );
    }
    piix4_io_quirk(
        o,
        t,
        io,
        slot_i,
        bus,
        devfn,
        b"PIIX4 devres I",
        0x78,
        1 << 20,
    );
    piix4_io_quirk(
        o,
        t,
        io,
        slot_i,
        bus,
        devfn,
        b"PIIX4 devres J",
        0x7c,
        1 << 20,
    );
}

/// ≙ `quirk_ich4_lpc_acpi` (quirks.c:878-908): the ICH4 enable bits and
/// register locations differ from ICH6, while both reads ignore errors.
#[allow(clippy::too_many_arguments)]
fn quirk_ich4_lpc_acpi(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    let (_, enable) = cfg_read(t, io, bus as u32, devfn as u32, ICH_ACPI_CNTL as u32, 1);
    if enable as u8 & ICH4_ACPI_EN != 0 {
        quirk_io_region(
            o,
            t,
            tree,
            io,
            slot_i,
            bus,
            devfn,
            ICH_PMBASE,
            128,
            PCI_BRIDGE_RESOURCES,
            b"ICH4 ACPI/GPIO/TCO",
        );
    }
    let (_, enable) = cfg_read(t, io, bus as u32, devfn as u32, ICH4_GPIO_CNTL as u32, 1);
    if enable as u8 & ICH4_GPIO_EN != 0 {
        quirk_io_region(
            o,
            t,
            tree,
            io,
            slot_i,
            bus,
            devfn,
            ICH4_GPIOBASE,
            64,
            PCI_BRIDGE_RESOURCES + 1,
            b"ICH4 GPIO",
        );
    }
}

/// ≙ `ich6_lpc_acpi_gpio` (quirks.c:910-924).
fn ich6_lpc_acpi_gpio(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    let (_, enable) = cfg_read(t, io, bus as u32, devfn as u32, ICH_ACPI_CNTL as u32, 1);
    // ich6_lpc_acpi_gpio ignores the read result; the wrapper's 0xff response
    // still enables the ACPI region leg.
    if enable as u8 & ICH6_ACPI_EN != 0 {
        quirk_io_region(
            o,
            t,
            tree,
            io,
            slot_i,
            bus,
            devfn,
            ICH_PMBASE,
            128,
            PCI_BRIDGE_RESOURCES,
            b"ICH6 ACPI/GPIO/TCO",
        );
    }
    let (_, enable) = cfg_read(t, io, bus as u32, devfn as u32, ICH6_GPIO_CNTL as u32, 1);
    // The second pinned read is also ignored; 0xff enables the GPIO leg.
    if enable as u8 & ICH6_GPIO_EN != 0 {
        quirk_io_region(
            o,
            t,
            tree,
            io,
            slot_i,
            bus,
            devfn,
            ICH6_GPIOBASE,
            64,
            PCI_BRIDGE_RESOURCES + 1,
            b"ICH6 GPIO",
        );
    }
}

/// ≙ `ich6_lpc_generic_decode` (quirks.c:925-955): the enabled dword,
/// the 16/128-byte size selection, alignment, and base/end print. The read
/// result is deliberately ignored, so the wrapper's error response is enabled.
#[allow(clippy::too_many_arguments)]
fn ich6_lpc_generic_decode(
    o: &mut PciObjects,
    t: &mut PciTable,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
    reg: u8,
    label: &'static [u8],
    dynsize: u8,
) {
    let (_, val) = cfg_read(t, io, bus as u32, devfn as u32, reg as u32, 4);
    if val & 1 == 0 {
        return;
    }
    let base = val & 0xfffc;
    let size = if dynsize != 0 { 16u32 } else { 128u32 };
    let base = base & !(size - 1);
    let end = base + size - 1;
    let d = &o.devs[slot_i];
    let mut lab = [0u8; 32];
    let n = label.len();
    lab[..n].copy_from_slice(label);
    t.push_print(PciPrint::Ich6GenericDecode {
        name: d.name,
        name_len: d.name_len,
        label: lab,
        label_len: n as u8,
        base,
        end,
    });
}

/// ≙ `quirk_ich6_lpc` (quirks.c:957-967): shared ACPI/GPIO followed by
/// the two ICH6-specific generic decodes in pinned order.
#[allow(clippy::too_many_arguments)]
fn quirk_ich6_lpc(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    ich6_lpc_acpi_gpio(o, t, tree, io, slot_i, bus, devfn);
    ich6_lpc_generic_decode(
        o,
        t,
        io,
        slot_i,
        bus,
        devfn,
        0x84,
        b"LPC Generic IO decode 1",
        0,
    );
    ich6_lpc_generic_decode(
        o,
        t,
        io,
        slot_i,
        bus,
        devfn,
        0x88,
        b"LPC Generic IO decode 2",
        1,
    );
}

/// ≙ `ich7_lpc_generic_decode` (quirks.c:969-993): dword read,
/// the enable bit, and the `%s PIO at %04x (mask %04x)` print
/// (base bits 15:2, mask bits 23:18 |3, dword-based — pinned).
/// The model represents the PRINT (the "reserve after more
/// debugging" comment: upstream never claims these).
#[allow(clippy::too_many_arguments)]
fn ich7_lpc_generic_decode(
    o: &mut PciObjects,
    t: &mut PciTable,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
    reg: u8,
    which: u8,
) {
    let (_, val) = cfg_read(t, io, bus as u32, devfn as u32, reg as u32, 4);
    // ich7_lpc_generic_decode ignores the read result; the wrapper's
    // 0xffffffff response still takes the enabled decode-print leg.
    if val & 1 == 0 {
        return;
    }
    let base = (val & 0xfffc) as u16;
    let mask = ((val >> 16) & 0xfc) as u16 | 3;
    t.push_print(PciPrint::IchGenericDecode {
        name: o.devs[slot_i].name,
        name_len: o.devs[slot_i].name_len,
        which,
        base,
        mask,
    });
}

/// ≙ `quirk_ich7_lpc` (quirks.c:994-1004).
#[allow(clippy::too_many_arguments)]
fn quirk_ich7_lpc(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    ich6_lpc_acpi_gpio(o, t, tree, io, slot_i, bus, devfn);
    for (i, reg) in ICH_LPC_DECODES.iter().enumerate() {
        ich7_lpc_generic_decode(o, t, io, slot_i, bus, devfn, *reg, i as u8);
    }
}

/// ≙ `pci_fixup_device(pci_fixup_header, dev)` →
/// `pci_do_fixups` (quirks.c:159-177): iterate the section, match
/// per :161-166, call hooks in table order. (fixup_debug_start/
/// report: CONFIG_PCI_DEBUG absent — recorded.)
pub fn pci_fixup_device_header(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
) {
    for f in HEADER_FIXUPS.iter() {
        if f.matches(&o.devs[slot_i]) {
            o.fixups_run += 1;
            match f.hook {
                FIXUP_VIDEO => pci_fixup_video(o, t, tree, io, slot_i, bus, devfn),
                FIXUP_ALI7101_ACPI => quirk_ali7101_acpi(o, t, tree, io, slot_i, bus, devfn),
                FIXUP_VT82C586_ACPI => quirk_vt82c586_acpi(o, t, tree, io, slot_i, bus, devfn),
                FIXUP_VT82C686_ACPI => quirk_vt82c686_acpi(o, t, tree, io, slot_i, bus, devfn),
                FIXUP_VT8235_ACPI => quirk_vt8235_acpi(o, t, tree, io, slot_i, bus, devfn),
                FIXUP_ICH4_LPC => quirk_ich4_lpc_acpi(o, t, tree, io, slot_i, bus, devfn),
                FIXUP_ICH6_LPC => quirk_ich6_lpc(o, t, tree, io, slot_i, bus, devfn),
                FIXUP_ICH7_LPC => quirk_ich7_lpc(o, t, tree, io, slot_i, bus, devfn),
                FIXUP_PIIX4_ACPI => quirk_piix4_acpi(o, t, tree, io, slot_i, bus, devfn),
                _ => {}
            }
        }
    }
}

/// `quirk_passive_release` (quirks.c:322-340): find every Intel
/// 82371SB ISA function and enable its passive-release bit.  The print
/// precedes the config write, as in the pinned operation.
fn quirk_passive_release(o: &mut PciObjects, t: &mut PciTable, io: &PciIo) -> Result<(), i32> {
    for k in 0..o.ndev {
        let i = o.dev_order[k];
        let d = o.devs[i];
        if d.vendor != 0x8086 || d.device != 0x7000 {
            continue;
        }
        let (rc, dlc) = cfg_read(t, io, o.busnr as u32, d.devfn as u32, 0x82, 1);
        if rc != 0 {
            return Err(rc);
        }
        if dlc & (1 << 1) == 0 {
            t.push_print(PciPrint::PassiveRelease {
                name: d.name,
                name_len: d.name_len,
            });
            let rc = cfg_write(
                t,
                io,
                o.busnr as u32,
                d.devfn as u32,
                0x82,
                1,
                dlc | (1 << 1),
            );
            if rc != 0 {
                return Err(rc);
            }
        }
    }
    Ok(())
}

/// `quirk_natoma` (quirks.c:537-549): set the shared PCI/PCI problem
/// bit once and print on the matching host bridge.
fn quirk_natoma(o: &mut PciObjects, t: &mut PciTable, slot_i: usize) -> Result<(), i32> {
    if o.pci_pci_problems & PCIPCI_NATOMA == 0 {
        let d = o.devs[slot_i];
        t.push_print(PciPrint::LimitPciTransfers {
            name: d.name,
            name_len: d.name_len,
        });
        o.pci_pci_problems |= PCIPCI_NATOMA;
    }
    Ok(())
}

/// `quirk_via_vt8237_bypass_apic_deassert` (quirks.c:1114-1126):
/// read the misc-control byte, and only when bit 3 is clear emit the pinned
/// informational print and set it. Both config accessors' return values are
/// intentionally ignored by the upstream quirk.
fn quirk_via_vt8237_bypass_apic_deassert(
    o: &PciObjects,
    t: &mut PciTable,
    io: &PciIo,
    slot_i: usize,
) {
    let d = o.devs[slot_i];
    let (_, misc_control2) = cfg_read(t, io, o.busnr as u32, d.devfn as u32, 0x5b, 1);
    if misc_control2 & 8 == 0 {
        t.push_print(PciPrint::Via8237Bypass {
            name: d.name,
            name_len: d.name_len,
        });
        let _ = cfg_write(
            t,
            io,
            o.busnr as u32,
            d.devfn as u32,
            0x5b,
            1,
            misc_control2 | 8,
        );
    }
}

/// The final-fixup portion of `pci_apply_final_quirks`
/// (quirks.c:257-296).  The caller retains the separate CLS-byte fold
/// and its secondary-bus checks, so this function does not duplicate
/// that part of the initcall.
pub fn pci_apply_final_fixups(o: &mut PciObjects, t: &mut PciTable, io: &PciIo) -> Result<(), i32> {
    o.apply_final_quirks = true;
    for k in 0..o.ndev {
        let slot = o.dev_order[k];
        for f in FINAL_FIXUPS.iter() {
            if !f.matches(&o.devs[slot]) {
                continue;
            }
            o.final_fixups_run += 1;
            match f.hook {
                FIXUP_PASSIVE_RELEASE => quirk_passive_release(o, t, io)?,
                FIXUP_NATOMA => quirk_natoma(o, t, slot)?,
                FIXUP_VT8237_BYPASS => quirk_via_vt8237_bypass_apic_deassert(o, t, io, slot),
                _ => return Err(-22),
            }
        }
    }
    Ok(())
}

/// ≙ `pci_device_add` (probe.c:2732-2784) restricted to the
/// observable legs: pci_configure_device FIRST (:2736 → the ext-
/// tags leg), device_initialize (:2738), fixup_header (:2753),
/// the bus_list add (:2764 — the `dev_order` push), pcibios_-
/// device_add (:2768 — arch/x86/pci/common.c:643: the domain/sys-
/// data field legs, silent), device_add (:2774) through the F.8
/// model (bus = &pci_bus_type, parent = bus_did, name =
/// dev_name).
#[allow(clippy::too_many_arguments)]
pub fn pci_device_add(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    model: &mut DeviceModel,
    tab: &mut KobjectTable,
    slot_i: usize,
    bus: u8,
    devfn: u8,
    io: &PciIo,
) -> i32 {
    // :2736 pci_configure_device → pci_configure_extended_tags
    // (:2461); mps/relaxed_ordering/ltr/l1ss/eetlp/serr/rcb legs:
    // each is gated on PCIe caps this VM's devices mostly lack —
    // pinned: none print (the golden carries none besides #15)
    // and each returns silently on the missing-cap checks
    // (recorded: pci_configure_mps reads the MPS caps silently;
    // the payload's endstate asserts no other DEVCTL bits
    // changed beyond EXT_TAG).
    pci_configure_extended_tags(o, t, io, slot_i, bus, devfn);

    // :2738 device_initialize (the F.8 device_register bundles
    // initialize+add; the fixups/list legs sit BETWEEN upstream's
    // two calls, so the model splits them: initialize → legs →
    // add).
    let did = model.device_initialize(
        tab,
        &DeviceInit {
            name: Some(&o.devs[slot_i].name[..o.devs[slot_i].name_len as usize]),
            parent: o.bus_did, // setup_device :2035 dev.parent = bus->bridge
            bus: Some(&PCI_BUS_TYPE),
            class: None, // PCI devices reach the class only via pci_register_driver-era pcibus_class-free paths (class dirs are later)
            platform: None,
            has_release: true, // pci_release_dev (:2741)
            id: 0,
            kobj_parent: kobject::NIL,
            offline: false,
            offline_disabled: false,
        },
    );
    o.devs[slot_i].did = did;

    // :2752-2753 "Fix up broken headers".
    pci_fixup_device_header(o, t, tree, io, slot_i, bus, devfn);

    // :2755 pci_reassigndev_resource_alignment (pci_probe flag
    // legs; default off — silent). :2757 pci_init_capabilities:
    // the cap scans this era needs (MSI/AER/PME...) have no
    // output in this window; the ext-tags DEVCAP read already ran
    // above. Recorded absent: the full capability bookkeeping.
    // :2759 platform_pci_configure_wake — silent (wake-cap scan;
    // no output, no d3cold legs consumed this era).

    // :2761-2764 list_add_tail(&dev->bus_list, &bus->devices).
    if o.ndev >= NDEV {
        return -28;
    }
    o.dev_order[o.ndev] = slot_i;
    o.ndev += 1;
    o.devs[slot_i].is_added = true;

    // :2768 pcibios_device_add (common.c:643: dev->sysdata do-
    // main, dev_to_node legs — silent field ops).
    // :2771 pci_set_msi_domain (bus msi domain already the
    // default-domain state set by F.9b-1's init.c:30-33 leg).
    // :2774-2775 device_add. Attach only after header fixups and the
    // other pre-publication legs, so pci_uevent observes the final record.
    let pci = o.devs[slot_i];
    model.set_pci_uevent(
        did,
        PciUeventData {
            class: pci.class,
            vendor: pci.vendor,
            device: pci.device,
            subsystem_vendor: pci.subsystem_vendor,
            subsystem_device: pci.subsystem_device,
            slot_name: pci.name,
            slot_name_len: pci.name_len,
        },
    );
    let err = model.device_add(tab, did);
    if err != 0 {
        return err;
    }
    // :2777-2783 pci_tsm_init/npem/doe: TSM/DOE absent this era
    // (no TSM driver, DOE cap legs silent) — recorded.
    0
}

// --- scan ------------------------------------------------------------------

/// ≙ `pci_scan_device` (:2604-2626): the read_dev_vendor_id leg
/// (bails → None), alloc (the slot), vendor/device,
/// pci_setup_device (failure frees the slot).
pub fn pci_scan_device(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    bus: u8,
    devfn: u8,
) -> Option<usize> {
    let l0 = pci_bus_read_dev_vendor_id(t, io, bus as u32, devfn as u32)?;
    let slot_i = (0..NDEV).find(|i| !o.devs[*i].used)?; // pci_alloc_dev
    match pci_setup_device(o, t, tree, io, slot_i, bus, devfn, l0) {
        Ok(()) => Some(slot_i),
        Err(_) => {
            o.devs[slot_i] = PCIDEV_ZERO; // :2622-2623 kfree
            None
        }
    }
}

/// ≙ `pci_scan_single_device` (:2786-2803): pci_get_slot dedup →
/// scan → device_add.
#[allow(clippy::too_many_arguments)]
pub fn pci_scan_single_device(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    model: &mut DeviceModel,
    tab: &mut KobjectTable,
    io: &PciIo,
    bus: u8,
    devfn: u8,
) -> Option<usize> {
    if let Some(i) = o.get_slot(devfn) {
        return Some(i); // :2791-2793 (the pci_dev_put is refcount — recorded absent)
    }
    let i = pci_scan_device(o, t, tree, io, bus, devfn)?;
    let e = pci_device_add(o, t, tree, model, tab, i, bus, devfn, io);
    if e != 0 {
        // :2769/:2775 WARN_ON legs: the payload's endstate gates
        // pin this never fires on q35; fail loud upstream-side.
        o.devs[i] = PCIDEV_ZERO;
        return None;
    }
    Some(i)
}

/// ≙ `next_fn` (:2824-2835): ARI absent (bus->self NULL →
/// pci_ari_enabled false :2825-2827), fn>=7 bail, fn0 multifunc-
/// tion gate (:2831-2833 — for a live dev only).
fn next_fn(dev: Option<&PciDevRec>, fn_: u8) -> Option<u8> {
    if fn_ >= 7 {
        return None;
    }
    if let Some(d) = dev {
        if !d.multifunction {
            return None;
        }
        Some(fn_ + 1)
    } else {
        // missing fn mid-scan: keep walking (:2834 falls through
        // for dev NULL).
        Some(fn_ + 1)
    }
}

/// ≙ `only_one_child` (:2837-2857): bus->self NULL on the root
/// → false (scan every slot).
fn only_one_child(_o: &PciObjects) -> bool {
    false
}

/// ≙ `pci_scan_slot` (:2872-2906): the do-loop with fn0-bail
/// (fn0 missing → break, :2890-2895), `fn > 0` multifunction
/// forcing (:2886), `next_fn`. Returns the added-device count.
#[allow(clippy::too_many_arguments)]
pub fn pci_scan_slot(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    model: &mut DeviceModel,
    tab: &mut KobjectTable,
    io: &PciIo,
    bus: u8,
    devfn: u8,
) -> usize {
    if only_one_child(o) && devfn > 0 {
        return 0; // :2876-2877
    }
    let mut fn_: u8 = 0;
    let mut nr = 0usize;
    loop {
        let dev = pci_scan_single_device(o, t, tree, model, tab, io, bus, devfn + fn_);
        if let Some(i) = dev {
            if !o.devs[i].is_added {
                nr += 1; // (is_added is set inside device_add; a
                         // dedup find keeps nr at 0 — upstream
                         // pci_dev_is_added at :2885)
            }
            if fn_ > 0 {
                o.devs[i].multifunction = true; // :2886
            }
        } else if fn_ == 0 {
            break; // :2887-2895 (hypervisor_isolated_pci_-
                   // functions false: pinned default)
        }
        match next_fn(dev.map(|i| &o.devs[i]), fn_) {
            Some(nf) => fn_ = nf,
            None => break,
        }
    }
    nr
}

/// ≙ `pci_scan_child_bus_extend` (:3090-3175) the flat-root
/// subset: the slot loop (:3102-3103 over PCI_MAX_NR_DEVS=32),
/// the bridge legs (:3141-3175 — no header-1 devices on this VM's
/// bus 0; the caller's geometry gate asserts `hdr_type` 0 for
/// every discovered device, making the bridge loops inert,
/// recorded), `pcibios_fixup_bus` (:3117 — the x86 body
/// pcibios_fixup_bus (i386.c: pcibios_fixup_bus_ranges/BARs/IRQs
/// legs are silent fixups; the golden era runs them BEFORE the
/// claims) — modelled silent with the recorded-deviation note).
/// Returns `max` (bus numbers consumed).
pub fn pci_scan_child_bus_extend(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    model: &mut DeviceModel,
    tab: &mut KobjectTable,
    io: &PciIo,
    bus: u8,
) -> u8 {
    // ≙ `max = start = bus->busn_res.start`; grows only through
    // the bridge scans below (inert — geometry-gated, see docs).
    let max = o.busnr;
    for devnr in 0..32u8 {
        pci_scan_slot(o, t, tree, model, tab, io, bus, devnr << 3);
    }
    // :3106-3108 pci_iov_bus_range: no IOV-capable device (the
    // six's ext caps contain none — recorded, max += 0).
    // :3115-3119 pcibios_fixup_bus + is_added.
    pcibios_fixup_bus(o, t, io, bus);
    // :3124-3175 the bridge scans: inert (geometry gate proved no
    // bridges; `max` unchanged).
    max
}

/// ≙ `pcibios_fixup_bus` (arch/x86/pci/i386.c: the
/// pcibios_fixup_bus_ranges + per-device
/// pcibios_fixup_device_resources + pcibios_fixup_irqs legs —
/// all silent fixups of resources/IRQs already BIOS-assigned on
/// this VM; no golden output; recorded silent legs).
fn pcibios_fixup_bus(_o: &mut PciObjects, _t: &mut PciTable, _io: &PciIo, _bus: u8) {}

// --- resource claims -------------------------------------------------------

/// ≙ `pci_find_parent_resource` (pci.c:754-784): the
/// `pci_bus_for_each_resource` walk over `bus->resource[0..4]`
/// (empty on the root bus) + the appended window list in insertion
/// order, gated by `resource_contains` (ioport.h:313-331: the type
/// equality excludes the IORESOURCE_BUS entry, the UNSET guards,
/// then containment), and the "prefetch window cannot parent a
/// non-prefetch BAR → NULL" leg (:761-766).
pub fn pci_find_parent_resource(
    o: &PciObjects,
    tree: &ResourceTree,
    start: u64,
    end: u64,
    flags: u64,
) -> Rid {
    for k in 0..o.nwin {
        let rid = o.wins[k];
        if rid == RNIL {
            continue; // pci_bus_resource_n NULL slot → continue
        }
        let w = match tree.slot(rid) {
            Some(w) => w,
            None => continue,
        };
        if w.flags & resource::IORESOURCE_UNSET != 0 || flags & resource::IORESOURCE_UNSET != 0 {
            continue; // ioport.h:327
        }
        if w.flags & resource::IORESOURCE_TYPE_BITS != flags & resource::IORESOURCE_TYPE_BITS {
            continue; // ioport.h:318
        }
        if w.start <= start && w.end >= end {
            // :761-766: a PREFETCH window cannot parent a
            // non-prefetch BAR.
            if w.flags & resource::IORESOURCE_PREFETCH != 0
                && flags & resource::IORESOURCE_PREFETCH == 0
            {
                return RNIL; // NULL → the caller's no-window leg
            }
            return rid;
        }
    }
    RNIL
}

/// ≙ `pci_claim_resource` (setup-res.c:136-177): the UNSET print
/// leg (out of model — the payload renderer panics; the crate
/// returns -EINVAL without emitting), the ROM_SHADOW silent skip
/// (:151-154), the parent pick (:156-162, the no-parent print leg
/// likewise out of model), `request_resource_conflict` (:164-170
/// — the conflict print leg is out of model; a conflict returns
/// -EBUSY silently and the caller's fail-loud gates prove none
/// occur this boot). Success links the slot into the window (the
/// `r->parent` becomes non-NIL).
pub fn pci_claim_resource(
    o: &mut PciObjects,
    t: &PciTable,
    tree: &mut ResourceTree,
    slot_i: usize,
    res_idx: usize,
) -> i32 {
    let r = o.devs[slot_i].res[res_idx];
    if r.rid == RNIL {
        return -22;
    }
    if r.flags & resource::IORESOURCE_ROM_SHADOW != 0 {
        return 0; // :151-154 the shadow silent leg
    }
    let parent = pci_find_parent_resource(o, tree, r.start, r.end, r.flags);
    if parent == RNIL {
        // :156-162 "can't claim; no compatible bridge window" is
        // OUT OF MODEL (golden has none; the payload renderer
        // panic-gates such a ring event); the state leg is real:
        // `res->flags |= IORESOURCE_UNSET` then -EINVAL.
        o.devs[slot_i].res[res_idx].flags |= resource::IORESOURCE_UNSET;
        tree.set_flags(r.rid, o.devs[slot_i].res[res_idx].flags);
        return -22;
    }
    let conflict = tree.request_resource_conflict(parent, r.rid);
    if conflict != RNIL {
        // :164-171 the conflict print is out of model; the UNSET
        // flag leg + -EBUSY are represented.
        o.devs[slot_i].res[res_idx].flags |= resource::IORESOURCE_UNSET;
        tree.set_flags(r.rid, o.devs[slot_i].res[res_idx].flags);
        return -16; // -EBUSY
    }
    let _ = t;
    0
}

/// ≙ `pcibios_allocate_dev_resources` (i386.c:252-312) for the
/// pass: `r->parent` skip (:268), `!r->start` skip (:270), the
/// command-encoding disabled gate (:272-277), pass==disabled →
/// claim (:278-292; on failure PCI_FIXED → the "immovable" print
/// leg, else save-fw-addr + `start = 0` reassign-pending
/// (:284-291)); pass-0-only ROM turn-off (:313-326): if
/// ROM_ENABLE clear the flag + the rom-register write.
#[allow(clippy::too_many_arguments)]
pub fn pcibios_allocate_dev_resources(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    slot_i: usize,
    bus: u8,
    devfn: u8,
    pass: usize,
) {
    let (_, command) = cfg_read(t, io, bus as u32, devfn as u32, PCI_COMMAND as u32, 2);
    // pcibios_allocate_dev_resources ignores the command read result; the
    // wrapper's error response leaves both decode enables set.
    let command = command as u16;
    for idx in 0..=PCI_STD_RESOURCE_END {
        let r = o.devs[slot_i].res[idx];
        if r.rid == RNIL {
            continue;
        }
        if tree.parent(r.rid) != RNIL {
            continue; // :268 already allocated
        }
        if r.start == 0 {
            continue; // :270 not assigned
        }
        let disabled = if r.flags & resource::IORESOURCE_IO != 0 {
            command & PCI_COMMAND_IO == 0
        } else {
            command & PCI_COMMAND_MEMORY == 0
        };
        if pass != disabled as usize {
            continue;
        }
        // :279-292.
        if pci_claim_resource(o, t, tree, slot_i, idx) < 0 {
            if r.flags & resource::IORESOURCE_PCI_FIXED != 0 {
                // :281-283 the "BAR %d %pR is immovable" dev_info
                // — out of model; the payload's gate proves none.
                continue;
            }
            // :285-291: pcibios_save_fw_addr (a fw-addr list leg,
            // consumed by the fs_initcall reassignment — recorded
            // absent) + the UNSET-to-reassign zeroing.
            let r = &mut o.devs[slot_i].res[idx];
            r.end -= r.start;
            r.start = 0;
            tree.set_range(r.rid, 0, r.end);
        }
    }
    if pass == 0 {
        // :313-326 the ROM_ENABLE turn-off.
        let rom = o.devs[slot_i].res[PCI_ROM_RESOURCE];
        if rom.flags & resource::IORESOURCE_ROM_ENABLE != 0 {
            let r = &mut o.devs[slot_i].res[PCI_ROM_RESOURCE];
            r.flags &= !resource::IORESOURCE_ROM_ENABLE;
            if r.rid != RNIL {
                tree.set_flags(r.rid, r.flags);
            }
            let rom_reg = o.devs[slot_i].rom_base_reg;
            if rom_reg != 0 {
                let (_, reg) = cfg_read(t, io, bus as u32, devfn as u32, rom_reg as u32, 4);
                // The pinned pass-0 ROM turn-off ignores the read result and
                // always writes the cleared-enable value.
                cfg_write(
                    t,
                    io,
                    bus as u32,
                    devfn as u32,
                    rom_reg as u32,
                    4,
                    reg & !PCI_ROM_ADDRESS_ENABLE,
                );
            }
        }
    }
}

/// ≙ `pcibios_allocate_dev_rom_resource` (i386.c:325-342): the
/// `!r->flags || !r->start` skip, the already-allocated skip, the
/// claim (fail → `start = 0` zeroing).
pub fn pcibios_allocate_dev_rom_resource(
    o: &mut PciObjects,
    t: &PciTable,
    tree: &mut ResourceTree,
    slot_i: usize,
) {
    let r = o.devs[slot_i].res[PCI_ROM_RESOURCE];
    if r.rid == RNIL || r.flags == 0 || r.start == 0 {
        return; // :333-335
    }
    if tree.parent(r.rid) != RNIL {
        return; // :336-337
    }
    if pci_claim_resource(o, t, tree, slot_i, PCI_ROM_RESOURCE) < 0 {
        let r = &mut o.devs[slot_i].res[PCI_ROM_RESOURCE];
        r.end -= r.start;
        r.start = 0;
        tree.set_range(r.rid, 0, r.end);
    }
}

/// ≙ `pcibios_allocate_rom_resources` (i386.c:344-356) over the
/// flat device list — the BOOT ROM pass of
/// `pcibios_assign_resources()` (i386.c:358-370), gated at
/// :362-363 by `!(pci_probe & PCI_ASSIGN_ROMS)` (default
/// `pci_probe` lacks it — common.c:24-25 pinned). BOOT-ERA
/// placement: fs_initcall, i.e. a separate stage from
/// [`pcibios_resource_survey`] (subsys); the payload records
/// where it wires each.
pub fn pcibios_allocate_rom_resources(o: &mut PciObjects, t: &PciTable, tree: &mut ResourceTree) {
    for k in 0..o.ndev {
        let i = o.dev_order[k];
        pcibios_allocate_dev_rom_resource(o, t, tree, i);
    }
}

/// ≙ `pcibios_resource_survey()` (i386.c:391-408) restricted to
/// the single root bus: the silent `DBG("PCI: Allocating
/// resources")` (recorded), `pcibios_allocate_bus_resources`
/// (root bus: `bus->self` NULL → inert), then `pcibios_allocate_-
/// resources(bus, 0)` and `(bus, 1)` per-device passes. The
/// `e820__reserve_resources_late()` + `ioapic_insert_resources()`
/// tails are the caller's eras (payload-side obligations,
/// recorded). BOOT placement: `pci_subsys_init()` (legacy.c:57-77,
/// subsys_initcall) → `pcibios_init()` (common.c:502-515) — in
/// the pinned vmlinux link order this runs AFTER `acpi_init`
/// (which creates and scans the root bus): System.map initcall
/// cells `acpi_init4` @ffffffff837034c8 < `pci_subsys_init4`
/// @ffffffff8370358c (defconfig build 20261217T021654Z) —
/// verified 2026-12-19.
pub fn pcibios_resource_survey(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    bus: u8,
) {
    for k in 0..o.ndev {
        let i = o.dev_order[k];
        let devfn = o.devs[i].devfn;
        pcibios_allocate_dev_resources(o, t, tree, io, i, bus, devfn, 0);
    }
    for k in 0..o.ndev {
        let i = o.dev_order[k];
        let devfn = o.devs[i].devfn;
        pcibios_allocate_dev_resources(o, t, tree, io, i, bus, devfn, 1);
    }
}

/// ≙ `pcibios_resource_survey_bus` (i386.c:378-389) — the HOTADD
/// shape (acpi_pci_root.c:739 `if (hotadd)`; `hotadd =
/// system_state == SYSTEM_RUNNING` :646 — UNREACHABLE at boot,
/// pinned; acpiphp add-bus path). All three passes in one call
/// (the boot era takes [`pcibios_resource_survey`] +
/// [`pcibios_allocate_rom_resources`] at their own levels instead).
pub fn pcibios_resource_survey_bus(
    o: &mut PciObjects,
    t: &mut PciTable,
    tree: &mut ResourceTree,
    io: &PciIo,
    bus: u8,
) {
    pcibios_resource_survey(o, t, tree, io, bus);
    if t.pci_probe & crate::PCI_ASSIGN_ROMS == 0 {
        pcibios_allocate_rom_resources(o, t, tree);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::vec::Vec;

    std::thread_local! {
        static COMMAND_WRITES: RefCell<Vec<u32>> = RefCell::new(Vec::new());
    }

    fn conf2_in(port: u16, len: u8) -> u32 {
        // devfn 0x08 maps to Conf2 device 1; PCI_COMMAND is port 0xc104.
        if port == 0xc104 && len == 2 {
            0x0007 // IO | MEM | BUS MASTER
        } else {
            0
        }
    }

    fn conf2_out(port: u16, _len: u8, value: u32) {
        if port == 0xc104 {
            COMMAND_WRITES.with(|writes| writes.borrow_mut().push(value));
        }
    }

    fn run_command_case(fault_enabled: bool) -> Vec<u32> {
        COMMAND_WRITES.with(|writes| writes.borrow_mut().clear());
        FAIL_READ.with(|fault| {
            fault.set(if fault_enabled {
                (u32::from(PCI_COMMAND), 2)
            } else {
                (u32::MAX, 0)
            })
        });
        let mut table = PciTable::NEW;
        table.raw_pci_ops = RawOps::Conf2;
        let mut objects = PciObjects::NEW;
        let mut tree = ResourceTree::NEW;
        let io = PciIo {
            rin: conf2_in,
            rout: conf2_out,
        };
        pci_read_bases(&mut objects, &mut table, &mut tree, &io, 0, 0, 0x08);
        FAIL_READ.with(|fault| fault.set((u32::MAX, 0)));
        COMMAND_WRITES.with(|writes| writes.borrow().clone())
    }

    #[test]
    fn command_read_error_preserves_decode_restore_writes() {
        let normal = run_command_case(false);
        assert_eq!(normal.as_slice(), &[0x0004, 0x0007]);

        let error = run_command_case(true);
        assert_eq!(error.as_slice(), &[0xfffc, 0xffff]);
    }

    fn cap_in(port: u16, len: u8) -> u32 {
        // devfn 0x10 maps to Conf2 device 2. The normal chain is
        // 0x34 -> 0x40 -> EXP; 0xfc is the fallback after a 0xff pointer.
        match (port, len) {
            (0xc206, 2) => 0x0010, // PCI_STATUS_CAP_LIST
            (0xc234, 1) => 0x40,
            (0xc240, 2) | (0xc2fc, 2) => 0x0010, // PCI_CAP_ID_EXP
            _ => 0,
        }
    }

    fn cap_out(_port: u16, _len: u8, _value: u32) {}

    fn run_cap_case(fault: Option<(u32, u8)>) -> u8 {
        FAIL_READ.with(|cell| cell.set(fault.unwrap_or((u32::MAX, 0))));
        let mut table = PciTable::NEW;
        table.raw_pci_ops = RawOps::Conf2;
        let io = PciIo {
            rin: cap_in,
            rout: cap_out,
        };
        let result = find_cap(&table, &io, 0, 0x10, 0, PCI_CAP_ID_EXP);
        FAIL_READ.with(|cell| cell.set((u32::MAX, 0)));
        result
    }

    #[test]
    fn capability_read_errors_preserve_error_response_walk() {
        let normal = run_cap_case(None);
        let status = run_cap_case(Some((u32::from(PCI_STATUS), 2)));
        let pointer = run_cap_case(Some((u32::from(PCI_CAPABILITY_LIST), 1)));
        assert_eq!((normal, status, pointer), (0x40, 0x40, 0xfc));
    }

    std::thread_local! {
        static VIDEO_WRITES: RefCell<Vec<u32>> = RefCell::new(Vec::new());
    }

    fn video_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc104, 2) => 0x0007,
            (0xc130, 4) => 0x0000_0001,
            _ => 0,
        }
    }

    fn video_out(port: u16, _len: u8, value: u32) {
        if port == 0xc130 {
            VIDEO_WRITES.with(|writes| writes.borrow_mut().push(value));
        }
    }

    fn run_video_case(fault: Option<(u32, u8)>) -> (bool, Vec<u32>, usize) {
        VIDEO_WRITES.with(|writes| writes.borrow_mut().clear());
        FAIL_READ.with(|cell| cell.set(fault.unwrap_or((u32::MAX, 0))));
        let mut table = PciTable::NEW;
        table.raw_pci_ops = RawOps::Conf2;
        let mut objects = PciObjects::NEW;
        let mut device = PCIDEV_ZERO;
        device.used = true;
        device.devfn = 0x08;
        device.vendor = 0x1234;
        device.device = 0x1111;
        device.class = 0x030000;
        device.rom_base_reg = PCI_ROM_ADDRESS;
        device.name[..12].copy_from_slice(b"0000:00:01.0");
        device.name_len = 12;
        device.res[PCI_ROM_RESOURCE] = DevRes {
            rid: RNIL,
            flags: resource::IORESOURCE_MEM | resource::IORESOURCE_ROM_ENABLE,
            start: 0xfebc_0000,
            end: 0xfebc_ffff,
        };
        objects.devs[0] = device;
        objects.ndev = 1;
        objects.dev_order[0] = 0;
        let mut tree = ResourceTree::NEW;
        let io = PciIo {
            rin: video_in,
            rout: video_out,
        };
        pci_fixup_video(&mut objects, &mut table, &mut tree, &io, 0, 0, 0x08);
        FAIL_READ.with(|cell| cell.set((u32::MAX, 0)));
        let rom = objects.devs[0].res[PCI_ROM_RESOURCE];
        let shadow = rom.start == 0x000c_0000 && rom.flags & resource::IORESOURCE_ROM_SHADOW != 0;
        let writes = VIDEO_WRITES.with(|writes| writes.borrow().clone());
        (shadow, writes, table.nprints())
    }

    #[test]
    fn video_fixup_preserves_command_and_rom_error_responses() {
        let normal = run_video_case(None);
        let command = run_video_case(Some((u32::from(PCI_COMMAND), 2)));
        let rom = run_video_case(Some((u32::from(PCI_ROM_ADDRESS), 4)));
        assert_eq!(
            (normal, command, rom),
            (
                (true, Vec::from([0]), 1),
                (true, Vec::from([0]), 1),
                (true, Vec::from([0xffff_fffe]), 1),
            )
        );
    }

    std::thread_local! {
        static ALLOC_WRITES: RefCell<Vec<u32>> = RefCell::new(Vec::new());
    }

    fn alloc_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc104, 2) => 0x0007,
            (0xc130, 4) => 0x0000_0001,
            _ => 0,
        }
    }

    fn alloc_out(port: u16, _len: u8, value: u32) {
        if port == 0xc130 {
            ALLOC_WRITES.with(|writes| writes.borrow_mut().push(value));
        }
    }

    fn alloc_setup(with_bar: bool) -> (PciObjects, PciTable, ResourceTree) {
        let mut tree = ResourceTree::NEW;
        let mut device = PCIDEV_ZERO;
        device.used = true;
        device.devfn = 0x08;
        device.vendor = 0x1234;
        device.device = 0x1111;
        device.class = 0x030000;
        device.rom_base_reg = PCI_ROM_ADDRESS;
        device.name[..12].copy_from_slice(b"0000:00:01.0");
        device.name_len = 12;
        if with_bar {
            let flags = resource::IORESOURCE_MEM | resource::IORESOURCE_SIZEALIGN;
            let rid = tree.new_resource(0xfff0_0000, 0xfff0_0fff, b"bar", flags, 0);
            device.res[0] = DevRes {
                rid,
                flags,
                start: 0xfff0_0000,
                end: 0xfff0_0fff,
            };
        }
        let rom_flags = resource::IORESOURCE_MEM
            | resource::IORESOURCE_SIZEALIGN
            | resource::IORESOURCE_ROM_ENABLE;
        let rom_rid = tree.new_resource(0xfebc_0000, 0xfebc_ffff, b"rom", rom_flags, 0);
        device.res[PCI_ROM_RESOURCE] = DevRes {
            rid: rom_rid,
            flags: rom_flags,
            start: 0xfebc_0000,
            end: 0xfebc_ffff,
        };
        let mut objects = PciObjects::NEW;
        objects.devs[0] = device;
        objects.ndev = 1;
        objects.dev_order[0] = 0;
        let mut table = PciTable::NEW;
        table.raw_pci_ops = RawOps::Conf2;
        (objects, table, tree)
    }

    fn run_alloc_case(
        fault: Option<(u32, u8)>,
        with_bar: bool,
    ) -> (u64, u64, bool, bool, Vec<u32>) {
        ALLOC_WRITES.with(|writes| writes.borrow_mut().clear());
        FAIL_READ.with(|cell| cell.set(fault.unwrap_or((u32::MAX, 0))));
        let (mut objects, mut table, mut tree) = alloc_setup(with_bar);
        let io = PciIo {
            rin: alloc_in,
            rout: alloc_out,
        };
        pcibios_allocate_dev_resources(&mut objects, &mut table, &mut tree, &io, 0, 0, 0x08, 0);
        FAIL_READ.with(|cell| cell.set((u32::MAX, 0)));
        let bar = objects.devs[0].res[0];
        let rom = objects.devs[0].res[PCI_ROM_RESOURCE];
        let unset = bar.flags & resource::IORESOURCE_UNSET != 0
            || tree
                .slot(bar.rid)
                .is_some_and(|slot| slot.flags & resource::IORESOURCE_UNSET != 0);
        let rom_cleared = rom.flags & resource::IORESOURCE_ROM_ENABLE == 0
            && tree
                .slot(rom.rid)
                .is_some_and(|slot| slot.flags & resource::IORESOURCE_ROM_ENABLE == 0);
        let writes = ALLOC_WRITES.with(|writes| writes.borrow().clone());
        if with_bar {
            (bar.start, bar.end, unset, rom_cleared, writes)
        } else {
            (0, 0, false, rom_cleared, writes)
        }
    }

    #[test]
    fn resource_allocation_preserves_command_and_rom_error_responses() {
        let normal = run_alloc_case(None, true);
        let command = run_alloc_case(Some((u32::from(PCI_COMMAND), 2)), true);
        let rom = run_alloc_case(Some((u32::from(PCI_ROM_ADDRESS), 4)), false);
        assert_eq!(
            (normal, command, rom),
            (
                (0, 0xfff, true, true, Vec::from([0])),
                (0, 0xfff, true, true, Vec::from([0])),
                (0, 0, false, true, Vec::from([0xffff_fffe])),
            )
        );
    }

    fn ide_in(port: u16, len: u8) -> u32 {
        // devfn 0x08 maps to Conf2 device 1; PCI_CLASS_PROG is port 0xc109.
        let _ = (port, len);
        0
    }

    fn ide_out(_port: u16, _len: u8, _value: u32) {}

    fn run_ide_case(fault: bool) -> (Result<(), i32>, usize, [u64; 4]) {
        FAIL_READ.with(|cell| {
            cell.set(if fault {
                (u32::from(PCI_CLASS_PROG), 1)
            } else {
                (u32::MAX, 0)
            })
        });
        let mut objects = PciObjects::NEW;
        let mut device = PCIDEV_ZERO;
        device.used = true;
        device.devfn = 0x08;
        device.class = (PCI_CLASS_STORAGE_IDE as u32) << 8;
        device.name[..12].copy_from_slice(b"0000:00:01.0");
        device.name_len = 12;
        objects.devs[0] = device;
        objects.ndev = 1;
        objects.dev_order[0] = 0;
        let mut table = PciTable::NEW;
        table.raw_pci_ops = RawOps::Conf2;
        let mut tree = ResourceTree::NEW;
        let io = PciIo {
            rin: ide_in,
            rout: ide_out,
        };
        let result = pci_legacy_ide_quirks(&mut objects, &mut table, &mut tree, &io, 0, 0, 0x08);
        FAIL_READ.with(|cell| cell.set((u32::MAX, 0)));
        let starts = [
            objects.devs[0].res[0].start,
            objects.devs[0].res[1].start,
            objects.devs[0].res[2].start,
            objects.devs[0].res[3].start,
        ];
        (result, table.nprints(), starts)
    }

    #[test]
    fn legacy_ide_preserves_progif_error_response() {
        let normal = run_ide_case(false);
        let error = run_ide_case(true);
        assert_eq!(
            (normal, error),
            (
                (Ok(()), 4, [0x1f0, 0x3f6, 0x170, 0x376]),
                (Ok(()), 0, [0, 0, 0, 0]),
            )
        );
    }

    fn quirk_in(port: u16, len: u8) -> u32 {
        if port == 0xc140 && len == 2 {
            0x0040
        } else {
            0
        }
    }

    fn quirk_out(_port: u16, _len: u8, _value: u32) {}

    fn run_quirk_case(fault: bool) -> (u64, u64, bool, usize) {
        FAIL_READ.with(|cell| cell.set(if fault { (0x40, 2) } else { (u32::MAX, 0) }));
        let mut objects = PciObjects::NEW;
        let mut device = PCIDEV_ZERO;
        device.used = true;
        device.devfn = 0x08;
        device.name[..12].copy_from_slice(b"0000:00:01.0");
        device.name_len = 12;
        objects.devs[0] = device;
        objects.ndev = 1;
        objects.dev_order[0] = 0;
        let mut table = PciTable::NEW;
        table.raw_pci_ops = RawOps::Conf2;
        let mut tree = ResourceTree::NEW;
        let io = PciIo {
            rin: quirk_in,
            rout: quirk_out,
        };
        quirk_io_region(
            &mut objects,
            &mut table,
            &mut tree,
            &io,
            0,
            0,
            0x08,
            0x40,
            64,
            PCI_BRIDGE_RESOURCES,
            b"test",
        );
        FAIL_READ.with(|cell| cell.set((u32::MAX, 0)));
        let resource = objects.devs[0].res[PCI_BRIDGE_RESOURCES];
        (
            resource.start,
            resource.end,
            resource.flags & resource::IORESOURCE_IO != 0,
            table.nprints(),
        )
    }

    #[test]
    fn io_region_preserves_read_error_response() {
        let normal = run_quirk_case(false);
        let error = run_quirk_case(true);
        assert_eq!(
            (normal, error),
            ((0x40, 0x7f, true, 0), (0xffc0, 0xffff, true, 0),)
        );
    }

    fn piix4_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc160, 4) => (3 << 21) | 0x40,
            (0xc16c, 4) => (1 << 7) | 0x0001_0000,
            _ => 0,
        }
    }

    fn piix4_out(_port: u16, _len: u8, _value: u32) {}

    fn run_piix4_case(mem: bool, fault: bool) -> (usize, Option<(u64, u64)>) {
        let (port, enable) = if mem { (0x6c, 1 << 7) } else { (0x60, 3 << 21) };
        FAIL_READ.with(|cell| {
            cell.set(if fault {
                (u32::from(port), 4)
            } else {
                (u32::MAX, 0)
            })
        });
        let mut objects = PciObjects::NEW;
        let mut device = PCIDEV_ZERO;
        device.used = true;
        device.devfn = 0x08;
        device.name[..12].copy_from_slice(b"0000:00:01.0");
        device.name_len = 12;
        objects.devs[0] = device;
        objects.ndev = 1;
        objects.dev_order[0] = 0;
        let mut table = PciTable::NEW;
        table.raw_pci_ops = RawOps::Conf2;
        let io = PciIo {
            rin: piix4_in,
            rout: piix4_out,
        };
        if mem {
            piix4_mem_quirk(
                &mut objects,
                &mut table,
                &io,
                0,
                0,
                0x08,
                b"test-mem",
                port,
                enable,
            );
        } else {
            piix4_io_quirk(
                &mut objects,
                &mut table,
                &io,
                0,
                0,
                0x08,
                b"test-io",
                port,
                enable,
            );
        }
        FAIL_READ.with(|cell| cell.set((u32::MAX, 0)));
        let last = table
            .prints()
            .iter()
            .flatten()
            .rev()
            .find_map(|print| match print {
                PciPrint::Piix4Resource { start, end, .. } => Some((*start, *end)),
                _ => None,
            });
        (table.nprints(), last)
    }

    fn piix4_acpi_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc140, 2) => 0x0600,
            (0xc190, 2) => 0x0700,
            (0xc160, 4) | (0xc164, 4) | (0xc168, 4) | (0xc170, 4) | (0xc178, 4) | (0xc17c, 4) => {
                0x0077_0040
            }
            (0xc16c, 4) | (0xc174, 4) => 0x0010_0082,
            _ => 0,
        }
    }

    fn run_piix4_acpi_case(fault: bool) -> (usize, Vec<(Vec<u8>, u64, u64, bool)>) {
        FAIL_READ.with(|cell| cell.set(if fault { (0x5c, 4) } else { (u32::MAX, 0) }));
        let mut objects = PciObjects::NEW;
        let mut device = PCIDEV_ZERO;
        device.used = true;
        device.devfn = 0x08;
        device.vendor = 0x8086;
        device.device = 0x7113;
        device.class = 0x0601_0000;
        device.name[..12].copy_from_slice(b"0000:00:01.0");
        device.name_len = 12;
        objects.devs[0] = device;
        objects.ndev = 1;
        objects.dev_order[0] = 0;
        let mut table = PciTable::NEW;
        table.raw_pci_ops = RawOps::Conf2;
        let mut tree = ResourceTree::NEW;
        objects.wins[0] = tree.new_resource(0, 0xffff, b"PCI IO", resource::IORESOURCE_IO, 0);
        objects.nwin = 1;
        let io = PciIo {
            rin: piix4_acpi_in,
            rout: piix4_out,
        };
        pci_fixup_device_header(&mut objects, &mut table, &mut tree, &io, 0, 0, 0x08);
        FAIL_READ.with(|cell| cell.set((u32::MAX, 0)));
        let prints = table
            .prints()
            .iter()
            .flatten()
            .filter_map(|print| match print {
                PciPrint::Piix4Resource {
                    label,
                    label_len,
                    start,
                    end,
                    memory,
                    ..
                } => Some((label[..*label_len as usize].to_vec(), *start, *end, *memory)),
                _ => None,
            })
            .collect();
        (objects.fixups_run, prints)
    }

    #[test]
    fn piix4_acpi_res_a_read_error_preserves_devres_walk() {
        let normal = run_piix4_acpi_case(false);
        let error = run_piix4_acpi_case(true);
        assert_eq!((normal.0, error.0), (1, 1));
        assert_eq!(
            normal.1,
            Vec::from([
                (b"PIIX4 devres B".to_vec(), 0x40, 0x47, false),
                (b"PIIX4 devres C".to_vec(), 0x40, 0x47, false),
                (b"PIIX4 devres I".to_vec(), 0x40, 0x47, false),
                (b"PIIX4 devres J".to_vec(), 0x40, 0x47, false),
            ])
        );
        assert_eq!(
            error.1,
            Vec::from([
                (b"PIIX4 devres B".to_vec(), 0x40, 0x47, false),
                (b"PIIX4 devres C".to_vec(), 0x40, 0x47, false),
                (b"PIIX4 devres E".to_vec(), 0x40, 0x47, false),
                (b"PIIX4 devres F".to_vec(), 0x10_0000, 0x13_ffff, true),
                (b"PIIX4 devres G".to_vec(), 0x40, 0x47, false),
                (b"PIIX4 devres H".to_vec(), 0x10_0000, 0x13_ffff, true),
                (b"PIIX4 devres I".to_vec(), 0x40, 0x47, false),
                (b"PIIX4 devres J".to_vec(), 0x40, 0x47, false),
            ])
        );
    }

    fn ich_out(_port: u16, _len: u8, _value: u32) {}

    fn run_ich_case(
        rin: fn(u16, u8) -> u32,
        fault: Option<(u32, u8)>,
    ) -> (PciObjects, PciTable, ResourceTree) {
        run_ich_case_for(0x2918, rin, fault)
    }

    fn run_ich_case_for(
        device_id: u16,
        rin: fn(u16, u8) -> u32,
        fault: Option<(u32, u8)>,
    ) -> (PciObjects, PciTable, ResourceTree) {
        run_ich_case_for_vendor(0x8086, device_id, rin, fault)
    }

    fn run_ich_case_for_vendor(
        vendor: u16,
        device_id: u16,
        rin: fn(u16, u8) -> u32,
        fault: Option<(u32, u8)>,
    ) -> (PciObjects, PciTable, ResourceTree) {
        run_ich_case_for_vendor_revision(vendor, device_id, 0, rin, fault)
    }

    fn run_ich_case_for_vendor_revision(
        vendor: u16,
        device_id: u16,
        revision: u8,
        rin: fn(u16, u8) -> u32,
        fault: Option<(u32, u8)>,
    ) -> (PciObjects, PciTable, ResourceTree) {
        FAIL_READ.with(|cell| cell.set(fault.unwrap_or((u32::MAX, 0))));
        let mut objects = PciObjects::NEW;
        let mut device = PCIDEV_ZERO;
        device.used = true;
        device.devfn = 0x08;
        device.vendor = vendor;
        device.device = device_id;
        device.revision = revision;
        device.class = 0x0601_0000;
        device.name[..12].copy_from_slice(b"0000:00:01.0");
        device.name_len = 12;
        objects.devs[0] = device;
        objects.ndev = 1;
        objects.dev_order[0] = 0;
        let mut table = PciTable::NEW;
        table.raw_pci_ops = RawOps::Conf2;
        let mut tree = ResourceTree::NEW;
        objects.wins[0] = tree.new_resource(0, 0xffff, b"PCI IO", resource::IORESOURCE_IO, 0);
        objects.nwin = 1;
        let io = PciIo { rin, rout: ich_out };
        pci_fixup_device_header(&mut objects, &mut table, &mut tree, &io, 0, 0, 0x08);
        FAIL_READ.with(|cell| cell.set((u32::MAX, 0)));
        (objects, table, tree)
    }

    fn ich_acpi_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc140, 2) => 0x0600,
            (0xc144, 1) => 0x80,
            _ => 0,
        }
    }

    fn ich_gpio_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc140, 2) => 0x0600,
            (0xc144, 1) => 0x80,
            (0xc148, 2) => 0x0680,
            (0xc14c, 1) => 0x10,
            _ => 0,
        }
    }

    fn ich_generic_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc184, 4) | (0xc188, 4) | (0xc18c, 4) | (0xc190, 4) => 0x0001_0001,
            _ => 0,
        }
    }

    fn ich_claims(t: &PciTable) -> Vec<(Vec<u8>, u64, u64)> {
        t.prints()
            .iter()
            .flatten()
            .filter_map(|print| match print {
                PciPrint::QuirkClaimed {
                    label,
                    label_len,
                    start,
                    end,
                    ..
                } => Some((label[..*label_len as usize].to_vec(), *start, *end)),
                _ => None,
            })
            .collect()
    }

    fn ich_generic_prints(t: &PciTable) -> Vec<(u8, u16, u16)> {
        t.prints()
            .iter()
            .flatten()
            .filter_map(|print| match print {
                PciPrint::IchGenericDecode {
                    which, base, mask, ..
                } => Some((*which, *base, *mask)),
                _ => None,
            })
            .collect()
    }

    fn vt8235_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc188, 2) => 0x0600,
            (0xc1d0, 2) => 0x0680,
            _ => 0,
        }
    }

    #[test]
    fn vt8235_declared_fixup_preserves_region_error_responses() {
        let normal = run_ich_case_for_vendor(0x1106, 0x3177, vt8235_in, None);
        let expected = Vec::from([
            (b"vt8235 PM".to_vec(), 0x600, 0x67f),
            (b"vt8235 SMB".to_vec(), 0x680, 0x68f),
        ]);
        assert_eq!(normal.0.fixups_run, 1);
        assert_eq!(ich_claims(&normal.1), expected);
        let pm = normal.0.devs[0].res[PCI_BRIDGE_RESOURCES];
        let smb = normal.0.devs[0].res[PCI_BRIDGE_RESOURCES + 1];
        assert_eq!(normal.2.parent(pm.rid), normal.0.wins[0]);
        assert_eq!(normal.2.parent(smb.rid), normal.0.wins[0]);
        for (reg, expected) in [
            (
                0x88,
                Vec::from([
                    (b"vt8235 PM".to_vec(), 0xff80, 0xffff),
                    (b"vt8235 SMB".to_vec(), 0x680, 0x68f),
                ]),
            ),
            (
                0xd0,
                Vec::from([
                    (b"vt8235 PM".to_vec(), 0x600, 0x67f),
                    (b"vt8235 SMB".to_vec(), 0xfff0, 0xffff),
                ]),
            ),
        ] {
            let error = run_ich_case_for_vendor(0x1106, 0x3177, vt8235_in, Some((reg, 2)));
            assert_eq!(error.0.fixups_run, 1);
            assert_eq!(ich_claims(&error.1), expected);
        }
    }

    fn via82c686_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc148, 2) => 0x0600,
            (0xc170, 2) => 0x0700,
            (0xc190, 2) => 0x0780,
            _ => 0,
        }
    }

    #[test]
    fn via82c686_revision_and_region_errors_preserve_claims() {
        let disabled = run_ich_case_for_vendor_revision(0x1106, 0x3057, 0x00, via82c686_in, None);
        let disabled_expected = Vec::from([
            (b"vt82c686 HW-mon".to_vec(), 0x700, 0x77f),
            (b"vt82c686 SMB".to_vec(), 0x780, 0x78f),
        ]);
        assert_eq!(disabled.0.fixups_run, 1);
        assert_eq!(ich_claims(&disabled.1), disabled_expected);
        let normal = run_ich_case_for_vendor_revision(0x1106, 0x3057, 0x10, via82c686_in, None);
        let expected = Vec::from([
            (b"vt82c586 ACPI".to_vec(), 0x600, 0x6ff),
            (b"vt82c686 HW-mon".to_vec(), 0x700, 0x77f),
            (b"vt82c686 SMB".to_vec(), 0x780, 0x78f),
        ]);
        assert_eq!(normal.0.fixups_run, 1);
        assert_eq!(ich_claims(&normal.1), expected);
        for (index, resource_index) in [
            PCI_BRIDGE_RESOURCES,
            PCI_BRIDGE_RESOURCES + 1,
            PCI_BRIDGE_RESOURCES + 2,
        ]
        .into_iter()
        .enumerate()
        {
            let resource = normal.0.devs[0].res[resource_index];
            assert_eq!(normal.2.parent(resource.rid), normal.0.wins[0]);
            assert_eq!(
                (resource.start, resource.end),
                (expected[index].1, expected[index].2)
            );
        }
        for (reg, expected) in [
            (
                0x48,
                Vec::from([
                    (b"vt82c586 ACPI".to_vec(), 0xff00, 0xffff),
                    (b"vt82c686 HW-mon".to_vec(), 0x700, 0x77f),
                    (b"vt82c686 SMB".to_vec(), 0x780, 0x78f),
                ]),
            ),
            (
                0x70,
                Vec::from([
                    (b"vt82c586 ACPI".to_vec(), 0x600, 0x6ff),
                    (b"vt82c686 HW-mon".to_vec(), 0xff80, 0xffff),
                    (b"vt82c686 SMB".to_vec(), 0x780, 0x78f),
                ]),
            ),
            (
                0x90,
                Vec::from([
                    (b"vt82c586 ACPI".to_vec(), 0x600, 0x6ff),
                    (b"vt82c686 HW-mon".to_vec(), 0x700, 0x77f),
                    (b"vt82c686 SMB".to_vec(), 0xfff0, 0xffff),
                ]),
            ),
        ] {
            let error = run_ich_case_for_vendor_revision(
                0x1106,
                0x3057,
                0x10,
                via82c686_in,
                Some((reg, 2)),
            );
            assert_eq!(error.0.fixups_run, 1);
            assert_eq!(ich_claims(&error.1), expected);
        }
    }

    fn via82c586_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc148, 2) => 0x0600,
            _ => 0,
        }
    }

    #[test]
    fn via82c586_revision_and_region_error_preserve_claim() {
        let disabled = run_ich_case_for_vendor_revision(0x1106, 0x3040, 0x00, via82c586_in, None);
        assert_eq!(disabled.0.fixups_run, 1);
        assert_eq!(ich_claims(&disabled.1), Vec::new());
        let normal = run_ich_case_for_vendor_revision(0x1106, 0x3040, 0x10, via82c586_in, None);
        let expected = Vec::from([(b"vt82c586 ACPI".to_vec(), 0x600, 0x6ff)]);
        assert_eq!(normal.0.fixups_run, 1);
        assert_eq!(ich_claims(&normal.1), expected);
        let resource = normal.0.devs[0].res[PCI_BRIDGE_RESOURCES];
        assert_eq!((resource.start, resource.end), (0x600, 0x6ff));
        assert_eq!(normal.2.parent(resource.rid), normal.0.wins[0]);
        let error =
            run_ich_case_for_vendor_revision(0x1106, 0x3040, 0x10, via82c586_in, Some((0x48, 2)));
        assert_eq!(error.0.fixups_run, 1);
        assert_eq!(
            ich_claims(&error.1),
            Vec::from([(b"vt82c586 ACPI".to_vec(), 0xff00, 0xffff)])
        );
    }

    fn ali7101_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc1e0, 2) => 0x0600,
            (0xc1e2, 2) => 0x0680,
            _ => 0,
        }
    }

    #[test]
    fn ali7101_declared_fixup_preserves_region_error_responses() {
        let normal = run_ich_case_for_vendor(0x10b9, 0x7101, ali7101_in, None);
        let normal_expected = Vec::from([
            (b"ali7101 ACPI".to_vec(), 0x600, 0x63f),
            (b"ali7101 SMB".to_vec(), 0x680, 0x69f),
        ]);
        assert_eq!(normal.0.fixups_run, 1);
        assert_eq!(ich_claims(&normal.1), normal_expected);
        let acpi = normal.0.devs[0].res[PCI_BRIDGE_RESOURCES];
        let smb = normal.0.devs[0].res[PCI_BRIDGE_RESOURCES + 1];
        assert_eq!(normal.2.parent(acpi.rid), normal.0.wins[0]);
        assert_eq!(normal.2.parent(smb.rid), normal.0.wins[0]);
        for (reg, expected) in [
            (
                0xe0,
                Vec::from([
                    (b"ali7101 ACPI".to_vec(), 0xffc0, 0xffff),
                    (b"ali7101 SMB".to_vec(), 0x680, 0x69f),
                ]),
            ),
            (
                0xe2,
                Vec::from([
                    (b"ali7101 ACPI".to_vec(), 0x600, 0x63f),
                    (b"ali7101 SMB".to_vec(), 0xffe0, 0xffff),
                ]),
            ),
        ] {
            let error = run_ich_case_for_vendor(0x10b9, 0x7101, ali7101_in, Some((reg, 2)));
            assert_eq!(error.0.fixups_run, 1);
            assert_eq!(ich_claims(&error.1), expected);
        }
    }

    fn ich4_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc140, 2) => 0x0600,
            (0xc144, 1) => 0x10,
            (0xc158, 2) => 0x0680,
            (0xc15c, 1) => 0x10,
            _ => 0,
        }
    }

    fn ich6_in(port: u16, len: u8) -> u32 {
        match (port, len) {
            (0xc140, 2) => 0x0600,
            (0xc144, 1) => 0x80,
            (0xc148, 2) => 0x0680,
            (0xc14c, 1) => 0x10,
            (0xc184, 4) => 0x0000_0601,
            (0xc188, 4) => 0x0000_0681,
            _ => 0,
        }
    }

    fn ich6_generic_prints(t: &PciTable) -> Vec<(Vec<u8>, u32, u32)> {
        t.prints()
            .iter()
            .flatten()
            .filter_map(|print| match print {
                PciPrint::Ich6GenericDecode {
                    label,
                    label_len,
                    base,
                    end,
                    ..
                } => Some((label[..*label_len as usize].to_vec(), *base, *end)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn ich4_declared_fixup_preserves_byte_error_claims() {
        let expected = Vec::from([
            (b"ICH4 ACPI/GPIO/TCO".to_vec(), 0x600, 0x67f),
            (b"ICH4 GPIO".to_vec(), 0x680, 0x6bf),
        ]);
        for fault in [None, Some((0x44, 1)), Some((0x5c, 1))] {
            let (objects, table, tree) = run_ich_case_for(0x2410, ich4_in, fault);
            assert_eq!(objects.fixups_run, 1);
            assert_eq!(ich_claims(&table), expected);
            let acpi = objects.devs[0].res[PCI_BRIDGE_RESOURCES];
            let gpio = objects.devs[0].res[PCI_BRIDGE_RESOURCES + 1];
            assert_eq!((acpi.start, acpi.end), (0x600, 0x67f));
            assert_eq!((gpio.start, gpio.end), (0x680, 0x6bf));
            assert_eq!(tree.parent(acpi.rid), objects.wins[0]);
            assert_eq!(tree.parent(gpio.rid), objects.wins[0]);
        }
    }

    #[test]
    fn ich6_declared_fixup_preserves_generic_error_ranges() {
        let expected_claims = Vec::from([
            (b"ICH6 ACPI/GPIO/TCO".to_vec(), 0x600, 0x67f),
            (b"ICH6 GPIO".to_vec(), 0x680, 0x6bf),
        ]);
        let expected_generic = Vec::from([
            (b"LPC Generic IO decode 1".to_vec(), 0x600, 0x67f),
            (b"LPC Generic IO decode 2".to_vec(), 0x680, 0x68f),
        ]);
        let normal = run_ich_case_for(0x2640, ich6_in, None);
        assert_eq!(normal.0.fixups_run, 1);
        assert_eq!(ich_claims(&normal.1), expected_claims);
        assert_eq!(ich6_generic_prints(&normal.1), expected_generic);
        for (index, reg) in [(0usize, 0x84), (1, 0x88)] {
            let error = run_ich_case_for(0x2640, ich6_in, Some((reg, 4)));
            assert_eq!(error.0.fixups_run, 1);
            assert_eq!(ich_claims(&error.1), expected_claims);
            let mut expected = expected_generic.clone();
            expected[index].1 = if index == 0 { 0xff80 } else { 0xfff0 };
            expected[index].2 = 0xffff;
            assert_eq!(ich6_generic_prints(&error.1), expected);
        }
        for fault in [Some((0x44, 1)), Some((0x4c, 1))] {
            let error = run_ich_case_for(0x2640, ich6_in, fault);
            assert_eq!(error.0.fixups_run, 1);
            assert_eq!(ich_claims(&error.1), expected_claims);
            assert_eq!(ich6_generic_prints(&error.1), expected_generic);
        }
    }

    #[test]
    fn ich_acpi_byte_error_preserves_claim() {
        let normal = run_ich_case(ich_acpi_in, None);
        let error = run_ich_case(ich_acpi_in, Some((0x44, 1)));
        let expected = Vec::from([(b"ICH6 ACPI/GPIO/TCO".to_vec(), 0x600, 0x67f)]);
        assert_eq!(ich_claims(&normal.1), expected);
        assert_eq!(ich_claims(&error.1), expected);
        let resource = error.0.devs[0].res[PCI_BRIDGE_RESOURCES];
        assert_eq!((resource.start, resource.end), (0x600, 0x67f));
        assert_eq!(resource.flags, resource::IORESOURCE_IO);
        assert_eq!(error.2.parent(resource.rid), error.0.wins[0]);
        assert_eq!((normal.0.fixups_run, error.0.fixups_run), (1, 1));
    }

    #[test]
    fn ich_gpio_byte_error_preserves_claim() {
        let normal = run_ich_case(ich_gpio_in, None);
        let error = run_ich_case(ich_gpio_in, Some((0x4c, 1)));
        let expected = Vec::from([
            (b"ICH6 ACPI/GPIO/TCO".to_vec(), 0x600, 0x67f),
            (b"ICH6 GPIO".to_vec(), 0x680, 0x6bf),
        ]);
        assert_eq!(ich_claims(&normal.1), expected);
        assert_eq!(ich_claims(&error.1), expected);
        let resource = error.0.devs[0].res[PCI_BRIDGE_RESOURCES + 1];
        assert_eq!((resource.start, resource.end), (0x680, 0x6bf));
        assert_eq!(resource.flags, resource::IORESOURCE_IO);
        assert_eq!(error.2.parent(resource.rid), error.0.wins[0]);
        assert_eq!((normal.0.fixups_run, error.0.fixups_run), (1, 1));
    }

    #[test]
    fn ich_generic_dword_errors_preserve_decode_prints() {
        let normal = run_ich_case(ich_generic_in, None);
        assert_eq!(normal.0.fixups_run, 1);
        assert_eq!(
            ich_generic_prints(&normal.1),
            Vec::from([(0, 0, 3), (1, 0, 3), (2, 0, 3), (3, 0, 3)])
        );
        for (index, reg) in [0x84, 0x88, 0x8c, 0x90].into_iter().enumerate() {
            let error = run_ich_case(ich_generic_in, Some((reg, 4)));
            let mut expected = Vec::from([(0, 0, 3), (1, 0, 3), (2, 0, 3), (3, 0, 3)]);
            expected[index] = (index as u8, 0xfffc, 0xff);
            assert_eq!(ich_generic_prints(&error.1), expected, "reg={reg:#x}");
            assert_eq!(error.0.fixups_run, 1);
        }
    }

    #[test]
    fn piix4_devres_preserves_read_error_responses() {
        let normal_io = run_piix4_case(false, false);
        let error_io = run_piix4_case(false, true);
        let normal_mem = run_piix4_case(true, false);
        let error_mem = run_piix4_case(true, true);
        assert_eq!(
            (normal_io, error_io, normal_mem, error_mem),
            (
                (1, Some((0x40, 0x40))),
                (1, Some((0xfff0, 0xffff))),
                (1, Some((0x10000, 0x10000))),
                (1, Some((0xffc0_0000, 0xffff_ffff))),
            )
        );
    }
}
