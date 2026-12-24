//! Upstream's session recording, `want_pcap_logging` (PcapLogger.java, PcapLoggerService.java): every packet a
//! logged-in player sends and is sent, its opcode and payload before any cipher, with the session's metadata first,
//! as a gzipped pcap in rscminus's framing that rscminus and its replay tools read. One file a session, at
//! upstream's path under the world's log directory:
//! `pcaps/<server name>/<username>/<yyyy-MM>/<yyyy-MM-dd_HH.mm.ss username>.pcap.gz` (PcapLogger.java:106-121,
//! LoginPacketHandler.java:52-61).
//!
//! The bytes a file unpacks to are upstream's (PcapLogger.java:54-144). How they reach it is not: upstream keeps a
//! session's every packet in memory and writes the file at the logout (World.java:884-890), which a world of players
//! in long sessions cannot hold. Here a session's records go to its file in chunks of [`CHUNK`] bytes as they fill,
//! on one writer thread for the process, the file named `.part` until the logout closes it. A writer that falls
//! [`MOST_QUEUED`] bytes behind drops what comes next, logged once a session.

use flate2::Compression;
use flate2::write::GzEncoder;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// Recorded as the client sees it: what the server sends is incoming (RSCProtocolEncoderMain.java:27).
const SENT: bool = true;
const RECEIVED: bool = false;

pub const VIRTUAL_OPCODE_CONNECT: i32 = 10000;
pub const VIRTUAL_OPCODE_NOP: i32 = 10001;
/// The session's first record, upstream's metadata (LoginPacketHandler.java:62-71).
pub const VIRTUAL_OPCODE_SERVER_METADATA: i32 = 12345;

const CLIENT_MAC: [u8; 6] = [0, 0, 0, 0xCC, 0xCC, 0xCC];
const SERVER_MAC: [u8; 6] = [0, 0, 0, 0x55, 0x55, 0x55];

pub const CHUNK: usize = 64 * 1024;
pub const MOST_QUEUED: i64 = 64 << 20;

/// The wall clock's milliseconds.
pub type Millis = Arc<dyn Fn() -> i64 + Send + Sync>;

pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

/// An instant in the host's time zone, as `SimpleDateFormat` reads it for a file's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

type Job = Box<dyn FnOnce() + Send>;

/// The process's writer thread and how far behind it is.
struct Writer {
    jobs: Mutex<Sender<Job>>,
    queued: Arc<AtomicI64>,
}

static WRITER: OnceLock<Writer> = OnceLock::new();

fn writer() -> &'static Writer {
    WRITER.get_or_init(|| {
        let (jobs, taken) = channel::<Job>();
        std::thread::Builder::new()
            .name("pcap writer".to_string())
            .spawn(move || {
                for job in taken {
                    job();
                }
            })
            .expect("the pcap writer's thread");
        Writer { jobs: Mutex::new(jobs), queued: Arc::new(AtomicI64::new(0)) }
    })
}

/// Queues `job`, false when the writer is too far behind to take its `bytes`; one of no bytes always.
#[must_use]
fn submit(job: impl FnOnce() + Send + 'static, bytes: usize) -> bool {
    let w = writer();
    let bytes = bytes as i64;
    if bytes > 0 && w.queued.load(Ordering::SeqCst) + bytes > MOST_QUEUED {
        return false;
    }
    w.queued.fetch_add(bytes, Ordering::SeqCst);
    let queued = w.queued.clone();
    let job: Job = Box::new(move || {
        job();
        queued.fetch_sub(bytes, Ordering::SeqCst);
    });
    let _ = w.jobs.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send(job);
    true
}

/// Waits until every job queued so far has run: a world's stop, so its last files are closed before the process
/// exits.
pub fn drain(timeout_ms: u64) {
    let (done, waits) = channel::<()>();
    let _ = submit(
        move || {
            let _ = done.send(());
        },
        0,
    );
    let _ = waits.recv_timeout(Duration::from_millis(timeout_ms));
}

