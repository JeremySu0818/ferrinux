//! FADT (FACP) access with tbfadt.c::acpi_tb_convert_fadt semantics.
//!
//! The baseline copies the BIOS FADT into a common internal
//! `acpi_gbl_FADT` and converts it: `acpi_tb_select_address` prefers a
//! non-zero 64-bit X_* field, else expands the legacy 32-bit field
//! (space_id = SystemIO, bit_width = legacy_length * 8); later code
//! uses ONLY the X fields. GAS bit_width carries the register-block
//! length in bits (byte length = bit_width / 8 — the value ACPICA
//! keeps as `length` for the GPE block math).
//!
//! All offsets verified by compiling the frozen tree's own
//! include/acpi/actbl.h `struct acpi_table_fadt` and printing
//! offsetof() — see tests (offset pins) — not from memory.

use super::{le32, AcpiErr, AcpiResult};

// struct acpi_table_fadt offsets (frozen tree actbl.h, verified).
pub const FACS_ADDR: usize = 0x24;
pub const DSDT: usize = 0x28;
/// struct acpi_table_fadt.sci_interrupt (u16): offset pinned from the
/// frozen tree's `struct acpi_table_fadt` field order (header 36 +
/// facs 4 + dsdt 4 + model 1 + preferred_profile 1 = 46 = 0x2E), same
/// verification as every other offset here.
pub const SCI_INTERRUPT: usize = 0x2E;
/// struct acpi_table_fadt.SMI_cmd (u32): the `acpi_hw_set_mode`
/// port; 0 = "no mode transition" (hwacpi.c:48).
pub const SMI_CMD: usize = 0x30;
/// struct acpi_table_fadt.acpi_enable (u8): the value written to
/// SMI_cmd to enter ACPI mode (hwacpi.c:112).
pub const ACPI_ENABLE: usize = 0x34;
/// struct acpi_table_fadt.acpi_disable (u8).
pub const ACPI_DISABLE: usize = 0x35;
pub const PM1A_EVT_BLK: usize = 0x38;
pub const PM1B_EVT_BLK: usize = 0x3C;
pub const PM1A_CNT_BLK: usize = 0x40;
pub const PM1B_CNT_BLK: usize = 0x44;
pub const PMTMR_BLK: usize = 0x4C;
pub const GPE0_BLK: usize = 0x50;
pub const GPE1_BLK: usize = 0x54;
pub const PM1_EVT_LEN: usize = 0x58;
pub const PM1_CNT_LEN: usize = 0x59;
pub const PMTMR_LEN: usize = 0x5B;
pub const GPE0_BLK_LEN: usize = 0x5C;
pub const GPE1_BLK_LEN: usize = 0x5D;
/// struct acpi_table_fadt.gpe1_base (u8): the GPE number offset of
/// block 1 (evgpeinit.c:151 passes it as gpe_block_base_number).
pub const GPE1_BASE: usize = 0x5E;
/// `struct acpi_table_fadt.day_alarm/month_alarm/century` (u8s,
/// actbl.h) — the rtc_cmos era's inputs (rtc-cmos.c:884-897: the
/// day/mon alarm flags + the century CMOS register ADDRESS; the
/// LIVE q35 fixture carries century = 50 = its CMOS_CENTURY
/// register index, which the golden's `y3k` print leg proves).
pub const DAY_ALARM: usize = 0x6A;
pub const MONTH_ALARM: usize = 0x6B;
pub const CENTURY: usize = 0x6C;
pub const BOOT_FLAGS: usize = 0x6D;
pub const FLAGS: usize = 0x70;
/// `struct acpi_table_fadt.reset_register` (a 12-byte GAS).
pub const RESET_REGISTER: usize = 0x74;
/// `struct acpi_table_fadt.reset_value` (u8).
pub const RESET_VALUE: usize = 0x80;
pub const XFACTS: usize = 0x84;
pub const XDSDT: usize = 0x8C;
pub const XPM1A_EVT: usize = 0x94;
pub const XPM1B_EVT: usize = 0xA0;
pub const XPM1A_CNT: usize = 0xAC;
pub const XPM1B_CNT: usize = 0xB8;
pub const XPMTMR: usize = 0xD0;
pub const XGPE0: usize = 0xDC;
pub const XGPE1: usize = 0xE8;
pub const SLEEP_CONTROL: usize = 0xF4;
/// `struct acpi_table_fadt.minor_revision` (actbl.h): after reset_value,
/// arm_boot_flags and their padding, not immediately after the header.
pub const MINOR_REVISION: usize = 131;

