#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE:u64=1;
const SYS_CLOCK_GETRES:u64=229;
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
fn cr(clock:u64,tp:*mut i64)->i64{unsafe{sc3(SYS_CLOCK_GETRES,clock,tp as u64,0)}}
fn shutdown()->!{unsafe{sc1(SYS_IOPL,3);}unsafe{sc6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
macro_rules! show{($name:ident,$clock:expr)=>{{let mut ts=[-1i64,-1i64];let rc=cr($clock,ts.as_mut_ptr());field(stringify!($name),rc);field(concat!(stringify!($name),"_SEC"),ts[0]);field(concat!(stringify!($name),"_NSEC"),ts[1]);}}}
#[no_mangle]pub extern "C" fn _start()->!{
 ws("CLOCK_GETRES:start\n");
 show!(RES_REALTIME,0);show!(RES_MONO,1);show!(RES_RAW,4);show!(RES_REAL_COARSE,5);show!(RES_MONO_COARSE,6);show!(RES_BOOT,7);show!(RES_ALARM_REAL,8);show!(RES_ALARM_BOOT,9);show!(RES_TAI,11);show!(RES_PROCESS,2);show!(RES_THREAD,3);
 field("INVALID_NULL",cr(999,core::ptr::null_mut()));field("VALID_NULL",cr(1,core::ptr::null_mut()));show!(RES_HIGH_BITS,0x1_0000_0001);show!(RES_NEG1,u64::MAX);show!(RES_NEGFD,(-5i32) as u64);
 ws("CLOCK_GETRES:done\n");ws("FERRINUX-INIT: done, requesting orderly shutdown\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
