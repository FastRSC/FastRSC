//! `DetailFanout`: bot fields sent only to the viewers that ask for the bot, as `bx` frames: every detail field to a
//! viewer watching it, the first line of its description (`doing`) to one listing it. A viewer gets a bot's fields
//! whole, absent ones as null, when it starts asking for them, then each change. Entries are `username` plus fields, a
//! null field is one that is gone. Anonymous viewers get neither description, dialog nor windows.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use fastrsc_java::map::HashSet;
use fastrsc_map::json::Node;

use crate::dto::BotLiveDto;
use crate::obj::{Obj, ToObj, node_equals, node_put};
use crate::stream::stream_registry::envelope_json;
use crate::stream::{Message, StreamClient};

pub const TICK: &str = "serverTick";
pub const DESCRIPTION: &str = "description";
pub const DIALOG: &str = "dialog";
pub const WINDOWS: &str = "windows";
pub const FATIGUE: &str = "fatiguePercent";
pub const DOING: &str = "doing";

pub const MAX_WATCHED: usize = 64;
pub const MAX_LISTED: usize = 512;

const AUTHED_ONLY: [&str; 3] = [DESCRIPTION, DIALOG, WINDOWS];

/// Whether an anonymous viewer may see the bot named.
pub type Visibility = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// The bots a viewer asks detail for: `HashSet`s, whose order is the order of a frame's entries.
struct Interest {
    client: Arc<StreamClient>,
    watched: HashSet<String>,
    listed: HashSet<String>,
}

type Props = Vec<(String, Node)>;

struct Inner {
    interests: HashMap<u64, Interest>,
    details: HashMap<String, Props>,
    doing: HashMap<String, Option<String>>,
}

pub struct DetailFanout {
    visible: Visibility,
    inner: Mutex<Inner>,
}

impl DetailFanout {
    /// `visible` is the application's [`crate::live::AnonymousView::shows_detail`].
    pub fn new(visible: Visibility) -> DetailFanout {
        DetailFanout {
            visible,
            inner: Mutex::new(Inner { interests: HashMap::new(), details: HashMap::new(), doing: HashMap::new() }),
        }
    }

    /// Replaces the bots `client` asks detail for, sending the ones it did not have yet whole. A bot it may not see is
    /// left out, and each set is cut to its cap.
    pub fn interest(&self, client: &Arc<StreamClient>, watched: &[String], listed: &[String]) {
        let mut inner = self.inner.lock().unwrap();
        let w = self.capped(watched, MAX_WATCHED, client);
        let mut l = self.capped(listed, MAX_LISTED, client);
        l.retain(|b| !w.contains(b));
        let empty = (HashSet::new(), HashSet::new());
        let was = inner.interests.remove(&client.serial()).map_or(empty, |i| (i.watched, i.listed));
        send(&inner, client, &w, &l, &was);
        inner.interests.insert(client.serial(), Interest { client: Arc::clone(client), watched: w, listed: l });
    }

    /// Sends `client` the fields of every bot it asks for whole, for a viewer whose bots were replaced.
    pub fn resend(&self, client: &Arc<StreamClient>) {
        let inner = self.inner.lock().unwrap();
        if let Some(i) = inner.interests.get(&client.serial()) {
            send(&inner, client, &i.watched, &i.listed, &(HashSet::new(), HashSet::new()));
        }
    }

    pub fn forget(&self, client: &StreamClient) {
        self.inner.lock().unwrap().interests.remove(&client.serial());
    }

    /// Takes in a flush's changed bots and sends each viewer what changed of the bots it asks for.
    pub fn flush(&self, changed: &[BotLiveDto]) {
        let mut inner = self.inner.lock().unwrap();
        let mut authed_delta: HashMap<String, Props> = HashMap::new();
        let mut doing_delta: HashMap<String, Props> = HashMap::new();
        for b in changed {
            let cur = detail(b);
            let prev = inner.details.insert(b.username.clone(), cur.clone());
            if let Some(d) = delta(&b.username, prev.as_ref(), &cur) {
                authed_delta.insert(b.username.clone(), d);
            }
            let line = first_line(b.description.as_deref()).map(str::to_string);
            let before = inner.doing.insert(b.username.clone(), line.clone());
            if before.flatten() != line {
                let mut e = entry(&b.username);
                node_put(&mut e, DOING, line.map_or(Node::Null, Node::Str));
                doing_delta.insert(b.username.clone(), e);
            }
        }
        if authed_delta.is_empty() && doing_delta.is_empty() {
            return;
        }
        let mut anon_delta: HashMap<String, Props> = HashMap::new();
        for (k, v) in &authed_delta {
            let a = scoped(v.clone(), false);
            if a.len() > 1 {
                anon_delta.insert(k.clone(), a);
            }
        }
        for i in inner.interests.values() {
            if !i.client.live_frames() {
                continue;
            }
            let watched_delta = if i.client.authed() { &authed_delta } else { &anon_delta };
            let mut out = Vec::new();
            for bot in i.watched.iter() {
                if let Some(d) = watched_delta.get(bot) {
                    out.push(d.clone());
                }
            }
            if i.client.authed() {
                for bot in i.listed.iter() {
                    if let Some(d) = doing_delta.get(bot) {
                        out.push(d.clone());
                    }
                }
            }
            if !out.is_empty() {
                i.client.offer(frame(out));
            }
        }
    }

