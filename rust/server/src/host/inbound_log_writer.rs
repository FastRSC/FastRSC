//! `fastrsc.server.ops.InboundLogWriter`: the inbound log's disk half ([`crate::ops::inbound_log`]): the game thread
//! fills preallocated chunks and hands each full one over; a thread of its own compresses them with zstd into segment
//! files under `inbound_log_dir`, starting a new segment past [`InboundLogWriter::segment_bytes`] and deleting the
//! oldest of its own past `inbound_log_mb`, so its own segments there take at most that; worlds sharing the directory
//! each take their own cap. With no free chunk the game thread drops the record from the disk, counts it, and writes a
//! `LOST` record once a chunk is free again; it never waits.
//!
//! A segment is `<server>-<yyyyMMdd-HHmmss-SSS>.ilog.zst`, a zstd stream of records, its first a `SEGMENT` record
//! naming the world; the game thread then writes a `PLAYER` record for everyone in the world
//! ([`InboundLogWriter::roster_wanted`]), so a segment names everyone it holds packets of, whatever older segments are
//! gone. Its zstd frames are the zstd library's at level 3, as Java's are zstd-jni's: a segment this writes
//! decompresses to the records Java's would, not to the same compressed bytes.

use crate::ops::inbound_log::{InboundWriter, LOST, PACKET, SEGMENT, put_var_long, var_long_size};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const CHUNK_BYTES: usize = 256 * 1024;
/// How long a part-filled chunk waits for the game thread to fill it before it goes to disk anyway.
pub const HAND_OVER_MS: i64 = 2_000;
pub const SUFFIX: &str = ".ilog.zst";

/// What the writer thread is handed: a chunk's bytes, or a mark asking it to flush.
enum Handed {
    Chunk(Vec<u8>),
    Flush,
}

/// The game thread's half.
struct GameSide {
    current: Option<Vec<u8>>,
    current_since: i64,
    lost_packets: i64,
    lost_bytes: i64,
    pending_lost: i64,
}

pub struct InboundLogWriter {
    dir: PathBuf,
    segment_bytes: i64,
    roster_wanted: Arc<AtomicBool>,
    log: Arc<dyn Fn(&str) + Send + Sync>,
    free: Arc<Mutex<Vec<Vec<u8>>>>,
    full: SyncSender<Handed>,
    game: Mutex<GameSide>,
    closed: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
    segment: Arc<Mutex<Option<PathBuf>>>,
    written: Arc<AtomicI64>,
    /// Flushes asked for and done, the second waited on.
    flushes: Arc<(Mutex<(i64, i64)>, Condvar)>,
}

fn wall_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

impl InboundLogWriter {
    /// A writer under `dir` keeping at most `cap_bytes` (InboundLogWriter.java:67-86): `chunks` chunks shared with the
    /// game thread, `segment_header` the body of the `SEGMENT` record each segment starts with.
    pub fn new(
        dir: &Path,
        cap_bytes: i64,
        server: &str,
        chunks: usize,
        segment_header: Vec<u8>,
        log: Arc<dyn Fn(&str) + Send + Sync>,
    ) -> std::io::Result<Arc<InboundLogWriter>> {
        std::fs::create_dir_all(dir)?;
        let segment_bytes = (1i64 << 20).max((64i64 << 20).min(cap_bytes / 8));
        let safe: String = server
            .encode_utf16()
            .map(|c| {
                if c < 128 && (c as u8).is_ascii_alphanumeric()
                    || c == u16::from(b'_')
                    || c == u16::from(b'.')
                    || c == u16::from(b'-')
                {
                    c as u8 as char
                } else {
                    '_'
                }
            })
            .collect();
        let free = Arc::new(Mutex::new((0..chunks).map(|_| Vec::with_capacity(CHUNK_BYTES)).collect::<Vec<_>>()));
        let (full, handed) = sync_channel::<Handed>(chunks + 1);
        let closed = Arc::new(AtomicBool::new(false));
        let roster_wanted = Arc::new(AtomicBool::new(false));
        let segment = Arc::new(Mutex::new(None));
        let written = Arc::new(AtomicI64::new(0));
        let flushes = Arc::new((Mutex::new((0i64, 0i64)), Condvar::new()));
        let mut thread = Disk {
            dir: dir.to_path_buf(),
            cap_bytes,
            segment_bytes,
            server: safe,
            segment_header,
            roster_wanted: roster_wanted.clone(),
            log: log.clone(),
            free: free.clone(),
            handed,
            closed: closed.clone(),
            segment: segment.clone(),
            written: written.clone(),
            flushes: flushes.clone(),
            out: None,
            closed_bytes: 0,
        };
        let handle = std::thread::Builder::new().name(format!("{server} : InboundLog")).spawn(move || thread.run())?;
        Ok(Arc::new(InboundLogWriter {
            dir: dir.to_path_buf(),
            segment_bytes,
            roster_wanted,
            log,
            free,
            full,
            game: Mutex::new(GameSide {
                current: None,
                current_since: 0,
                lost_packets: 0,
                lost_bytes: 0,
                pending_lost: 0,
            }),
            closed,
            thread: Mutex::new(Some(handle)),
            segment,
            written,
            flushes,
        }))
    }