/// GAS layout (struct acpi_generic_address, verified: address +4, total 12).
const GAS_ADDRESS: usize = 4;

/// `ACPI_FADT_RESET_REGISTER` (actbl.h): the FADT RESET_REG flag.
pub const ACPI_FADT_RESET_REGISTER: u32 = 1 << 10;
pub const ACPI_ADR_SPACE_SYSTEM_MEMORY: u8 = 0;
pub const ACPI_ADR_SPACE_SYSTEM_IO: u8 = 1;
pub const ACPI_ADR_SPACE_PCI_CONFIG: u8 = 2;

/// The byte-aligned `struct acpi_generic_address` layout from actbl.h.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GenericAddress {
    pub space_id: u8,
    pub bit_width: u8,
    pub bit_offset: u8,
    pub access_width: u8,
    pub address: u64,
}

fn length_gated_byte(t: &[u8], offset: usize, table_len: usize) -> u8 {
    if offset < table_len && offset < t.len() {
        t[offset]
    } else {
        // acpi_tb_parse_fadt copies min(table.length, sizeof(FADT)) into a
        // zero-initialized common FADT.  A short table therefore leaves the
        // unwritten bytes zero rather than making a partial GAS invalid.
        0
    }
}

fn length_gated_u16(t: &[u8], at: usize, table_len: usize) -> u16 {
    let byte = |offset| length_gated_byte(t, offset, table_len);
    u16::from_le_bytes([byte(at), byte(at + 1)])
}

fn length_gated_u32(t: &[u8], at: usize, table_len: usize) -> u32 {
    let byte = |offset| length_gated_byte(t, offset, table_len);
    u32::from_le_bytes([byte(at), byte(at + 1), byte(at + 2), byte(at + 3)])
}

fn length_gated_u64(t: &[u8], at: usize, table_len: usize) -> u64 {
    let byte = |offset| length_gated_byte(t, offset, table_len);
    u64::from_le_bytes([
        byte(at),
        byte(at + 1),
        byte(at + 2),
        byte(at + 3),
        byte(at + 4),
        byte(at + 5),
        byte(at + 6),
        byte(at + 7),
    ])
}

fn length_gated_gas(t: &[u8], at: usize, table_len: usize) -> GenericAddress {
    let byte = |offset| length_gated_byte(t, offset, table_len);
    GenericAddress {
        space_id: byte(at),
        bit_width: byte(at + 1),
        bit_offset: byte(at + 2),
        access_width: byte(at + 3),
        address: length_gated_u64(t, at + GAS_ADDRESS, table_len),
    }
}

