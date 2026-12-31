use init::known::{PARAMS, SETUPS};
use init::unknown::{classify_boot_option, BootOptionClass, InitOption, InitOptions, PanicKind};

fn render(options: &InitOptions<'_>) -> Vec<u8> {
    let len = options
        .unknown_len()
        .expect("unknown options should be present");
    let mut out = vec![0u8; len];
    let written = options.write_unknown(&mut out).expect("exact buffer");
    assert_eq!(written, len);
    out
}

#[test]
fn pinned_name_tables_are_not_truncated() {
    assert_eq!(PARAMS.len(), 554);
    assert_eq!(SETUPS.len(), 345);
    assert!(PARAMS.contains(&&b"panic"[..]));
    assert!(SETUPS
        .iter()
        .any(|entry| entry.text == b"console=" && !entry.early));
    assert!(SETUPS
        .iter()
        .any(|entry| entry.text == b"quiet" && entry.early));
    assert!(!PARAMS.contains(&&b"nokaslr"[..]));
    assert!(!SETUPS.iter().any(|entry| entry.text == b"nokaslr"));
}

#[test]
fn classification_preserves_known_unknown_and_filter_order() {
    assert_eq!(
        classify_boot_option(b"console", Some(b"ttyS0")),
        BootOptionClass::Known
    );
    assert_eq!(
        classify_boot_option(b"panic", Some(b"-1")),
        BootOptionClass::Known
    );
    assert_eq!(classify_boot_option(b"quiet", None), BootOptionClass::Known);
    assert_eq!(
        classify_boot_option(b"nokaslr", None),
        BootOptionClass::Argv
    );
    assert_eq!(
        classify_boot_option(b"zz_unknown", Some(b"value")),
        BootOptionClass::Env
    );
    assert_eq!(
        classify_boot_option(b"zz_unknown", Some(b"value.with.dots")),
        BootOptionClass::Env
    );
    assert_eq!(
        classify_boot_option(b"zz_unknown.module", Some(b"value")),
        BootOptionClass::Ignore
    );
    assert_eq!(
        classify_boot_option(b"BOOT_IMAGE", Some(b"/vmlinuz")),
        BootOptionClass::Ignore
    );
    assert_eq!(
        classify_boot_option(b"kexec", None),
        BootOptionClass::Ignore
    );
    assert_eq!(
        classify_boot_option(b"hung_task_panic", Some(b"1")),
        BootOptionClass::Known
    );
    assert_eq!(classify_boot_option(b"init", None), BootOptionClass::Argv);
    assert_eq!(
        classify_boot_option(b"init", Some(b"/bin/custom")),
        BootOptionClass::Known
    );
    assert_eq!(
        classify_boot_option(b"initcall_blacklist", None),
        BootOptionClass::Argv
    );
    assert_eq!(
        classify_boot_option(b"initcall_blacklist", Some(b"foo")),
        BootOptionClass::Known
    );
}

#[test]
fn formatting_orders_argv_before_env_and_repairs_values() {
    let mut options = InitOptions::new();
    options.init();
    options
        .push_unknown(false, InitOption::new(b"nokaslr", None))
        .unwrap();
    options
        .push_unknown(false, InitOption::new(b"after", None))
        .unwrap();
    options
        .push_unknown(true, InitOption::new(b"foo", Some(b"bar baz")))
        .unwrap();
    assert_eq!(render(&options), b" nokaslr after foo=bar baz\0");

    let len = options.unknown_len().unwrap();
    let mut short = vec![0u8; len - 1];
    assert!(options.write_unknown(&mut short).is_err());
}

#[test]
fn init_setup_clears_argv_but_not_env() {
    let mut options = InitOptions::new();
    options.init();
    options
        .push_unknown(false, InitOption::new(b"before", None))
        .unwrap();
    options
        .push_unknown(true, InitOption::new(b"env", Some(b"x")))
        .unwrap();
    options.clear_argv();
    assert!(options.argv()[0].is_some());
    assert!(options.argv()[1].is_none());
    options
        .push_unknown(false, InitOption::new(b"after", None))
        .unwrap();
    assert_eq!(render(&options), b" after env=x\0");
}

