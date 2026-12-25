//! `fastrsc.server.audit.AuditLog`'s disk half ([`crate::audit::audit_log`] is the game thread's): a writer thread
//! of the log's own, which writes each flush in order, so the game thread never waits on the disk. Past [`HELD`]
//! bytes handed and not yet written, a flush waits for the writer. A second thread syncs the file once a second and
//! compresses the files of past hours, [`SLICE`] bytes of them a second, one world's slice at a time in a process:
//! every world's hour ends at once, and a whole hour's file compressed at once is a second of a core's work. Nothing
//! here throws into the game: a file that cannot be written is logged and tried again.
//!
//! A compressed hour is gzip (RFC 1952), its members written by the log itself: Java's `GZIPOutputStream` header, a
//! raw deflate stream and its trailer. The deflate streams are flate2's, not the JDK's zlib's, so a file this writes
//! inflates to the same bytes as Java's and is not the same bytes compressed.

use crate::audit::audit_log::AuditFile;
use crate::persist::character_store::AuditBarrier;
use fastrsc_java::io as java_io;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// The bytes handed to the writer and not yet written past which a flush waits: hours of a busy world's lines.
pub const HELD: i64 = 64 << 20;
/// The bytes of past hours' files compressed at each of the syncing thread's rounds, a second apart.
pub const SLICE: usize = 2 << 20;
const HOUR_MS: i64 = 3_600_000;
const ALERT_EVERY_MS: i64 = 60_000;
/// Held through a slice, so that the worlds of a process compress one at a time.
static SLICING: Mutex<()> = Mutex::new(());

/// A flush's lines, as handed to the writer: its number, its bytes, how many lines, and the wall clock it took.
struct Chunk {
    seq: i64,
    bytes: Vec<u8>,
    lines: i32,
    at: i64,
}

type Hook = Box<dyn Fn(&str) + Send + Sync>;

/// The writer's file and its hour.
struct Channel {
    file: Option<Arc<File>>,
    hour: i64,
}

/// A past hour's file part compressed: its `.gz.tmp` written as far as the file is read, from past the bytes its
/// `.gz` already holds; and how many it has read.
struct Compressing {
    file: PathBuf,
    input: File,
    out: Gz,
    held: u64,
    size: u64,
}

struct Inner {
    dir: PathBuf,
    stem: String,
    held: i64,
    log: Box<dyn Fn(&str) + Send + Sync>,
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
    /// The bytes handed and not yet written; a flush and a commit wait on `moved`.
    held_bytes: Mutex<i64>,
    moved: Condvar,
    handed: AtomicI64,
    written: AtomicI64,
    /// The flushes waiting for the writer; none is the stop.
    queue: Mutex<VecDeque<Option<Chunk>>>,
    queued: Condvar,
    channel: Mutex<Channel>,
    syncing: Mutex<Option<Arc<File>>>,
    dirty: AtomicBool,
    closed: AtomicBool,
    rotated: Mutex<VecDeque<PathBuf>>,
    compressing: Mutex<Option<Compressing>>,
    /// The bytes a round compresses; a test's own.
    slice: AtomicUsize,
    /// Called with each flush's number before it is written: a test's hold on the disk.
    writing: Mutex<Box<dyn Fn(i64) + Send + Sync>>,
    /// Called with the name of each step of a compression's end as it is reached: a test's kill at that point.
    step: Mutex<Hook>,
    alert_at: Mutex<i64>,
    lines: AtomicI64,
    bytes: AtomicI64,
    failures: AtomicI64,
    /// The syncing thread's sleep, which the stop ends.
    sleep: Mutex<()>,
    wake: Condvar,
}

/// The log's writer and syncing threads, over one world's files.
pub struct AuditWriter {
    inner: Arc<Inner>,
    writer: Mutex<Option<JoinHandle<()>>>,
    syncer: Mutex<Option<JoinHandle<()>>>,
}

impl AuditWriter {
    /// The writer of the world named `name` in `dir` (AuditLog.java:199-233): the files of earlier hours left
    /// uncompressed by a death queued for compression, the threads started.
    pub fn open(dir: &Path, name: &str, log: Box<dyn Fn(&str) + Send + Sync>) -> Arc<AuditWriter> {
        let stem = fastrsc_java::string::to_lower_case(fastrsc_java::string::trim(name)).replace(' ', "_");
        AuditWriter::start(dir, &stem, name, log, HELD, Box::new(wall_ms))
    }

