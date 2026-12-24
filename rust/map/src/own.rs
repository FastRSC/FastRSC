//! Where a world's owner taps (`fastrsc.server.feed.OwnTaps`, docs/2026-11-24-world-map.md §7.5) meet the map links
//! that ask them: `OwnTaps.Viewer` (OwnTaps.java:60-110) and `OwnTaps.Out` (OwnTaps.java:41-47), and what a link asks
//! of a world's taps ([`Taps`]). The taps themselves are the feed's; a link holds one [`Viewer`] and is its [`Out`].
//! A deliberate deviation (design §2, D-map-link).

use crate::chat_line;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// An OWN frame's kinds: a stream's seed, its bytes since, its end.
pub const SEED: i32 = 0;
pub const BYTES: i32 = 1;
pub const ENDED: i32 = 2;
/// The slots a link's streams take.
pub const SLOTS: usize = 16;

/// What the taps hand a link: world `world`'s stream in slot `slot`, of `kind`, its payload. Any thread, never
/// blocking.
pub trait Out: Send + Sync {
    fn own(&self, world: i32, slot: usize, kind: i32, payload: &[u8]);
}

/// A world's owner taps as a link asks them.
pub trait Taps: Send + Sync {
    fn world(&self) -> i32;

    /// `v`'s asks changed: the taps follow them at their next cleanup.
    fn due(&self, v: &Arc<Viewer>);
}

struct Asked {
    world: i32,
    /// The names asked for, each folded ([`chat_line::name`]) at its slot; none for none.
    names: Vec<Option<String>>,
    reseed: bool,
    gone: bool,
}

/// What a link asks of its world's taps.
pub struct Viewer {
    pub out: Arc<dyn Out>,
    asked: Mutex<Asked>,
}

impl Viewer {
    pub fn new(out: Arc<dyn Out>) -> Viewer {
        Viewer { out, asked: Mutex::new(Asked { world: -1, names: Vec::new(), reseed: false, gone: false }) }
    }

    fn lock(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Watches world `world`, asking for `names` by slot, each as the link's token allows; none for none.
    pub fn set(&self, world: i32, names: &[Option<String>]) {
        let mut a = self.lock();
        a.world = world;
        a.names = names.iter().take(SLOTS).map(|n| n.as_deref().map(chat_line::name)).collect();
    }

    /// Every stream it holds seeded again: its link dropped what it had queued.
    pub fn reseed(&self) {
        self.lock().reseed = true;
    }

    /// Its link is gone.
    pub fn gone(&self) {
        self.lock().gone = true;
    }

    /// The names asked for of world `number`; none when it is gone or watches another.
    pub fn wanted(&self, number: i32) -> Option<Vec<Option<String>>> {
        let a = self.lock();
        if a.gone || a.world != number { None } else { Some(a.names.clone()) }
    }

    pub fn take_reseed(&self) -> bool {
        std::mem::take(&mut self.lock().reseed)
    }
}