/// The session's open file, the writer thread's alone.
struct Disk {
    file: PathBuf,
    part: PathBuf,
    log: Log,
    stream: Option<BufWriter<GzEncoder<File>>>,
}

impl Disk {
    fn open(&mut self) {
        let opened = (|| {
            if let Some(dir) = self.file.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let gzip = GzEncoder::new(File::create(&self.part)?, Compression::default());
            let mut stream = BufWriter::with_capacity(8192, gzip);
            let mut d = Vec::with_capacity(24);
            d.extend_from_slice(&0xa1b2_c3d4u32.to_be_bytes());
            d.extend_from_slice(&2u16.to_be_bytes());
            d.extend_from_slice(&4u16.to_be_bytes());
            d.extend_from_slice(&0u32.to_be_bytes());
            d.extend_from_slice(&0u32.to_be_bytes());
            d.extend_from_slice(&65535u32.to_be_bytes());
            d.extend_from_slice(&1u32.to_be_bytes());
            stream.write_all(&d)?;
            std::io::Result::Ok(stream)
        })();
        match opened {
            Ok(stream) => self.stream = Some(stream),
            Err(e) => (self.log)(&format!("pcap: could not open {}: {e}", self.part.display())),
        }
    }

    fn write(&mut self, chunk: &[u8]) {
        let Some(stream) = &mut self.stream else { return };
        if let Err(e) = stream.write_all(chunk) {
            (self.log)(&format!("pcap: could not write {}: {e}", self.part.display()));
            // Already failing; the .part file stays as far as it got.
            self.stream = None;
        }
    }

    fn finish(&mut self) {
        let Some(stream) = self.stream.take() else { return };
        let finished = stream
            .into_inner()
            .map_err(|e| e.into_error())
            .and_then(GzEncoder::finish)
            .and_then(|_| std::fs::rename(&self.part, &self.file));
        if let Err(e) = finished {
            (self.log)(&format!("pcap: could not finish {}: {e}", self.file.display()));
        }
    }
}

/// One session's recording: made as the player joins, closed as it leaves. The world's game thread.
pub struct Recorder {
    file: PathBuf,
    log: Log,
    millis: Millis,
    records: Vec<u8>,
    dropped: bool,
    closed: bool,
    disk: Arc<Mutex<Disk>>,
}

impl Recorder {
    fn new(file: PathBuf, log: Log, millis: Millis) -> Recorder {
        let mut name = file.file_name().unwrap_or_default().to_os_string();
        name.push(".part");
        let part = file.with_file_name(name);
        let disk = Arc::new(Mutex::new(Disk { file: file.clone(), part, log: log.clone(), stream: None }));
        let opening = disk.clone();
        let _ = submit(move || opening.lock().unwrap_or_else(std::sync::PoisonError::into_inner).open(), 0);
        Recorder { file, log, millis, records: Vec::with_capacity(CHUNK + 1024), dropped: false, closed: false, disk }
    }

    /// A frame the server sends: its opcode and payload, before any cipher.
    pub fn sent(&mut self, opcode: i32, payload: &[u8]) {
        self.record(opcode, payload, SENT);
    }

    /// A packet the player's client sent, as decoded.
    pub fn received(&mut self, opcode: i32, payload: &[u8]) {
        self.record(opcode, payload, RECEIVED);
    }

