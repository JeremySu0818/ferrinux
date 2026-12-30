#![no_std]
#![no_main]
use core::arch::asm;
const AF_NETLINK: u64 = 16;
const NETLINK_KOBJECT_UEVENT: u64 = 15;
const SOL_SOCKET: u64 = 1;
const SO_PEERNAME: u64 = 28;
const SYS_WRITE: u64 = 1;
const SYS_CLOSE: u64 = 3;
const SYS_SOCKET: u64 = 41;
const SYS_CONNECT: u64 = 42;
const SYS_GETSOCKOPT: u64 = 55;
const SYS_REBOOT: u64 = 169;
const SYS_IOPL: u64 = 172;
const RESTART: u64 = 0x4321fedc;
#[repr(C)] struct SockAddrNl { family: u16, pad: u16, pid: u32, groups: u32 }
#[inline(never)] unsafe fn syscall1(n:u64,a:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
#[inline(never)] unsafe fn syscall3(n:u64,a:u64,b:u64,c:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
#[inline(never)] unsafe fn syscall6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
fn write_bytes(b:&[u8]) { let mut o=0; while o<b.len() { let n=unsafe{syscall3(SYS_WRITE,1,b.as_ptr().add(o) as u64,(b.len()-o) as u64)}; if n<=0{break;} o+=n as usize; } }
fn write_str(s:&str){write_bytes(s.as_bytes());}
fn print_i64(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}write_bytes(&b[..n]);}
fn field(name:&str,v:i64){write_str(name);write_str("=");print_i64(v);write_str("\n");}
fn get_peer(fd:i64,value:&mut[u8;12],len:&mut i32)->i64{unsafe{syscall6(SYS_GETSOCKOPT,fd as u64,SOL_SOCKET,SO_PEERNAME,value.as_mut_ptr()as u64,len as *mut i32 as u64,0)}}
fn show_get(tag:&str,fd:i64,input_len:i32){let mut b=[0xaau8;12];let mut l=input_len;let rc=get_peer(fd,&mut b,&mut l);write_str(tag);write_str("_FAMILY=");print_i64(u16::from_le_bytes([b[0],b[1]])as i64);write_str("\n");write_str(tag);write_str("_PID=");print_i64(u32::from_le_bytes([b[4],b[5],b[6],b[7]])as i64);write_str("\n");write_str(tag);write_str("_GROUPS=");print_i64(u32::from_le_bytes([b[8],b[9],b[10],b[11]])as i64);write_str("\n");write_str(tag);write_str("_RC=");print_i64(rc);write_str("\n");write_str(tag);write_str("_LEN=");print_i64(l as i64);write_str("\n");}
fn shutdown()->!{unsafe{syscall1(SYS_IOPL,3);}unsafe{syscall6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle] pub extern "C" fn _start()->!{
 write_str("SO-PEERNAME:start\n");
 let fd=unsafe{syscall6(SYS_SOCKET,AF_NETLINK,3,NETLINK_KOBJECT_UEVENT,0,0,0)};field("SOCKET",fd);if fd<0{shutdown();}
 show_get("INITIAL",fd,12);show_get("SHORT",fd,4);show_get("ZERO",fd,0);show_get("OVERLONG",fd,13);show_get("NEGATIVE",fd,-1);
 let mut l=4;field("BAD_VALUE",unsafe{syscall6(SYS_GETSOCKOPT,fd as u64,SOL_SOCKET,SO_PEERNAME,1,&mut l as *mut i32 as u64,0)});field("BAD_VALUE_LEN",l as i64);
 let mut b=[0u8;12];field("BAD_LENGTH",unsafe{syscall6(SYS_GETSOCKOPT,fd as u64,SOL_SOCKET,SO_PEERNAME,b.as_mut_ptr()as u64,1,0)});
 let address=SockAddrNl{family:AF_NETLINK as u16,pad:0,pid:123,groups:1};
 field("CONNECT",unsafe{syscall3(SYS_CONNECT,fd as u64,&address as *const SockAddrNl as u64,12)});
 show_get("CONNECTED",fd,12);
 field("CLOSE",unsafe{syscall3(SYS_CLOSE,fd as u64,0,0)});
 write_str("SO-PEERNAME:done\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
