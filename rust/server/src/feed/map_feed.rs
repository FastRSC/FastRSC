//! `fastrsc.server.feed.MapFeed`: a world's feed read in the process for the map hub (docs/2026-11-24-world-map.md
//! §7.3): on a thread of its own, each of the feed's binary frames applied to the world's rows ([`FeedWorld`]) and
//! published to the hub, and the players the hub's viewers inspect watched. A frame that does not read drops the
//! world's rows and reads the feed afresh, from a full snapshot. A deliberate deviation (design §2, D-map-link).

use super::world_feed::{Reader, WorldFeed};
use fastrsc_map::feed_world::{BadFrame, FeedWorld};
use fastrsc_map::map_hub::MapHub;
use fastrsc_map::world_wire::{Decoder, Malformed};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Where its lines go.
pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

/// What the thread and the asker share: the reader now, which a failed frame replaces.
struct Shared {
    feed: Arc<WorldFeed>,
    number: i32,
    hub: Arc<MapHub>,
    log: Log,
    closing: AtomicBool,
    reader: Mutex<Arc<Reader>>,
}

pub struct MapFeed {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl MapFeed {
    /// Reads `feed`, world `number`'s, into `hub` from now on (MapFeed.java:26-35).
    pub fn new(feed: Arc<WorldFeed>, number: i32, hub: Arc<MapHub>, log: Log) -> MapFeed {
        let reader = feed.subscribe();
        let shared =
            Arc::new(Shared { feed, number, hub, log, closing: AtomicBool::new(false), reader: Mutex::new(reader) });
        #[cfg(feature = "walks")]
        let mut world = FeedWorld::walking(number);
        #[cfg(not(feature = "walks"))]
        let mut world = FeedWorld::new(number);
        let asks = Arc::downgrade(&shared);
        world.ask_with(Arc::new(move |keys: &[i64]| {
            if let Some(s) = asks.upgrade() {
                s.watch(keys);
            }
        }));
        shared.hub.attach(world);
        let runs = shared.clone();
        let thread = std::thread::Builder::new()
            .name(format!("world {number} : map"))
            .spawn(move || runs.run())
            .expect("a thread");
        MapFeed { shared, thread: Some(thread) }
    }

    /// Stops reading, its thread's wait interrupted, waiting up to 5 s for the thread (MapFeed.java:88-97).
    pub fn close(&mut self) {
        let Some(thread) = self.thread.take() else { return };
        self.shared.closing.store(true, Ordering::SeqCst);
        lock(&self.shared.reader).interrupt();
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while !thread.is_finished() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        if thread.is_finished() {
            let _ = thread.join();
        }
        let reader = lock(&self.shared.reader).clone();
        self.shared.feed.unsubscribe(&reader);
    }
}

impl Drop for MapFeed {
    fn drop(&mut self) {
        self.close();
    }
}

impl Shared {
    /// The players at `keys` watched: `feed.watch(reader, keys)` (MapFeed.java:33).
    fn watch(&self, keys: &[i64]) {
        let players: Vec<i32> = keys.iter().map(|&k| k as i32).collect();
        let reader = lock(&self.reader).clone();
        if let Err(e) = self.feed.watch(&reader, &players) {
            (self.log)(&format!("world map: a watch was refused: {e}"));
        }
    }

    /// MapFeed.java:37-74.
    fn run(&self) {
        let mut decoder = Decoder::new();
        while !self.closing.load(Ordering::SeqCst) {
            let reader = lock(&self.reader).clone();
            let Some(f) = reader.poll(Duration::from_secs(1)) else { continue };
            if let Err(e) = self.apply(&mut decoder, &f) {
                (self.log)(&format!("world map: a feed frame failed; reading the feed afresh: {e}"));
                if let Err(e) = self.hub.lost(self.number) {
                    (self.log)(&format!("world map: the world's rows were not dropped: {e}"));
                }
                decoder = Decoder::new();
                self.feed.unsubscribe(&reader);
                let fresh = self.feed.subscribe();
                *lock(&self.reader) = fresh.clone();
                let watched = self.hub.with_world(self.number, |w| w.watched().to_vec()).unwrap_or_default();
                let players: Vec<i32> = watched.iter().map(|&k| k as i32).collect();
                if let Err(e) = self.feed.watch(&fresh, &players) {
                    (self.log)(&format!("world map: a watch was refused: {e}"));
                }
            }
        }
    }

    /// One frame after its length, decoded and applied; the error as Java's exception's `toString`.
    fn apply(&self, decoder: &mut Decoder, f: &[u8]) -> Result<(), String> {
        let mut at = 0;
        let len = varint(f, &mut at).map_err(|e| bad_frame(&e))?;
        if at as u64 + len != f.len() as u64 {
            return Err(bad_frame(&BadFrame(format!("a frame of {} bytes says {len}", f.len() - at))));
        }
        let frame = decoder.decode(&f[at..]).map_err(|e| malformed(&e))?;
        // Each link's frame wakes its shard once every few links, as the game thread's flush does.
        fastrsc_net::shard::hold_wakes();
        let applied = self.hub.apply(self.number, &frame, now_ms());
        fastrsc_net::shard::wake_held();
        match applied {
            Ok(()) => Ok(()),
            Err(Ok(bad)) => Err(bad_frame(&bad)),
            Err(Err(failed)) => Err(failed.0),
        }
    }
}

fn bad_frame(e: &BadFrame) -> String {
    format!("fastrsc.map.FeedWorld$BadFrame: {e}")
}

fn malformed(e: &Malformed) -> String {
    let class = if e.format().is_some() { "UnknownFormat" } else { "Malformed" };
    format!("openrsc.livemap.live.WorldWire${class}: {e}")
}

/// A frame's length, unsigned LEB128 of at most five bytes (MapFeed.java:76-86).
fn varint(b: &[u8], at: &mut usize) -> Result<u64, BadFrame> {
    let mut v = 0u64;
    let mut shift = 0;
    loop {
        if *at >= b.len() || shift > 35 {
            return Err(BadFrame("a frame's length does not read".to_string()));
        }
        let c = b[*at];
        *at += 1;
        v |= u64::from(c & 0x7F) << shift;
        if c & 0x80 == 0 {
            return Ok(v);
        }
        shift += 7;
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