/// A converted (post-`acpi_tb_convert_fadt`) FADT view: every address
/// is the final 64-bit value the baseline uses, every block length is
/// the final byte length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fadt {
    pub revision: u8,
    /// FADT minor revision, zero when the declared table is too short to
    /// contain the field (ACPICA's zero-initialized local FADT copy).
    pub minor_revision: u8,
    pub table_len: u32,
    pub header_checksum_ok: bool,
    /// acpi_gbl_FADT.Xdsdt after acpi_tb_select_address.
    pub dsdt_address: u64,
    pub flags: u32,
    /// Raw RESET_REG GAS and value from the length-gated FADT copy.
    /// `acpi_reboot` applies the revision and ACPI_FADT_RESET_REGISTER
    /// gates before consuming them; a zero address is not a fabricated reset.
    pub reset_register: GenericAddress,
    pub reset_value: u8,
    pub boot_flags: u16,
    pub pm1a_evt_blk: u64,
    pub pm1a_evt_len: u8,
    pub pm1a_cnt_blk: u64,
    pub pm_timer_blk: u64,
    pub gpe0_blk: u64,
    /// Byte length of the GPE0 register block (X GAS bit_width / 8
    /// when populated, else the legacy byte length).
    pub gpe0_blk_len: u8,
    /// `ACPI_FADT_HW_REDUCED` = `(1<<20)` (actbl.h:296).
    pub reduced_hardware: bool,
    /// FADT carries a usable sleep_control GAS (drives the modern
    /// sleep path; absence selects the legacy PM1_CNT path).
    pub has_sleep_control: bool,

    // ---- F.14 rtc_cmos-era fields (acpi_cmos_wake_setup inputs,
    // rtc-cmos.c:884-897).
    /// `.day_alarm` / `.month_alarm` (u8 @0x6A/0x6B): nonzero =
    /// alarm supports day/month rollover (clamped >=128→0 in the
    /// probe). LIVE q35 fixture: both 0 → "alarms up to one day".
    pub day_alarm: u8,
    pub month_alarm: u8,
    /// `acpi_gbl_FADT.century` (RAW length-gated copy, ACPICA
    /// semantics). The consumers add their own gates:
    /// `acpi_cmos_wake_setup` uses it directly (rtc-cmos.c:890);
    /// `mc146818_get_time` only under `tbl->revision >=
    /// FADT2_REVISION_ID` (rtc-mc146818-lib.c:131). LIVE q35
    /// fixture: revision 0x42, byte 50 (QEMU's CMOS_CENTURY
    /// register) — the golden `y3k` leg proves nonzero.
    pub century: u8,

    // ---- F.13 event-subsystem fields (post acpi_tb_convert_fadt /
    // acpi_tb_setup_fadt_registers semantics, tbfadt.c).
    /// `acpi_gbl_FADT.sci_interrupt` (u16 @0x2E, verbatim copy).
    pub sci_interrupt: u16,
    /// `acpi_gbl_FADT.smi_command` (u32 @0x30).
    pub smi_command: u32,
    /// `acpi_gbl_FADT.acpi_enable` / `.acpi_disable` (u8 @0x34/0x35).
    pub acpi_enable: u8,
    pub acpi_disable: u8,
    /// Resolved `xpm1a_event_block.bit_width` AFTER the
    /// `use_default_register_widths` fixup (default 32 =
    /// ACPI_PM1_REGISTER_WIDTH*2, tbfadt.c:48-54).
    pub pm1a_evt_bit_width: u8,
    /// Resolved `xpm1b_event_block` (address + bit_width, default 32).
    pub pm1b_evt_blk: u64,
    pub pm1b_evt_bit_width: u8,
    /// Resolved `xpm1a_control_block.bit_width` (default 16 =
    /// ACPI_PM1_REGISTER_WIDTH, tbfadt.c:56-61).
    pub pm1a_cnt_bit_width: u8,
    /// Resolved `xpm1b_control_block` (default 16).
    pub pm1b_cnt_blk: u64,
    pub pm1b_cnt_bit_width: u8,
    /// Resolved `xgpe0_block.space_id` (IO for the legacy path,
    /// verbatim for the X path).
    pub gpe0_space_id: u8,
    /// GAS space_ids of the four PM1 blocks (SystemIO unless the X
    /// GAS says otherwise).
    pub pm1a_evt_space_id: u8,
    pub pm1b_evt_space_id: u8,
    pub pm1a_cnt_space_id: u8,
    pub pm1b_cnt_space_id: u8,
    /// GPE block 1 (all zero on the q35 fixture): resolved address,
    /// byte length, base GPE number and space_id.
    pub gpe1_blk: u64,
    pub gpe1_blk_len: u8,
    pub gpe1_base: u8,
    pub gpe1_space_id: u8,
    /// The `use_default_register_widths` fixup REPLACED a nonzero
    /// GAS width for one of the PM1 blocks
    /// ("Invalid length for FADT/%s" BIOS warning — ABSENT in the
    /// golden, so the payload gate asserts `false`).
    pub pm_width_fixed_up: bool,
}

