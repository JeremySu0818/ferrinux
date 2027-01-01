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
#[inline(never)]unsafe fn rdtsc()->u64{let lo:u32;let hi:u32;asm!("rdtsc",out("eax")lo,out("edx")hi,options(nostack));((hi as u64)<<32)|(lo as u64)}
fn wb(b:&[u8]){let mut o=0;while o<b.len(){let n=unsafe{sc3(SYS_WRITE,1,b.as_ptr().add(o)as u64,(b.len()-o)as u64)};if n<=0{break;}o+=n as usize;}}
fn ws(s:&str){wb(s.as_bytes());}
fn pi(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}wb(&b[..n]);}
fn field(n:&str,v:i64){ws(n);ws("=");pi(v);ws("\n");}
fn cn(clock:u64,req:*const i64)->i64{unsafe{sc6(SYS_CLOCK_NANOSLEEP,clock,0,req as u64,0,0,0)}}
fn shutdown()->!{unsafe{sc1(SYS_IOPL,3);}unsafe{sc6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle]pub extern "C" fn _start()->!{
    ws("CLOCK_NANOSLEEP_TIMING:start\n");
    let req=[0i64,5_000_000i64];
    let start=unsafe{rdtsc()};let rc=cn(1,req.as_ptr());let end=unsafe{rdtsc()};
    field("MONO_RC",rc);field("MONO_TSC_DELTA",(end-start) as i64);
    let start=unsafe{rdtsc()};let rc=cn(8,req.as_ptr());let end=unsafe{rdtsc()};
    field("ALARM_REALTIME_RC",rc);field("ALARM_REALTIME_TSC_DELTA",(end-start) as i64);
    let start=unsafe{rdtsc()};let rc=cn(9,req.as_ptr());let end=unsafe{rdtsc()};
    field("ALARM_BOOTTIME_RC",rc);field("ALARM_BOOTTIME_TSC_DELTA",(end-start) as i64);
    ws("CLOCK_NANOSLEEP_TIMING:done\n");
    ws("FERRINUX-INIT: done, requesting orderly shutdown\n");
    shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
