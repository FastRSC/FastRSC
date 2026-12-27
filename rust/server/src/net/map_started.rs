//! `fastrsc.server.net.MapStarted`: a session the map started for a character offline
//! (docs/2026-11-24-world-map.md §7.8): a bot channel carried by the map links that control it in place of a bot link,
//! logged in as the custom client with the link's right for its credential, the first control's link's address and
//! WebSocket upgrade its own. What the world writes to it is dropped: every controller reads the character's own
//! stream (§7.5). Held while a control is on it; when the last ends it is a bot link's channel lost, held to the
//! activity time-out. A deliberate deviation (design §2, D-map-control).

use super::map_control::{self, Control};
use super::map_controls::MapControls;
use fastrsc_bot_transport::{BotChannel, BotTransport, Carrier, World, wire};
use fastrsc_net::event::Connection;
use fastrsc_net::ws::Handshake;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

pub struct MapStarted {
    me: Weak<MapStarted>,
    owner: Weak<Mutex<MapControls>>,
    world: Arc<World>,
    pub hash: i64,
    account: String,
    host: String,
    upgrade: Arc<Handshake>,
    channel: OnceLock<Arc<BotChannel>>,
    /// Written on the game thread once its login is answered with a success.
    answered: AtomicBool,
    code: AtomicI32,
}

impl MapStarted {
    /// A session started for `first`'s character, its world's controls `owner`; none when the world's client version
    /// is no custom client's, so nothing started.
    pub(crate) fn start(first: &Arc<Control>, owner: &Weak<Mutex<MapControls>>) -> Option<Arc<MapStarted>> {
        let s = Arc::new_cyclic(|me| MapStarted {
            me: me.clone(),
            owner: owner.clone(),
            world: first.world.clone(),
            hash: first.hash,
            account: first.account.clone(),
            host: first.link.host.clone(),
            upgrade: first.link.handshake(),
            channel: OnceLock::new(),
            answered: AtomicBool::new(false),
            code: AtomicI32::new(0),
        });
        let carrier: Arc<dyn Carrier> = s.clone();
        let c = BotTransport::start_map(&s.world, carrier, &first.name, &first.account)?;
        let _ = s.channel.set(c);
        Some(s)
    }

    fn channel(&self) -> &Arc<BotChannel> {
        self.channel.get().expect("a started session's channel")
    }

    pub fn answered(&self) -> bool {
        self.answered.load(Ordering::SeqCst)
    }

    /// Its login's success code.
    pub fn code(&self) -> i32 {
        self.code.load(Ordering::SeqCst)
    }

    /// Whether its connection is closing: its player leaving or gone.
    pub fn leaving(&self) -> bool {
        let c = self.channel();
        Connection::closing(c.as_ref()) || Connection::closed(c.as_ref())
    }

    /// Held no more: a control attached again.
    pub fn resume(&self) {
        if let Some(me) = self.me.upgrade() {
            let carrier: Arc<dyn Carrier> = me;
            let _ = self.channel().resume(&carrier);
        }
    }

    /// No control left on it: held as a lost link's channel is.
    pub fn detach(&self) {
        self.channel().detach(self, false);
    }

    /// Its right gone and no control left on it: logged out as its own logout and a lost connection would.
    pub fn log_out(&self) {
        let c: Arc<dyn Connection> = self.channel().clone();
        self.world.hooks.log_out(c);
    }

    /// `then` with its world's controls, on the world's game thread.
    fn on_game_thread(&self, then: impl FnOnce(&mut MapControls, &Arc<MapStarted>) + Send + 'static) {
        let (owner, me) = (self.owner.clone(), self.me.clone());
        self.world.hooks.on_game_thread(Box::new(move || {
            if let (Some(owner), Some(me)) = (owner.upgrade(), me.upgrade()) {
                super::map_controls::with_controls(&owner, |owner| then(owner, &me));
            }
        }));
    }
}

impl Carrier for MapStarted {
    fn open_sent(&self) {}

    fn open_answered(&self) {}

    fn put(&self, _id: i32, _c: &Arc<BotChannel>) {}

    fn forget(&self, _id: i32, _c: &Arc<BotChannel>) {}

    fn close_channel(&self, _id: i32, _c: &Arc<BotChannel>, _reason: u8) {
        self.on_game_thread(|owner, me| owner.closed(me));
    }

    fn opened(&self, _w: Option<&Arc<World>>, _id: i32, status: u8, code: i32, _retry_after_ms: i32) {
        let ok = status == wire::OK;
        self.on_game_thread(move |owner, me| {
            if ok {
                me.answered.store(true, Ordering::SeqCst);
                me.code.store(code, Ordering::SeqCst);
            }
            owner.opened(me, ok, code);
        });
    }

    /// Never: a map's session is not of the hosted family.
    fn held(&self, _w: &Arc<World>, _id: i32) {}

    /// Dropped: every controller reads the character's own stream.
    fn data(&self, _c: &Arc<BotChannel>, _id: i32, _b: &[u8]) {}

    fn label(&self) -> String {
        format!("the map's session of {}", self.account)
    }

    fn host(&self) -> String {
        self.host.clone()
    }

    fn tls(&self) -> bool {
        self.upgrade.tls
    }

    fn client(&self) -> String {
        map_control::CLIENT.to_string()
    }

    fn map(&self) -> bool {
        true
    }

    fn upgrade(&self) -> Option<Arc<Handshake>> {
        Some(self.upgrade.clone())
    }
}
