#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE:u64=1;
const SYS_CLOCK_NANOSLEEP:u64=230;
const SYS_REBOOT:u64=169;
const SYS_IOPL:u64=172;
const RESTART:u64=0x4321fedc;
#[inline(never)]unsafe fn sc1(n:u64,a:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc3(n:u64,a:u64,b:u64,c:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack));r}
fn wb(b:&[u8]){let mut o=0;while o<b.len(){let n=unsafe{sc3(SYS_WRITE,1,b.as_ptr().add(o)as u64,(b.len()-o)as u64)};if n<=0{break;}o+=n as usize;}}
fn ws(s:&str){wb(s.as_bytes());}
fn pi(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}wb(&b[..n]);}
fn field(n:&str,v:i64){ws(n);ws("=");pi(v);ws("\n");}
fn cn(clock:u64,flags:u64,req:*const i64,rem:*mut i64)->i64{unsafe{sc6(SYS_CLOCK_NANOSLEEP,clock,flags,req as u64,rem as u64,0,0)}}
fn shutdown()->!{unsafe{sc1(SYS_IOPL,3);}unsafe{sc6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle]pub extern "C" fn _start()->!{
    ws("CLOCK_NANOSLEEP_MATRIX:start\n");
    let zero=[0i64,0i64];let one_ms=[0i64,1_000_000i64];let neg=[-1i64,0i64];let bad_nsec=[0i64,1_000_000_000i64];
    let mut rem=[77i64,88i64];
    field("REL_MONO_1MS",cn(1,0,one_ms.as_ptr(),core::ptr::null_mut()));
    field("REL_REALTIME_ZERO",cn(0,0,zero.as_ptr(),core::ptr::null_mut()));
    field("REL_BOOTTIME_ZERO",cn(7,0,zero.as_ptr(),core::ptr::null_mut()));
    field("REL_TAI_ZERO",cn(11,0,zero.as_ptr(),core::ptr::null_mut()));
    field("ABS_MONO_EPOCH",cn(1,1,zero.as_ptr(),rem.as_mut_ptr()));
    field("ABS_REALTIME_EPOCH",cn(0,1,zero.as_ptr(),core::ptr::null_mut()));
    field("ABS_BOOTTIME_EPOCH",cn(7,1,zero.as_ptr(),core::ptr::null_mut()));
    field("ABS_TAI_EPOCH",cn(11,1,zero.as_ptr(),core::ptr::null_mut()));
    field("ABS_IGNORES_REM",cn(1,1,zero.as_ptr(),1 as *mut i64));
    field("ABS_REM_SEC",rem[0]);field("ABS_REM_NSEC",rem[1]);
    field("INVALID_CLOCK_NULL",cn(999,0,core::ptr::null(),core::ptr::null_mut()));
    field("UNSUPPORTED_RAW_NULL",cn(4,0,core::ptr::null(),core::ptr::null_mut()));
    field("UNSUPPORTED_PROCESS_NULL",cn(2,0,core::ptr::null(),core::ptr::null_mut()));
    field("SUPPORTED_NULL",cn(1,0,core::ptr::null(),core::ptr::null_mut()));
    field("INVALID_NEG_SEC",cn(1,0,neg.as_ptr(),core::ptr::null_mut()));
    field("INVALID_NSEC",cn(1,0,bad_nsec.as_ptr(),core::ptr::null_mut()));
    field("HIGH_BITS_CLOCK",cn(0x1_0000_0001,0,zero.as_ptr(),core::ptr::null_mut()));
    field("MONO_UNKNOWN_FLAG",cn(1,2,zero.as_ptr(),core::ptr::null_mut()));
    field("ALARM_REALTIME_ZERO",cn(8,0,zero.as_ptr(),core::ptr::null_mut()));
    field("ALARM_BOOTTIME_ZERO",cn(9,0,zero.as_ptr(),core::ptr::null_mut()));
    field("ALARM_REALTIME_BAD_FLAG",cn(8,2,zero.as_ptr(),core::ptr::null_mut()));
    field("PROCESS_ZERO",cn(2,0,zero.as_ptr(),core::ptr::null_mut()));
    field("PROCESS_BAD_FLAG",cn(2,2,zero.as_ptr(),core::ptr::null_mut()));
    field("PROCESS_BAD_NSEC",cn(2,0,bad_nsec.as_ptr(),core::ptr::null_mut()));
    field("PROCESS_ABS_EPOCH",cn(2,1,zero.as_ptr(),core::ptr::null_mut()));
    field("PROCESS_NULL",cn(2,0,core::ptr::null(),core::ptr::null_mut()));
    field("NEG_PROF_ZERO",cn((-8i32) as u64,0,zero.as_ptr(),core::ptr::null_mut()));
    field("NEG_VIRT_ZERO",cn((-7i32) as u64,0,zero.as_ptr(),core::ptr::null_mut()));
    field("NEG_SCHED_ZERO",cn((-6i32) as u64,0,zero.as_ptr(),core::ptr::null_mut()));
    field("NEG_PROF_ABS_EPOCH",cn((-8i32) as u64,1,zero.as_ptr(),core::ptr::null_mut()));
    field("NEG_PROF_PID1_ZERO",cn((-16i32) as u64,0,zero.as_ptr(),core::ptr::null_mut()));
    field("NEG_THREAD_PROF",cn((-4i32) as u64,0,zero.as_ptr(),core::ptr::null_mut()));
    field("NEG_THREAD_SCHED",cn((-2i32) as u64,0,zero.as_ptr(),core::ptr::null_mut()));
    field("NEG_BAD_PID",cn((-98766i32) as u64,0,zero.as_ptr(),core::ptr::null_mut()));
    field("THREAD_NULL",cn(3,0,core::ptr::null(),core::ptr::null_mut()));
    field("DYNAMIC_NEG_NULL",cn(u64::MAX,0,core::ptr::null(),core::ptr::null_mut()));
    field("ALARM_REALTIME_1MS",cn(8,0,one_ms.as_ptr(),core::ptr::null_mut()));
    field("ALARM_BOOTTIME_1MS",cn(9,0,one_ms.as_ptr(),core::ptr::null_mut()));
    field("ALARM_NULL",cn(8,0,core::ptr::null(),core::ptr::null_mut()));
    field("ALARM_BAD_FLAG_NULL",cn(8,2,core::ptr::null(),core::ptr::null_mut()));
    field("REL_ZERO_BAD_REM",cn(1,0,zero.as_ptr(),1 as *mut i64));
    field("HIGH_BITS_FLAGS",cn(1,0x1_0000_0000,zero.as_ptr(),core::ptr::null_mut()));
    ws("CLOCK_NANOSLEEP_MATRIX:done\n");
    ws("FERRINUX-INIT: done, requesting orderly shutdown\n");
    shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
