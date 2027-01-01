#![no_std]
#![no_main]
use core::arch::asm;

const AF_NETLINK: u64 = 16;
const NETLINK_KOBJECT_UEVENT: u64 = 15;
const SOL_SOCKET: u64 = 1;
const SO_PRIORITY: u64 = 12;
const SO_RCVPRIORITY: u64 = 82;
const SYS_WRITE: u64 = 1;
const SYS_CLOSE: u64 = 3;
const SYS_SOCKET: u64 = 41;
const SYS_SENDTO: u64 = 44;
const SYS_RECVMSG: u64 = 47;
const SYS_BIND: u64 = 49;
const SYS_SETSOCKOPT: u64 = 54;
const SYS_REBOOT: u64 = 169;
const SYS_IOPL: u64 = 172;
const RESTART: u64 = 0x4321fedc;

#[repr(C)]
struct SockAddrNl { family: u16, pad: u16, pid: u32, groups: u32 }
#[repr(C)]
struct Iovec { base: *mut u8, len: usize }
#[repr(C)]
struct MsgHdr {
    name: *mut u8,
    namelen: u32,
    iov: *mut Iovec,
    iovlen: usize,
    control: *mut u8,
    controllen: usize,
    flags: i32,
}

#[inline(never)] unsafe fn syscall1(n:u64,a:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
#[inline(never)] unsafe fn syscall3(n:u64,a:u64,b:u64,c:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
#[inline(never)] unsafe fn syscall6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack)); r }

fn write_bytes(b:&[u8]) { let mut o=0; while o<b.len() { let n=unsafe{syscall3(SYS_WRITE,1,b.as_ptr().add(o) as u64,(b.len()-o) as u64)}; if n<=0{break;} o+=n as usize; } }
fn write_str(s:&str){write_bytes(s.as_bytes());}
fn print_i64(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}write_bytes(&b[..n]);}
fn field(name:&str,v:i64){write_str(name);write_str("=");print_i64(v);write_str("\n");}
fn put16(b:&mut [u8],off:usize,v:u16){b[off..off+2].copy_from_slice(&v.to_le_bytes());}
fn put32(b:&mut [u8],off:usize,v:u32){b[off..off+4].copy_from_slice(&v.to_le_bytes());}
fn get32(b:&[u8],off:usize)->u32{u32::from_le_bytes([b[off],b[off+1],b[off+2],b[off+3]])}
fn get64(b:&[u8],off:usize)->u64{u64::from_le_bytes([b[off],b[off+1],b[off+2],b[off+3],b[off+4],b[off+5],b[off+6],b[off+7]])}
fn set_opt(fd:i64,opt:u64,value:i32)->i64{let b=(value as u32).to_le_bytes();unsafe{syscall6(SYS_SETSOCKOPT,fd as u64,SOL_SOCKET,opt,b.as_ptr()as u64,4,0)}}
fn shutdown()->!{unsafe{syscall1(SYS_IOPL,3);}unsafe{syscall6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}

#[no_mangle] pub extern "C" fn _start()->!{
    write_str("PRIORITY-CMSG:start\n");
    let rx=unsafe{syscall6(SYS_SOCKET,AF_NETLINK,3,NETLINK_KOBJECT_UEVENT,0,0,0)};
    let tx=unsafe{syscall6(SYS_SOCKET,AF_NETLINK,3,NETLINK_KOBJECT_UEVENT,0,0,0)};
    field("RX",rx);field("TX",tx);if rx<0||tx<0{shutdown();}
    let rxaddr=SockAddrNl{family:AF_NETLINK as u16,pad:0,pid:100,groups:0};
    let txaddr=SockAddrNl{family:AF_NETLINK as u16,pad:0,pid:101,groups:0};
    field("RX_BIND",unsafe{syscall6(SYS_BIND,rx as u64,&rxaddr as *const _ as u64,12,0,0,0)});
    field("TX_BIND",unsafe{syscall6(SYS_BIND,tx as u64,&txaddr as *const _ as u64,12,0,0,0)});
    field("RX_FLAG",set_opt(rx,SO_RCVPRIORITY,1));
    field("TX_PRIORITY",set_opt(tx,SO_PRIORITY,7));
    let mut packet=[0u8;16];put32(&mut packet,0,16);put16(&mut packet,4,3);put16(&mut packet,6,0);put32(&mut packet,8,1);put32(&mut packet,12,101);
    field("SEND",unsafe{syscall6(SYS_SENDTO,tx as u64,packet.as_ptr() as u64,16,0,&rxaddr as *const _ as u64,12)});
    let mut received=[0u8;64];let mut control=[0xaau8;64];
    let mut iov=Iovec{base:received.as_mut_ptr(),len:received.len()};
    let mut msg=MsgHdr{name:core::ptr::null_mut(),namelen:0,iov:&mut iov,iovlen:1,control:control.as_mut_ptr(),controllen:control.len(),flags:0};
    let rc=unsafe{syscall3(SYS_RECVMSG,rx as u64,&mut msg as *mut _ as u64,0)};
    field("RECV_RC",rc);field("RECV_LEN",msg.controllen as i64);field("RECV_FLAGS",msg.flags as i64);
    if msg.controllen>=16 {
        field("CMSG_LEN",get64(&control,0) as i64);field("CMSG_LEVEL",get32(&control,8) as i32 as i64);field("CMSG_TYPE",get32(&control,12) as i32 as i64);field("CMSG_PRIORITY",get32(&control,16) as i64);
    }
    field("CLOSE_RX",unsafe{syscall3(SYS_CLOSE,rx as u64,0,0)});field("CLOSE_TX",unsafe{syscall3(SYS_CLOSE,tx as u64,0,0)});
    write_str("PRIORITY-CMSG:done\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
