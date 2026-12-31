#![no_std]
#![no_main]
use core::arch::asm;
const AF_NETLINK:u64=16;const NETLINK_ROUTE:u64=0;const SOL_SOCKET:u64=1;
const SYS_WRITE:u64=1;const SYS_CLOSE:u64=3;const SYS_SOCKET:u64=41;const SYS_SENDTO:u64=44;const SYS_RECVFROM:u64=45;const SYS_REBOOT:u64=169;const SYS_IOPL:u64=172;const RESTART:u64=0x4321fedc;
#[inline(never)]unsafe fn sc1(n:u64,a:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc3(n:u64,a:u64,b:u64,c:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack));r}
fn wb(b:&[u8]){let mut o=0;while o<b.len(){let n=unsafe{sc3(SYS_WRITE,1,b.as_ptr().add(o)as u64,(b.len()-o)as u64)};if n<=0{break;}o+=n as usize;}}
fn ws(s:&str){wb(s.as_bytes());}
fn pi(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}wb(&b[..n]);}
fn field(n:&str,v:i64){ws(n);ws("=");pi(v);ws("\n");}
fn put16(b:&mut[u8],o:usize,v:u16){b[o..o+2].copy_from_slice(&v.to_le_bytes());}
fn put32(b:&mut[u8],o:usize,v:u32){b[o..o+4].copy_from_slice(&v.to_le_bytes());}
fn shutdown()->!{unsafe{sc1(SYS_IOPL,3);}unsafe{sc6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle]pub extern "C" fn _start()->!{
 ws("RTM-SETLINK:start\n");
 let fd=unsafe{sc6(SYS_SOCKET,AF_NETLINK,3,NETLINK_ROUTE,0,0,0)};field("SOCKET",fd);if fd<0{shutdown();}
 let mut msg=[0u8;68];
 put32(&mut msg,0,68);put16(&mut msg,4,19);put16(&mut msg,6,5);put32(&mut msg,8,1);put32(&mut msg,12,0);
 // ifinfomsg is zero: AF_UNSPEC, index 0, flags/change 0.
 put16(&mut msg,16+16,9);put16(&mut msg,16+18,3);msg[16+20..16+25].copy_from_slice(b"eth0\0");
 put16(&mut msg,16+28,10);put16(&mut msg,16+30,1);msg[16+32..16+38].copy_from_slice(&[2,0,0,0,0,1]);
 put16(&mut msg,16+40,12);put16(&mut msg,16+42,43);put16(&mut msg,16+44,8);put16(&mut msg,16+46,3);put32(&mut msg,16+48,0x80000000);
 let addr=[16u8,0,0,0,0,0,0,0,0,0,0,0];
 let src=unsafe{sc6(SYS_SENDTO,fd as u64,msg.as_ptr()as u64,68,0,addr.as_ptr()as u64,12)};field("SEND_RC",src);
 let mut buf=[0u8;4096];let rc=unsafe{sc6(SYS_RECVFROM,fd as u64,buf.as_mut_ptr()as u64,4096,0,0,0)};field("RECV_RC",rc);
 if rc>=16{let typ=u16::from_le_bytes([buf[4],buf[5]])as i64;let err=i32::from_le_bytes([buf[16],buf[17],buf[18],buf[19]])as i64;field("ACK_TYPE",typ);field("ACK_ERROR",err);field("ACK_LEN",u32::from_le_bytes([buf[0],buf[1],buf[2],buf[3]])as i64);field("ACK_FLAGS",u16::from_le_bytes([buf[6],buf[7]])as i64);field("ACK_SEQ",u32::from_le_bytes([buf[8],buf[9],buf[10],buf[11]])as i64);field("ACK_PID",u32::from_le_bytes([buf[12],buf[13],buf[14],buf[15]])as i64);}
 field("CLOSE",unsafe{sc3(SYS_CLOSE,fd as u64,0,0)});ws("RTM-SETLINK:done\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
