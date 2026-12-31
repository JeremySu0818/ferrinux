// SPDX-License-Identifier: GPL-2.0-only
use std::cell::RefCell;

use drivers_net_intel::{
    read_mac_addr, write_mac_addr, ProbeIo, E1000_RAH, E1000_RAH_AV, E1000_RAL, E1000_STATUS,
    ETH_ALEN,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Read(u32),
    Write(u32, u32),
}

struct RarIo {
    ral: u32,
    rah: u32,
    events: RefCell<Vec<Event>>,
}

impl RarIo {
    fn new() -> Self {
        Self {
            ral: 0x1200_5452,
            rah: 0x0000_5634,
            events: RefCell::new(Vec::new()),
        }
    }
}

impl ProbeIo for RarIo {
    fn cfg_read(&mut self, _reg: u32, _len: u8) -> (i32, u32) {
        (0, 0)
    }

    fn cfg_write(&mut self, _reg: u32, _len: u8, _val: u32) -> i32 {
        0
    }

    fn mmio_read(&self, off: u32) -> u32 {
        self.events.borrow_mut().push(Event::Read(off));
        match off {
            E1000_RAL => self.ral,
            E1000_RAH => self.rah,
            E1000_STATUS => 0,
            _ => 0,
        }
    }

    fn mmio_write(&mut self, off: u32, val: u32) {
        self.events.borrow_mut().push(Event::Write(off, val));
        match off {
            E1000_RAL => self.ral = val,
            E1000_RAH => self.rah = val,
            _ => {}
        }
    }
}

#[test]
fn rar0_write_uses_pinned_byte_order_av_and_flushes() {
    let mut io = RarIo::new();
    let address = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    write_mac_addr(&mut io, &address);

    assert_eq!(io.ral, 0x1200_5452);
    assert_eq!(io.rah, E1000_RAH_AV | 0x0000_5634);
    assert_eq!(read_mac_addr(&io), address);
    assert_eq!(
        *io.events.borrow(),
        vec![
            Event::Write(E1000_RAL, 0x1200_5452),
            Event::Read(E1000_STATUS),
            Event::Write(E1000_RAH, E1000_RAH_AV | 0x0000_5634),
            Event::Read(E1000_STATUS),
            Event::Read(E1000_RAL),
            Event::Read(E1000_RAH),
        ]
    );
}

#[test]
fn rar0_zero_address_clears_av() {
    let mut io = RarIo::new();
    let address = [0u8; ETH_ALEN];
    write_mac_addr(&mut io, &address);
    assert_eq!(io.ral, 0);
    assert_eq!(io.rah, 0);
    assert_eq!(read_mac_addr(&io), address);
}