    /// A writer of the files `<dir>/<stem>-*.audit`, its threads named for `name`, keeping up to `held` bytes handed
    /// and not yet written, its wall clock `clock`.
    pub fn start(
        dir: &Path,
        stem: &str,
        name: &str,
        log: Box<dyn Fn(&str) + Send + Sync>,
        held: i64,
        clock: Box<dyn Fn() -> i64 + Send + Sync>,
    ) -> Arc<AuditWriter> {
        let now = clock();
        let inner = Arc::new(Inner {
            dir: dir.to_path_buf(),
            stem: stem.to_string(),
            held,
            log,
            clock,
            held_bytes: Mutex::new(0),
            moved: Condvar::new(),
            handed: AtomicI64::new(0),
            written: AtomicI64::new(0),
            queue: Mutex::new(VecDeque::new()),
            queued: Condvar::new(),
            // The writer's hours start here and never go back, so it never opens a file queued below.
            channel: Mutex::new(Channel { file: None, hour: now / HOUR_MS }),
            syncing: Mutex::new(None),
            dirty: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            rotated: Mutex::new(VecDeque::new()),
            compressing: Mutex::new(None),
            slice: AtomicUsize::new(SLICE),
            writing: Mutex::new(Box::new(|_| {})),
            step: Mutex::new(Box::new(|_| {})),
            alert_at: Mutex::new(i64::MIN),
            lines: AtomicI64::new(0),
            bytes: AtomicI64::new(0),
            failures: AtomicI64::new(0),
            sleep: Mutex::new(()),
            wake: Condvar::new(),
        });
        if let Err(e) = inner.earlier(now) {
            inner.failed(&e.to_string());
        }
        let w = inner.clone();
        let writer = std::thread::Builder::new()
            .name(format!("{name} : audit log writer"))
            .spawn(move || w.write())
            .expect("the audit log's writer thread");
        let s = inner.clone();
        let syncer = std::thread::Builder::new()
            .name(format!("{name} : audit log"))
            .spawn(move || s.sync())
            .expect("the audit log's thread");
        Arc::new(AuditWriter { inner, writer: Mutex::new(Some(writer)), syncer: Mutex::new(Some(syncer)) })
    }

    /// The game thread's side of the log.
    pub fn file(self: &Arc<Self>) -> Box<dyn AuditFile> {
        Box::new(Handle(self.clone()))
    }

    /// What the store's commits wait on.
    pub fn barrier(self: &Arc<Self>) -> Arc<dyn AuditBarrier> {
        Arc::new(Handle(self.clone()))
    }

    /// Lines written so far.
    pub fn lines(&self) -> i64 {
        self.inner.lines.load(Ordering::SeqCst)
    }

    /// Bytes written so far, uncompressed.
    pub fn bytes(&self) -> i64 {
        self.inner.bytes.load(Ordering::SeqCst)
    }

    /// Flushes that could not be written, each of which lost its lines.
    pub fn failures(&self) -> i64 {
        self.inner.failures.load(Ordering::SeqCst)
    }

    /// The bytes each of the syncing thread's rounds compresses.
    pub fn set_slice(&self, bytes: usize) {
        self.inner.slice.store(bytes, Ordering::SeqCst);
    }

    /// Called on the writer thread with each flush's number before it is written.
    pub fn set_writing(&self, hook: Box<dyn Fn(i64) + Send + Sync>) {
        *lock(&self.inner.writing) = hook;
    }

    /// Called with the name of each step of a compression's end.
    pub fn set_step(&self, hook: Box<dyn Fn(&str) + Send + Sync>) {
        *lock(&self.inner.step) = hook;
    }

    /// One round of compression, as the syncing thread runs it each second.
    pub fn compress_slice(&self) {
        self.inner.compress_slice();
    }

    fn end(&self) {
        let inner = &self.inner;
        if let Some(writer) = lock(&self.writer).take() {
            lock(&inner.queue).push_back(None);
            inner.queued.notify_all();
            let _ = writer.join();
        }
        inner.closed.store(true, Ordering::SeqCst);
        if let Some(syncer) = lock(&self.syncer).take() {
            {
                let _sleeping = lock(&inner.sleep);
                inner.wake.notify_all();
            }
            let _ = syncer.join();
        }
        inner.dirty.store(true, Ordering::SeqCst);
        inner.sync_now();
        inner.drop_channel(&mut lock(&inner.channel));
    }
}

