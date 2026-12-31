#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE: u64 = 1;
const SYS_SETUID: u64 = 105;
const SYS_SETREGID: u64 = 114;
const SYS_GETRESGID: u64 = 120;
const SYS_SETFSGID: u64 = 123;
const SYS_GETGID: u64 = 104;
const SYS_GETEGID: u64 = 108;
const SYS_REBOOT: u64 = 169;
const SYS_IOPL: u64 = 172;
const RESTART: u64 = 0x4321fedc;
#[inline(never)] unsafe fn syscall1(n:u64,a:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
#[inline(never)] unsafe fn syscall2(n:u64,a:u64,b:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
#[inline(never)] unsafe fn syscall3(n:u64,a:u64,b:u64,c:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
#[inline(never)] unsafe fn syscall6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
fn write_bytes(b:&[u8]) { let mut o=0; while o<b.len() { let n=unsafe{syscall3(SYS_WRITE,1,b.as_ptr().add(o) as u64,(b.len()-o) as u64)}; if n<=0{break;} o+=n as usize; } }
fn write_str(s:&str){write_bytes(s.as_bytes());}
fn print_i64(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}write_bytes(&b[..n]);}
fn field(name:&str,v:i64){write_str(name);write_str("=");print_i64(v);write_str("\n");}
fn getresgid(a:*mut u32,b:*mut u32,c:*mut u32)->i64{unsafe{syscall3(SYS_GETRESGID,a as u64,b as u64,c as u64)}}
fn ptr_add(p:*mut u32,i:usize)->*mut u32{unsafe{p.add(i)}}
fn show(tag:&str,rc:i64){let mut v=[0u32;3];let grc=getresgid(v.as_mut_ptr(),ptr_add(v.as_mut_ptr(),1),ptr_add(v.as_mut_ptr(),2));write_str(tag);write_str("_RC=");print_i64(rc);write_str("\n");write_str(tag);write_str("_GETRC=");print_i64(grc);write_str("\n");write_str(tag);write_str("_R=");print_i64(v[0] as i64);write_str("\n");write_str(tag);write_str("_E=");print_i64(v[1] as i64);write_str("\n");write_str(tag);write_str("_S=");print_i64(v[2] as i64);write_str("\n");write_str(tag);write_str("_F=");print_i64(unsafe{syscall1(SYS_SETFSGID,999999)});write_str("\n");write_str(tag);write_str("_GID=");print_i64(unsafe{syscall1(SYS_GETGID,0)});write_str("\n");write_str(tag);write_str("_EGID=");print_i64(unsafe{syscall1(SYS_GETEGID,0)});write_str("\n");}
fn shutdown()->!{unsafe{syscall1(SYS_IOPL,3);}unsafe{syscall6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle] pub extern "C" fn _start()->!{
 write_str("SO-SETREGID:start\n");
 field("SETREGID_ROOT",unsafe{syscall2(SYS_SETREGID,100,200)});
 field("SETREGID_SAVED_ROOT",unsafe{syscall2(SYS_SETREGID,u32::MAX as u64,300)});
 field("SETUID_DROP",unsafe{syscall1(SYS_SETUID,1000)});
 show("SAVED",unsafe{syscall2(SYS_SETREGID,u32::MAX as u64,300)});
 show("REAL",unsafe{syscall2(SYS_SETREGID,100,u32::MAX as u64)});
 show("RDENIED",unsafe{syscall2(SYS_SETREGID,200,u32::MAX as u64)});
 show("EDENIED",unsafe{syscall2(SYS_SETREGID,u32::MAX as u64,400)});
 show("SAVED_PRESERVE",unsafe{syscall2(SYS_SETREGID,u32::MAX as u64,100)});
 show("SAVED_REAL_DENIED",unsafe{syscall2(SYS_SETREGID,300,u32::MAX as u64)});
 show("ATOMIC_DENIED",unsafe{syscall2(SYS_SETREGID,100,200)});
 show("NOOP",unsafe{syscall2(SYS_SETREGID,u32::MAX as u64,u32::MAX as u64)});
 write_str("SO-SETREGID:done\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
