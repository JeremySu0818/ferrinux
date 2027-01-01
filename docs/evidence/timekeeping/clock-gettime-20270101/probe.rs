#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE:u64=1;
const SYS_CLOCK_GETTIME:u64=228;
const SYS_CLOCK_NANOSLEEP:u64=230;
const SYS_REBOOT:u64=169;
const SYS_IOPL:u64=172;
const RESTART:u64=0x4321fedc;
#[inline(never)]unsafe fn sc1(n:u64,a:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc3(n:u64,a:u64,b:u64,c:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn rdtsc()->u64{let lo:u32;let hi:u32;asm!("rdtsc",out("eax")lo,out("edx")hi,options(nostack));((hi as u64)<<32)|(lo as u64)}
fn wb(b:&[u8]){let mut o=0;while o<b.len(){let n=unsafe{sc3(SYS_WRITE,1,b.as_ptr().add(o)as u64,(b.len()-o)as u64)};if n<=0{break;}o+=n as usize;}}
fn ws(s:&str){wb(s.as_bytes());}
fn pi(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}wb(&b[..n]);}
fn field(n:&str,v:i64){ws(n);ws("=");pi(v);ws("\n");}
fn cg(clock:u64,tp:*mut i64)->i64{unsafe{sc3(SYS_CLOCK_GETTIME,clock,tp as u64,0)}}
fn cn(clock:u64,flags:u64,req:*const i64)->i64{unsafe{sc6(SYS_CLOCK_NANOSLEEP,clock,flags,req as u64,0,0,0)}}
fn shutdown()->!{unsafe{sc1(SYS_IOPL,3);}unsafe{sc6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
macro_rules! show{($name:ident,$clock:expr)=>{{let mut ts=[-1i64,-1i64];let rc=cg($clock,ts.as_mut_ptr());field(stringify!($name),rc);field(concat!(stringify!($name),"_SEC"),ts[0]);field(concat!(stringify!($name),"_NSEC"),ts[1]);}}}
fn deadline(now:&[i64;2])->[i64;2]{let total=now[0] as i128*1_000_000_000+now[1] as i128+5_000_000;[(total/1_000_000_000) as i64,(total%1_000_000_000) as i64]}
#[no_mangle]pub extern "C" fn _start()->!{
    ws("CLOCK_GETTIME:start\n");
    show!(GET_REALTIME,0);show!(GET_MONO,1);show!(GET_RAW,4);show!(GET_REAL_COARSE,5);show!(GET_MONO_COARSE,6);show!(GET_BOOT,7);show!(GET_ALARM_REAL,8);show!(GET_ALARM_BOOT,9);show!(GET_TAI,11);show!(GET_PROCESS,2);show!(GET_THREAD,3);
    field("INVALID_NULL",cg(999,core::ptr::null_mut()));field("VALID_NULL",cg(1,core::ptr::null_mut()));
    show!(GET_HIGH_BITS,0x1_0000_0001);show!(GET_NEG1,u64::MAX);show!(GET_NEGFD,(-5i32) as u64);
    let mut now=[-1i64,-1i64];let rc=cg(1,now.as_mut_ptr());
    if rc==0{let deadline=deadline(&now);let start=unsafe{rdtsc()};let rc=cn(1,1,deadline.as_ptr());let end=unsafe{rdtsc()};field("ABS_FUTURE_RC",rc);field("ABS_FUTURE_TSC_DELTA",(end-start) as i64);}else{field("ABS_FUTURE_RC",-999);}
    let mut alarm_now=[-1i64,-1i64];let rc=cg(8,alarm_now.as_mut_ptr());
    if rc==0{let deadline=deadline(&alarm_now);let start=unsafe{rdtsc()};let rc=cn(8,1,deadline.as_ptr());let end=unsafe{rdtsc()};field("ALARM_ABS_FUTURE_RC",rc);field("ALARM_ABS_FUTURE_TSC_DELTA",(end-start) as i64);}else{field("ALARM_ABS_FUTURE_RC",-999);}
    ws("CLOCK_GETTIME:done\n");ws("FERRINUX-INIT: done, requesting orderly shutdown\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
