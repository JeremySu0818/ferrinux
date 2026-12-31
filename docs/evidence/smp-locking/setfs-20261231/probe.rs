#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE: u64 = 1;
const SYS_SETRESUID: u64 = 117;
const SYS_SETRESGID: u64 = 119;
const SYS_SETFSUID: u64 = 122;
const SYS_SETFSGID: u64 = 123;
const SYS_REBOOT: u64 = 169;
const SYS_IOPL: u64 = 172;
const RESTART: u64 = 0x4321fedc;
#[inline(never)] unsafe fn syscall1(n:u64,a:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
#[inline(never)] unsafe fn syscall3(n:u64,a:u64,b:u64,c:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
#[inline(never)] unsafe fn syscall6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
fn write_bytes(b:&[u8]) { let mut o=0; while o<b.len() { let n=unsafe{syscall3(SYS_WRITE,1,b.as_ptr().add(o) as u64,(b.len()-o) as u64)}; if n<=0{break;} o+=n as usize; } }
fn write_str(s:&str){write_bytes(s.as_bytes());}
fn print_i64(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}write_bytes(&b[..n]);}
fn field(name:&str,v:i64){write_str(name);write_str("=");print_i64(v);write_str("\n");}
fn shutdown()->!{unsafe{syscall1(SYS_IOPL,3);}unsafe{syscall6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle] pub extern "C" fn _start()->!{
 write_str("SO-SETFS:start\n");
 field("FSUID_ROOT_DROP",unsafe{syscall1(SYS_SETFSUID,1000)});
 field("FSUID_ROOT_RESTORE",unsafe{syscall1(SYS_SETFSUID,0)});
 field("FSGID_ROOT_DROP",unsafe{syscall1(SYS_SETFSGID,1000)});
 field("FSGID_ROOT_RESTORE",unsafe{syscall1(SYS_SETFSGID,0)});
 field("SETRES_GID",unsafe{syscall3(SYS_SETRESGID,100,200,300)});
 field("SETRES_UID",unsafe{syscall3(SYS_SETRESUID,100,200,300)});
 field("FSUID_SAVED",unsafe{syscall1(SYS_SETFSUID,300)});
 field("FSUID_REAL",unsafe{syscall1(SYS_SETFSUID,100)});
 field("FSUID_EFFECTIVE",unsafe{syscall1(SYS_SETFSUID,200)});
 field("FSUID_DENIED",unsafe{syscall1(SYS_SETFSUID,400)});
 field("FSUID_INVALID",unsafe{syscall1(SYS_SETFSUID,u32::MAX as u64)});
 field("FSGID_SAVED",unsafe{syscall1(SYS_SETFSGID,300)});
 field("FSGID_REAL",unsafe{syscall1(SYS_SETFSGID,100)});
 field("FSGID_EFFECTIVE",unsafe{syscall1(SYS_SETFSGID,200)});
 field("FSGID_DENIED",unsafe{syscall1(SYS_SETFSGID,400)});
 field("FSGID_INVALID",unsafe{syscall1(SYS_SETFSGID,u32::MAX as u64)});
 write_str("SO-SETFS:done\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