impl Fadt {
    /// `fadt` = the full FACP table bytes (length from the root walk).
    pub fn parse(fadt: &[u8]) -> AcpiResult<Fadt> {
        if fadt.len() < 0x74 || &fadt[..4] != b"FACP" {
            return Err(AcpiErr::TableTruncated);
        }
        let table_len = le32(fadt, 4)?;
        let len = table_len as usize;
        if len < 36 || len > fadt.len() {
            return Err(AcpiErr::TableTruncated);
        }
        let revision = fadt[8];
        // acpi_tb_create_local_fadt (tbfadt.c:368-373) copies only
        // min(table_len, sizeof(FADT)) into a zero-initialized local struct.
        // Every field read below uses the length-gated view so truncated
        // tables zero-extend cleanly and bytes past table_len are never read.
        let sel = |legacy_off: usize, x_off: usize, x_is_gas: bool| -> u64 {
            let a32 = u64::from(length_gated_u32(fadt, legacy_off, len));
            let a64 = if x_is_gas {
                length_gated_gas(fadt, x_off, len).address
            } else {
                length_gated_u64(fadt, x_off, len)
            };
            if a64 != 0 {
                a64
            } else {
                a32
            }
        };
        let gpe0_gas = length_gated_gas(fadt, XGPE0, len);
        let gpe0_len = {
            let legacy = length_gated_byte(fadt, GPE0_BLK_LEN, len);
            // GAS bit_width populated -> authoritative (ACPI spec:
            // 64-bit supersedes); else legacy byte length.
            if gpe0_gas.bit_width >= 8 {
                gpe0_gas.bit_width / 8
            } else {
                legacy
            }
        };
        // The tbfadt.c PM1 pair resolution: acpi_tb_select_address
        // (64-bit X GAS wins when non-zero, else legacy byte length
        // * 8) + the `use_default_register_widths` fixup
        // (tbfadt.c:653-681, default widths from fadt_info_table).
        let pm_gas = |legacy_off: usize,
                      gas_off: usize,
                      legacy_len_off: usize,
                      default_len: u8|
         -> (u64, u8, bool) {
            let a32 = u64::from(length_gated_u32(fadt, legacy_off, len));
            let gas = length_gated_gas(fadt, gas_off, len);
            let len8 = length_gated_byte(fadt, legacy_len_off, len).wrapping_mul(8); // C u8 truncation
            let (addr, raw_bw) = if gas.address != 0 {
                (gas.address, gas.bit_width)
            } else {
                (a32, len8)
            };
            let fixed = addr != 0 && default_len > 0 && raw_bw != default_len;
            (addr, if fixed { default_len } else { raw_bw }, fixed)
        };
        // ACPI_PM1_REGISTER_WIDTH * 2 = 32 for the EVENT blocks,
        // ACPI_PM1_REGISTER_WIDTH = 16 for the CONTROL blocks
        // (tbfadt.c:48-69; ACPI_PM1_REGISTER_WIDTH = 16, hwregs.h).
        let (_, pm1a_evt_bw, pm1a_evt_fixed) = pm_gas(PM1A_EVT_BLK, XPM1A_EVT, PM1_EVT_LEN, 32);
        let (pm1b_evt_blk, pm1b_evt_bw, pm1b_evt_fixed) =
            pm_gas(PM1B_EVT_BLK, XPM1B_EVT, PM1_EVT_LEN, 32);
        let (_, pm1a_cnt_bw, pm1a_cnt_fixed) = pm_gas(PM1A_CNT_BLK, XPM1A_CNT, PM1_CNT_LEN, 16);
        let (pm1b_cnt_blk, pm1b_cnt_bw, pm1b_cnt_fixed) =
            pm_gas(PM1B_CNT_BLK, XPM1B_CNT, PM1_CNT_LEN, 16);
        // GPE block 1 (SEPARATE_LENGTH, default 0 — no width fixup).
        let gpe1_gas = length_gated_gas(fadt, XGPE1, len);
        let gpe1_blk = sel(GPE1_BLK, XGPE1, true);
        let gpe1_blk_len = {
            let legacy = length_gated_byte(fadt, GPE1_BLK_LEN, len);
            if gpe1_gas.bit_width >= 8 {
                gpe1_gas.bit_width / 8
            } else {
                legacy
            }
        };
        let gas_space = |gas_off: usize| -> u8 {
            let gas = length_gated_gas(fadt, gas_off, len);
            if gas.address != 0 {
                gas.space_id
            } else {
                ACPI_ADR_SPACE_SYSTEM_IO // legacy path
            }
        };
        let flags = length_gated_u32(fadt, FLAGS, len);
        Ok(Fadt {
            sci_interrupt: length_gated_u16(fadt, SCI_INTERRUPT, len),
            smi_command: length_gated_u32(fadt, SMI_CMD, len),
            acpi_enable: length_gated_byte(fadt, ACPI_ENABLE, len),
            acpi_disable: length_gated_byte(fadt, ACPI_DISABLE, len),
            pm1a_evt_bit_width: pm1a_evt_bw,
            pm1b_evt_blk,
            pm1b_evt_bit_width: pm1b_evt_bw,
            pm1a_cnt_bit_width: pm1a_cnt_bw,
            pm1b_cnt_blk,
            pm1b_cnt_bit_width: pm1b_cnt_bw,
            gpe0_space_id: gas_space(XGPE0),
            pm1a_evt_space_id: gas_space(XPM1A_EVT),
            pm1b_evt_space_id: gas_space(XPM1B_EVT),
            pm1a_cnt_space_id: gas_space(XPM1A_CNT),
            pm1b_cnt_space_id: gas_space(XPM1B_CNT),
            gpe1_blk,
            gpe1_blk_len,
            gpe1_base: length_gated_byte(fadt, GPE1_BASE, len),
            gpe1_space_id: gas_space(XGPE1),
            pm_width_fixed_up: pm1a_evt_fixed || pm1b_evt_fixed || pm1a_cnt_fixed || pm1b_cnt_fixed,
            revision,
            minor_revision: length_gated_byte(fadt, MINOR_REVISION, len),
            table_len,
            header_checksum_ok: super::checksum_ok(&fadt[..len]),
            dsdt_address: sel(DSDT, XDSDT, false),
            flags,
            reset_register: length_gated_gas(fadt, RESET_REGISTER, len),
            reset_value: length_gated_byte(fadt, RESET_VALUE, len),
            boot_flags: length_gated_u16(fadt, BOOT_FLAGS, len),
            pm1a_evt_blk: sel(PM1A_EVT_BLK, XPM1A_EVT, true),
            pm1a_evt_len: length_gated_byte(fadt, PM1_EVT_LEN, len),
            pm1a_cnt_blk: sel(PM1A_CNT_BLK, XPM1A_CNT, true),
            pm_timer_blk: sel(PMTMR_BLK, XPMTMR, true),
            gpe0_blk: sel(GPE0_BLK, XGPE0, true),
            gpe0_blk_len: gpe0_len,
            // ACPI_FADT_HW_REDUCED = (1<<20) (actbl.h:296).
            reduced_hardware: flags & (1 << 20) != 0,
            has_sleep_control: length_gated_gas(fadt, SLEEP_CONTROL, len).address != 0,
            day_alarm: length_gated_byte(fadt, DAY_ALARM, len),
            month_alarm: length_gated_byte(fadt, MONTH_ALARM, len),
            century: length_gated_byte(fadt, CENTURY, len),
        })
    }

