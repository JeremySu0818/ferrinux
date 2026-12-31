use printk::early::{parse_get_option, scan, scan_token, EarlyEvent};
use printk::{suppress_message_printing, LogConsoleCfg};

#[test]
fn numeric_prefixes_and_signed_wraparound_match_c() {
    let cases: &[(&[u8], Option<i32>)] = &[
        (b"0", Some(0)),
        (b"7", Some(7)),
        (b"-1", Some(-1)),
        (b"0x10", Some(16)),
        (b"010", Some(8)),
        (b"08", Some(0)),
        (b"0x", Some(0)),
        (b"0xg", Some(0)),
        (b"4,foo", Some(4)),
        (b"4-5", Some(4)),
        (b"0x10junk", Some(16)),
        (b"abc", None),
        (b"-", None),
        (b"+1", None),
        (b"18446744073709551615", Some(-1)),
        (b"18446744073709551616", Some(-1)),
        (b"-18446744073709551615", Some(1)),
        (b"-18446744073709551616", Some(1)),
    ];
    for (input, expected) in cases {
        assert_eq!(parse_get_option(input), *expected, "input {input:?}");
    }
}

#[test]
fn suppression_uses_signed_loglevel_and_ignore_override() {
    let mut cfg = LogConsoleCfg::default();
    assert!(!suppress_message_printing(6, &cfg));
    cfg.console_loglevel = 4;
    assert!(suppress_message_printing(4, &cfg));
    assert!(suppress_message_printing(6, &cfg));
    assert!(!suppress_message_printing(3, &cfg));
    cfg.ignore_loglevel = true;
    assert!(!suppress_message_printing(6, &cfg));
    cfg.ignore_loglevel = false;
    cfg.console_loglevel = -1;
    assert!(suppress_message_printing(0, &cfg));
    cfg.console_loglevel = 255;
    assert!(!suppress_message_printing(7, &cfg));
}

#[test]
fn scan_preserves_order_events_and_delimiter() {
    let mut cfg = LogConsoleCfg::default();
    let mut events = Vec::new();
    scan(
        b"quiet loglevel=7 ignore_loglevel loglevel=abc -- quiet",
        &mut cfg,
        |event, snapshot| events.push((event, *snapshot)),
    );
    assert_eq!(cfg.console_loglevel, 7);
    assert!(cfg.ignore_loglevel);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].0, EarlyEvent::IgnoreLoglevel);
    assert!(events[0].1.ignore_loglevel);
    assert_eq!(events[1].0, EarlyEvent::MalformedLoglevel);
    assert_eq!(events[1].1.console_loglevel, 7);

    let mut cfg = LogConsoleCfg::default();
    let mut snapshots = Vec::new();
    scan(b"loglevel=abc quiet", &mut cfg, |_, snapshot| {
        snapshots.push(*snapshot)
    });
    assert_eq!(cfg.console_loglevel, 4);
    assert_eq!(snapshots.len(), 1);
    assert!(!suppress_message_printing(4, &snapshots[0]));
    assert!(suppress_message_printing(4, &cfg));
}

#[test]
fn token_handlers_cover_values_and_bare_malformed_input() {
    let mut cfg = LogConsoleCfg::default();
    assert_eq!(scan_token(b"quiet", Some(b"1"), &mut cfg), None);
    assert_eq!(cfg.console_loglevel, 4);
    assert_eq!(scan_token(b"debug", None, &mut cfg), None);
    assert_eq!(cfg.console_loglevel, 10);
    assert_eq!(
        scan_token(b"loglevel", None, &mut cfg),
        Some(EarlyEvent::MalformedLoglevel)
    );
    assert_eq!(cfg.console_loglevel, 10);
    assert_eq!(
        scan_token(b"ignore_loglevel", Some(b"0"), &mut cfg),
        Some(EarlyEvent::IgnoreLoglevel)
    );
    assert!(cfg.ignore_loglevel);
}
