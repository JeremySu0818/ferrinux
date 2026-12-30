// SPDX-License-Identifier: GPL-2.0-only
//! Host regressions for the pinned `WARN_ON_ONCE` call-site semantics.

use printk::WarnOnce;

#[test]
fn once_flag_is_per_site_and_preserves_the_condition_result() {
    let mut lapic = WarnOnce::new();
    let mut topology = WarnOnce::new();

    // The first registration has no prior address/boot ID and therefore does
    // not warn or consume either call site's once flag.
    assert!(!lapic.evaluate(false).emit);
    assert!(!topology.evaluate(false).emit);

    // The second registration warns at each independent call site.  A later
    // true condition still returns true from the macro condition, but emits
    // no second warning.
    let second = lapic.evaluate(true);
    assert!(second.condition && second.emit);
    let third = lapic.evaluate(true);
    assert!(third.condition && !third.emit);
    assert!(!lapic.evaluate(false).emit);

    let topology_second = topology.evaluate(true);
    assert!(topology_second.condition && topology_second.emit);
    let topology_third = topology.evaluate(true);
    assert!(topology_third.condition && !topology_third.emit);
}

#[test]
fn a_false_evaluation_does_not_consume_a_fresh_site() {
    let mut site = WarnOnce::new();
    assert!(!site.evaluate(false).condition);
    let first_true = site.evaluate(true);
    assert!(first_true.condition && first_true.emit);
    let suppressed = site.evaluate(true);
    assert!(suppressed.condition && !suppressed.emit);
}
