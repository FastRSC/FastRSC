//! `StaffAuth`: the map's sessions, staff's and those of users owning characters. A sign-in proved elsewhere (a
//! provider's grant) starts a session the logins keep ([`StaffAuth::adopt`]), whose token the browser holds in an
//! `HttpOnly` cookie: the session lives in the API's database, so it outlives this service, and lasts until its
//! logout, its expiry (the API's: a while after its last use, renewed by each use, and a longest length after its
//! login) or its revocation (a change of group, an unlink of its login). This service only keeps what the API last
//! answered for a token, for [`CHECKED_MS`], and asks again after that, at each map token's minting, and every
//! [`StaffAuth::revalidate`] while a map token minted for it may be live; a session the API no longer answers for ends
//! here too, and `ended` hears its token, and a session the API answers for in another scope than before (staff's no
//! more, another group or other reads of staff's, or other characters) is told of ([`StaffAuth::on_rescope`]), so the
//! worlds end its map links; while the API cannot be reached, a session whose last answer came at most [`CHECKED_MS`]
//! before the first failure (as fresh as an answer is ever believed: every session with a map token live is) is held
//! to that answer for as long as the logins say ([`StaffLogins::held_while_unreachable`]), and a session not held is
//! neither logged out nor served. A token reaches it from the cookie, or in a tab of its own from [`HEADER`] alone,
//! never from a URL, and a token it did not hand out is no session. A logout the API could not take is offered again
//! at each [`StaffAuth::sweep`]. Thread-safe.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, RwLock};

use crate::http::Request;
use crate::logger::{Level, Logger};
use crate::map::staff_logins::{Live, Login, StaffLogins, Started};

/// The session cookie's name unless the settings name another (`session_cookie`).
pub const COOKIE: &str = "worldmap_session";

/// The header a tab of its own sends its session's token in, in place of the cookie: a View as tab
/// (docs/staff-pages.md, View as), which keeps the token in its `sessionStorage`. A request carrying it is that
/// tab's, its session the header's alone, none for a value that is no token (the tab's session ended), and its
/// answers never set or drop the cookie.
pub const HEADER: &str = "Fastrsc-View-As";

/// How long an answer of the API's for a token is believed before the API is asked again.
pub const CHECKED_MS: i64 = 30_000;

/// The most tokens remembered as no session's, so a stream of made-up tokens does not each reach the API twice.
const MAX_UNKNOWN: usize = 4096;

