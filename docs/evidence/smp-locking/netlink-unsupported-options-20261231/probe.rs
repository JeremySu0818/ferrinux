#![no_std]
#![no_main]
use core::arch::asm;
const AF_NETLINK: u64 = 16;
const NETLINK_KOBJECT_UEVENT: u64 = 15;
const SOL_SOCKET: u64 = 1;
const SO_ZEROCOPY: u64 = 60;
const SO_TXREHASH: u64 = 74;
const SYS_WRITE: u64 = 1;
const SYS_CLOSE: u64 = 3;
const SYS_SOCKET: u64 = 41;
const SYS_SETSOCKOPT: u64 = 54;
const SYS_GETSOCKOPT: u64 = 55;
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
fn set_named(name:&str,opt:u64,fd:i64,value:i32){write_str("SET_");write_str(name);write_str("=");print_i64(set_opt(fd,opt,value,4));write_str("\n");}
fn show_get(tag:&str,opt:u64,fd:i64,input_len:i32){let mut v=[0xaau8;4];let mut l=input_len;let rc=get_opt(fd,opt,&mut v,&mut l);write_str(tag);write_str("_VALUE=");print_i64(i32::from_le_bytes(v)as i64);write_str("\n");write_str(tag);write_str("_RC=");print_i64(rc);write_str("\n");write_str(tag);write_str("_LEN=");print_i64(l as i64);write_str("\n");}
fn shutdown()->!{unsafe{syscall1(SYS_IOPL,3);}unsafe{syscall6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle] pub extern "C" fn _start()->!{
 write_str("SO-UNSUPPORTED:start\n");
 let fd=unsafe{syscall6(SYS_SOCKET,AF_NETLINK,3,NETLINK_KOBJECT_UEVENT,0,0,0)};field("SOCKET",fd);if fd<0{shutdown();}
 show_get("Z_INITIAL",SO_ZEROCOPY,fd,4);show_get("T_INITIAL",SO_TXREHASH,fd,4);
 for &(name,opt,value) in [
  ("ZERO",SO_ZEROCOPY,0),("ONE",SO_ZEROCOPY,1),("MINUS",SO_ZEROCOPY,-1),("TWO",SO_ZEROCOPY,2),
  ("TZERO",SO_TXREHASH,0),("TONE",SO_TXREHASH,1),("TMINUS",SO_TXREHASH,-1),("TTWO",SO_TXREHASH,2),
 ].iter(){set_named(name,opt,fd,value);show_get(name,opt,fd,4);}
 field("Z_SHORT_SET",set_opt(fd,SO_ZEROCOPY,0,3));show_get("Z_AFTER_SHORT",SO_ZEROCOPY,fd,4);
 field("T_SHORT_SET",set_opt(fd,SO_TXREHASH,0,3));show_get("T_AFTER_SHORT",SO_TXREHASH,fd,4);
 show_get("Z_SHORT_GET",SO_ZEROCOPY,fd,2);show_get("T_SHORT_GET",SO_TXREHASH,fd,2);
 field("Z_BAD_SET",unsafe{syscall6(SYS_SETSOCKOPT,fd as u64,SOL_SOCKET,SO_ZEROCOPY,1,4,0)});show_get("Z_AFTER_BAD",SO_ZEROCOPY,fd,4);
 field("T_BAD_SET",unsafe{syscall6(SYS_SETSOCKOPT,fd as u64,SOL_SOCKET,SO_TXREHASH,1,4,0)});show_get("T_AFTER_BAD",SO_TXREHASH,fd,4);
 let mut l=4;field("Z_BAD_GET",unsafe{syscall6(SYS_GETSOCKOPT,fd as u64,SOL_SOCKET,SO_ZEROCOPY,1,&mut l as *mut i32 as u64,0)});field("Z_BAD_GET_LEN",l as i64);
 field("T_BAD_GET",unsafe{syscall6(SYS_GETSOCKOPT,fd as u64,SOL_SOCKET,SO_TXREHASH,1,&mut l as *mut i32 as u64,0)});field("T_BAD_GET_LEN",l as i64);
 let mut b=[0u8;4];field("Z_BAD_LENGTH",unsafe{syscall6(SYS_GETSOCKOPT,fd as u64,SOL_SOCKET,SO_ZEROCOPY,b.as_mut_ptr()as u64,1,0)});
 field("T_BAD_LENGTH",unsafe{syscall6(SYS_GETSOCKOPT,fd as u64,SOL_SOCKET,SO_TXREHASH,b.as_mut_ptr()as u64,1,0)});
 let mut v=[0u8;4];let mut l=-1;field("Z_NEGATIVE",get_opt(fd,SO_ZEROCOPY,&mut v,&mut l));field("Z_NEGATIVE_LEN",l as i64);
 field("T_NEGATIVE",get_opt(fd,SO_TXREHASH,&mut v,&mut l));field("T_NEGATIVE_LEN",l as i64);
 field("CLOSE",unsafe{syscall3(SYS_CLOSE,fd as u64,0,0)});
 write_str("SO-UNSUPPORTED:done\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
