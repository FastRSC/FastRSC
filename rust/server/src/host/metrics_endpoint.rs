//! `fastrsc.server.ops.MetricsEndpoint`: this process's metrics over HTTP: `GET /metrics` answers [`scrape`] in
//! Prometheus's text format, on one thread of its own. It listens where `listen` says, `host:port`, by default on the
//! loopback address only: nothing in it is for players.

use crate::ops::exposition::Exposition;
use crate::ops::metrics;
use crate::ops::process_figures::{ProcessFigures, stat_field};
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// `127.0.0.1:9460`, the default, or `off`.
pub const DEFAULT: &str = "127.0.0.1:9460";

/// How long a scraper has to send its request.
const READ: Duration = Duration::from_secs(10);
/// The most a request's line and headers may hold.
const HEAD: usize = 16 * 1024;

pub struct MetricsEndpoint {
    local: SocketAddr,
    stopping: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

/// `host:port`, a port alone on the loopback address, or none for `off` (MetricsEndpoint.java:41-61); the error as
/// the JVM's `IllegalArgumentException` prints it.
pub fn address(listen: &str) -> Result<Option<(String, u16)>, String> {
    let v = fastrsc_java::string::trim(listen);
    if fastrsc_java::string::equals_ignore_case(v, "off") {
        return Ok(None);
    }
    let refused = || {
        format!(
            "java.lang.IllegalArgumentException: the metrics endpoint listens at host:port, a port, or off; not {listen}"
        )
    };
    let (host, port) = match v.rfind(':') {
        None => ("127.0.0.1".to_string(), v),
        Some(colon) => {
            let mut host = &v[..colon];
            if host.starts_with('[') && host.ends_with(']') && host.len() >= 2 {
                host = &host[1..host.len() - 1];
            }
            (host.to_string(), &v[colon + 1..])
        }
    };
    let port = fastrsc_java::number::parse_int(port, 10).map_err(|_| refused())?;
    let port =
        u16::try_from(port).map_err(|_| format!("java.lang.IllegalArgumentException: port out of range:{port}"))?;
    // `InetAddress.getByName("")` is the loopback address.
    Ok(Some((if host.is_empty() { "127.0.0.1".to_string() } else { host }, port)))
}

impl MetricsEndpoint {
    /// Listens at `listen` (`host:port`, `port` alone for the loopback address, or `off`); none for off.
    pub fn start(listen: &str) -> Result<Option<MetricsEndpoint>, String> {
        let Some((host, port)) = address(listen)? else { return Ok(None) };
        let at: Vec<SocketAddr> = (host.as_str(), port).to_socket_addrs().map_err(|e| e.to_string())?.collect();
        let listener = TcpListener::bind(&at[..]).map_err(|e| e.to_string())?;
        let local = listener.local_addr().map_err(|e| e.to_string())?;
        let stopping = Arc::new(AtomicBool::new(false));
        let stop = stopping.clone();
        let thread = std::thread::Builder::new()
            .name("metrics".to_string())
            .spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    match stream {
                        Ok(stream) => {
                            let _ = answer(stream);
                        }
                        // Out of descriptors, say: the next accept a moment later.
                        Err(_) => std::thread::sleep(Duration::from_millis(50)),
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Some(MetricsEndpoint { local, stopping, thread: Mutex::new(Some(thread)) }))
    }

    pub fn port(&self) -> u16 {
        self.local.port()
    }

    pub fn close(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        // The accept that waits wakes for a connection of the endpoint's own.
        let mut wake = self.local;
        if wake.ip().is_unspecified() {
            wake.set_ip(if wake.is_ipv4() {
                std::net::Ipv4Addr::LOCALHOST.into()
            } else {
                std::net::Ipv6Addr::LOCALHOST.into()
            });
        }
        let _ = TcpStream::connect_timeout(&wake, Duration::from_secs(1));
        if let Some(thread) = self.thread.lock().unwrap_or_else(PoisonError::into_inner).take() {
            let _ = thread.join();
        }
    }
}

/// One request, answered and closed (MetricsEndpoint.java:67-85): `GET` and `HEAD` of `/metrics` answered, any other
/// method 405, any other path 404.
fn answer(mut stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(READ))?;
    stream.set_write_timeout(Some(READ))?;
    let mut head = Vec::new();
    let mut buf = [0u8; 2048];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut buf)?;
        if n == 0 || head.len() + n > HEAD {
            return Ok(());
        }
        head.extend_from_slice(&buf[..n]);
    }
    let line = head.split(|b| *b == b'\r').next().unwrap_or_default();
    let line = String::from_utf8_lossy(line);
    let mut parts = line.split(' ');
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return respond(&mut stream, "400 Bad Request", None, b"");
    };
    let path = target.split(['?', '#']).next().unwrap_or_default();
    if path != "/metrics" && !path.starts_with("/metrics/") {
        return respond(&mut stream, "404 Not Found", None, b"<h1>404 Not Found</h1>No context found for request");
    }
    if method != "GET" && method != "HEAD" {
        return respond(&mut stream, "405 Method Not Allowed", None, b"");
    }
    let body = scrape();
    let content_type = Some("text/plain; version=0.0.4; charset=utf-8");
    if method == "HEAD" {
        stream.write_all(header("200 OK", content_type, body.len()).as_bytes())?;
        return finish(&mut stream);
    }
    respond(&mut stream, "200 OK", content_type, body.as_bytes())
}

