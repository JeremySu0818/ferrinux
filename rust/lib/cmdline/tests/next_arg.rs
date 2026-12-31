// SPDX-License-Identifier: GPL-2.0-only

use cmdline::{parameq, NextArg};

fn collect(input: &[u8]) -> Vec<(String, Option<String>)> {
    let mut cursor = NextArg::new(input);
    let mut result = Vec::new();
    while let Some(arg) = cursor.next_arg() {
        let param = String::from_utf8_lossy(cursor.param(&arg)).into_owned();
        let value = cursor
            .value(&arg)
            .map(|value| String::from_utf8_lossy(value).into_owned());
        result.push((param, value));
    }
    result
}

#[test]
fn plain_bare_empty_and_whitespace_forms() {
    assert_eq!(
        collect(b"idle=poll acpi_apic_instance=2"),
        vec![
            ("idle".into(), Some("poll".into())),
            ("acpi_apic_instance".into(), Some("2".into())),
        ]
    );
    assert_eq!(
        collect(b"idle idle= foo="),
        vec![
            ("idle".into(), None),
            ("idle".into(), Some("".into())),
            ("foo".into(), Some("".into())),
        ]
    );
    assert_eq!(
        collect(b" \tidle=poll\nfoo=bar\r"),
        vec![
            ("idle".into(), Some("poll".into())),
            ("foo".into(), Some("bar".into())),
        ]
    );
}

#[test]
fn quotes_group_whitespace_and_are_removed() {
    assert_eq!(
        collect(b"idle=\"poll\""),
        vec![("idle".into(), Some("poll".into()))]
    );
    assert_eq!(
        collect(b"\"idle=poll\""),
        vec![("idle".into(), Some("poll".into()))]
    );
    assert_eq!(
        collect(b"idle=\"poll with space\""),
        vec![("idle".into(), Some("poll with space".into()))]
    );
    assert_eq!(
        collect(b"\"idle=poll with space\" next"),
        vec![
            ("idle".into(), Some("poll with space".into())),
            ("next".into(), None),
        ]
    );
    assert_eq!(collect(b"\"\""), vec![("".into(), None)]);
}

#[test]
fn noncanonical_equals_and_unterminated_quotes_keep_c_spans() {
    assert_eq!(collect(b"=foo"), vec![("=foo".into(), None)]);
    assert_eq!(collect(b"a=\""), vec![("a".into(), Some("".into()))]);
    assert_eq!(collect(b"=="), vec![("=".into(), Some("".into()))]);
    assert_eq!(collect(b"foo=="), vec![("foo".into(), Some("=".into()))]);
    assert_eq!(
        collect(b"foo=\"bar"),
        vec![("foo".into(), Some("bar".into()))]
    );
    assert_eq!(collect(b"\"foo\"bar"), vec![("foo\"bar".into(), None)]);
}

#[test]
fn remaining_supports_a_second_after_dashes_pass() {
    let mut cursor = NextArg::new(b"one -- two=2 three");
    let first = cursor.next_arg().expect("first token");
    assert_eq!(cursor.param(&first), b"one");
    let delimiter = cursor.next_arg().expect("delimiter");
    assert_eq!(cursor.param(&delimiter), b"--");
    assert_eq!(cursor.remaining(), b"two=2 three");

    let mut rest = NextArg::new(cursor.remaining());
    let argument = rest.next_arg().expect("after-dashes argument");
    assert_eq!(rest.param(&argument), b"two");
    assert_eq!(rest.value(&argument), Some(&b"2"[..]));
    let last = rest.next_arg().expect("last argument");
    assert_eq!(rest.param(&last), b"three");
}

#[test]
fn parameq_normalizes_dashes_but_not_other_characters() {
    assert!(parameq(b"acpi-apic-instance", b"acpi_apic_instance"));
    assert!(parameq(b"acpi_apic_instance", b"acpi-apic-instance"));
    assert!(!parameq(b"acpi.apic-instance", b"acpi_apic_instance"));
    assert!(!parameq(b"idle", b"idle-long"));
    assert!(!parameq(b"idle-long", b"idle"));
}

#[test]
fn find_param_uses_quotes_names_and_delimiter_rules() {
    let mut cursor = NextArg::new(b"idle=\"poll\" acpi-apic-instance=2");
    let arg = cursor
        .find_param(b"acpi_apic_instance")
        .expect("APIC option");
    assert_eq!(cursor.param(&arg), b"acpi-apic-instance");
    assert_eq!(cursor.value(&arg), Some(&b"2"[..]));

    let mut cursor = NextArg::new(b"idle=halt idle=poll");
    let arg = cursor.find_param(b"idle").expect("first idle option");
    assert_eq!(cursor.value(&arg), Some(&b"halt"[..]));

    let mut cursor = NextArg::new(b"-- idle=nomwait");
    assert!(cursor.find_param(b"idle").is_none());
}
