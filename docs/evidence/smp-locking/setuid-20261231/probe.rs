#![no_std]
#![no_main]
use core::arch::asm;
const AF_NETLINK: u64 = 16;
const NETLINK_KOBJECT_UEVENT: u64 = 15;
const SOL_SOCKET: u64 = 1;
const SO_DEBUG: u64 = 1;
const SO_PRIORITY: u64 = 12;
const SYS_WRITE: u64 = 1;
const SYS_CLOSE: u64 = 3;
const SYS_SOCKET: u64 = 41;
const SYS_SETSOCKOPT: u64 = 54;
const SYS_GETSOCKOPT: u64 = 55;
const SYS_GETUID: u64 = 102;
const SYS_SETUID: u64 = 105;
const SYS_SETGID: u64 = 106;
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
fn set_opt(fd:i64,opt:u64,value:i32,len:i32)->i64{let b=(value as u32).to_le_bytes();unsafe{syscall6(SYS_SETSOCKOPT,fd as u64,SOL_SOCKET,opt,b.as_ptr()as u64,len as u64,0)}}
fn get_opt(fd:i64,opt:u64,value:&mut[u8;4],len:&mut i32)->i64{unsafe{syscall6(SYS_GETSOCKOPT,fd as u64,SOL_SOCKET,opt,value.as_mut_ptr()as u64,len as *mut i32 as u64,0)}}
fn show_get(tag:&str,opt:u64,fd:i64,input_len:i32){let mut v=[0xaau8;4];let mut l=input_len;let rc=get_opt(fd,opt,&mut v,&mut l);write_str(tag);write_str("_VALUE=");print_i64(i32::from_le_bytes(v)as i64);write_str("\n");write_str(tag);write_str("_RC=");print_i64(rc);write_str("\n");write_str(tag);write_str("_LEN=");print_i64(l as i64);write_str("\n");}
fn shutdown()->!{unsafe{syscall1(SYS_IOPL,3);}unsafe{syscall6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle] pub extern "C" fn _start()->!{
 write_str("SO-SETUID:start\n");
 field("UID",unsafe{syscall1(SYS_GETUID,0)});field("GID",unsafe{syscall1(SYS_GETGID,0)});field("EUID",unsafe{syscall1(SYS_GETEUID,0)});field("EGID",unsafe{syscall1(SYS_GETEGID,0)});
 field("SETUID",unsafe{syscall1(SYS_SETUID,1000)});field("UID_AFTER",unsafe{syscall1(SYS_GETUID,0)});field("EUID_AFTER",unsafe{syscall1(SYS_GETEUID,0)});
 field("SETUID_BACK",unsafe{syscall1(SYS_SETUID,0)});
 let fd=unsafe{syscall6(SYS_SOCKET,AF_NETLINK,3,NETLINK_KOBJECT_UEVENT,0,0,0)};field("SOCKET",fd);if fd<0{shutdown();}
 field("UNPRIV_PRIORITY",set_opt(fd,SO_PRIORITY,7,4));show_get("UNPRIV_PRIORITY_GET",SO_PRIORITY,fd,4);
 field("UNPRIV_DEBUG",set_opt(fd,SO_DEBUG,1,4));show_get("UNPRIV_DEBUG_GET",SO_DEBUG,fd,4);
 field("UNPRIV_CLEAR",set_opt(fd,SO_DEBUG,0,4));show_get("UNPRIV_CLEAR_GET",SO_DEBUG,fd,4);
 show_get("INITIAL_PRIORITY",SO_PRIORITY,fd,4);show_get("INITIAL_DEBUG",SO_DEBUG,fd,4);
 for value in [0,6,7,-1]{field("SET_PRIORITY",set_opt(fd,SO_PRIORITY,value,4));show_get("AFTER_PRIORITY",SO_PRIORITY,fd,4);}
 field("SET_DEBUG",set_opt(fd,SO_DEBUG,1,4));show_get("AFTER_DEBUG",SO_DEBUG,fd,4);
 field("CLEAR_DEBUG",set_opt(fd,SO_DEBUG,0,4));show_get("AFTER_CLEAR",SO_DEBUG,fd,4);
 field("SET_SHORT",set_opt(fd,SO_PRIORITY,0,3));show_get("AFTER_SHORT_SET",SO_PRIORITY,fd,4);
 field("SET_BAD_PTR",unsafe{syscall6(SYS_SETSOCKOPT,fd as u64,SOL_SOCKET,SO_PRIORITY,1,4,0)});
 field("NEG_LEN",set_opt(fd,SO_PRIORITY,0,-1));
 show_get("SHORT_GET",SO_PRIORITY,fd,2);show_get("ZERO_GET",SO_PRIORITY,fd,0);show_get("OVER_GET",SO_PRIORITY,fd,8);
 let mut l=4;field("BAD_GET",unsafe{syscall6(SYS_GETSOCKOPT,fd as u64,SOL_SOCKET,SO_PRIORITY,1,&mut l as *mut i32 as u64,0)});field("BAD_GET_LEN",l as i64);
 let mut v=[0u8;4];let mut l=-1;field("NEG_GET_LEN",get_opt(fd,SO_PRIORITY,&mut v,&mut l));field("NEG_GET_LEN_VALUE",l as i64);
 field("CLOSE",unsafe{syscall3(SYS_CLOSE,fd as u64,0,0)});
 write_str("SO-SETUID:done\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