    /// `writePCAPPacket` (PcapLogger.java:54-104) for a packet of `opcode` with `payload`.
    fn record(&mut self, opcode: i32, payload: &[u8], incoming: bool) {
        if self.closed || opcode == VIRTUAL_OPCODE_NOP {
            return;
        }
        let mut size = 1 + payload.len() as i32;
        let mut length_size = if size >= 160 { 2 } else { 1 };
        let mut wire_opcode = opcode;
        if opcode == VIRTUAL_OPCODE_CONNECT {
            if !incoming {
                wire_opcode = 0;
            } else {
                wire_opcode = i32::from(payload[0] as i8);
                size = 1;
                length_size = 0;
            }
        }
        let ms = (self.millis)();
        let d = &mut self.records;
        d.extend_from_slice(&((ms / 1000) as i32).to_be_bytes());
        d.extend_from_slice(&((ms.wrapping_mul(1000) % 1_000_000) as i32).to_be_bytes());
        d.extend_from_slice(&(size + length_size + 19).to_be_bytes());
        d.extend_from_slice(&(size + length_size + 19).to_be_bytes());
        d.extend_from_slice(if incoming { &CLIENT_MAC } else { &SERVER_MAC });
        d.extend_from_slice(if incoming { &SERVER_MAC } else { &CLIENT_MAC });
        d.extend_from_slice(&0u16.to_be_bytes());
        d.push(u8::from(!incoming));
        d.extend_from_slice(&opcode.to_be_bytes());
        if length_size > 0 {
            if size >= 160 {
                d.push((size / 256 + 160) as u8);
                d.push((size & 0xFF) as u8);
            } else {
                d.push(size as u8);
            }
        }
        d.push(wire_opcode as u8);
        if size > 1 {
            d.extend_from_slice(payload);
        }
        if self.records.len() >= CHUNK {
            self.flush();
        }
    }

    fn flush(&mut self) {
        let chunk = std::mem::replace(&mut self.records, Vec::with_capacity(CHUNK + 1024));
        let disk = self.disk.clone();
        let bytes = chunk.len();
        let taken = submit(move || disk.lock().unwrap_or_else(std::sync::PoisonError::into_inner).write(&chunk), bytes);
        if !taken && !self.dropped {
            self.dropped = true;
            (self.log)(&format!(
                "pcap: the recording writer is {} MB behind; {} is missing what comes next",
                writer().queued.load(Ordering::SeqCst) / (1 << 20),
                self.file.file_name().unwrap_or_default().to_string_lossy()
            ));
        }
    }

    /// The logout: what is left written, the file closed under its own name (World.java:884-890).
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.flush();
        self.closed = true;
        let disk = self.disk.clone();
        let _ = submit(move || disk.lock().unwrap_or_else(std::sync::PoisonError::into_inner).finish(), 0);
    }

    /// The file the session's recording ends in.
    pub fn file(&self) -> &Path {
        &self.file
    }
}

/// What a session's recording starts from.
pub struct Session<'a> {
    /// The world's log directory, upstream's working directory's `logs`.
    pub log_dir: &'a Path,
    pub server_name: &'a str,
    pub username: &'a str,
    pub login_response: i32,
    pub client_version: i32,
    pub custom_client: bool,
    pub world_number: i32,
    pub ip: &'a str,
}

/// A session's recording from the player's login (LoginPacketHandler.java:52-71): its file named from the clock as
/// `local` reads it in the host's time zone, the metadata first.
pub fn start(s: &Session<'_>, millis: Millis, local: &dyn Fn(i64) -> LocalTime, log: Log) -> Recorder {
    let start_time = millis();
    let now = local(start_time);
    let month = format!("{:04}-{:02}", now.year, now.month);
    let name = format!("{month}-{:02}_{:02}.{:02}.{:02} {}", now.day, now.hour, now.minute, now.second, s.username);
    let file = s.log_dir.join("pcaps").join(s.server_name).join(s.username).join(month).join(format!("{name}.pcap.gz"));
    let mut r = Recorder::new(file, log, millis);
    let mut meta = Vec::new();
    meta.extend_from_slice(&s.login_response.to_be_bytes());
    meta.extend_from_slice(&s.client_version.to_be_bytes());
    meta.extend_from_slice(&i32::from(!s.custom_client).to_be_bytes());
    meta.extend_from_slice(&start_time.to_be_bytes());
    meta.extend_from_slice(&s.world_number.to_be_bytes());
    for text in [s.server_name, s.username, s.ip] {
        meta.push(0);
        meta.extend_from_slice(text.as_bytes());
        meta.push(0);
    }
    r.record(VIRTUAL_OPCODE_SERVER_METADATA, &meta, SENT);
    r
}
