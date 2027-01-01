use slub::sheaf::{CacheSheaves, PerCpuSheaves, SlubState};
use std::mem::{size_of, size_of_val};
fn main() {
    println!(
        "cache={} array={} sheaves={} state={} per-cache rollback total={}",
        size_of::<CacheSheaves>(),
        size_of_val(&CacheSheaves::ZERO.percpu),
        size_of::<PerCpuSheaves>(),
        size_of::<SlubState>(),
        (size_of::<CacheSheaves>() - size_of_val(&CacheSheaves::ZERO.percpu))
            * slub::slab::CACHE_CAP
    );
}