struct Handle(Arc<AuditWriter>);

impl AuditFile for Handle {
    fn now(&self) -> i64 {
        (self.0.inner.clock)()
    }

    fn hand(&self, bytes: Vec<u8>, lines: i32, at: i64) -> i64 {
        self.0.inner.hand(bytes, lines, at)
    }

    fn handed(&self) -> i64 {
        self.0.inner.handed.load(Ordering::SeqCst)
    }

    fn end(&self) {
        self.0.end();
    }
}

impl AuditBarrier for Handle {
    fn handed(&self) -> i64 {
        self.0.inner.handed.load(Ordering::SeqCst)
    }

    /// Returns once flush `seq` is with the operating system, or its write failed and was reported.
    fn await_written(&self, seq: i64) {
        let inner = &self.0.inner;
        if inner.written.load(Ordering::SeqCst) >= seq {
            return;
        }
        let mut held = lock(&inner.held_bytes);
        while inner.written.load(Ordering::SeqCst) < seq {
            held = inner.moved.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wall_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

impl Inner {
    fn file_name(&self, ms: i64) -> String {
        format!("{}-{}.audit", self.stem, crate::ops::instant::hour_stamp(ms))
    }

    /// The files of hours before `now`'s, from a run that died before it compressed them, queued oldest first.
    fn earlier(&self, now: i64) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir).map_err(on(&self.dir))?;
        let current = self.file_name(now);
        let prefix = format!("{}-", self.stem);
        let mut earlier: Vec<(String, PathBuf)> = Vec::new();
        for e in std::fs::read_dir(&self.dir).map_err(on(&self.dir))? {
            // `DirectoryStream`'s iterator throws what a read of the directory throws, wrapped.
            let e = e.map_err(|e| {
                std::io::Error::other(format!(
                    "java.nio.file.DirectoryIteratorException: {}",
                    java_io::io_exception(&e)
                ))
            })?;
            let name = e.file_name().to_string_lossy().into_owned();
            // A later hour's file, from a run whose clock was ahead, is written on when its hour comes.
            if name.starts_with(&prefix)
                && name.ends_with(".audit")
                && fastrsc_java::string::compare_to(&name, &current) < 0
            {
                earlier.push((name, e.path()));
            }
        }
        earlier.sort_by(|a, b| fastrsc_java::string::compare_to(&a.0, &b.0).cmp(&0));
        lock(&self.rotated).extend(earlier.into_iter().map(|(_, p)| p));
        Ok(())
    }

    fn hand(&self, bytes: Vec<u8>, lines: i32, at: i64) -> i64 {
        let seq = self.handed.load(Ordering::SeqCst) + 1;
        let c = Chunk { seq, bytes, lines, at };
        if self.closed.load(Ordering::SeqCst) {
            // The writer has stopped: written here, as the stop wrote the last of its own.
            self.write_chunks(&[c]);
            self.handed.store(seq, Ordering::SeqCst);
            self.progressed(seq, 0);
            return seq;
        }
        let n = c.bytes.len() as i64;
        let mut held = lock(&self.held_bytes);
        while *held > 0 && *held + n > self.held {
            held = self.moved.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
        *held += n;
        drop(held);
        self.handed.store(seq, Ordering::SeqCst);
        lock(&self.queue).push_back(Some(c));
        self.queued.notify_all();
        seq
    }

    /// The writer thread: each run of flushes the queue holds, written in order.
    fn write(&self) {
        loop {
            let mut run: Vec<Chunk> = Vec::new();
            let mut stop = false;
            {
                let mut q = lock(&self.queue);
                while q.is_empty() {
                    q = self.queued.wait(q).unwrap_or_else(PoisonError::into_inner);
                }
                for c in q.drain(..) {
                    match c {
                        Some(c) => run.push(c),
                        None => stop = true,
                    }
                }
            }
            if !run.is_empty() {
                let bytes: i64 = run.iter().map(|c| c.bytes.len() as i64).sum();
                // A commit waits for this run: whatever happens to the write, it is counted done, its failure
                // reported.
                let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    for c in &run {
                        (lock(&self.writing))(c.seq);
                    }
                    self.write_chunks(&run);
                }));
                if let Err(e) = done {
                    self.failed(&format!("{e:?}"));
                }
                self.progressed(run[run.len() - 1].seq, bytes);
            }
            if stop {
                return;
            }
        }
    }

    fn progressed(&self, seq: i64, bytes: i64) {
        let mut held = lock(&self.held_bytes);
        self.written.store(seq, Ordering::SeqCst);
        *held -= bytes;
        self.moved.notify_all();
    }

    /// `run`'s bytes, each hour's together; a failure loses the lines it could not write.
    fn write_chunks(&self, run: &[Chunk]) {
        let mut channel = lock(&self.channel);
        let mut from = 0;
        while from < run.len() {
            // A flush stamped before the current hour, the clock stepped back, goes to the current hour's file: an
            // earlier hour's may be queued for compression, which deletes it.
            let h = (run[from].at / HOUR_MS).max(channel.hour);
            let mut to = from + 1;
            while to < run.len() && (run[to].at / HOUR_MS).max(h) == h {
                to += 1;
            }
            // Each failure as Java's channel throws it (AuditLog.java:510-531).
            let wrote = (|| -> Result<(), String> {
                if h != channel.hour || channel.file.is_none() {
                    self.rotate(&mut channel, h)?;
                }
                let file = channel.file.clone().expect("a file rotated to");
                let mut n = 0;
                let mut line_count = 0;
                for c in &run[from..to] {
                    (&*file).write_all(&c.bytes).map_err(|e| java_io::io_exception(&e))?;
                    n += c.bytes.len() as i64;
                    line_count += i64::from(c.lines);
                }
                self.lines.fetch_add(line_count, Ordering::SeqCst);
                self.bytes.fetch_add(n, Ordering::SeqCst);
                self.dirty.store(true, Ordering::SeqCst);
                Ok(())
            })();
            if let Err(e) = wrote {
                self.failed(&e);
                self.drop_channel(&mut channel);
            }
            from = to;
        }
    }

    /// The writer on hour `h`'s file; the hour it leaves on disk and queued for compression.
    fn rotate(&self, channel: &mut Channel, h: i64) -> Result<(), String> {
        let old =
            (channel.hour >= 0 && h != channel.hour).then(|| self.dir.join(self.file_name(channel.hour * HOUR_MS)));
        if old.is_some()
            && let Some(file) = &channel.file
            && let Err(e) = file.sync_data()
        {
            self.failed(&java_io::io_exception(&e));
        }
        self.drop_channel(channel);
        let path = self.dir.join(self.file_name(h * HOUR_MS));
        let file = Arc::new(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .map_err(|e| java_io::file_exception(&e, &path, None))?,
        );
        channel.file = Some(file.clone());
        channel.hour = h;
        *lock(&self.syncing) = Some(file);
        if let Some(old) = old {
            lock(&self.rotated).push_back(old);
        }
        Ok(())
    }

    fn drop_channel(&self, channel: &mut Channel) {
        channel.file = None;
        *lock(&self.syncing) = None;
    }

    /// Called by the writer, the syncing thread and a flush after the stop.
    fn failed(&self, e: &str) {
        let failures = self.failures.fetch_add(1, Ordering::SeqCst) + 1;
        let now = wall_ms();
        let mut alert_at = lock(&self.alert_at);
        if now >= *alert_at {
            *alert_at = now + ALERT_EVERY_MS;
            (self.log)(&format!(
                "ALERT the audit log in {} could not be written, {failures} time(s) so far; its lines since are lost: {e}",
                self.dir.display()
            ));
        }
    }

    /// The log's thread: the file synced once a second when it was written, and a slice of past hours' files
    /// compressed.
    fn sync(&self) {
        while !self.closed.load(Ordering::SeqCst) {
            {
                let sleeping = lock(&self.sleep);
                if self.closed.load(Ordering::SeqCst) {
                    break;
                }
                let _ = self.wake.wait_timeout(sleeping, Duration::from_secs(1));
            }
            if self.closed.load(Ordering::SeqCst) {
                break;
            }
            self.sync_now();
            self.compress_slice();
        }
        self.abandon();
    }

    fn sync_now(&self) {
        if !self.dirty.swap(false, Ordering::SeqCst) {
            return;
        }
        let file = lock(&self.syncing).clone();
        if let Some(file) = file {
            // Closed by a rotation meanwhile, whose close wrote it out; any other failure shows at the next write.
            let _ = file.sync_data();
        }
    }

    /// Up to `slice` bytes more of past hours' files compressed, oldest queued first ([`Inner::finish`] for a file
    /// read to its end). One that cannot be is logged and left, for the next boot to queue again.
    fn compress_slice(&self) {
        let _slicing = lock(&SLICING);
        let mut buffer = vec![0u8; 1 << 16];
        let done = (|| -> std::io::Result<()> {
            let mut left = self.slice.load(Ordering::SeqCst);
            while left > 0 && !self.closed.load(Ordering::SeqCst) {
                let mut compressing = lock(&self.compressing);
                if compressing.is_none() {
                    let Some(p) = lock(&self.rotated).pop_front() else { return Ok(()) };
                    if !p.exists() {
                        continue;
                    }
                    *compressing = Some(Compressing::new(p)?);
                }
                let c = compressing.as_mut().expect("a file under way");
                let n = c.input.read(&mut buffer[..left.min(1 << 16)]).map_err(io)?;
                if n == 0 {
                    let c = compressing.take().expect("a file under way");
                    drop(compressing);
                    self.finish(c)?;
                } else {
                    c.size += n as u64;
                    c.out.write(&buffer[..n]).map_err(io)?;
                    left -= n;
                    drop(compressing);
                    (lock(&self.step))("slice");
                }
            }
            Ok(())
        })();
        if let Err(e) = done {
            self.abandon();
            if !self.closed.load(Ordering::SeqCst) {
                self.failed(&e.to_string());
            }
        }
    }

    /// A file read to its end as its hour's `.gz`, and then gone. The `.gz` is only ever replaced whole, by a rename
    /// of a file on disk, and the source is deleted only once the rename is: a death at any point leaves either the
    /// source, or the source and a `.gz` whose last members hold its start ([`held`]), which the next compression of
    /// it, or a reader, leaves out. An existing `.gz`, from an earlier run, gets the new member after its own.
    fn finish(&self, c: Compressing) -> std::io::Result<()> {
        drop(c.input);
        let raw = c.out.finish().map_err(io)?;
        raw.sync_all().map_err(io)?;
        drop(raw);
        let step = |s: &str| (lock(&self.step))(s);
        step("tmp written");
        let gz = gz(&c.file);
        let tmp = tmp(&c.file);
        if c.held > 0 && c.size == 0 {
            std::fs::remove_file(&tmp).map_err(on(&tmp))?;
        } else if gz.exists() {
            let next = sibling(&gz, ".new");
            {
                let mut to =
                    OpenOptions::new().create(true).write(true).truncate(true).open(&next).map_err(on(&next))?;
                std::io::copy(&mut File::open(&gz).map_err(on(&gz))?, &mut to).map_err(io)?;
                step("appending");
                std::io::copy(&mut File::open(&tmp).map_err(on(&tmp))?, &mut to).map_err(io)?;
                to.sync_all().map_err(io)?;
            }
            std::fs::rename(&next, &gz).map_err(moved(&next, &gz))?;
            step("moved");
            force_directory(gz.parent().unwrap_or(Path::new(".")))?;
            std::fs::remove_file(&tmp).map_err(on(&tmp))?;
        } else {
            std::fs::rename(&tmp, &gz).map_err(moved(&tmp, &gz))?;
            step("moved");
            force_directory(gz.parent().unwrap_or(Path::new(".")))?;
        }
        step("directory forced");
        std::fs::remove_file(&c.file).map_err(on(&c.file))?;
        step("source deleted");
        Ok(())
    }

    /// The file under way left as it is, uncompressed; its `.gz.tmp` is written anew when it is next taken up.
    fn abandon(&self) {
        lock(&self.compressing).take();
    }
}

