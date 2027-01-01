#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE:u64=1;
const SYS_CLOCK_NANOSLEEP:u64=230;
const SYS_SETUID:u64=105;
const SYS_IOPL:u64=172;
#[inline(never)]unsafe fn sc1(n:u64,a:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc3(n:u64,a:u64,b:u64,c:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack));r}
fn wb(b:&[u8]){let mut o=0;while o<b.len(){let n=unsafe{sc3(SYS_WRITE,1,b.as_ptr().add(o)as u64,(b.len()-o)as u64)};if n<=0{break;}o+=n as usize;}}
fn ws(s:&str){wb(s.as_bytes());}
fn pi(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}wb(&b[..n]);}
fn field(n:&str,v:i64){ws(n);ws("=");pi(v);ws("\n");}
fn cn(clock:u64,flags:u64,req:*const i64)->i64{unsafe{sc6(SYS_CLOCK_NANOSLEEP,clock,flags,req as u64,0,0,0)}}
fn shutdown()->!{unsafe{asm!("out dx, eax",in("dx")0x501u16,in("eax")0x31u32,options(nostack));}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle]pub extern "C" fn _start()->!{
    ws("CLOCK_NANOSLEEP_CAP:start\n");
    field("IOPL_RC",unsafe{sc1(SYS_IOPL,3)});
    field("SETUID_RC",unsafe{sc1(SYS_SETUID,1000)});
    let zero=[0i64,0i64];
    field("ALARM_AFTER_SETUID",cn(8,0,zero.as_ptr()));
    ws("CLOCK_NANOSLEEP_CAP:done\n");
    ws("FERRINUX-INIT: done, requesting orderly shutdown\n");
    shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
