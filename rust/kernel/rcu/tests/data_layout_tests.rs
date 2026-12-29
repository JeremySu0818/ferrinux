// SPDX-License-Identifier: GPL-2.0-only
//! Layout checks for the stable per-CPU cell ownership wrapper.

use core::mem::{align_of, size_of};
use rcu::{RcuData, RcuDataCell};

#[test]
fn rcu_data_cell_preserves_existing_layout() {
    assert_eq!(size_of::<RcuDataCell>(), size_of::<RcuData>());
    assert_eq!(align_of::<RcuDataCell>(), align_of::<RcuData>());
}