impl Compressing {
    fn new(file: PathBuf) -> std::io::Result<Compressing> {
        let held = held(&gz(&file), &file)?;
        let mut input = File::open(&file).map_err(on(&file))?;
        input.seek(SeekFrom::Start(held)).map_err(io)?;
        let tmp = tmp(&file);
        let raw = OpenOptions::new().create(true).write(true).truncate(true).open(&tmp).map_err(on(&tmp))?;
        Ok(Compressing { file, input, out: Gz::new(raw).map_err(io)?, held, size: 0 })
    }
}

/// One gzip member being written: `GZIPOutputStream`'s header (GZIPOutputStream.java `writeHeader`: no flags, no
/// time, the operating system unknown), the deflate stream, and its trailer. Dropped unfinished, it writes nothing
/// more.
struct Gz {
    out: std::io::BufWriter<File>,
    deflate: flate2::Compress,
    crc: flate2::Crc,
    buffer: Vec<u8>,
}

impl Gz {
    fn new(raw: File) -> std::io::Result<Gz> {
        let mut out = std::io::BufWriter::with_capacity(1 << 16, raw);
        out.write_all(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff])?;
        Ok(Gz {
            out,
            deflate: flate2::Compress::new(flate2::Compression::default(), false),
            crc: flate2::Crc::new(),
            buffer: Vec::with_capacity(1 << 16),
        })
    }

    fn write(&mut self, data: &[u8]) -> std::io::Result<()> {
        self.crc.update(data);
        self.run(data, flate2::FlushCompress::None)
    }

    fn run(&mut self, mut data: &[u8], flush: flate2::FlushCompress) -> std::io::Result<()> {
        loop {
            self.buffer.clear();
            let before = self.deflate.total_in();
            let status = self.deflate.compress_vec(data, &mut self.buffer, flush).map_err(std::io::Error::other)?;
            let used = (self.deflate.total_in() - before) as usize;
            data = &data[used..];
            self.out.write_all(&self.buffer)?;
            let finishing = matches!(flush, flate2::FlushCompress::Finish);
            if finishing && status == flate2::Status::StreamEnd {
                return Ok(());
            }
            if !finishing && data.is_empty() && self.buffer.len() < self.buffer.capacity() {
                return Ok(());
            }
        }
    }

    /// The member ended with its trailer; the file it was written to.
    fn finish(mut self) -> std::io::Result<File> {
        self.run(&[], flate2::FlushCompress::Finish)?;
        let (crc, size) = (self.crc.sum(), self.crc.amount());
        self.out.write_all(&crc.to_le_bytes())?;
        self.out.write_all(&size.to_le_bytes())?;
        self.out.into_inner().map_err(|e| e.into_error())
    }
}