#[test]
fn env_duplicate_uses_name_not_value_and_replaces_default() {
    let mut options = InitOptions::new();
    options.init();
    options
        .push_unknown(true, InitOption::new(b"foo", Some(b"one")))
        .unwrap();
    options
        .push_unknown(true, InitOption::new(b"foo", Some(b"two")))
        .unwrap();
    assert!(options.envp()[3].is_none());
    assert_eq!(options.envp()[2].unwrap().value, Some(&b"two"[..]));

    options
        .push_unknown(true, InitOption::new(b"HOME", Some(b"/other")))
        .unwrap();
    assert_eq!(options.envp()[0].unwrap().value, Some(&b"/other"[..]));
    assert_eq!(render(&options), b" foo=two\0");
}

#[test]
fn unknown_argv_overflow_uses_the_extra_slot() {
    let names: Vec<Vec<u8>> = (0..40).map(|i| format!("a{i}").into_bytes()).collect();
    let mut options = InitOptions::new();
    options.init();
    for name in &names[..32] {
        options
            .push_unknown(false, InitOption::new(name, None))
            .unwrap();
    }
    assert!(options.panic_later().is_none());
    assert!(options.argv()[32].is_some());
    assert!(options.argv()[33].is_none());

    let error = options
        .push_unknown(false, InitOption::new(&names[32], None))
        .unwrap_err();
    assert_eq!(error.kind, PanicKind::Init);
    assert!(options.argv()[33].is_some());
    assert!(options.unknown_len().is_none());
    let published = options.argv()[33];
    options
        .push_unknown(false, InitOption::new(&names[33], None))
        .unwrap();
    assert_eq!(options.argv()[33], published);
}

#[test]
fn unknown_env_overflow_is_reported_on_the_32nd_insert() {
    let names: Vec<Vec<u8>> = (0..40).map(|i| format!("e{i}").into_bytes()).collect();
    let mut options = InitOptions::new();
    options.init();
    for name in &names[..31] {
        options
            .push_unknown(true, InitOption::new(name, Some(b"v")))
            .unwrap();
    }
    assert!(options.panic_later().is_none());
    assert!(options.envp()[32].is_some());
    assert!(options.envp()[33].is_none());

    let error = options
        .push_unknown(true, InitOption::new(&names[31], Some(b"v")))
        .unwrap_err();
    assert_eq!(error.kind, PanicKind::Env);
    assert!(options.envp()[33].is_some());
    assert!(options.unknown_len().is_none());
}

#[test]
fn after_dashes_uses_init_arg_overflow_and_never_env() {
    let names: Vec<Vec<u8>> = (0..40).map(|i| format!("i{i}").into_bytes()).collect();
    let mut options = InitOptions::new();
    options.init();
    for name in &names[..32] {
        options.push_init_arg(InitOption::new(name, None)).unwrap();
    }
    assert!(options.panic_later().is_none());
    assert!(options.argv()[32].is_some());
    assert!(options.envp()[2].is_none());

    let error = options
        .push_init_arg(InitOption::new(&names[32], None))
        .unwrap_err();
    assert_eq!(error.kind, PanicKind::Init);
    assert!(options.argv()[33].is_none());
    assert!(options.unknown_len().is_none());
}

#[test]
fn no_unknown_options_has_no_allocation_length() {
    let mut options = InitOptions::new();
    options.init();
    assert!(options.unknown_len().is_none());
    assert!(options.write_unknown(&mut [0u8; 8]).is_err());
}

#[test]
fn nofsgsbase_rejects_only_nonempty_setup_suffixes() {
    assert_eq!(
        classify_boot_option(b"nofsgsbase", None),
        BootOptionClass::Known
    );
    assert_eq!(
        classify_boot_option(b"nofsgsbase", Some(b"foo")),
        BootOptionClass::Env
    );
    assert_eq!(
        classify_boot_option(b"nofsgsbase", Some(b"")),
        BootOptionClass::Env
    );
    assert_eq!(
        classify_boot_option(b"nofsgsbasefoo", None),
        BootOptionClass::Argv
    );
    assert_eq!(
        classify_boot_option(b"nofsgsbasefoo", Some(b"bar")),
        BootOptionClass::Env
    );

    let mut options = InitOptions::new();
    options.init();
    options
        .push_unknown(true, InitOption::new(b"nofsgsbase", Some(b"foo")))
        .unwrap();
    assert_eq!(options.unknown_len(), Some(16));
}

#[test]
fn empty_acpi_values_fall_through_but_nonempty_values_stay_known() {
    for name in [&b"acpi_os_name"[..], &b"acpi_enforce_resources"[..]] {
        assert_eq!(classify_boot_option(name, Some(b"")), BootOptionClass::Env);
        assert_eq!(
            classify_boot_option(name, Some(b"value")),
            BootOptionClass::Known
        );
    }
}