fn header(status: &str, content_type: Option<&str>, length: usize) -> String {
    let mut h = format!("HTTP/1.1 {status}\r\n");
    if let Some(t) = content_type {
        h.push_str(&format!("Content-Type: {t}\r\n"));
    }
    h.push_str(&format!("Content-Length: {length}\r\nConnection: close\r\n\r\n"));
    h
}

fn respond(stream: &mut TcpStream, status: &str, content_type: Option<&str>, body: &[u8]) -> io::Result<()> {
    let mut out = header(status, content_type, body.len()).into_bytes();
    out.extend_from_slice(body);
    stream.write_all(&out)?;
    finish(stream)
}

fn finish(stream: &mut TcpStream) -> io::Result<()> {
    stream.flush()?;
    stream.shutdown(Shutdown::Write)
}

/// The whole exposition, as `GET /metrics` answers it: every source's samples and the realms' (Metrics.java:37-46),
/// then this process's own figures.
pub fn scrape() -> String {
    let mut out = Exposition::new();
    metrics::scrape_into(&mut out);
    process(&mut out);
    out.text()
}

/// The process's threads, memory and CPU time from `/proc/self/stat`, where Java reads the JVM's (`::serverstats`,
/// GameEventHandler.java:142-241): none for a figure the system does not give.
pub fn process_figures() -> ProcessFigures {
    std::fs::read_to_string("/proc/self/stat").map_or_else(
        |_| ProcessFigures::default(),
        |stat| {
            ProcessFigures::of_stat(
                &stat,
                rustix::param::clock_ticks_per_second() as f64,
                rustix::param::page_size() as i64,
            )
        },
    )
}

/// The process's own figures from `/proc/self` and its allocator, under Java's names where the JVM has the figure
/// (Metrics.java:48-73): the allocator's heap as `jvm_memory_*{area="heap"}`, its limit -1 as no limit is set, and
/// the threads as `jvm_threads_current`; and content's regions, which Java's collector has no figure for. A figure the
/// system, the allocator or content does not give is left out.
fn process(out: &mut Exposition) {
    let none: [&str; 0] = [];
    if let Some(heap) = crate::host::allocations::heap() {
        let area = ["area", "heap"];
        out.gauge("jvm_memory_used_bytes", "Memory in use, by area.", &area, heap.used as f64);
        out.gauge("jvm_memory_committed_bytes", "Memory committed, by area.", &area, heap.committed as f64);
        out.gauge("jvm_memory_max_bytes", "The most memory an area may use; -1 for no limit.", &area, -1.0);
    }
    if let Some(regions) = crate::host::allocations::regions() {
        out.counter(
            "fastrsc_content_regions_kept_total",
            "Content's regions kept for their world's life, their objects with them.",
            &none,
            regions.kept as f64,
        );
        out.counter(
            "fastrsc_content_regions_freed_total",
            "Content's regions ended, their objects freed with them.",
            &none,
            regions.freed as f64,
        );
    }
    let stat = std::fs::read_to_string("/proc/self/stat").ok();
    let field = |n: usize| stat.as_deref().and_then(|s| stat_field(s, n));
    let ticks = rustix::param::clock_ticks_per_second() as f64;
    if let (Some(user), Some(system)) = (field(14), field(15)) {
        out.counter(
            "process_cpu_seconds_total",
            "CPU time the process has spent, user and system, in seconds.",
            &none,
            (user + system) / ticks,
        );
    }
    if let Ok(fds) = std::fs::read_dir("/proc/self/fd") {
        out.gauge("process_open_fds", "Open file descriptors.", &none, fds.count() as f64);
    }
    if let Some(max) = rustix::process::getrlimit(rustix::process::Resource::Nofile).current {
        out.gauge("process_max_fds", "The most file descriptors the process may open.", &none, max as f64);
    }
    if let Some(bytes) = field(23) {
        out.gauge("process_virtual_memory_bytes", "The process's virtual memory.", &none, bytes);
    }
    if let Some(pages) = field(24) {
        out.gauge(
            "process_resident_memory_bytes",
            "The process's memory in RAM.",
            &none,
            pages * rustix::param::page_size() as f64,
        );
    }
    if let Some(threads) = field(20) {
        out.gauge("jvm_threads_current", "Live platform threads.", &none, threads);
    }
    let boot = std::fs::read_to_string("/proc/stat")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("btime ").and_then(|v| v.trim().parse::<f64>().ok())));
    if let (Some(boot), Some(start)) = (boot, field(22)) {
        let started = boot + start / ticks;
        out.gauge(
            "process_start_time_seconds",
            "When the process started, in seconds since the epoch.",
            &none,
            started,
        );
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
        out.gauge("process_uptime_seconds", "Seconds since the process started.", &none, (now - started).max(0.0));
    }
}
