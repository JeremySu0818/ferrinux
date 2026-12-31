# ACPI empty-value setup counterexample

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Branch and owner

Pinned `acpi_os_name_setup` and `acpi_enforce_resources_setup` both return zero
when their value is empty. `obsolete_checksetup` therefore falls through to
`unknown_bootoption`, which collects the valued token into `envp_init`. A
nonempty value returns one and remains a known setup option. The Rust
`setup_known` previously treated both non-early prefixes as known even for the
empty value.

## Distinguishing input and predictions

For `console=ttyS0 panic=-1 acpi_os_name=`, the reference predicts an unknown
notice and `env=acpi_os_name=`; the old candidate predicts only the default
environment. `before/` preserves that mismatch. The new empty-value rule makes
the candidate produce the same notice and envp entry. The paired
`acpi_enforce_resources=` case verifies the identical pinned rule for the
second handler.

The nonempty controls `acpi_os_name=value` and
`acpi_enforce_resources=value` remain known on both sides and produce only the
default `HOME=/` and `TERM=linux` environment. The focused `init` tests cover
both empty and nonempty forms for both names.

## Evidence boundary

This verifies the empty-value return result and its unknown-option consumer for
these two handlers. It does not implement their valid string-copy/resource
side effects or any other setup handler's malformed-input behavior. Those remain
open obligations.
