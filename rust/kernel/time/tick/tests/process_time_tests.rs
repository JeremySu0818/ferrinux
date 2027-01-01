use std::cell::{Cell, RefCell};

use tick::{tick_periodic_with_process_times, TickLayer};

#[test]
fn process_time_callback_runs_at_the_pinned_tick_boundary() {
    unsafe {
        time_timer::JIFFIES_64 = time_timer::INITIAL_JIFFIES;
        time_timer::JIFFIES_LOCK_HELD = false;
        time_timer::JIFFIES_SEQ = 0;
    }
    let mut layer = TickLayer {
        do_timer_cpu: 0,
        ..Default::default()
    };
    let wall = Cell::new(0);
    let modes = RefCell::new(Vec::new());

    tick_periodic_with_process_times(
        0,
        &mut layer,
        &mut || wall.set(wall.get() + 1),
        true,
        &mut |user_tick| {
            assert_eq!(wall.get(), 1, "wall time precedes process accounting");
            modes.borrow_mut().push(user_tick);
        },
    );
    assert_eq!(modes.into_inner(), [true]);
    assert_eq!(wall.get(), 1);

    // update_process_times is outside the do_timer_cpu conditional in the
    // pinned tick-common.c, even when this CPU does not advance jiffies.
    layer.do_timer_cpu = 1;
    let modes = RefCell::new(Vec::new());
    tick_periodic_with_process_times(
        0,
        &mut layer,
        &mut || wall.set(wall.get() + 1),
        false,
        &mut |user_tick| modes.borrow_mut().push(user_tick),
    );
    assert_eq!(modes.into_inner(), [false]);
    assert_eq!(wall.get(), 1);
}
