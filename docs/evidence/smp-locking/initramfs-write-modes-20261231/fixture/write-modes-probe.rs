#![no_std]
#![no_main]
use core::arch::asm;
const SYS_READ: u64 = 0;
const SYS_WRITE: u64 = 1;
const SYS_OPEN: u64 = 2;
const SYS_CLOSE: u64 = 3;
const SYS_STAT: u64 = 4;
const SYS_IOPL: u64 = 172;
const SYS_REBOOT: u64 = 169;
const RESTART: u64 = 0x4321fedc;
#[repr(C)]
struct Stat { dev:u64, ino:u64, nlink:u64, mode:u32, uid:u32, gid:u32, pad0:u32, rdev:u64, size:i64, blksize:i64, blocks:i64, atim:[u64;2], mtim:[u64;2], ctim:[u64;2], reserved:[u64;3] }
impl Stat { const fn new() -> Self { Self { dev:0,ino:0,nlink:0,mode:0,uid:0,gid:0,pad0:0,rdev:0,size:0,blksize:0,blocks:0,atim:[0;2],mtim:[0;2],ctim:[0;2],reserved:[0;3] } } }
#[inline(never)]
unsafe fn sc3(n: u64, a: u64, b: u64, c: u64) -> i64 {
    let r: i64;
    asm!("syscall", inlateout("rax") n as i64 => r, in("rdi") a, in("rsi") b, in("rdx") c, lateout("rcx") _, lateout("r11") _, options(nostack));
    r
}
fn wb(bytes: &[u8]) { let mut o=0; while o<bytes.len() { let n=unsafe{sc3(SYS_WRITE,1,bytes.as_ptr().add(o) as u64,(bytes.len()-o) as u64)}; if n<=0 {break;} o+=n as usize; } }
fn ws(s: &str) { wb(s.as_bytes()); }
fn pi(mut v: i64) { let mut b=[0u8;32]; let mut n=0; if v<0 {b[0]=b'-';n=1;v=-v;} let mut d=[0u8;24]; let mut k=0; loop {d[k]=b'0'+(v%10) as u8;k+=1;v/=10;if v==0{break;}} while k!=0{k-=1;b[n]=d[k];n+=1;} wb(&b[..n]); }
fn shutdown() -> ! { unsafe{sc3(SYS_IOPL,3,0,0);} unsafe{sc3(SYS_REBOOT,0xfee1dead,0x28121969,RESTART);} loop{unsafe{asm!("cli","hlt",options(noreturn));}} }
fn open(path: &'static [u8], flags: u64) -> i64 { unsafe{sc3(SYS_OPEN,path.as_ptr() as u64,flags,0)} }
fn close(fd: i64) { if fd>=0 {unsafe{sc3(SYS_CLOSE,fd as u64,0,0);}} }
fn result(label: &str, value: i64) { ws(label); pi(value); ws("\n"); }
fn show_read(path: &'static [u8]) {
    let fd=open(path,0); result("READ_OPEN:",fd);
    if fd>=0 { let mut b=[0u8;32]; let n=unsafe{sc3(SYS_READ,fd as u64,b.as_mut_ptr() as u64,32)}; result("READ:",n); if n>0 {wb(&b[..n as usize]);} ws("\n"); }
    close(fd);
}
fn show_size(path: &'static [u8]) { let mut st=Stat::new(); let rc=unsafe{sc3(SYS_STAT,path.as_ptr() as u64,&mut st as *mut Stat as u64,0)}; result("STAT_RC:",rc); if rc==0 {result("SIZE:",st.size);} }
#[no_mangle]
pub extern "C" fn _start() -> ! {
    let a=b"/a\0"; let b=b"/b\0"; let c=b"/c\0"; let d=b"/d\0"; let e=b"/e\0";
    let fd=open(a,2); result("A_OPEN_RDWR:",fd); let n=unsafe{sc3(SYS_WRITE,fd as u64,b"XY".as_ptr() as u64,2)}; result("A_WRITE:",n); close(fd); show_read(a); show_size(a);
    let fd=open(b,1|0x400); result("B_OPEN_APPEND:",fd); let n=unsafe{sc3(SYS_WRITE,fd as u64,b"Z".as_ptr() as u64,1)}; result("B_WRITE:",n); close(fd); show_read(b); show_size(b);
    let fd=open(c,2|0x200); result("C_OPEN_TRUNC:",fd); let n=unsafe{sc3(SYS_WRITE,fd as u64,b"Q".as_ptr() as u64,1)}; result("C_WRITE:",n); close(fd); show_read(c); show_size(c);
    let fd=open(d,0); result("D_OPEN_RDONLY:",fd); let n=unsafe{sc3(SYS_WRITE,fd as u64,b"X".as_ptr() as u64,1)}; result("D_WRITE_RDONLY:",n); close(fd); show_read(d);
    let fd=open(e,0x200); result("E_OPEN_RDONLY_TRUNC:",fd); close(fd); show_size(e); show_read(e);
    let f=b"/f\0"; let fd=open(f,3); result("F_OPEN_MODE3:",fd); let n=unsafe{sc3(SYS_WRITE,fd as u64,b"M".as_ptr() as u64,1)}; result("F_WRITE_MODE3:",n); close(fd); show_read(f); show_size(f);
    let n=unsafe{sc3(SYS_WRITE,99,b"X".as_ptr() as u64,1)}; result("BAD_FD_WRITE:",n);
    ws("FERRINUX-INIT: done, requesting orderly shutdown\n"); shutdown()
}
#[no_mangle]
extern "C" fn memset(dest: *mut u8, value: i32, count: usize) -> *mut u8 { let mut i=0; while i<count {unsafe{*dest.add(i)=value as u8;}i+=1;} dest }
#[no_mangle]
extern "C" fn rust_eh_personality() {}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { shutdown() }