fn sibling(p: &Path, suffix: &str) -> PathBuf {
    let mut name = p.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(suffix);
    p.with_file_name(name)
}

/// The `.gz` of an hour's file.
pub fn gz(file: &Path) -> PathBuf {
    sibling(file, ".gz")
}

fn tmp(file: &Path) -> PathBuf {
    sibling(file, ".gz.tmp")
}

/// A rename in `dir` on disk.
fn force_directory(dir: &Path) -> std::io::Result<()> {
    File::open(dir).map_err(on(dir))?.sync_all().map_err(io)
}

/// An operation on `path` failed, as `Files` and `FileChannel.open` throw it ([`java_io::file_exception`]): the
/// error's text is the exception's.
fn on(path: &Path) -> impl Fn(std::io::Error) -> std::io::Error + '_ {
    move |e| std::io::Error::other(java_io::file_exception(&e, path, None))
}

/// `Files.move` from `from` to `to` failed, as it throws it.
fn moved<'a>(from: &'a Path, to: &'a Path) -> impl Fn(std::io::Error) -> std::io::Error + 'a {
    move |e| std::io::Error::other(java_io::file_exception(&e, from, Some(to)))
}

/// A read, write or sync of an open file failed, as the JDK throws it.
fn io(e: std::io::Error) -> std::io::Error {
    std::io::Error::other(java_io::io_exception(&e))
}