    fn capped(&self, bots: &[String], cap: usize, client: &StreamClient) -> HashSet<String> {
        let mut out = HashSet::new();
        for bot in bots {
            if out.len() >= cap {
                break;
            }
            if client.authed() || (self.visible)(bot) {
                out.add(bot.clone());
            }
        }
        out
    }
}

fn send(
    inner: &Inner,
    client: &StreamClient,
    watched: &HashSet<String>,
    listed: &HashSet<String>,
    had: &(HashSet<String>, HashSet<String>),
) {
    let mut seed = Vec::new();
    for bot in watched.iter() {
        if let Some(d) = inner.details.get(bot)
            && !had.0.contains(bot)
        {
            let mut whole = d.clone();
            for field in [DESCRIPTION, DIALOG, FATIGUE, WINDOWS] {
                if !whole.iter().any(|(k, _)| k == field) {
                    whole.push((field.to_string(), Node::Null));
                }
            }
            seed.push(scoped(whole, client.authed()));
        }
    }
    if client.authed() {
        for bot in listed.iter() {
            if !had.1.contains(bot)
                && let Some(doing) = inner.doing.get(bot)
            {
                let mut e = entry(bot);
                node_put(&mut e, DOING, doing.clone().map_or(Node::Null, Node::Str));
                seed.push(e);
            }
        }
    }
    if !seed.is_empty() && client.live_frames() {
        client.offer(frame(seed));
    }
}

fn detail(b: &BotLiveDto) -> Props {
    let mut n = entry(&b.username);
    if let Some(t) = b.server_tick {
        node_put(&mut n, TICK, Node::Long(t));
    }
    if let Some(d) = &b.description {
        node_put(&mut n, DESCRIPTION, Node::Str(d.clone()));
    }
    if let Some(d) = b.dialog.as_ref().filter(|d| !d.is_empty()) {
        node_put(&mut n, DIALOG, Obj::from(d.as_slice()).to_node());
    }
    if let Some(f) = b.fatigue_percent {
        node_put(&mut n, FATIGUE, Node::Double(f));
    }
    if let Some(w) = &b.windows {
        node_put(&mut n, WINDOWS, w.to_obj().to_node());
    }
    n
}

fn delta(bot: &str, prev: Option<&Props>, cur: &Props) -> Option<Props> {
    let Some(prev) = prev else { return (cur.len() > 1).then(|| cur.clone()) };
    let mut d: Option<Props> = None;
    for (k, v) in cur {
        let was = prev.iter().find(|(p, _)| p == k).map(|(_, v)| v);
        if !was.is_some_and(|w| node_equals(v, w)) {
            node_put(d.get_or_insert_with(|| entry(bot)), k, v.clone());
        }
    }
    for (k, _) in prev {
        if !cur.iter().any(|(c, _)| c == k) {
            node_put(d.get_or_insert_with(|| entry(bot)), k, Node::Null);
        }
    }
    d
}

fn scoped(mut entry: Props, authed: bool) -> Props {
    if !authed {
        entry.retain(|(k, _)| !AUTHED_ONLY.contains(&k.as_str()));
    }
    entry
}

fn entry(bot: &str) -> Props {
    vec![("username".to_string(), Node::Str(bot.to_string()))]
}

fn frame(entries: Vec<Props>) -> Message {
    Message::text(envelope_json("bx", &Obj::List(entries.into_iter().map(|e| Obj::Tree(Node::Object(e))).collect())))
}

pub fn first_line(description: Option<&str>) -> Option<&str> {
    let d = description?;
    Some(d.find('\n').map_or(d, |nl| &d[..nl]))
}
