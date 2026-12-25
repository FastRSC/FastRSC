//! A fatal signal's report (SIGSEGV, SIGBUS, SIGILL, SIGFPE, SIGABRT: unsafe code, a C library, a stack overflow, an
//! allocation that failed). The handler runs on the thread's alternate stack and only makes system calls a signal
//! handler may: it writes `fatal-<pid>.txt` beside the crash reports (the signal, the faulting address, the thread,
//! the clocks, the executable's build id and bias, and the thread's frame-pointer stack as addresses) and
//! `fatal-<pid>.frec` (every thread's rings as they are, an uncompressed chunk that `fastrsc-frec` reads), then hands
//! the signal on: to the handler that was there before (the standard library's, which names a stack overflow), else
//! to the default action, which dumps core. `fastrsc-frec fatal <txt>` symbolizes the stack.

use std::ffi::CString;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

const SIGNALS: [libc::c_int; 5] = [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE, libc::SIGABRT];

struct Installed {
    text: CString,
    rings: CString,
    /// The chunk's opening fields but the clocks: pid, note, table, modules, as [`crate::chunk`] encodes them.
    head: Vec<u8>,
    exe: Vec<u8>,
    before: [libc::sigaction; 5],
}

static INSTALLED: OnceLock<Installed> = OnceLock::new();
static REPORTING: AtomicBool = AtomicBool::new(false);

/// The report's buffers, off the alternate stack, which is a few kilobytes and holds the kernel's signal frame too.
/// Only the thread that set [`REPORTING`] touches them.
struct Scratch(std::cell::UnsafeCell<([u8; 4096], [u64; crate::stacks::DEPTH])>);
// SAFETY: one thread at a time, by REPORTING.
unsafe impl Sync for Scratch {}
static SCRATCH: Scratch = Scratch(std::cell::UnsafeCell::new(([0; 4096], [0; crate::stacks::DEPTH])));

