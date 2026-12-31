#![no_std]
#![no_main]
use core::arch::asm;
const AF_NETLINK: u64 = 16;
const NETLINK_KOBJECT_UEVENT: u64 = 15;
const SOL_SOCKET: u64 = 1;
const SO_PRIORITY: u64 = 12;
const SYS_WRITE: u64 = 1;
const SYS_CLOSE: u64 = 3;
const SYS_SOCKET: u64 = 41;
const SYS_SETSOCKOPT: u64 = 54;
const SYS_SETUID: u64 = 105;
const SYS_SETRESGID: u64 = 119;
const SYS_GETUID: u64 = 102;
const SYS_GETGID: u64 = 104;
const SYS_GETEUID: u64 = 107;
const SYS_GETEGID: u64 = 108;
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
fn priority(fd:i64,value:i32)->i64{let b=(value as u32).to_le_bytes();unsafe{syscall6(SYS_SETSOCKOPT,fd as u64,SOL_SOCKET,SO_PRIORITY,b.as_ptr()as u64,4,0)}}
fn ids(tag:&str){field(tag,unsafe{syscall1(SYS_GETGID,0)});let e=unsafe{syscall1(SYS_GETEGID,0)};write_str("EGID_");write_str(tag);write_str("=");print_i64(e);write_str("\n");}
fn shutdown()->!{unsafe{syscall1(SYS_IOPL,3);}unsafe{syscall6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle] pub extern "C" fn _start()->!{
 write_str("SO-SETRESGID:start\n");
 let fd=unsafe{syscall6(SYS_SOCKET,AF_NETLINK,3,NETLINK_KOBJECT_UEVENT,0,0,0)};field("SOCKET",fd);if fd<0{shutdown();}
 field("SETRESG_SPLIT",unsafe{syscall3(SYS_SETRESGID,0,100,200)});ids("SPLIT");
 field("PRIORITY_SPLIT",priority(fd,7));
 field("SETRESG_RESTORE",unsafe{syscall3(SYS_SETRESGID,u32::MAX as u64,0,u32::MAX as u64)});ids("RESTORE");
 field("PRIORITY_RESTORE",priority(fd,7));
 field("SETRESG_DROP",unsafe{syscall3(SYS_SETRESGID,100,200,300)});ids("DROP");
 field("PRIORITY_DROP",priority(fd,7));
 field("SETUID_DROP",unsafe{syscall1(SYS_SETUID,1000)});field("UID_AFTER",unsafe{syscall1(SYS_GETUID,0)});field("EUID_AFTER",unsafe{syscall1(SYS_GETEUID,0)});
 field("PRIORITY_UID_DROP",priority(fd,7));
 field("SETRESG_SAVED",unsafe{syscall3(SYS_SETRESGID,u32::MAX as u64,300,u32::MAX as u64)});ids("SAVED");
 field("PRIORITY_GID_SAVED",priority(fd,7));
 field("SETRESG_RGID_DENIED",unsafe{syscall3(SYS_SETRESGID,200,u32::MAX as u64,u32::MAX as u64)});ids("RGID_DENIED");
 field("SETRESG_EGID_DENIED",unsafe{syscall3(SYS_SETRESGID,u32::MAX as u64,400,u32::MAX as u64)});ids("EGID_DENIED");
 field("SETRESG_SGID_DENIED",unsafe{syscall3(SYS_SETRESGID,u32::MAX as u64,u32::MAX as u64,400)});ids("SGID_DENIED");
 field("SETRESG_NOOP",unsafe{syscall3(SYS_SETRESGID,u32::MAX as u64,300,u32::MAX as u64)});ids("NOOP");
 field("SETRESG_ALL_UNCHANGED",unsafe{syscall3(SYS_SETRESGID,u32::MAX as u64,u32::MAX as u64,u32::MAX as u64)});
 field("SETRESG_REAL",unsafe{syscall3(SYS_SETRESGID,300,u32::MAX as u64,u32::MAX as u64)});ids("REAL");
 field("SETRESG_BACK",unsafe{syscall3(SYS_SETRESGID,0,u32::MAX as u64,u32::MAX as u64)});ids("BACK");
 field("CLOSE",unsafe{syscall3(SYS_CLOSE,fd as u64,0,0)});
 write_str("SO-SETRESGID:done\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