/// How many of `file`'s first bytes the members of `gz` hold ([`held_of`]).
pub fn held(gz: &Path, file: &Path) -> std::io::Result<u64> {
    held_of(&members(gz)?, file)
}

/// The CRC-32 and length (RFC 1952 §2.3.1) of each whole member of `gz` in order, each checked against what it
/// inflates to; none with no such file. A member that is not whole ends the walk, with none before it kept: a file
/// this log writes is replaced whole, so only a legacy one has such a member.
pub fn members(gz: &Path) -> std::io::Result<Vec<(u32, u32)>> {
    let b = match std::fs::read(gz) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(on(gz)(e)),
    };
    let mut out = Vec::new();
    let mut at = 0;
    while at < b.len() {
        match member(&b, at, b.len()) {
            Member { data: Some(data), end, why: None } => {
                out.push(trailer(&b, end));
                let _ = data;
                at = end;
            }
            _ => {
                out.clear();
                break;
            }
        }
    }
    Ok(out)
}

/// The trailer of the member ending at `end` in `b`: its CRC-32 and its length modulo 2^32.
pub fn trailer(b: &[u8], end: usize) -> (u32, u32) {
    let t = &b[end - 8..end];
    (u32::from_le_bytes([t[0], t[1], t[2], t[3]]), u32::from_le_bytes([t[4], t[5], t[6], t[7]]))
}