    /// GPE0 register-block GPE count per ACPICA
    /// (evgpe.c::acpi_ev_create_gpe_block: register_count =
    /// byte_length / 2 — status+enable pairs — and each register
    /// covers 8 GPE numbers). 16 bytes => 64 GPEs => the golden
    /// "block 00 to 3F".
    pub fn gpe0_count(&self) -> usize {
        (self.gpe0_blk_len as usize / 2) * 8
    }
}

/// `ACPI_FADT_POWER_BUTTON` (actbl.h:280): set = power button is
/// handled as a CONTROL METHOD device — `acpi_bus_scan_fixed`
/// (scan.c:2871) creates the fixed POWER_BUTTON object only when
/// CLEAR. QEMU q35 family: the live fixture carries 0x84A5 (bit
/// CLEAR ⇒ fixed object created — the golden's "PWRF" pair).
pub const FADT_POWER_BUTTON: u32 = 1 << 4;
/// `ACPI_FADT_SLEEP_BUTTON` (actbl.h:281): set = sleep button is
/// handled as a control method device — `acpi_bus_scan_fixed`
/// (scan.c:2874) creates the fixed SLEEP_BUTTON object only when
/// CLEAR. QEMU q35 family: bit SET in the live 0x84A5 ⇒ NO sleep
/// object (see docs/design/f10b-button-input.md §1 — the earlier
/// "0x801" reading was the reset_register bytes at offset 116, not
/// the flags word at 112).
pub const FADT_SLEEP_BUTTON: u32 = 1 << 5;
