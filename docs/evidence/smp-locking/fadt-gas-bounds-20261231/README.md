# FADT GAS and Trailing-Byte Length Gate (`fadt-gas-bounds-20261231`)

## Upstream Contract

`drivers/acpi/acpica/tbfadt.c:350-389` (`acpi_tb_create_local_fadt`) zeroes a
local `struct acpi_table_fadt` and copies `ACPI_MIN(length, sizeof(struct
acpi_table_fadt))` bytes from the firmware table before `acpi_tb_convert_fadt`
expands legacy 32-bit addresses and `acpi_ut_verify_checksum(table, length)`
(`tbfadt.c:301`) checksums only the declared `length` bytes.

## Mismatch Fixed

In `rust/drivers/acpi/acpi-parse/src/fadt.rs`, `Fadt::parse` checked
`x_off + 8 <= table_len` and `SLEEP_CONTROL + 8 <= table_len` before reading
12-byte GAS fields (`le64(fadt, off + 4)` reaching `off + 12`), and read
`FLAGS`, `BOOT_FLAGS`, and `checksum_ok(fadt)` across the backing slice rather
than `&fadt[..table_len]`. On an exact-length truncated table ending inside a
GAS field (for example `table_len = 0xFC` at `SLEEP_CONTROL + 8`), `Fadt::parse`
failed with `Err(AmlTruncated)` instead of zero-extending; on an oversized
backing buffer it could read trailing bytes past `table_len` into GAS addresses,
`FLAGS`, `BOOT_FLAGS`, or the checksum.

`Fadt::parse` now validates `36 <= table_len <= fadt.len()`, routes every field
read through `length_gated_{byte,u16,u32,u64,gas}` bounded by `table_len`, and
verifies `checksum_ok(&fadt[..len])`.

## Verification

- **Red reproduction** (`clean-build-and-retry-logs.tar.gz` -> `red.log`):
  `fadt_gas_and_trailing_bytes_respect_declared_table_length` failed before the
  fix with `partial SLEEP_CONTROL GAS parses cleanly: AmlTruncated`.
- **Focused debug & release tests** (`clean-build-and-retry-logs.tar.gz` ->
  `debug.log`, `release.log`): all `acpi-parse`, `acpi-acpica`, and `rtc-core`
  tests passed in both debug and release profiles with `parse.rs` at 19/19.
- **Kernel build & verify** (`build-8d2d1c4e37d0.json.gz`,
  `dist/build-record-fadt-gas-bounds-20261231.json`): clean image SHA-256
  `ce651674338e2e46b1e5958cda2b5ce48fbe3f4ff01cf8c9b72c7cfd4afc6bfd` passed
  `xtask verify`.
- **Workspace tests** (`workspace-080df44194c0.json.gz`, `workspace.log.gz`):
  2604 passed, 0 failed, 0 ignored.
- **Q35 boot matrix** (`matrix-12fb23a771fd.json.gz`, `matrix.tar.gz`) on
  pinned QEMU 11.1.4: 20/20 passed across 256/512/2048/4096 MiB regular and
  flag boots on attempt 1 (no retries).
- **Preserved prior attempts**: `prior-build-0a77b54e0377.json.gz` and
  `failed-exercise-0248744f04bd.json.gz` (`prior-attempt-logs.tar.gz`) plus
  `failed-exercise-8277c5b5bcd3.json.gz` record an initial formatting accident
  on unrelated `acpi-parse` files that was reverted cleanly before rebuilding
  and re-running `--skills`, `--exercise`, and the Q35 matrix.

## Remaining Gaps

Full ACPICA `acpi_tb_convert_fadt` legacy-v1 reserved-field zeroing,
`use32_bit_fadt_addresses`, and non-System-IO FADT address-space runtime paths
remain open.