/// How many of `file`'s first bytes `members` (CRC-32 and length each, in order) hold: the most that the last of
/// them, taken together in order, have the CRC-32s of `file`'s consecutive parts from its start, else 0. A death
/// between a `.gz`'s rename and its source's delete leaves the source in its members, and a boot within the same
/// hour then writes on after it, perhaps more than once.
pub fn held_of(members: &[(u32, u32)], file: &Path) -> std::io::Result<u64> {
    let size = std::fs::metadata(file).map_err(on(file))?.len();
    let mut sums = vec![0u64; members.len() + 1];
    for j in (0..members.len()).rev() {
        sums[j] = sums[j + 1] + u64::from(members[j].1);
    }
    for j in 0..members.len() {
        if sums[j] > 0 && sums[j] <= size && covers(&members[j..], file)? {
            return Ok(sums[j]);
        }
    }
    Ok(0)
}

/// Whether `file`'s consecutive parts from its start have the CRC-32s and lengths of `members`.
fn covers(members: &[(u32, u32)], file: &Path) -> std::io::Result<bool> {
    let mut input = std::io::BufReader::with_capacity(1 << 16, File::open(file).map_err(on(file))?);
    let mut buf = vec![0u8; 1 << 16];
    for (crc, len) in members {
        let mut c = flate2::Crc::new();
        let mut left = u64::from(*len);
        while left > 0 {
            let n = input.read(&mut buf[..(left.min(1 << 16)) as usize]).map_err(io)?;
            if n == 0 {
                return Ok(false);
            }
            c.update(&buf[..n]);
            left -= n as u64;
        }
        if c.sum() != *crc {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A member decoded: its bytes, where the next starts, and why it is not whole (none when it is).
pub struct Member {
    pub data: Option<Vec<u8>>,
    pub end: usize,
    pub why: Option<String>,
}

/// The gzip member (RFC 1952) at `at` in `b`, read no further than `limit` (AuditTool.java:237-295).
pub fn member(b: &[u8], at: usize, limit: usize) -> Member {
    let not = |why: &str| Member { data: None, end: at, why: Some(why.to_string()) };
    if at + 18 > limit || b[at] != 0x1f || b[at + 1] != 0x8b || b[at + 2] != 8 {
        return not("not a gzip member");
    }
    let flags = b[at + 3];
    let mut i = at + 10;
    let header = (|| -> Option<usize> {
        if flags & 4 != 0 {
            i += 2 + (usize::from(*b.get(i)?) | usize::from(*b.get(i + 1)?) << 8);
        }
        for f in [8, 16] {
            if flags & f != 0 {
                while *b.get(i)? != 0 {
                    i += 1;
                }
                i += 1;
            }
        }
        if flags & 2 != 0 {
            i += 2;
        }
        Some(i)
    })();
    let Some(i) = header.filter(|i| *i < limit) else { return not("cut short in its header") };
    let mut inflate = flate2::Decompress::new(false);
    let mut data: Vec<u8> = Vec::new();
    let input = &b[i..limit];
    loop {
        if data.capacity() - data.len() < 1 << 16 {
            data.reserve(1 << 16);
        }
        let before_in = inflate.total_in();
        let before_out = inflate.total_out();
        let status = inflate.decompress_vec(&input[before_in as usize..], &mut data, flate2::FlushDecompress::None);
        match status {
            Ok(flate2::Status::StreamEnd) => break,
            Ok(_) => {
                if inflate.total_in() == before_in && inflate.total_out() == before_out {
                    return Member { data: Some(data), end: at, why: Some("cut short".to_string()) };
                }
            }
            Err(e) => return Member { data: Some(data), end: at, why: Some(format!("corrupt ({e})")) },
        }
    }
    let trailer_at = i + inflate.total_in() as usize;
    if trailer_at + 8 > limit {
        return Member { data: Some(data), end: at, why: Some("cut short in its trailer".to_string()) };
    }
    let (want, size) = trailer(b, trailer_at + 8);
    let mut crc = flate2::Crc::new();
    crc.update(&data);
    if crc.sum() != want || data.len() as u32 != size {
        return Member { data: Some(data), end: at, why: Some("corrupt (its trailer does not match)".to_string()) };
    }
    Member { data: Some(data), end: trailer_at + 8, why: None }
}
