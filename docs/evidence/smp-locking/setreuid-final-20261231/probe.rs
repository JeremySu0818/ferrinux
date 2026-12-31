#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE:u64=1;const SYS_SETREUID:u64=113;const SYS_GETRESUID:u64=118;const SYS_REBOOT:u64=169;const SYS_IOPL:u64=172;const RESTART:u64=0x4321fedc;const MAX:u64=u32::MAX as u64;
#[inline(never)]unsafe fn sc1(n:u64,a:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc3(n:u64,a:u64,b:u64,c:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack));r}
fn wb(b:&[u8]){let mut o=0;while o<b.len(){let n=unsafe{sc3(SYS_WRITE,1,b.as_ptr().add(o)as u64,(b.len()-o)as u64)};if n<=0{break;}o+=n as usize;}}
fn ws(s:&str){wb(s.as_bytes());}
fn pi(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}wb(&b[..n]);}
fn field(n:&str,v:i64){ws(n);ws("=");pi(v);ws("\n");}
fn shutdown()->!{unsafe{sc1(SYS_IOPL,3);}unsafe{sc6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
fn show(tag:&str,rc:i64){field(tag,rc);let mut r=0u32;let mut e=0u32;let mut s=0u32;let grc=unsafe{sc3(SYS_GETRESUID,&mut r as *mut u32 as u64,&mut e as *mut u32 as u64,&mut s as *mut u32 as u64)};field("GETRC",grc);field("RUID",r as i64);field("EUID",e as i64);field("SUID",s as i64);}
#[no_mangle]pub extern "C" fn _start()->!{
 ws("SETREUID:start\n");
 show("DROP",unsafe{sc3(SYS_SETREUID,100,200,0)});
 show("DENY_NEW_R",unsafe{sc3(SYS_SETREUID,300,MAX,0)});
 show("KEEP_E",unsafe{sc3(SYS_SETREUID,MAX,200,0)});
 show("DENY_NEW_E",unsafe{sc3(SYS_SETREUID,100,300,0)});
 show("SWAP",unsafe{sc3(SYS_SETREUID,200,100,0)});
 show("SAVED_RULE",unsafe{sc3(SYS_SETREUID,MAX,200,0)});
 show("DENY_AGAIN",unsafe{sc3(SYS_SETREUID,100,MAX,0)});
 show("SENTINEL",unsafe{sc3(SYS_SETREUID,MAX,MAX,0)});
 ws("SETREUID:done\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