/// The handlers installed, the reports to go in `dir`. Once a process.
pub fn install(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let pid = std::process::id();
    let text =
        CString::new(dir.join(format!("fatal-{pid}.txt")).to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    let rings =
        CString::new(dir.join(format!("fatal-{pid}.frec")).to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    let modules = crate::symbols::modules_text();
    let exe = crate::symbols::parse_modules(modules)
        .first()
        .map(|m| format!("exe: {}\nbuild-id: {}\nbias: 0x{:x}\n", m.path.display(), m.build_id, m.bias))
        .unwrap_or_default()
        .into_bytes();
    let mut head = Vec::new();
    head.extend_from_slice(&pid.to_le_bytes());
    for s in ["fatal", &crate::schema::text(), modules] {
        head.extend_from_slice(&(s.len() as u32).to_le_bytes());
        head.extend_from_slice(s.as_bytes());
    }
    crate::clock::calibrate();
    // SAFETY: zeroed sigactions, filled by sigaction with the handlers there now, which nothing changes.
    let mut before: [libc::sigaction; 5] = unsafe { std::mem::zeroed() };
    for (i, sig) in SIGNALS.iter().enumerate() {
        // SAFETY: a read of the action, nothing changed.
        unsafe { libc::sigaction(*sig, std::ptr::null(), &mut before[i]) };
    }
    if INSTALLED.set(Installed { text, rings, head, exe, before }).is_err() {
        return Ok(());
    }
    for sig in SIGNALS {
        // SAFETY: our handler, which only makes async-signal-safe calls.
        unsafe {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = handler as *const () as usize;
            sa.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            libc::sigemptyset(&mut sa.sa_mask);
            libc::sigaction(sig, &sa, std::ptr::null_mut());
        }
    }
    Ok(())
}

/// A buffer on the handler's stack, written out whole.
struct Out {
    fd: libc::c_int,
    buf: [u8; 512],
    len: usize,
}

impl Out {
    fn bytes(&mut self, b: &[u8]) {
        for &c in b {
            if self.len == self.buf.len() {
                self.flush();
            }
            self.buf[self.len] = c;
            self.len += 1;
        }
    }
    fn dec(&mut self, mut v: u64) {
        let mut d = [0u8; 20];
        let mut i = d.len();
        loop {
            i -= 1;
            d[i] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        self.bytes(&d[i..]);
    }
    fn hex(&mut self, v: u64) {
        self.bytes(b"0x");
        let mut started = false;
        for k in (0..16).rev() {
            let n = ((v >> (k * 4)) & 0xf) as u8;
            if n != 0 || started || k == 0 {
                started = true;
                self.bytes(&[if n < 10 { b'0' + n } else { b'a' + n - 10 }]);
            }
        }
    }
    fn flush(&mut self) {
        let mut at = 0;
        while at < self.len {
            // SAFETY: writing our own buffer to our own descriptor.
            let n = unsafe { libc::write(self.fd, self.buf[at..self.len].as_ptr().cast(), self.len - at) };
            if n <= 0 {
                break;
            }
            at += n as usize;
        }
        self.len = 0;
    }
}

fn open(path: &CString) -> libc::c_int {
    // SAFETY: a NUL-terminated path.
    unsafe { libc::open(path.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC | libc::O_CLOEXEC, 0o600) }
}

fn name(sig: libc::c_int) -> &'static [u8] {
    match sig {
        libc::SIGSEGV => b"SIGSEGV",
        libc::SIGBUS => b"SIGBUS",
        libc::SIGILL => b"SIGILL",
        libc::SIGFPE => b"SIGFPE",
        libc::SIGABRT => b"SIGABRT",
        _ => b"?",
    }
}

extern "C" fn handler(sig: libc::c_int, info: *mut libc::siginfo_t, ctx: *mut libc::c_void) {
    let Some(i) = INSTALLED.get() else { return };
    if !REPORTING.swap(true, Ordering::SeqCst) {
        report(i, sig, info, ctx);
    }
    hand_on(i, sig, info, ctx);
}

fn report(i: &Installed, sig: libc::c_int, info: *mut libc::siginfo_t, ctx: *mut libc::c_void) {
    let fd = open(&i.text);
    if fd < 0 {
        return;
    }
    let mut o = Out { fd, buf: [0; 512], len: 0 };
    let c = crate::clock::calibration_now();
    o.bytes(b"fastrsc fatal signal\nsignal: ");
    o.dec(sig as u64);
    o.bytes(b" ");
    o.bytes(name(sig));
    o.bytes(b"\naddress: ");
    // SAFETY: the kernel's siginfo for this signal.
    o.hex(if info.is_null() { 0 } else { unsafe { (*info).si_addr() as u64 } });
    o.bytes(b"\npid: ");
    o.dec(u64::from(std::process::id()));
    o.bytes(b"\ntid: ");
    // SAFETY: gettid has no preconditions.
    o.dec(unsafe { libc::gettid() } as u64);
    o.bytes(b"\nthread: ");
    let mut comm = [0u8; 32];
    let path = b"/proc/thread-self/comm\0";
    // SAFETY: a NUL-terminated path; reading into our own buffer.
    unsafe {
        let f = libc::open(path.as_ptr().cast(), libc::O_RDONLY | libc::O_CLOEXEC);
        if f >= 0 {
            let n = libc::read(f, comm.as_mut_ptr().cast(), comm.len());
            libc::close(f);
            if n > 0 {
                let n = n as usize;
                o.bytes(&comm[..n.saturating_sub(1)]);
            }
        }
    }
    o.bytes(b"\nwall_ns: ");
    o.dec(c.real_ns as u64);
    o.bytes(b"\n");
    o.bytes(&i.exe);
    o.bytes(b"stack:\n");
    #[cfg(target_arch = "x86_64")]
    {
        // SAFETY: the kernel's ucontext for this handler.
        let (ip, fp, sp) = unsafe {
            let uc = &*ctx.cast::<libc::ucontext_t>();
            let g = &uc.uc_mcontext.gregs;
            (g[libc::REG_RIP as usize] as u64, g[libc::REG_RBP as usize] as u64, g[libc::REG_RSP as usize] as u64)
        };
        // SAFETY: this thread set REPORTING, so it alone has the scratch.
        let (maps, frames) = unsafe { &mut *SCRATCH.0.get() };
        o.flush();
        let n = match mapping_of(sp, maps) {
            // SAFETY: the mapping holds the stack pointer, so it is the thread's stack, readable.
            Some((lo, hi)) => unsafe { crate::stacks::walk(ip, fp, sp.max(lo), hi, frames) },
            None => {
                frames[0] = ip;
                1
            }
        };
        for f in &frames[..n] {
            o.bytes(b"  ");
            o.hex(*f);
            o.bytes(b"\n");
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = ctx;
    o.flush();
    // SAFETY: our own descriptor.
    unsafe { libc::close(fd) };
    rings(i, c);
}

/// The mapping of `/proc/self/maps` that holds `sp`, read with system calls alone.
fn mapping_of(sp: u64, buf: &mut [u8; 4096]) -> Option<(u64, u64)> {
    let path = b"/proc/self/maps\0";
    // SAFETY: a NUL-terminated path.
    let f = unsafe { libc::open(path.as_ptr().cast(), libc::O_RDONLY | libc::O_CLOEXEC) };
    if f < 0 {
        return None;
    }
    let mut line = [0u8; 64];
    let (mut len, mut skipping, mut found) = (0usize, false, None);
    'read: loop {
        // SAFETY: reading into our own buffer.
        let n = unsafe { libc::read(f, buf.as_mut_ptr().cast(), buf.len()) };
        if n <= 0 {
            break;
        }
        for &c in &buf[..n as usize] {
            if c == b'\n' {
                if let Some((lo, hi)) = range(&line[..len])
                    && (lo..hi).contains(&sp)
                {
                    found = Some((lo, hi));
                    break 'read;
                }
                len = 0;
                skipping = false;
            } else if !skipping {
                if c == b' ' || len == line.len() {
                    skipping = true;
                } else {
                    line[len] = c;
                    len += 1;
                }
            }
        }
    }
    // SAFETY: our own descriptor.
    unsafe { libc::close(f) };
    found
}

/// `lo-hi` in hex.
fn range(b: &[u8]) -> Option<(u64, u64)> {
    let dash = b.iter().position(|&c| c == b'-')?;
    let hex = |s: &[u8]| -> Option<u64> {
        let mut v = 0u64;
        for &c in s {
            v = v.checked_mul(16)? + (c as char).to_digit(16)? as u64;
        }
        Some(v)
    };
    Some((hex(&b[..dash])?, hex(&b[dash + 1..])?))
}

/// Every registered thread's rings as an uncompressed chunk.
fn rings(i: &Installed, c: crate::clock::Calibration) {
    let fd = open(&i.rings);
    if fd < 0 {
        return;
    }
    let mut o = Out { fd, buf: [0; 512], len: 0 };
    // The payload's length is written last, at its place, once known.
    o.bytes(crate::chunk::MAGIC);
    o.bytes(b"U");
    o.bytes(&0u64.to_le_bytes());
    let mut len: u64 = 0;
    let mut put = |o: &mut Out, b: &[u8]| {
        o.bytes(b);
        len += b.len() as u64;
    };
    put(&mut o, &crate::chunk::VERSION.to_le_bytes());
    put(&mut o, &c.stamp.to_le_bytes());
    put(&mut o, &c.mono_ns.to_le_bytes());
    put(&mut o, &c.real_ns.to_le_bytes());
    put(&mut o, &c.per_ns.to_bits().to_le_bytes());
    put(&mut o, &i.head);
    let live: usize = crate::recorder::RAW.iter().filter(|p| !p.load(Ordering::Acquire).is_null()).count();
    put(&mut o, &(2 * live as u32).to_le_bytes());
    for p in &crate::recorder::RAW {
        let t = p.load(Ordering::Acquire);
        if t.is_null() {
            continue;
        }
        // SAFETY: a registered thread's rings, kept a minute past the thread's end before they are let go.
        let t = unsafe { &*t };
        for (detail, ring) in [(0u8, &t.always), (1u8, &t.detail)] {
            put(&mut o, &t.tid.to_le_bytes());
            for s in [t.name.as_bytes(), t.class.as_bytes()] {
                put(&mut o, &(s.len() as u32).to_le_bytes());
                put(&mut o, s);
            }
            put(&mut o, &[detail]);
            // The words as they lie, oldest first from the head on; the reader resumes on an event.
            let head = ring.head();
            let cap = ring.capacity();
            let from = ring.oldest_event();
            put(&mut o, &0u64.to_le_bytes());
            put(&mut o, &((head - from) as u32).to_le_bytes());
            let raw = ring.raw();
            for p in from..head {
                put(&mut o, &raw[(p % cap) as usize].load(Ordering::Relaxed).to_le_bytes());
            }
        }
    }
    o.flush();
    // SAFETY: our own descriptor; the length after the type byte.
    unsafe {
        libc::pwrite(fd, len.to_le_bytes().as_ptr().cast(), 8, 5);
        libc::close(fd);
    }
}

fn hand_on(i: &Installed, sig: libc::c_int, info: *mut libc::siginfo_t, ctx: *mut libc::c_void) {
    let Some(at) = SIGNALS.iter().position(|&s| s == sig) else { return };
    let before = &i.before[at];
    let h = before.sa_sigaction;
    if h != libc::SIG_DFL && h != libc::SIG_IGN {
        if before.sa_flags & libc::SA_SIGINFO != 0 {
            // SAFETY: the handler that was installed for this signal, called as it was installed to be.
            let f: extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void) =
                unsafe { std::mem::transmute(h) };
            f(sig, info, ctx);
        } else {
            // SAFETY: as above.
            let f: extern "C" fn(libc::c_int) = unsafe { std::mem::transmute(h) };
            f(sig);
        }
        // A fault returned from comes back at once, under what that handler left; a signal sent by a process
        // (`kill -SEGV`, si_code 0 or below) does not, and gets the default action below.
        // SAFETY: the kernel's siginfo for this signal.
        if info.is_null() || unsafe { (*info).si_code } > 0 {
            return;
        }
    }
    // SAFETY: the default action back, and the signal raised again for it: a core dump.
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = libc::SIG_DFL;
        libc::sigaction(sig, &sa, std::ptr::null_mut());
        libc::raise(sig);
    }
}
