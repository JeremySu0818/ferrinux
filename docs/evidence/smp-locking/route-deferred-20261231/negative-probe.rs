#![no_std]
#![no_main]
use core::arch::asm;
const AF_NETLINK:u64=16;const NETLINK_ROUTE:u64=0;
const SYS_WRITE:u64=1;const SYS_CLOSE:u64=3;const SYS_SOCKET:u64=41;const SYS_SENDTO:u64=44;const SYS_RECVFROM:u64=45;const SYS_NANOSLEEP:u64=35;const SYS_REBOOT:u64=169;const SYS_IOPL:u64=172;const RESTART:u64=0x4321fedc;
#[inline(never)]unsafe fn sc1(n:u64,a:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc3(n:u64,a:u64,b:u64,c:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack));r}
fn wb(b:&[u8]){let mut o=0;while o<b.len(){let n=unsafe{sc3(SYS_WRITE,1,b.as_ptr().add(o)as u64,(b.len()-o)as u64)};if n<=0{break;}o+=n as usize;}}
fn ws(s:&str){wb(s.as_bytes());}
fn pi(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}wb(&b[..n]);}
fn field(n:&str,v:i64){ws(n);ws("=");pi(v);ws("\n");}
fn p16(b:&mut[u8],o:usize,v:u16){b[o..o+2].copy_from_slice(&v.to_le_bytes());}
fn p32(b:&mut[u8],o:usize,v:u32){b[o..o+4].copy_from_slice(&v.to_le_bytes());}
fn message(seq:u32)->[u8;68]{let mut m=[0u8;68];p32(&mut m,0,68);p16(&mut m,4,19);p16(&mut m,6,5);p32(&mut m,8,seq);p32(&mut m,12,0);p16(&mut m,32,9);p16(&mut m,34,3);m[36..41].copy_from_slice(b"eth0\0");p16(&mut m,44,10);p16(&mut m,46,1);m[48..54].copy_from_slice(&[2,0,0,0,0,1]);p16(&mut m,56,12);p16(&mut m,58,43);p16(&mut m,60,8);p16(&mut m,62,3);p32(&mut m,64,0x80000000);m}
fn shutdown()->!{unsafe{sc1(SYS_IOPL,3);}unsafe{sc6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
fn fail(fd:i64,seq:u32){let m=message(seq);let addr=[16u8,0,0,0,0,0,0,0,0,0,0,0];let src=unsafe{sc6(SYS_SENDTO,fd as u64,m.as_ptr()as u64,68,0,addr.as_ptr()as u64,12)};let mut buf=[0u8;4096];let rc=unsafe{sc6(SYS_RECVFROM,fd as u64,buf.as_mut_ptr()as u64,4096,0,0,0)};let mut tag=[0u8;32];let mut n=0;tag[n]=b'R';n+=1;tag[n]=b'E';n+=1;tag[n]=b'Q';n+=1;let mut x=seq;let mut d=[0u8;10];let mut k=0;loop{d[k]=b'0'+(x%10)as u8;k+=1;x/=10;if x==0{break;}}while k!=0{k-=1;tag[n]=d[k];n+=1;}tag[n]=b'_';n+=1;ws(core::str::from_utf8(&tag[..n]).unwrap());field("_SEND",src);let err=if rc>=20{i32::from_le_bytes([buf[16],buf[17],buf[18],buf[19]])as i64}else{rc};field("_ACK",err);}
#[no_mangle]pub extern "C" fn _start()->!{
 ws("NANOSLEEP-NEG:start\n");
 let mut ts=[(-1i64)as u64,0u64];field("NEG_SEC",unsafe{sc3(SYS_NANOSLEEP,ts.as_ptr()as u64,0,0)});
 ts=[0u64,1_000_000_000u64];field("BAD_NSEC",unsafe{sc3(SYS_NANOSLEEP,ts.as_ptr()as u64,0,0)});
 field("NULL_REQ",unsafe{sc3(SYS_NANOSLEEP,0,0,0)});
 ts=[0u64,0u64];field("ZERO",unsafe{sc3(SYS_NANOSLEEP,ts.as_ptr()as u64,0,0)});
 ts=[0u64,1_000_000u64];field("ONE_MS",unsafe{sc3(SYS_NANOSLEEP,ts.as_ptr()as u64,0,0)});
 ws("NANOSLEEP-NEG:done\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
