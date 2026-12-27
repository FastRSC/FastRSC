//! The links to one server JVM signed in by one session token (bot-link's `LinkPool`): channels go on a live link with
//! room, and a new link is connected when none has, up to `max_links`, after a backoff of 250 ms doubling to 8 s while
//! connects keep failing. A managed channel is opened again, reattach only, when its link is lost.

use super::link::{self, BotLink, Channel, End, LinkErr, OpenRequest, Options, Receiver, Status, Welcome};
use super::sync::Locked;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct St {
    links: Vec<Arc<BotLink>>,
    failures: u32,
    next_connect: Option<Instant>,
    refusal: Option<(LinkErr, Instant)>,
}

pub struct LinkPool {
    uri: String,
    session: Mutex<String>,
    options: Options,
    max_links: usize,
    st: tokio::sync::Mutex<St>,
    closed: AtomicBool,
}

impl LinkPool {
    pub fn new(uri: &str, session: &str, options: Options, max_links: usize) -> Arc<LinkPool> {
        Arc::new(LinkPool {
            uri: uri.into(),
            session: Mutex::new(session.into()),
            options,
            max_links,
            st: tokio::sync::Mutex::new(St { links: Vec::new(), failures: 0, next_connect: None, refusal: None }),
            closed: AtomicBool::new(false),
        })
    }

    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// The JVM's WELCOME, connecting a link if none is up.
    pub async fn welcome(&self) -> Result<Welcome, LinkErr> {
        let mut st = self.st.lock().await;
        st.links.retain(|l| l.alive());
        if let Some(l) = st.links.first() {
            return l.welcome().ok_or_else(|| LinkErr::io("no WELCOME"));
        }
        let l = self.connect(&mut st, None).await?;
        l.welcome().ok_or_else(|| LinkErr::io("no WELCOME"))
    }

    /// Links up.
    pub async fn links(&self) -> usize {
        let mut st = self.st.lock().await;
        st.links.retain(|l| l.alive());
        st.links.len()
    }

    /// The first link's WELCOME without waiting on a connect under way; None for none.
    pub fn welcome_now(&self) -> Option<Welcome> {
        let st = self.st.try_lock().ok()?;
        st.links.iter().find(|l| l.alive()).and_then(|l| l.welcome())
    }

    /// A channel for `r` on a link with room; a link lost while it waits is replaced and the open made again, once.
    async fn open(
        &self,
        r: &OpenRequest,
        receiver: Option<Receiver>,
        refused_after: Option<Instant>,
    ) -> Result<Arc<Channel>, LinkErr> {
        let mut last = None;
        for attempt in 0..2 {
            let link = self.pick(refused_after).await?;
            match link.open(r, receiver.clone()).await {
                Ok(c) => return Ok(c),
                Err(e @ LinkErr::Refused { status, .. }) => {
                    if status != Status::BotLimit || attempt > 0 {
                        return Err(e);
                    }
                    last = Some(e);
                }
                Err(e) => {
                    if link.alive() {
                        return Err(e);
                    }
                    last = Some(e);
                }
            }
        }
        Err(last.expect("an attempt"))
    }

    /// A channel the pool keeps open across lost links, raw to `receiver`.
    pub async fn open_managed(
        self: &Arc<Self>,
        r: OpenRequest,
        receiver: Receiver,
        listener: Arc<dyn Listener>,
    ) -> Result<Arc<Managed>, LinkErr> {
        let mut reopen = r.clone();
        reopen.reattach_only = true;
        let m = Arc::new(Managed {
            pool: self.clone(),
            request: r,
            reopen,
            receiver,
            listener,
            current: Mutex::new(None),
            stopped: AtomicBool::new(false),
        });
        let c = self.open(&m.request, Some(m.receiver.clone()), None).await?;
        m.attach(c);
        Ok(m)
    }

    async fn pick(&self, refused_after: Option<Instant>) -> Result<Arc<BotLink>, LinkErr> {
        let mut st = self.st.lock().await;
        if self.closed.load(Ordering::SeqCst) {
            return Err(LinkErr::io("link pool closed"));
        }
        st.links.retain(|l| l.alive());
        let mut best: Option<&Arc<BotLink>> = None;
        for l in &st.links {
            let max = l.welcome().map(|w| w.max_channels).unwrap_or(0) as usize;
            if l.load() < max && best.map(|b| l.load() < b.load()).unwrap_or(true) {
                best = Some(l);
            }
        }
        if let Some(b) = best {
            return Ok(b.clone());
        }
        if st.links.len() < self.max_links {
            return self.connect(&mut st, refused_after).await;
        }
        let per = st.links.first().and_then(|l| l.welcome()).map(|w| w.max_channels).unwrap_or(0);
        Err(LinkErr::io(format!("every link to {} is full: {} links of {} channels", self.uri, self.max_links, per)))
    }

    /// A new link, after the backoff; under the lock.
    async fn connect(&self, st: &mut St, refused_after: Option<Instant>) -> Result<Arc<BotLink>, LinkErr> {
        if let (Some((r, at)), Some(after)) = (&st.refusal, refused_after) {
            if *at > after {
                return Err(r.clone());
            }
        }
        if let Some(next) = st.next_connect {
            if next > Instant::now() {
                tokio::time::sleep_until(next.into()).await;
            }
        }
        let session = self.session.locked().clone();
        match BotLink::connect(&self.uri, &session, self.options.clone()).await {
            Ok(l) => {
                st.failures = 0;
                st.next_connect = None;
                st.refusal = None;
                st.links.push(l.clone());
                Ok(l)
            }
            Err(e) => {
                st.failures += 1;
                let backoff = std::cmp::min(8_000, 250u64 << std::cmp::min(5, st.failures - 1));
                st.next_connect = Some(Instant::now() + Duration::from_millis(backoff));
                if e.refused_connect() {
                    st.refusal = Some((e.clone(), Instant::now()));
                }
                Err(e)
            }
        }
    }