    /// The size past which a new segment starts: an eighth of the cap, 1 MB to 64 MB.
    pub fn segment_bytes(&self) -> i64 {
        self.segment_bytes
    }

    /// The segment being written; none before the first.
    pub fn segment_path(&self) -> Option<PathBuf> {
        lock(&self.segment).clone()
    }

    pub fn dir_path(&self) -> &Path {
        &self.dir
    }

    /// The packets the disk lost to a writer behind.
    pub fn lost_packets(&self) -> i64 {
        lock(&self.game).lost_packets
    }

    /// The compressed bytes written.
    pub fn written(&self) -> i64 {
        self.written.load(Ordering::SeqCst)
    }

    fn offer(&self, chunk: Vec<u8>) {
        if let Err(TrySendError::Full(Handed::Chunk(c)) | TrySendError::Disconnected(Handed::Chunk(c))) =
            self.full.try_send(Handed::Chunk(chunk))
        {
            drop(c);
        }
    }

    /// Whether the current chunk, or a free one, has `n` bytes; hands over a full one. Never waits.
    fn room(&self, g: &mut GameSide, n: usize) -> bool {
        if n > CHUNK_BYTES {
            return false;
        }
        if let Some(c) = &g.current
            && c.len() + n <= CHUNK_BYTES
        {
            return true;
        }
        if let Some(c) = g.current.take() {
            self.offer(c);
        }
        g.current = lock(&self.free).pop();
        g.current_since = wall_ms();
        g.current.is_some()
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn write(c: &mut Vec<u8>, kind: u8, body: usize, head: &[u8], payload: &[u8]) {
    let mut len = [0u8; 10];
    let n = put_var_long(&mut len, 0, body as i64);
    c.push(kind);
    c.extend_from_slice(&len[..n]);
    c.extend_from_slice(head);
    c.extend_from_slice(payload);
}

impl InboundWriter for InboundLogWriter {
    /// Game thread: one record for the disk.
    fn append(&self, kind: u8, body: usize, head: &[u8], payload: &[u8]) {
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        let mut g = lock(&self.game);
        if g.pending_lost > 0 && kind != LOST {
            let mut lost = [0u8; 10];
            let len = put_var_long(&mut lost, 0, g.pending_lost);
            if self.room(&mut g, 1 + var_long_size(len as i64) + len) {
                g.pending_lost = 0;
                write(g.current.as_mut().expect("a chunk with room"), LOST, len, &lost[..len], &[]);
            }
        }
        let n = 1 + var_long_size(body as i64) + body;
        if !self.room(&mut g, n) {
            if kind == PACKET {
                g.lost_packets += 1;
                g.pending_lost += 1;
            }
            g.lost_bytes += n as i64;
            return;
        }
        write(g.current.as_mut().expect("a chunk with room"), kind, body, head, payload);
    }

    /// Game thread, at a tick's end: a chunk that has waited long enough goes to disk part filled.
    fn tick_end(&self, _wall_ms: i64) {
        let mut g = lock(&self.game);
        if g.current.as_ref().is_some_and(|c| !c.is_empty()) && wall_ms() - g.current_since >= HAND_OVER_MS {
            let c = g.current.take().expect("a current chunk");
            self.offer(c);
        }
    }

    /// What the game thread holds goes to disk, and the writer flushes it; waits up to five seconds for that.
    fn flush(&self) {
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        let (flushed, done) = &*self.flushes;
        let ask = {
            let mut f = lock(flushed);
            f.0 += 1;
            f.0
        };
        {
            let mut g = lock(&self.game);
            if g.current.as_ref().is_some_and(|c| !c.is_empty()) {
                let c = g.current.take().expect("a current chunk");
                self.offer(c);
            }
        }
        let _ = self.full.try_send(Handed::Flush);
        let until = Instant::now() + Duration::from_secs(5);
        let mut f = lock(flushed);
        while f.1 < ask && Instant::now() < until {
            f = done.wait_timeout(f, Duration::from_millis(100)).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    fn roster_wanted(&self) -> bool {
        self.roster_wanted.swap(false, Ordering::SeqCst)
    }

    fn segment(&self) -> Option<String> {
        lock(&self.segment).as_ref().map(|p| p.display().to_string())
    }

    fn dir(&self) -> String {
        self.dir.display().to_string()
    }

    /// Flushed, then the writer stops with its segment closed.
    fn close(&self) {
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        self.flush();
        self.closed.store(true, Ordering::SeqCst);
        if let Some(thread) = lock(&self.thread).take() {
            let deadline = Instant::now() + Duration::from_secs(10);
            while !thread.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            if thread.is_finished() {
                let _ = thread.join();
            }
        }
        let g = lock(&self.game);
        if g.lost_packets > 0 {
            (self.log)(&format!(
                "ALERT the inbound log lost {} packets ({} bytes) to a writer behind",
                g.lost_packets, g.lost_bytes
            ));
        }
    }
}

/// A stream counting what goes through it.
struct Counting {
    file: std::fs::File,
    count: Arc<AtomicI64>,
}

impl Write for Counting {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let n = self.file.write(b)?;
        self.count.fetch_add(n as i64, Ordering::SeqCst);
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

/// The writer thread's half.
struct Disk {
    dir: PathBuf,
    cap_bytes: i64,
    segment_bytes: i64,
    server: String,
    segment_header: Vec<u8>,
    roster_wanted: Arc<AtomicBool>,
    log: Arc<dyn Fn(&str) + Send + Sync>,
    free: Arc<Mutex<Vec<Vec<u8>>>>,
    handed: Receiver<Handed>,
    closed: Arc<AtomicBool>,
    segment: Arc<Mutex<Option<PathBuf>>>,
    written: Arc<AtomicI64>,
    flushes: Arc<(Mutex<(i64, i64)>, Condvar)>,
    out: Option<(zstd::stream::write::Encoder<'static, Counting>, Arc<AtomicI64>)>,
    closed_bytes: i64,
}

impl Disk {
    fn run(&mut self) {
        if let Err(e) = self.serve() {
            (self.log)(&format!("ALERT the inbound log's writer stopped: {e}"));
            self.closed.store(true, Ordering::SeqCst);
            let (flushed, done) = &*self.flushes;
            lock(flushed).1 = i64::MAX;
            done.notify_all();
        }
    }

    fn serve(&mut self) -> std::io::Result<()> {
        loop {
            let handed = match self.handed.recv_timeout(Duration::from_secs(1)) {
                Ok(h) => h,
                Err(RecvTimeoutError::Timeout) if self.closed.load(Ordering::SeqCst) => break,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            match handed {
                Handed::Flush => {
                    if let Some((out, _)) = &mut self.out {
                        out.flush()?;
                    }
                    let (flushed, done) = &*self.flushes;
                    lock(flushed).1 += 1;
                    done.notify_all();
                }
                Handed::Chunk(mut c) => {
                    if self.out.as_ref().is_none_or(|(_, count)| count.load(Ordering::SeqCst) >= self.segment_bytes) {
                        self.rotate()?;
                    }
                    let (out, count) = self.out.as_mut().expect("a segment rotated to");
                    out.write_all(&c)?;
                    self.written.store(count.load(Ordering::SeqCst) + self.closed_bytes, Ordering::SeqCst);
                    c.clear();
                    lock(&self.free).push(c);
                }
            }
        }
        if let Some((out, _)) = self.out.take() {
            out.finish()?;
        }
        Ok(())
    }

    fn rotate(&mut self) -> std::io::Result<()> {
        if let Some((out, count)) = self.out.take() {
            out.finish()?;
            self.closed_bytes += count.load(Ordering::SeqCst);
        }
        let stamp = crate::ops::instant::milli_stamp(wall_ms());
        let p = self.dir.join(format!("{}-{stamp}{SUFFIX}", self.server));
        let count = Arc::new(AtomicI64::new(0));
        let file = std::fs::File::create(&p)?;
        let mut out = zstd::stream::write::Encoder::new(Counting { file, count: count.clone() }, 3)?;
        *lock(&self.segment) = Some(p.clone());
        let mut rec = vec![SEGMENT];
        let mut len = [0u8; 10];
        let n = put_var_long(&mut len, 0, self.segment_header.len() as i64);
        rec.extend_from_slice(&len[..n]);
        rec.extend_from_slice(&self.segment_header);
        out.write_all(&rec)?;
        self.out = Some((out, count));
        self.roster_wanted.store(true, Ordering::SeqCst);
        self.prune(&p)
    }

    /// The oldest of this writer's own segments out until the rest, the current one at its full size, fit the cap.
    /// Another writer's segments in the same directory are its own to keep (InboundLogWriter.java:300-316).
    fn prune(&self, keep: &Path) -> std::io::Result<()> {
        let all: Vec<PathBuf> = segments(&self.dir)?.into_iter().filter(|p| own(p, &self.server)).collect();
        // The current segment at its most: past its size by at most the chunk it rotates after.
        let mut total = self.segment_bytes + CHUNK_BYTES as i64;
        for p in &all {
            if p != keep {
                total += std::fs::metadata(p)?.len() as i64;
            }
        }
        for p in &all {
            if total <= self.cap_bytes || p == keep {
                continue;
            }
            total -= std::fs::metadata(p)?.len() as i64;
            match std::fs::remove_file(p) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(())
    }
}

/// Whether `p` is a segment of writer `server`'s: `<server>-<yyyyMMdd-HHmmss-SSS>.ilog.zst`
/// (InboundLogWriter.java:319-324).
fn own(p: &Path, server: &str) -> bool {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let Some(stamp) = name.strip_prefix(server).and_then(|n| n.strip_prefix('-')).and_then(|n| n.strip_suffix(SUFFIX))
    else {
        return false;
    };
    let b = stamp.as_bytes();
    b.len() == 19 && b.iter().enumerate().all(|(i, &c)| if i == 8 || i == 15 { c == b'-' } else { c.is_ascii_digit() })
}

/// The segments in `dir`, oldest first.
pub fn segments(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.file_name().is_some_and(|n| n.to_string_lossy().ends_with(SUFFIX)) {
            out.push(p);
        }
    }
    // Path's natural order, as `Stream.sorted` sorts `Path`s: by their names' characters.
    out.sort_by(|a, b| fastrsc_java::string::compare_to(&a.to_string_lossy(), &b.to_string_lossy()).cmp(&0));
    Ok(out)
}
