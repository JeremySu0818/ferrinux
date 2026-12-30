use std::mem::{offset_of, size_of};

const F16D3_MAXD: usize = 7;
const F16D3_NR_CPUS: usize = 64;
const BAD: u32 = u32::MAX;

struct F16d3State {
    dom_shifts: [u32; F16D3_MAXD],
    dom_ncpus: [u32; F16D3_MAXD],
    apic_maps: [[u64; 4]; F16D3_MAXD],
    phys_cpu_present_map: [u64; 4],
    cpuid_to_apicid: [u32; F16D3_NR_CPUS],
    cpu_to_apicid: [u32; F16D3_NR_CPUS],
    cpu_to_acpiid: [u32; F16D3_NR_CPUS],
    boot_cpu_apic_id: u32,
    real_bsp_apic_id: u32,
    nr_assigned_cpus: usize,
    nr_disabled_cpus: usize,
    nr_rejected_cpus: usize,
    nr_cpu_ids: usize,
    total_cpus: usize,
    max_logical_packages: u32,
    num_nodes_per_package: u32,
    max_dies_per_package: u32,
    max_threads_per_core: u32,
    num_cores_per_package: u32,
    num_threads_per_package: u32,
    cpu_possible: u64,
    cpu_present: u64,
    primary_thread_mask: u64,
    err_once_apicid: bool,
    warn_once_cpulimit: bool,
    xtopology: bool,
    initial_apicid: u32,
    err_once_xtopotype: bool,
    warn_once_xapicid: bool,
}

#[derive(Clone, Copy)]
struct CpuHotplugRec {
    present: bool,
    online: bool,
    hotpluggable: bool,
    arch_id: u64,
    inserting: bool,
    removing: bool,
    fw_remove: bool,
    ost_event: u32,
    ost_status: u32,
}

#[derive(Clone, Copy, Default)]
struct RcuOfflineProgress {
    reported_dead: bool,
    callbacks_migrated: bool,
    dead_count_updated: bool,
}

struct RcuTransition {
    cpu: usize,
    destination: usize,
    task_id: usize,
    progress: RcuOfflineProgress,
}

struct CpuHotplugState {
    cpus: [CpuHotplugRec; 64],
    nr_cpus: usize,
    selector: usize,
    command: u8,
    transition: Option<RcuTransition>,
}

fn main() {
    println!("state size={} cpus={} nr={} selector={} command={} transition={}",
        size_of::<CpuHotplugState>(), offset_of!(CpuHotplugState, cpus),
        offset_of!(CpuHotplugState, nr_cpus), offset_of!(CpuHotplugState, selector),
        offset_of!(CpuHotplugState, command), offset_of!(CpuHotplugState, transition));
    println!("F16 size={} possible={} present={} primary={} assigned={} cpuid={} cpu_to={}",
        size_of::<F16d3State>(), offset_of!(F16d3State, cpu_possible),
        offset_of!(F16d3State, cpu_present), offset_of!(F16d3State, primary_thread_mask),
        offset_of!(F16d3State, nr_assigned_cpus), offset_of!(F16d3State, cpuid_to_apicid),
        offset_of!(F16d3State, cpu_to_apicid));
    println!("rec size={} present={} online={} hotpluggable={} arch={} inserting={} removing={} fw={} event={} status={}",
        size_of::<CpuHotplugRec>(), offset_of!(CpuHotplugRec, present), offset_of!(CpuHotplugRec, online),
        offset_of!(CpuHotplugRec, hotpluggable), offset_of!(CpuHotplugRec, arch_id),
        offset_of!(CpuHotplugRec, inserting), offset_of!(CpuHotplugRec, removing),
        offset_of!(CpuHotplugRec, fw_remove), offset_of!(CpuHotplugRec, ost_event),
        offset_of!(CpuHotplugRec, ost_status));
    let _ = BAD;
}