    /// The links connected from now on signed in by `session`, at once, its backoff and any refusal forgotten: the
    /// machine signed in again. The links up keep the session they connected with until they are lost.
    pub async fn set_session(&self, session: &str) {
        let mut st = self.st.lock().await;
        *self.session.locked() = session.into();
        st.failures = 0;
        st.next_connect = None;
        st.refusal = None;
    }

    /// When the backoff lets the next connect begin; None when it may begin now.
    pub async fn next_connect(&self) -> Option<Instant> {
        self.st.lock().await.next_connect
    }

    pub fn closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    pub async fn close(&self) {
        let all = {
            let mut st = self.st.lock().await;
            self.closed.store(true, Ordering::SeqCst);
            std::mem::take(&mut st.links)
        };
        for l in all {
            l.close().await;
        }
    }
}

/// What a managed channel tells its owner.
pub trait Listener: Send + Sync {
    /// Its link was lost: what the channel's stream had begun of a frame will never end, and the reopens begin.
    fn lost(&self) {}
    /// A reopen reattached: the server sends the full login state on `c`.
    fn reattached(&self, c: &Arc<Channel>);
    /// It will not be reopened: `why` ended it, or `error` refused the reopen.
    fn ended(&self, why: End, error: Option<LinkErr>);
}

pub struct Managed {
    pool: Arc<LinkPool>,
    request: OpenRequest,
    reopen: OpenRequest,
    receiver: Receiver,
    listener: Arc<dyn Listener>,
    current: Mutex<Option<Arc<Channel>>>,
    stopped: AtomicBool,
}

impl Managed {
    /// The channel now: ended while a reopen is under way, or for good once `ended` was called.
    pub fn current(&self) -> Option<Arc<Channel>> {
        self.current.locked().clone()
    }

    /// `b` on the channel now; false, the bytes dropped, while it is between links or after it ended.
    pub fn send(&self, b: &[u8]) -> bool {
        match self.current() {
            Some(c) => c.send(b).is_ok(),
            None => false,
        }
    }

    /// Stops reopening and closes the channel.
    pub fn close(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        if let Some(c) = self.current() {
            c.close();
        }
    }

    fn attach(self: &Arc<Self>, c: Arc<Channel>) {
        *self.current.locked() = Some(c.clone());
        let me = self.clone();
        c.on_end(Box::new(move |why| {
            if why == End::LinkLost && !me.stopped.load(Ordering::SeqCst) && !me.pool.closed() {
                let again = me.clone();
                // A panic while reopening ends the channel as a failed reopen would, rather than leave it between links.
                super::sync::spawn(async move { me.reopen().await }, move |m| {
                    (again.pool.options.log)(&format!("bot link: reopening {} failed: {}", again.request.username, m));
                    again.listener.ended(End::LinkLost, None);
                });
            } else {
                me.listener.ended(why, None);
            }
        }));
    }

    /// Opens again, reattach only, until four hold times have passed.
    async fn reopen(self: Arc<Self>) {
        let lost_at = Instant::now();
        self.listener.lost();
        let mut hold_s: u64 = 30;
        if let Some(was) = self.current() {
            if let Some(w) = was.link().welcome() {
                hold_s = std::cmp::max(1, w.hold_s) as u64;
            }
        }
        let deadline = Instant::now() + Duration::from_secs(hold_s * 4);
        let mut backoff: i64 = 250;
        let mut last: Option<LinkErr> = None;
        while !self.stopped.load(Ordering::SeqCst) && !self.pool.closed() && Instant::now() < deadline {
            let mut hint: i64 = 0;
            match self.pool.open(&self.reopen, Some(self.receiver.clone()), Some(lost_at)).await {
                Ok(c) => {
                    self.attach(c.clone());
                    self.listener.reattached(&c);
                    return;
                }
                Err(e @ LinkErr::Refused { .. }) => {
                    let LinkErr::Refused { status, code, retry_after_ms, .. } = &e else { unreachable!() };
                    let departing = *status == Status::Refused && *code == 4;
                    let throttled = *status == Status::Throttled && !self.pool.options.wait_out_throttled;
                    if !departing && !throttled {
                        self.listener.ended(End::LinkLost, Some(e));
                        return;
                    }
                    hint = if throttled { *retry_after_ms } else { 0 };
                    last = Some(e);
                }
                Err(e @ LinkErr::Server { .. }) => {
                    if e.refuses_every_link() {
                        self.listener.ended(End::LinkLost, Some(e));
                        return;
                    }
                    last = Some(e);
                }
                Err(e) => {
                    if e.refused_connect() {
                        self.listener.ended(End::LinkLost, Some(e));
                        return;
                    }
                    last = Some(e);
                }
            }
            let wait = std::cmp::max(backoff, hint);
            let left = deadline.saturating_duration_since(Instant::now()).as_millis() as i64;
            if wait > left {
                break;
            }
            tokio::time::sleep(Duration::from_millis(link::retry_wait_ms(wait, left) as u64)).await;
            backoff = std::cmp::min(4_000, backoff * 2);
        }
        self.listener.ended(End::LinkLost, last);
    }
}
