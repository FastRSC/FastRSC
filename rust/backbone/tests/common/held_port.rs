//! A TCP port for a test's server that binds it later, shared by the Rust tests that name one (`#[path]`): needs
//! `rustix` with its `fs` feature.

use rustix::fs::{FlockOperation, fcntl_lock};
use std::collections::HashSet;
use std::fs::File;
use std::net::TcpListener;
use std::path::Path;
use std::sync::Mutex;

/// A TCP port no other test's server on this machine is given while it is held, by `HeldPort`'s rule
/// (tools/embedded-postgres): from below the ephemeral range, where no `bind(0)` or outgoing connection lands, held by a
/// lock on `/tmp/fastrsc-ports/<port>.lock`, the lock a JVM's `FileChannel.tryLock` takes, so the Java tests' servers
/// and these never share one. A process's own locks do not exclude its other threads, and closing any of its
/// descriptors of the file lets go of them, so the ports this process holds are kept apart in `HELD` as well.
pub struct HeldPort {
    pub number: u16,
    lock: Option<File>,
}

const FIRST: u32 = 20000;
const COUNT: u32 = 12000;

static HELD: Mutex<Option<HashSet<u16>>> = Mutex::new(None);

fn held() -> std::sync::MutexGuard<'static, Option<HashSet<u16>>> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

impl HeldPort {
    pub fn take() -> HeldPort {
        let dir = Path::new("/tmp/fastrsc-ports");
        std::fs::create_dir_all(dir).expect("the ports' directory");
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
        let start = (std::process::id() ^ nanos) % COUNT;
        for i in 0..COUNT {
            let port = (FIRST + (start + i) % COUNT) as u16;
            if !held().get_or_insert_with(HashSet::new).insert(port) {
                continue;
            }
            let file = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join(format!("{port}.lock")))
                .expect("a port's lock file");
            // Locked by another process, or something else listening on it: passed over.
            if fcntl_lock(&file, FlockOperation::NonBlockingLockExclusive).is_err()
                || TcpListener::bind(("0.0.0.0", port)).is_err()
            {
                held().get_or_insert_with(HashSet::new).remove(&port);
                continue;
            }
            return HeldPort { number: port, lock: Some(file) };
        }
        panic!("no port free in {FIRST} to {}", FIRST + COUNT - 1);
    }
}

impl Drop for HeldPort {
    /// The lock let go of first, so that a thread here that takes the port next holds a lock of its own.
    fn drop(&mut self) {
        drop(self.lock.take());
        held().get_or_insert_with(HashSet::new).remove(&self.number);
    }
}
