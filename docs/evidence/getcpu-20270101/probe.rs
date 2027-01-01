#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE:u64=1;
const SYS_GETCPU:u64=309;
const SYS_REBOOT:u64=169;
const SYS_IOPL:u64=172;
const RESTART:u64=0x4321fedc;
#[inline(never)]unsafe fn sc1(n:u64,a:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc3(n:u64,a:u64,b:u64,c:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack));r}
fn wb(b:&[u8]){let mut o=0;while o<b.len(){let n=unsafe{sc3(SYS_WRITE,1,b.as_ptr().add(o)as u64,(b.len()-o)as u64)};if n<=0{break;}o+=n as usize;}}
fn ws(s:&str){wb(s.as_bytes());}
fn pi(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}wb(&b[..n]);}
fn field(n:&str,v:i64){ws(n);ws("=");pi(v);ws("\n");}
fn gc(cpu:*mut u32,node:*mut u32,unused:u64)->i64{unsafe{sc3(SYS_GETCPU,cpu as u64,node as u64,unused)}}
fn shutdown()->!{unsafe{sc1(SYS_IOPL,3);}unsafe{sc6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle]pub extern "C" fn _start()->!{
 ws("GETCPU:start\n");
 let mut cpu=u32::MAX;let mut node=u32::MAX;let rc=gc(&mut cpu,&mut node,0);field("BASIC_RC",rc);field("BASIC_CPU",cpu as i64);field("BASIC_NODE",node as i64);
 let rc=gc(core::ptr::null_mut(),core::ptr::null_mut(),0);field("NULL_RC",rc);
 cpu=u32::MAX;node=u32::MAX;let rc=gc(1 as *mut u32,&mut node,0);field("BAD_CPU_RC",rc);field("BAD_CPU_VALUE",cpu as i64);field("BAD_CPU_NODE",node as i64);
 cpu=u32::MAX;node=u32::MAX;let rc=gc(&mut cpu,1 as *mut u32,0);field("BAD_NODE_RC",rc);field("BAD_NODE_CPU",cpu as i64);field("BAD_NODE_VALUE",node as i64);
 cpu=u32::MAX;node=u32::MAX;let rc=gc(1 as *mut u32,1 as *mut u32,0);field("BOTH_BAD_RC",rc);field("BOTH_BAD_CPU",cpu as i64);field("BOTH_BAD_NODE",node as i64);
 cpu=u32::MAX;node=u32::MAX;let rc=gc(&mut cpu,&mut node,0xdeadbeef);field("UNUSED_RC",rc);field("UNUSED_CPU",cpu as i64);field("UNUSED_NODE",node as i64);
 ws("GETCPU:done\n");ws("FERRINUX-INIT: done, requesting orderly shutdown\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
