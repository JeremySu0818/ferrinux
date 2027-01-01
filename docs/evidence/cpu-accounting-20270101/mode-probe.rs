#![no_std]
#![no_main]
use core::arch::asm;
const SYS_WRITE: u64 = 1;
const SYS_CLOCK_GETTIME: u64 = 228;
const SYS_CLOCK_NANOSLEEP: u64 = 230;
const SYS_REBOOT: u64 = 169;
const SYS_IOPL: u64 = 172;
const RESTART: u64 = 0x4321fedc;
#[inline(never)]
unsafe fn sc1(n: u64, a: u64) -> i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
#[inline(never)]
unsafe fn sc3(n: u64, a: u64, b: u64, c: u64) -> i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
#[inline(never)]
unsafe fn sc6(n: u64, a: u64, b: u64, c: u64, d: u64, e: u64, f: u64) -> i64 { let r:i64; asm!("syscall",inlateout("rax")n as i64=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack)); r }
#[inline(never)]
unsafe fn rdtsc() -> u64 { let lo:u32; let hi:u32; asm!("rdtsc",out("eax")lo,out("edx")hi,options(nostack)); ((hi as u64)<<32)|(lo as u64) }
fn wb(b:&[u8]) { let mut o=0; while o<b.len(){let n=unsafe{sc3(SYS_WRITE,1,b.as_ptr().add(o)as u64,(b.len()-o)as u64)};if n<=0{break;}o+=n as usize;} }
fn ws(s:&str){wb(s.as_bytes());}
fn pi(mut v:i64){let mut b=[0u8;32];let mut n=0;if v<0{b[0]=b'-';n=1;v=-v;}let mut d=[0u8;24];let mut k=0;loop{d[k]=b'0'+(v%10)as u8;k+=1;v/=10;if v==0{break;}}while k!=0{k-=1;b[n]=d[k];n+=1;}wb(&b[..n]);}
fn field(n:&str,v:i64){ws(n);ws("=");pi(v);ws("\n");}
fn cg(clock:i32,tp:*mut i64)->i64{unsafe{sc3(SYS_CLOCK_GETTIME,clock as u64,tp as u64,0)}}
fn cn(clock:i32,flags:u64,req:*const i64)->i64{unsafe{sc6(SYS_CLOCK_NANOSLEEP,clock as u64,flags,req as u64,0,0,0)}}
fn shutdown()->!{unsafe{sc1(SYS_IOPL,3);}unsafe{sc6(SYS_REBOOT,0xfee1dead,0x28121969,RESTART,0,0,0);}loop{unsafe{asm!("cli","hlt",options(noreturn));}}}
#[no_mangle]
pub extern "C" fn _start()->!{
    ws("CPU_MODE:start\n");
    let mut before=[-1i64;2];let before_rc=cg(-7,before.as_mut_ptr());field("VIRT_BEFORE_RC",before_rc);
    let start=unsafe{rdtsc()};
    loop{unsafe{asm!("pause",options(nomem,nostack));}let now=unsafe{rdtsc()};if now.wrapping_sub(start)>=40_000_000{break;}}
    let mut busy=[-1i64;2];let busy_rc=cg(-7,busy.as_mut_ptr());field("VIRT_BUSY_RC",busy_rc);
    let mut mono=[-1i64;2];let mono_rc=cg(1,mono.as_mut_ptr());field("MONO_RC",mono_rc);
    if mono_rc==0{let total=mono[0]as i128*1_000_000_000+mono[1]as i128+5_000_000;let deadline=[(total/1_000_000_000)as i64,(total%1_000_000_000)as i64];let rc=cn(1,1,deadline.as_ptr());field("SLEEP_RC",rc);}else{field("SLEEP_RC",-999);}
    let mut after=[-1i64;2];let after_rc=cg(-7,after.as_mut_ptr());field("VIRT_AFTER_RC",after_rc);
    field("VIRT_BEFORE_SEC",before[0]);field("VIRT_BEFORE_NSEC",before[1]);field("VIRT_BUSY_SEC",busy[0]);field("VIRT_BUSY_NSEC",busy[1]);field("VIRT_AFTER_SEC",after[0]);field("VIRT_AFTER_NSEC",after[1]);
    ws("CPU_MODE:done\n");ws("FERRINUX-INIT: done, requesting orderly shutdown\n");shutdown()
}
#[no_mangle]
extern "C" fn rust_eh_personality() {}
#[panic_handler]
fn panic(_:&core::panic::PanicInfo)->!{shutdown()}
