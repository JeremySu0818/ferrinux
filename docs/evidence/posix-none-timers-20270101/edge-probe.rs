#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE:u64=1;
const SYS_TIMER_CREATE:u64=222;
const SYS_TIMER_SETTIME:u64=223;
const SYS_TIMER_GETTIME:u64=224;
const SYS_TIMER_GETOVERRUN:u64=225;
const SYS_TIMER_DELETE:u64=226;
const SYS_REBOOT:u64=169;
const SYS_IOPL:u64=172;
const RESTART:u64=0x4321fedc;
#[inline(never)]unsafe fn sc1(n:u64,a:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc2(n:u64,a:u64,b:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc3(n:u64,a:u64,b:u64,c:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc4(n:u64,a:u64,b:u64,c:u64,d:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn rdtsc()->u64{let lo:u32;let hi:u32;asm!("rdtsc",out("eax")lo,out("edx")hi,options(nostack));((hi as u64)<<32)|(lo as u64)}
fn wb(b:&[u8]){let mut o=0;while o<b.len(){let n=unsafe{sc3(SYS_WRITE,1,b.as_ptr().add(o)as u64,(b.len()-o)as u64)};if n<=0{break;}o+=n as usize;}}
fn ws(s:&str){wb(s.as_bytes());}
fn pi(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}wb(&b[..n]);}
fn field(n:&str,v:i64){ws(n);ws("=");pi(v);ws("\n");}
fn shutdown()->!{unsafe{sc1(SYS_IOPL,3);}unsafe{sc6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
fn tc(clock:i32,event:*const u8,id:*mut u8)->i64{unsafe{sc3(SYS_TIMER_CREATE,clock as u64,event as u64,id as u64)}}
fn ts(id:i32,flags:i32,new:*const u8,old:*mut u8)->i64{unsafe{sc4(SYS_TIMER_SETTIME,id as u64,flags as u64,new as u64,old as u64)}}
fn tg(id:i32,spec:*mut u8)->i64{unsafe{sc2(SYS_TIMER_GETTIME,id as u64,spec as u64)}}
fn to(id:i32)->i64{unsafe{sc1(SYS_TIMER_GETOVERRUN,id as u64)}}
fn td(id:i32)->i64{unsafe{sc1(SYS_TIMER_DELETE,id as u64)}}
fn notify(event:&mut [u8;64],value:i32){for i in 0..4{event[12+i]=(value>>(8*i))as u8;}}
macro_rules! show4{($name:ident,$v:expr)=>{{let v=$v;field(concat!(stringify!($name),"_INT_SEC"),v[0]);field(concat!(stringify!($name),"_INT_NSEC"),v[1]);field(concat!(stringify!($name),"_VALUE_SEC"),v[2]);field(concat!(stringify!($name),"_VALUE_NSEC"),v[3]);}}}
#[no_mangle]pub extern "C" fn _start()->!{
    ws("POSIX_NONE_TIMERS:start\n");
    let mut event=[0u8;64];notify(&mut event,1);
    let mut id:i32=-1;
    field("CREATE_RC",tc(2,event.as_ptr(),&mut id as *mut i32 as *mut u8));field("CREATE_ID",id as i64);
    let mut spec=[0i64;4];field("GET_INITIAL_RC",tg(id,spec.as_mut_ptr() as *mut u8));show4!(INITIAL,spec);
    field("OVERRUN_INITIAL",to(id));
    let mut new=[0i64,0,0,5_000_000];let mut old=[-1i64;4];
    field("SET_REL_RC",ts(id,0,new.as_ptr() as *const u8,old.as_mut_ptr() as *mut u8));show4!(OLD_REL,old);
    field("GET_REL_RC",tg(id,spec.as_mut_ptr() as *mut u8));show4!(CURRENT_REL,spec);
    new=[0,1_000_000,0,5_000_000];old=[-1i64;4];
    field("SET_INTERVAL_RC",ts(id,0,new.as_ptr() as *const u8,old.as_mut_ptr() as *mut u8));show4!(OLD_INTERVAL,old);
    let start=unsafe{rdtsc()};loop{unsafe{asm!("pause",options(nomem,nostack));}let now=unsafe{rdtsc()};if now.wrapping_sub(start)>=40_000_000{break;}}
    field("GET_INTERVAL_RC",tg(id,spec.as_mut_ptr() as *mut u8));show4!(CURRENT_INTERVAL,spec);
    field("OVERRUN_INTERVAL",to(id));
    new=[0i64,0,0,0];old=[-1i64;4];
    field("SET_ZERO_RC",ts(id,0,new.as_ptr() as *const u8,old.as_mut_ptr() as *mut u8));show4!(OLD_ZERO,old);
    field("GET_ZERO_RC",tg(id,spec.as_mut_ptr() as *mut u8));show4!(CURRENT_ZERO,spec);
    field("DELETE_RC",td(id));field("GET_DELETED_RC",tg(id,spec.as_mut_ptr() as *mut u8));field("DELETE_AGAIN_RC",td(id));field("OVERRUN_DELETED",to(id));
    let mut thread_id:i32=-1;field("CREATE_THREAD_RC",tc(3,event.as_ptr(),&mut thread_id as *mut i32 as *mut u8));field("CREATE_THREAD_ID",thread_id as i64);field("DELETE_THREAD_RC",td(thread_id));
    let mut neg_id:i32=-1;field("CREATE_NEG_RC",tc(-6,event.as_ptr(),&mut neg_id as *mut i32 as *mut u8));field("CREATE_NEG_ID",neg_id as i64);field("DELETE_NEG_RC",td(neg_id));
    let mut thread_neg_id:i32=-1;field("CREATE_THREAD_NEG_RC",tc(-2,event.as_ptr(),&mut thread_neg_id as *mut i32 as *mut u8));field("CREATE_THREAD_NEG_ID",thread_neg_id as i64);field("DELETE_THREAD_NEG_RC",td(thread_neg_id));
    let mut bad_id:i32=-1;field("CREATE_BAD_CLOCK_RC",tc(999,event.as_ptr(),&mut bad_id as *mut i32 as *mut u8));field("CREATE_BAD_CLOCK_ID",bad_id as i64);
    field("CREATE_NULL_ID_RC",tc(2,event.as_ptr(),core::ptr::null_mut()));
    notify(&mut event,3);let mut notify_id:i32=-1;field("CREATE_BAD_NOTIFY_RC",tc(2,event.as_ptr(),&mut notify_id as *mut i32 as *mut u8));field("CREATE_BAD_NOTIFY_ID",notify_id as i64);
    notify(&mut event,1);
    let mut bad_pid_id:i32=-1;field("CREATE_BAD_PID_RC",tc(-98766,event.as_ptr(),&mut bad_pid_id as *mut i32 as *mut u8));field("CREATE_BAD_PID_ID",bad_pid_id as i64);
    field("SET_NULL_RC",ts(0,0,core::ptr::null(),core::ptr::null_mut()));
    let mut valid=[0i64,0,0,0];field("SET_BAD_ID_RC",ts(999,0,valid.as_ptr() as *const u8,core::ptr::null_mut()));
    let mut edge_id:i32=-1;field("CREATE_EDGE_RC",tc(2,event.as_ptr(),&mut edge_id as *mut i32 as *mut u8));field("CREATE_EDGE_ID",edge_id as i64);
    let mut edge_new=[0i64,0,0,5_000_000];let mut edge_old=[-1i64;4];field("SET_EDGE_INITIAL_RC",ts(edge_id,0,edge_new.as_ptr() as *const u8,edge_old.as_mut_ptr() as *mut u8));
    edge_new=[0i64,0,0,1_000_000];field("SET_OLD_FAULT_RC",ts(edge_id,0,edge_new.as_ptr() as *const u8,1 as *mut u8));
    field("GET_AFTER_OLD_FAULT_RC",tg(edge_id,spec.as_mut_ptr() as *mut u8));show4!(AFTER_OLD_FAULT,spec);
    field("GET_NULL_RC",tg(edge_id,core::ptr::null_mut()));field("GET_BAD_ID_NULL_RC",tg(999,core::ptr::null_mut()));
    field("SET_NULL_BAD_ID_RC",ts(999,0,core::ptr::null(),core::ptr::null_mut()));
    let mut bad_ts=[0i64,0,0,1_000_000_000];field("SET_BAD_TIMESPEC_RC",ts(edge_id,0,bad_ts.as_ptr() as *const u8,core::ptr::null_mut()));
    field("CREATE_BAD_OUTPUT_RC",tc(2,event.as_ptr(),1 as *mut u8));notify(&mut event,3);field("CREATE_BAD_NOTIFY_OUTPUT_RC",tc(2,event.as_ptr(),1 as *mut u8));
    field("DELETE_EDGE_RC",td(edge_id));
    ws("POSIX_NONE_TIMERS:done\n");ws("FERRINUX-INIT: done, requesting orderly shutdown\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
