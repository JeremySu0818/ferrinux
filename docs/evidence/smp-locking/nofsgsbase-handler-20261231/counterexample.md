# `nofsgsbase` setup-suffix counterexample

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Branch and owner

Pinned `obsolete_checksetup` matches the setup name and calls
`x86_nofsgsbase_setup` with the suffix after that name. The handler returns
zero for every nonempty suffix, so `unknown_bootoption` subsequently classifies
the original token using its parsed value: a valued suffix enters `envp_init`,
and a bare suffixed name enters `argv_init`. The exact bare name succeeds and
is not passed to init.

The Rust `setup_known` previously treated every non-early setup prefix as
known and discarded all of these tokens.

## Distinguishing input and predictions

For `console=ttyS0 panic=-1 nofsgsbase=foo`, the reference predicts an unknown
notice and `env=nofsgsbase=foo`; the old candidate predicts only the default
environment. The raw pre-fix logs in `before/` show exactly that difference:
the reference reports `PROBE argc=1 ... env=nofsgsbase=foo`, while the candidate
reports only `HOME=/` and `TERM=linux`.

The new rule implements the handler's complete suffix domain rather than the
single fixture string:

- bare `nofsgsbase` remains `Known`;
- `nofsgsbase=` and `nofsgsbase=foo` become `Env`;
- bare `nofsgsbasefoo` becomes `Argv`;
- `nofsgsbasefoo=bar` becomes `Env`.

The focused `init` tests cover all four forms and the unknown-string length.
The paired post-fix logs in `after/` and `controls/` show matching unknown
notices and userspace argv/envp observations for the valued, empty-value, and
suffixed-name cases. The bare control has no unknown notice on either side.

## Evidence boundary

This verifies the pinned `nofsgsbase` suffix result and its unknown-option
consumer. It does not implement the other setup handlers or claim their valid
side effects, malformed-input behavior, or full boot-log parity. Those remain
open obligations.
