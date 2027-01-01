#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE:u64=1;
const SYS_RT_SIGPROCMASK:u64=14;
const SYS_KILL:u64=62;
const SYS_RT_SIGPENDING:u64=127;
const SYS_REBOOT:u64=169;
const SYS_IOPL:u64=172;
const RESTART:u64=0x4321fedc;
#[inline(never)]unsafe fn sc1(n:u64,a:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc2(n:u64,a:u64,b:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc3(n:u64,a:u64,b:u64,c:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc4(n:u64,a:u64,b:u64,c:u64,d:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,lateout("rcx")_,lateout("r11")_,options(nostack));r}
#[inline(never)]unsafe fn sc6(n:u64,a:u64,b:u64,c:u64,d:u64,e:u64,f:u64)->i64{let r:i64;asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack));r}
fn wb(b:&[u8]){let mut o=0;while o<b.len(){let n=unsafe{sc3(SYS_WRITE,1,b.as_ptr().add(o)as u64,(b.len()-o)as u64)};if n<=0{break;}o+=n as usize;}}
fn ws(s:&str){wb(s.as_bytes());}
fn pi(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}wb(&b[..n]);}
fn fu(mut v:u64){let mut b=[0u8;32];let mut n=0;let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}wb(&b[..n]);}
fn field(n:&str,v:i64){ws(n);ws("=");pi(v);ws("\n");}
fn ufield(n:&str,v:u64){ws(n);ws("=");fu(v);ws("\n");}
fn shutdown()->!{unsafe{sc1(SYS_IOPL,3);}unsafe{sc6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
fn pm(how:i32,new:*const u8,old:*mut u8,size:u64)->i64{unsafe{sc4(SYS_RT_SIGPROCMASK,how as i64 as u64,new as u64,old as u64,size)}}
fn pend(out:*mut u8,size:u64)->i64{unsafe{sc2(SYS_RT_SIGPENDING,out as u64,size)}}
fn bit(sig:u32)->u64{1u64<<(sig-1)}
#[no_mangle]pub extern "C" fn _start()->!{
    ws("SIGNAL_MASKS:start\n");
    let mut old=u64::MAX;
    field("QUERY_INITIAL_RC",pm(99,core::ptr::null(),&mut old as *mut u64 as *mut u8,8));ufield("QUERY_INITIAL_OLD",old);
    let mut set=bit(9)|bit(19)|bit(10)|bit(12)|bit(40)|bit(64);old=u64::MAX;
    field("SET_INITIAL_RC",pm(2,&set as *const u64 as *const u8,&mut old as *mut u64 as *mut u8,8));ufield("SET_INITIAL_OLD",old);
    old=u64::MAX;field("QUERY_SET_RC",pm(99,core::ptr::null(),&mut old as *mut u64 as *mut u8,8));ufield("QUERY_SET_OLD",old);
    set=bit(11)|bit(10);old=u64::MAX;field("BLOCK_RC",pm(0,&set as *const u64 as *const u8,&mut old as *mut u64 as *mut u8,8));ufield("BLOCK_OLD",old);
    set=bit(10);old=u64::MAX;field("UNBLOCK_RC",pm(1,&set as *const u64 as *const u8,&mut old as *mut u64 as *mut u8,8));ufield("UNBLOCK_OLD",old);
    set=bit(13);old=0x1111111111111111;field("BAD_HOW_RC",pm(77,&set as *const u64 as *const u8,&mut old as *mut u64 as *mut u8,8));ufield("BAD_HOW_OLD",old);
    old=u64::MAX;field("BAD_HOW_NULL_RC",pm(77,core::ptr::null(),&mut old as *mut u64 as *mut u8,8));ufield("BAD_HOW_NULL_OLD",old);
    old=0x2222222222222222;field("BAD_NEW_RC",pm(2,1 as *const u8,&mut old as *mut u64 as *mut u8,8));ufield("BAD_NEW_OLD",old);
    set=bit(14);field("BAD_OLD_RC",pm(2,&set as *const u64 as *const u8,1 as *mut u8,8));
    old=u64::MAX;field("QUERY_AFTER_BAD_OLD_RC",pm(99,core::ptr::null(),&mut old as *mut u64 as *mut u8,8));ufield("QUERY_AFTER_BAD_OLD",old);
    set=bit(15);old=0x3333333333333333;field("BAD_SIZE7_RC",pm(2,&set as *const u64 as *const u8,&mut old as *mut u64 as *mut u8,7));ufield("BAD_SIZE7_OLD",old);
    field("BAD_SIZE9_RC",pm(2,&set as *const u64 as *const u8,&mut old as *mut u64 as *mut u8,9));ufield("BAD_SIZE9_OLD",old);
    let mut out=[0xaau8;8];
    field("PEND_ZERO_RC",pend(out.as_mut_ptr(),0));ufield("PEND_ZERO_OUT",u64::from_le_bytes(out));
    field("PEND_ZERO_BAD_RC",pend(1 as *mut u8,0));
    out=[0xaau8;8];field("PEND_ONE_RC",pend(out.as_mut_ptr(),1));ufield("PEND_ONE_OUT",u64::from_le_bytes(out));
    out=[0xaau8;8];field("PEND_SEVEN_RC",pend(out.as_mut_ptr(),7));ufield("PEND_SEVEN_OUT",u64::from_le_bytes(out));
    out=[0xaau8;8];field("PEND_EIGHT_RC",pend(out.as_mut_ptr(),8));ufield("PEND_EIGHT_OUT",u64::from_le_bytes(out));
    out=[0xaau8;8];field("PEND_NINE_RC",pend(out.as_mut_ptr(),9));ufield("PEND_NINE_OUT",u64::from_le_bytes(out));
    field("PEND_NULL_ONE_RC",pend(core::ptr::null_mut(),1));field("PEND_NULL_ZERO_RC",pend(core::ptr::null_mut(),0));field("PEND_BAD_ONE_RC",pend(1 as *mut u8,1));
    // A self-directed blocked signal is a separate producer obligation.  Keep
    // it blocked so the reference does not deliver it during this probe.
    set=bit(10);field("BLOCK_USR1_RC",pm(0,&set as *const u64 as *const u8,core::ptr::null_mut(),8));
    field("KILL_USR1_RC",unsafe{sc2(SYS_KILL,1,10)});
    out=[0xaau8;8];field("PEND_AFTER_KILL_RC",pend(out.as_mut_ptr(),8));ufield("PEND_AFTER_KILL_OUT",u64::from_le_bytes(out));
    ws("SIGNAL_MASKS:done\n");ws("FERRINUX-INIT: done, requesting orderly shutdown\n");shutdown()
}
#[panic_handler]fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
