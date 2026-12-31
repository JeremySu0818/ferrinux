#![no_std]
#![no_main]
use core::arch::asm;
const AF_NETLINK: u64 = 16;
const NETLINK_KOBJECT_UEVENT: u64 = 15;
const SOL_SOCKET: u64 = 1;
const SO_RCVTIMEO_OLD: u64 = 20;
const SO_SNDTIMEO_OLD: u64 = 21;
const SO_RCVTIMEO_NEW: u64 = 66;
const SO_SNDTIMEO_NEW: u64 = 67;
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
fn set_tv(fd:i64,opt:u64,sec:i64,usec:i64,len:i32)->i64{let mut b=[0u8;16];b[..8].copy_from_slice(&sec.to_le_bytes());b[8..].copy_from_slice(&usec.to_le_bytes());unsafe{syscall6(SYS_SETSOCKOPT,fd as u64,SOL_SOCKET,opt,b.as_ptr()as u64,len as u64,0)}}
fn show_get(tag:&str,opt:u64,fd:i64,input_len:i32){let mut b=[0xaau8;32];let mut l=input_len;let rc=unsafe{syscall6(SYS_GETSOCKOPT,fd as u64,SOL_SOCKET,opt,b.as_mut_ptr()as u64,&mut l as *mut i32 as u64,0)};let sec=i64::from_le_bytes([b[0],b[1],b[2],b[3],b[4],b[5],b[6],b[7]]);let usec=i64::from_le_bytes([b[8],b[9],b[10],b[11],b[12],b[13],b[14],b[15]]);write_str(tag);write_str("_SEC=");print_i64(sec);write_str("\n");write_str(tag);write_str("_USEC=");print_i64(usec);write_str("\n");write_str(tag);write_str("_RC=");print_i64(rc);write_str("\n");write_str(tag);write_str("_LEN=");print_i64(l as i64);write_str("\n");}
fn shutdown()->!{unsafe{syscall1(SYS_IOPL,3);}unsafe{syscall6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle] pub extern "C" fn _start()->!{
 write_str("SO-TIMEOUT:start\n");
 let fd=unsafe{syscall6(SYS_SOCKET,AF_NETLINK,3,NETLINK_KOBJECT_UEVENT,0,0,0)};field("SOCKET",fd);if fd<0{shutdown();}
 field("NEG_RCV",set_tv(fd,SO_RCVTIMEO_OLD,-1,0,16));show_get("GET_NEG_RCV",SO_RCVTIMEO_OLD,fd,16);
 field("NEG_SND",set_tv(fd,SO_SNDTIMEO_OLD,-1,0,16));show_get("GET_NEG_SND",SO_SNDTIMEO_OLD,fd,16);
 field("BAD_USEC",set_tv(fd,SO_RCVTIMEO_OLD,0,-1,16));show_get("GET_BAD_USEC",SO_RCVTIMEO_OLD,fd,16);
 field("BIG_USEC",set_tv(fd,SO_RCVTIMEO_OLD,0,1000000,16));show_get("GET_BIG_USEC",SO_RCVTIMEO_OLD,fd,16);
 field("ZERO",set_tv(fd,SO_RCVTIMEO_OLD,0,0,16));show_get("GET_ZERO",SO_RCVTIMEO_OLD,fd,16);
 field("POS",set_tv(fd,SO_RCVTIMEO_OLD,1,500000,16));show_get("GET_POS",SO_RCVTIMEO_OLD,fd,16);
 field("HUGE",set_tv(fd,SO_RCVTIMEO_OLD,i64::MAX,0,16));show_get("GET_HUGE",SO_RCVTIMEO_OLD,fd,16);
 field("SHORT_SET",set_tv(fd,SO_RCVTIMEO_OLD,1,0,8));
 field("BAD_SET",unsafe{syscall6(SYS_SETSOCKOPT,fd as u64,SOL_SOCKET,SO_RCVTIMEO_OLD,1,16,0)});
 field("NEG_LEN",set_tv(fd,SO_RCVTIMEO_OLD,1,0,-1));
 show_get("SHORT_GET",SO_RCVTIMEO_OLD,fd,8);show_get("ZERO_GET",SO_RCVTIMEO_OLD,fd,0);show_get("OVER_GET",SO_RCVTIMEO_OLD,fd,32);
 let mut l=16;field("BAD_GET",unsafe{syscall6(SYS_GETSOCKOPT,fd as u64,SOL_SOCKET,SO_RCVTIMEO_OLD,1,&mut l as *mut i32 as u64,0)});field("BAD_GET_LEN",l as i64);
 let mut b=[0u8;32];let mut l=-1;field("NEG_GET_LEN",unsafe{syscall6(SYS_GETSOCKOPT,fd as u64,SOL_SOCKET,SO_RCVTIMEO_OLD,b.as_mut_ptr()as u64,&mut l as *mut i32 as u64,0)});field("NEG_GET_LEN_VALUE",l as i64);
 field("NEW_NEG",set_tv(fd,SO_RCVTIMEO_NEW,-1,0,16));show_get("GET_NEW_NEG",SO_RCVTIMEO_NEW,fd,16);
 field("NEW_POS",set_tv(fd,SO_SNDTIMEO_NEW,2,250000,16));show_get("GET_NEW_POS",SO_SNDTIMEO_NEW,fd,16);
 field("CLOSE",unsafe{syscall3(SYS_CLOSE,fd as u64,0,0)});
 write_str("SO-TIMEOUT:done\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