/// The tokens the API hands out: 256 random bits as URL-safe base64 (`[A-Za-z0-9_-]{43}`). Anything else is asked of
/// no one.
fn is_token(t: &str) -> bool {
    t.len() == 43 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An account logged in to the map, as the API last answered for it.
#[derive(Debug)]
pub struct Session {
    token: String,
    state: Mutex<State>,
}

#[derive(Debug)]
struct State {
    login: Login,
    expires_ms: i64,
    checked_ms: i64,
    /// Until when a map token minted for it may be live, epoch ms ([`StaffAuth::mapped`]).
    mapped_until_ms: i64,
}

impl Session {
    fn new(token: String, live: Live, now_ms: i64) -> Session {
        Session {
            token,
            state: Mutex::new(State {
                login: live.login,
                expires_ms: live.expires_ms,
                checked_ms: now_ms,
                mapped_until_ms: 0,
            }),
        }
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn login(&self) -> Login {
        lock(&self.state).login.clone()
    }

    /// When the session ends unless used again, epoch ms.
    pub fn expires_ms(&self) -> i64 {
        lock(&self.state).expires_ms
    }

    /// When the logins last answered for it, epoch ms: what is known of it is as of then.
    pub fn checked_ms(&self) -> i64 {
        lock(&self.state).checked_ms
    }

    fn mapped_until_ms(&self) -> i64 {
        lock(&self.state).mapped_until_ms
    }
}

/// What is known of a token now: its live session, or none; `known` is false when the API could not be asked and no
/// answer of its for the token is held, so that none means only that this service cannot tell.
#[derive(Clone, Debug)]
pub struct Check {
    pub session: Option<Arc<Session>>,
    pub known: bool,
}

impl Check {
    const NONE: Check = Check { session: None, known: true };
    const UNKNOWN: Check = Check { session: None, known: false };

    /// Whether the API could not be asked whether the token has a session.
    pub fn unknown(&self) -> bool {
        !self.known
    }
}

/// What the API answered for a token: its session, none, or nothing at all (it could not be reached).
#[derive(Clone)]
struct Answer {
    live: Option<Live>,
    reached: bool,
}

/// An answer being awaited: every asker of one token waits on the one call.
#[derive(Default)]
struct Pending {
    answer: Mutex<Option<Answer>>,
    done: Condvar,
}

/// Tokens no session has here, by token: when the API said so, or when the session ended here; in the order first
/// named (`LinkedHashMap`).
#[derive(Default)]
struct Unknown {
    by_token: HashMap<String, (u64, i64)>,
    order: BTreeMap<u64, String>,
    next: u64,
}

impl Unknown {
    fn get(&self, token: &str) -> Option<i64> {
        self.by_token.get(token).map(|&(_, said)| said)
    }

    fn put(&mut self, token: &str, said: i64) {
        if let Some(e) = self.by_token.get_mut(token) {
            e.1 = said;
            return;
        }
        let seq = self.next;
        self.next += 1;
        self.by_token.insert(token.to_string(), (seq, said));
        self.order.insert(seq, token.to_string());
    }

    fn remove_first(&mut self) {
        if let Some((_, token)) = self.order.pop_first() {
            self.by_token.remove(&token);
        }
    }

    fn remove_if(&mut self, gone: impl Fn(i64) -> bool) {
        let by_token = &mut self.by_token;
        self.order.retain(|_, token| {
            let keep = !gone(by_token[token.as_str()].1);
            if !keep {
                by_token.remove(token.as_str());
            }
            keep
        });
    }

    fn len(&self) -> usize {
        self.by_token.len()
    }
}

type Heard = Box<dyn Fn(&str) + Send + Sync>;

pub struct StaffAuth {
    logins: Arc<dyn StaffLogins>,
    /// [`StaffLogins::held_while_unreachable`], ms.
    held_ms: i64,
    /// When the logins first could not be asked since they last answered, epoch ms; -1 while they answer.
    unreachable_since: AtomicI64,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    ended: Heard,
    rescoped: RwLock<Vec<Heard>>,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    unknown: Mutex<Unknown>,
    asking: Mutex<HashMap<String, Arc<Pending>>>,
    /// Tokens whose logout the API could not take: no session's here meanwhile, offered to the API again.
    unrecorded: Mutex<HashSet<String>>,
    closing: AtomicBool,
    cookie: String,
    former_cookies: Vec<String>,
    log: Logger,
}

impl StaffAuth {
    /// - `clock`: epoch ms
    /// - `cookie`: the session cookie's name
    /// - `former_cookies`: names the cookie had before, read when it is absent, so that a session outlives a rename
    pub fn new(
        logins: Arc<dyn StaffLogins>,
        clock: Arc<dyn Fn() -> i64 + Send + Sync>,
        ended: impl Fn(&str) + Send + Sync + 'static,
        cookie: &str,
        former_cookies: &[String],
        log: Logger,
    ) -> StaffAuth {
        let held_ms = i64::try_from(logins.held_while_unreachable().as_millis()).unwrap_or(i64::MAX);
        StaffAuth {
            logins,
            held_ms,
            unreachable_since: AtomicI64::new(-1),
            clock,
            ended: Box::new(ended),
            rescoped: RwLock::new(Vec::new()),
            sessions: Mutex::new(HashMap::new()),
            unknown: Mutex::new(Unknown::default()),
            asking: Mutex::new(HashMap::new()),
            unrecorded: Mutex::new(HashSet::new()),
            closing: AtomicBool::new(false),
            cookie: cookie.to_string(),
            former_cookies: former_cookies.to_vec(),
            log,
        }
    }

    fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Has `rescoped` hear, beside those before it, the token of a session the logins answered for in another scope
    /// ([`same_scope`]), whose map links the worlds end, for the page to open them again in it.
    pub fn on_rescope(&self, rescoped: impl Fn(&str) + Send + Sync + 'static) {
        self.rescoped.write().unwrap_or_else(PoisonError::into_inner).push(Box::new(rescoped));
    }

    /// The session of `token` as last answered for, without asking; none for none held.
    pub fn known(&self, token: &str) -> Option<Arc<Session>> {
        lock(&self.sessions).get(token).cloned()
    }

    /// The session cookie's name.
    pub fn cookie(&self) -> &str {
        &self.cookie
    }

    /// The names the session cookie had before, which a response drops once it sets the cookie.
    pub fn former_cookies(&self) -> &[String] {
        &self.former_cookies
    }

    /// A session the logins started for a sign-in proved elsewhere (a provider's grant), kept here; none once the
    /// service is stopping.
    pub fn adopt(&self, started: Started) -> Option<Arc<Session>> {
        if self.closing.load(Ordering::SeqCst) {
            return None;
        }
        let s = Arc::new(Session::new(started.token, started.live, self.now()));
        lock(&self.sessions).insert(s.token.clone(), Arc::clone(&s));
        let l = s.login();
        self.info(&format!("website sign-in: {} ({}), session {}", l.username, l.group_name, l.session));
        Some(s)
    }

    /// The live session the request's cookie names; none for none.
    pub fn session_of(&self, request: &Request) -> Option<Arc<Session>> {
        self.session(self.token(request).as_deref())
    }

    /// The live session of `token`, as the API answered for it in the last [`CHECKED_MS`]; none for none.
    pub fn session(&self, token: Option<&str>) -> Option<Arc<Session>> {
        let token = token?;
        let s = self.known(token);
        if let Some(s) = s
            && self.now() - s.checked_ms() < CHECKED_MS
        {
            return Some(s);
        }
        self.ask(token).session
    }

    /// The live session of `token` as the API answers for it now: at a map token's minting; none for none.
    pub fn checked(&self, token: Option<&str>) -> Option<Arc<Session>> {
        self.check(token).session
    }

    /// [`checked`](Self::checked), telling apart a token that has no session from one the API could not be asked
    /// about.
    pub fn check(&self, token: Option<&str>) -> Check {
        match token {
            None => Check::NONE,
            Some(t) => self.ask(t),
        }
    }

    /// Whether `token` is one no session has: a cookie the browser may drop.
    pub fn refused(&self, token: Option<&str>) -> bool {
        let Some(token) = token else { return false };
        if !is_token(token) || lock(&self.unrecorded).contains(token) {
            return true;
        }
        lock(&self.unknown).get(token).is_some()
    }

    /// Whether `s` was answered for by the logins within [`CHECKED_MS`]: not a session held to an older answer while
    /// they cannot be asked.
    pub fn current(&self, s: &Session) -> bool {
        self.now() - s.checked_ms() < CHECKED_MS
    }

    /// Whether `s` is still a live session of this service's.
    pub fn live(&self, s: &Arc<Session>) -> bool {
        lock(&self.sessions).get(&s.token).is_some_and(|h| Arc::ptr_eq(h, s))
    }

    /// The API's answer for `token`: the session kept up to date, or ended here when the API has none. While the API
    /// cannot be reached, the session as it was last answered for, for as long as the logins hold one, and after that
    /// [`Check::unknown`].
    fn ask(&self, token: &str) -> Check {
        if !is_token(token) {
            return Check::NONE;
        }
        let asked = self.now();
        if lock(&self.unrecorded).contains(token) || self.unknown_since(token, asked - CHECKED_MS) {
            self.end(token, None);
            return Check::NONE;
        }
        let a = self.answer(token);
        if !a.reached {
            return match self.fallback(token, asked) {
                Some(held) => Check { session: Some(held), known: true },
                None => Check::UNKNOWN,
            };
        }
        let Some(live) = a.live else {
            self.end(token, Some("the logins hold it no more"));
            return Check::NONE;
        };
        let mut before: Option<Login> = None;
        let s = {
            let mut sessions = lock(&self.sessions);
            let was = sessions.get(token).cloned();
            // A logout or a refusal since this question was asked wins over its answer.
            if self.unknown_since(token, asked) {
                was
            } else {
                match was {
                    None => {
                        let s = Arc::new(Session::new(token.to_string(), live.clone(), asked));
                        sessions.insert(token.to_string(), Arc::clone(&s));
                        Some(s)
                    }
                    Some(w) => {
                        let mut st = lock(&w.state);
                        before = Some(std::mem::replace(&mut st.login, live.login.clone()));
                        st.expires_ms = live.expires_ms;
                        st.checked_ms = asked;
                        drop(st);
                        Some(w)
                    }
                }
            }
        };
        if self.unknown_since(token, asked) {
            self.end(token, None);
            return Check::NONE;
        }
        if let Some(was) = before
            && !same_scope(&was, &live.login)
        {
            // The session stays, in another scope: its map links open again in the new one.
            self.info(&format!("map session {} of {}: its scope changed", live.login.session, live.login.username));
            for r in self.rescoped.read().unwrap_or_else(PoisonError::into_inner).iter() {
                r(token);
            }
        }
        Check { session: s, known: true }
    }

    /// The API's answer for `token`, one call however many ask for it at once.
    fn answer(&self, token: &str) -> Answer {
        let mine = Arc::new(Pending::default());
        let theirs = {
            let mut asking = lock(&self.asking);
            match asking.get(token) {
                Some(t) => Some(Arc::clone(t)),
                None => {
                    asking.insert(token.to_string(), Arc::clone(&mine));
                    None
                }
            }
        };
        if let Some(t) = theirs {
            let mut a = lock(&t.answer);
            while a.is_none() {
                a = t.done.wait(a).unwrap_or_else(PoisonError::into_inner);
            }
            return a.clone().expect("waited for");
        }
        let a = match self.logins.resolve(token) {
            Ok(live) => {
                self.unreachable_since.store(-1, Ordering::SeqCst);
                Answer { live, reached: true }
            }
            Err(e) => {
                self.warn(&format!("map session: the logins could not be asked: {}", e.0));
                let _ = self.unreachable_since.compare_exchange(-1, self.now(), Ordering::SeqCst, Ordering::SeqCst);
                Answer { live: None, reached: false }
            }
        };
        {
            let mut asking = lock(&self.asking);
            if asking.get(token).is_some_and(|p| Arc::ptr_eq(p, &mine)) {
                asking.remove(token);
            }
        }
        *lock(&mine.answer) = Some(a.clone());
        mine.done.notify_all();
        a
    }

    /// The session of `token` as last answered for, while it is [`held`](Self::held).
    fn fallback(&self, token: &str, now: i64) -> Option<Arc<Session>> {
        let s = self.known(token)?;
        if self.held(&s, now) {
            return Some(s);
        }
        let removed = {
            let mut sessions = lock(&self.sessions);
            if sessions.get(token).is_some_and(|h| Arc::ptr_eq(h, &s)) {
                sessions.remove(token);
                true
            } else {
                false
            }
        };
        if removed {
            let l = s.login();
            self.info(&format!("map session {} of {} ended: the logins could not be asked", l.session, l.username));
            (self.ended)(token);
        }
        None
    }

    /// Whether `s` is held to its last answer while the logins cannot be asked: that answer came at most
    /// [`CHECKED_MS`] before they first could not be (so it misses no revocation an answer believed anyway would not),
    /// it is younger than the logins' hold, and the session has not ended.
    fn held(&self, s: &Session, now: i64) -> bool {
        let since = self.unreachable_since.load(Ordering::SeqCst);
        let (expires, checked) = {
            let st = lock(&s.state);
            (st.expires_ms, st.checked_ms)
        };
        now < expires
            && now.wrapping_sub(checked) < self.held_ms
            && checked >= (if since < 0 { now } else { since }).wrapping_sub(CHECKED_MS)
    }

    /// Whether `token` was named no session's at `since` or after.
    fn unknown_since(&self, token: &str, since: i64) -> bool {
        lock(&self.unknown).get(token).is_some_and(|said| said >= since)
    }

    /// Ends the session of `token` here, if there is one, remembering the token as no session's.
    fn end(&self, token: &str, why: Option<&str>) {
        let now = self.now();
        {
            let mut unknown = lock(&self.unknown);
            let said = now.max(unknown.get(token).unwrap_or(now));
            unknown.put(token, said);
            if unknown.len() > MAX_UNKNOWN {
                unknown.remove_first();
            }
        }
        let gone = lock(&self.sessions).remove(token);
        if let Some(gone) = gone {
            if let Some(why) = why {
                let l = gone.login();
                self.info(&format!("map session {} of {} ended: {why}", l.session, l.username));
            }
            (self.ended)(token);
        }
    }

    /// The session token of the request's [`HEADER`], for a request that carries it (none when its value is no
    /// token: never the cookie's then), else of its cookie, else of a cookie of a former name; none for none. Nothing
    /// else of the request names a session.
    pub fn token(&self, request: &Request) -> Option<String> {
        if let Some(tab) = request.header(HEADER) {
            return is_token(tab).then(|| tab.to_string());
        }
        self.cookie_token(request)
    }

    /// The session token of the request's cookie, else of a cookie of a former name, whatever [`HEADER`] says; none
    /// for none: the browser's sign-in, which a provider's sign-in replaces.
    pub fn cookie_token(&self, request: &Request) -> Option<String> {
        let cookies = request.cookies();
        let mut t = cookie(&cookies, &self.cookie);
        let mut i = 0;
        while t.is_none() && i < self.former_cookies.len() {
            t = cookie(&cookies, &self.former_cookies[i]);
            i += 1;
        }
        t
    }

    /// The former names of the request's cookies that are this service's to drop: those holding the token
    /// [`token`](Self::token) reads. One holding another token is another service's of that name, and is left as
    /// it is.
    pub fn former_cookies_to_drop(&self, request: &Request) -> Vec<String> {
        let Some(t) = self.cookie_token(request) else { return Vec::new() };
        let cookies = request.cookies();
        self.former_cookies.iter().filter(|name| cookie(&cookies, name).as_deref() == Some(&t)).cloned().collect()
    }

    /// A map token minted for `s` that may be live until `until_ms`: until then the session is asked about every
    /// [`revalidate`](Self::revalidate), so a change of its scope reaches its links within one.
    pub fn mapped(&self, s: &Session, until_ms: i64) {
        let mut st = lock(&s.state);
        if until_ms > st.mapped_until_ms {
            st.mapped_until_ms = until_ms;
        }
    }

    /// Ends the session of `token` here and at the API, by its token. A logout the API cannot take now is offered
    /// again at each [`sweep`](Self::sweep), and the token is no session's here meanwhile.
    pub fn logout(&self, token: Option<&str>) {
        let Some(token) = token.filter(|t| is_token(t)) else { return };
        self.end(token, Some("logout"));
        if let Err(e) = self.logins.logout(token) {
            lock(&self.unrecorded).insert(token.to_string());
            self.warn(&format!("map logout: the logins could not take it, and are asked again: {}", e.0));
        }
    }

    /// Forgets the sessions with no map token live that the API was not asked about lately (the API keeps them), but
    /// those held while it cannot be reached, and offers the API the logouts it could not take; now and then.
    pub fn sweep(&self) {
        let now = self.now();
        let away = self.unreachable_since.load(Ordering::SeqCst) >= 0;
        for s in self.sessions() {
            let forget = !open(&s, now) && now - s.checked_ms() >= CHECKED_MS && !(away && self.held(&s, now));
            if forget {
                let mut sessions = lock(&self.sessions);
                if sessions.get(&s.token).is_some_and(|h| Arc::ptr_eq(h, &s)) {
                    sessions.remove(&s.token);
                }
            }
        }
        lock(&self.unknown).remove_if(|said| now - said >= CHECKED_MS);
        let unrecorded: Vec<String> = lock(&self.unrecorded).iter().cloned().collect();
        for token in unrecorded {
            if self.logins.logout(&token).is_err() {
                return;
            }
            lock(&self.unrecorded).remove(&token);
        }
    }

    /// Asks the API about every session with a map token live ([`mapped`](Self::mapped)), which renews it, ending
    /// here those it no longer holds (a demoted moderator's map links end, and open again as the public's); now and
    /// then. Once the API cannot be reached, the rest are held to their last answers without asking.
    pub fn revalidate(&self) {
        let mut away = false;
        for s in self.sessions() {
            if !open(&s, self.now()) {
                continue;
            }
            if away {
                self.fallback(&s.token, self.now());
            } else {
                let asked = self.now();
                self.ask(&s.token);
                away = self.live(&s) && s.checked_ms() < asked;
            }
        }
    }

    /// Refuses every sign-in from now on; at the service's stop. The sessions are the API's, and outlive the service.
    pub fn stop(&self) {
        self.closing.store(true, Ordering::SeqCst);
    }

    pub fn sessions(&self) -> Vec<Arc<Session>> {
        lock(&self.sessions).values().cloned().collect()
    }

    fn info(&self, line: &str) {
        (self.log)(Level::Info, line);
    }

    fn warn(&self, line: &str) {
        (self.log)(Level::Warn, line);
    }
}

/// Whether the request is a tab's of its own, its session named by [`HEADER`], whatever the cookie holds.
pub fn tab_scoped(request: &Request) -> bool {
    request.header(HEADER).is_some()
}

/// Whether `a` and `b` are sent the same: staff's view of the same group with the same reads (`StaffScope`), or the
/// same characters in full.
pub fn same_scope(a: &Login, b: &Login) -> bool {
    a.staff == b.staff
        && a.characters == b.characters
        && a.banned == b.banned
        && (!a.staff || (a.group == b.group && a.reads == b.reads))
}

/// Whether a map token minted for `s` may be live at `now`.
fn open(s: &Session, now: i64) -> bool {
    s.mapped_until_ms() > now
}

fn cookie(cookies: &[(String, String)], name: &str) -> Option<String> {
    cookies.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone())
}
