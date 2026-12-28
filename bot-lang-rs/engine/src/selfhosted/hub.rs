//! What the local page watches of the engine's bots (docs/self-hosted-bots.md §5.1): the map hub's `hosted`, `bot` and
//! `botStatus` events of the website (docs/hosted-engine.md §13), made here from what each world's fleet tells of its
//! bots. Every bot of the engine is watched, by its page and its list (`WATCH_PAGE | WATCH_LIST`): its notes as they
//! change, its turn each tick, the players' chat it was shown and its variables when asked come from its fleet, and the
//! hub keeps each bot's status, templates and log so a page that starts watching is sent them whole.
//!
//! A `bot` event is `{"name", "world", "tick"}` with what changed of `"full"`, `"state"` and `"why"`, `"cpu"`
//! (`{"turn", "taken"}`: no bucket, as no budget runs here), `"lines"`, `"status"`, `"log"` (`{"whole", "entries"}`),
//! `"templates"` and `"vars"`; a `botStatus` event `{"name", "world", "status", "templates"}`; a `hosted` event the bots'
//! list as `/api/me/hosted` has it (`local`). Each is `{"event", "data"}` on the page's WebSocket.

use crate::link::{TURN_LATE, TURN_RAN, TURN_SAT_OUT};
use bot_lang::api::LOG_ENTRIES;
use bot_lang::notes::{json_entry, json_status};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use tokio::sync::broadcast;

/// What the hub tells the pages watching: the bots' list changed, or an event of one bot (its name folded to lower
/// case, the event and its JSON).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Hosted,
    Bot { name: String, event: &'static str, json: String },
}

/// How many pieces of news wait for a slow page before it misses some, and is sent each bot whole again.
const BACKLOG: usize = 1024;

/// A bot's notes as kept for a page that starts watching.
#[derive(Clone, Debug, Default)]
struct Kept {
    name: String,
    world: u16,
    tick: u32,
    /// Its status's JSON, `null` for none.
    status: String,
    templates: String,
    /// Its log's entries' JSON, the oldest first.
    log: VecDeque<String>,
}

pub struct Hub {
    kept: Mutex<HashMap<String, Kept>>,
    news: broadcast::Sender<News>,
}

impl Default for Hub {
    fn default() -> Hub {
        Hub { kept: Mutex::default(), news: broadcast::channel(BACKLOG).0 }
    }
}

fn quoted(s: &str) -> String {
    serde_json::Value::String(s.to_owned()).to_string()
}

impl Hub {
    pub fn subscribe(&self) -> broadcast::Receiver<News> {
        self.news.subscribe()
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, HashMap<String, Kept>> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn send(&self, name: &str, event: &'static str, json: String) {
        let _ = self.news.send(News::Bot { name: name.to_ascii_lowercase(), event, json });
    }

    /// The bots' list changed: their states, scripts or worlds.
    pub fn hosted(&self) {
        let _ = self.news.send(News::Hosted);
    }

    /// Bot `name` runs a program afresh on `world`: its notes begin anew, with `templates`.
    pub fn started(&self, name: &str, world: u16, templates: &str) {
        let k = Kept {
            name: name.to_owned(),
            world,
            tick: 0,
            status: "null".into(),
            templates: templates.to_owned(),
            log: VecDeque::new(),
        };
        let (bot, status) = (whole(&k), status_json(&k));
        self.kept().insert(name.to_ascii_lowercase(), k);
        self.send(name, "botStatus", status);
        self.send(name, "bot", bot);
    }

    /// Bot `name`'s state now, as the list shows it, and why.
    pub fn state(&self, name: &str, state: &str, why: &str) {
        let (world, tick) = self.kept().get(&name.to_ascii_lowercase()).map_or((0, 0), |k| (k.world, k.tick));
        let json = format!("{},\"state\":{},\"why\":{}}}", head(name, world, tick), quoted(state), quoted(why));
        self.send(name, "bot", json);
    }

    /// Bot `name`'s notes as its fleet told them in `tick`: its status where it changed, and its log's entries, `whole`
    /// for its whole ring.
    pub fn notes(&self, name: &str, tick: u32, status: Option<&[u8]>, whole: bool, log: &[Vec<u8>]) {
        let mut kept = self.kept();
        let Some(k) = kept.get_mut(&name.to_ascii_lowercase()) else { return };
        k.tick = tick;
        let entries: Vec<String> = log.iter().map(|e| json_entry(e)).collect();
        if whole {
            k.log.clear();
        }
        k.log.extend(entries.iter().cloned());
        while k.log.len() > LOG_ENTRIES {
            k.log.pop_front();
        }
        let mut o = head(&k.name, k.world, tick);
        if let Some(s) = status {
            k.status = json_status(s);
            o.push_str(&format!(",\"status\":{}", k.status));
        }
        if whole || !entries.is_empty() {
            o.push_str(&format!(",\"log\":{{\"whole\":{whole},\"entries\":[{}]}}", entries.join(",")));
        }
        o.push('}');
        let changed = status.is_some().then(|| status_json(k));
        drop(kept);
        if let Some(s) = changed {
            self.send(name, "botStatus", s);
        }
        self.send(name, "bot", o);
    }

    /// Bot `name`'s turn in `tick`: `turn` a `TURN_*`, `taken` the work it took.
    pub fn cpu(&self, name: &str, tick: u32, turn: u8, taken: u32) {
        let turn = match turn {
            TURN_RAN => "ran",
            TURN_SAT_OUT => "satOut",
            TURN_LATE => "late",
            _ => return,
        };
        let world = self.touch(name, tick);
        let json = format!("{},\"cpu\":{{\"turn\":\"{turn}\",\"taken\":{taken}}}}}", head(name, world, tick));
        self.send(name, "bot", json);
    }

    /// The players' chat bot `name` was shown in `tick`, each its sender and its text.
    pub fn heard(&self, name: &str, tick: u32, lines: &[(String, String)]) {
        let world = self.touch(name, tick);
        let lines: Vec<String> = lines
            .iter()
            .map(|(from, text)| format!("{{\"kind\":\"public\",\"from\":{},\"text\":{}}}", quoted(from), quoted(text)))
            .collect();
        let json = format!("{},\"lines\":[{}]}}", head(name, world, tick), lines.join(","));
        self.send(name, "bot", json);
    }

    /// Bot `name`'s variables as its fleet rendered them, a JSON object.
    pub fn vars(&self, name: &str, tick: u32, json: &str) {
        let world = self.touch(name, tick);
        let vars =
            if serde_json::from_str::<serde_json::Value>(json).is_ok_and(|v| v.is_object()) { json } else { "{}" };
        self.send(name, "bot", format!("{},\"vars\":{vars}}}", head(name, world, tick)));
    }

    fn touch(&self, name: &str, tick: u32) -> u16 {
        let mut kept = self.kept();
        kept.get_mut(&name.to_ascii_lowercase()).map_or(0, |k| {
            k.tick = tick;
            k.world
        })
    }

    /// Bot `name` whole, as a page that starts watching it is sent it: a `bot` event, `"full": true`; none for a bot
    /// that has not run.
    pub fn whole(&self, name: &str) -> Option<String> {
        self.kept().get(&name.to_ascii_lowercase()).map(whole)
    }

    /// Bot `name`'s status as the website keeps a bot's last (`HostedBots.Bot`'s `lastStatus`): `{"md", "lines"}`, each
    /// line's template given as its fixed parts (`{"parts", "v"}`); none before its script's first.
    pub fn last_status(&self, name: &str) -> Option<serde_json::Value> {
        let kept = self.kept();
        let k = kept.get(&name.to_ascii_lowercase())?;
        let mut status: serde_json::Value =
            serde_json::from_str(&k.status).ok().filter(serde_json::Value::is_object)?;
        let templates: Vec<Vec<String>> = serde_json::from_str(&k.templates).unwrap_or_default();
        if let Some(lines) = status.get_mut("lines").and_then(serde_json::Value::as_array_mut) {
            for line in lines {
                if let Some(t) = line.get("t").and_then(serde_json::Value::as_u64) {
                    let parts = templates.get(t as usize).cloned().unwrap_or_default();
                    let v = line.get("v").cloned().unwrap_or_else(|| serde_json::json!([]));
                    *line = serde_json::json!({"parts": parts, "v": v});
                }
            }
        }
        Some(status)
    }

    /// Each bot's `botStatus` event, as a list that starts watching is sent them.
    pub fn statuses(&self) -> Vec<String> {
        self.kept().values().map(status_json).collect()
    }
}

fn head(name: &str, world: u16, tick: u32) -> String {
    format!("{{\"name\":{},\"world\":{world},\"tick\":{tick}", quoted(name))
}

fn whole(k: &Kept) -> String {
    let log: Vec<&str> = k.log.iter().map(String::as_str).collect();
    format!(
        "{},\"full\":true,\"status\":{},\"log\":{{\"whole\":true,\"entries\":[{}]}},\"templates\":{}}}",
        head(&k.name, k.world, k.tick),
        k.status,
        log.join(","),
        k.templates
    )
}

fn status_json(k: &Kept) -> String {
    format!(
        "{{\"name\":{},\"world\":{},\"status\":{},\"templates\":{}}}",
        quoted(&k.name),
        k.world,
        k.status,
        k.templates
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn next(r: &mut broadcast::Receiver<News>) -> (String, Value) {
        match r.try_recv().expect("news") {
            News::Bot { event, json, .. } => (event.to_owned(), serde_json::from_str(&json).expect("JSON")),
            News::Hosted => ("hosted".into(), Value::Null),
        }
    }

    #[test]
    fn a_bot_started_is_sent_whole_then_its_notes_turns_lines_and_variables_as_they_come() {
        let hub = Hub::default();
        let mut r = hub.subscribe();
        hub.started("Wren", 2, r#"[["Chopping ",""]]"#);
        let (e, status) = next(&mut r);
        assert_eq!(e, "botStatus");
        assert_eq!(status, json!({"name": "Wren", "world": 2, "status": null, "templates": [["Chopping ", ""]]}));
        let (e, full) = next(&mut r);
        assert_eq!(e, "bot");
        assert_eq!(full["full"], json!(true));
        assert_eq!(full["log"], json!({"whole": true, "entries": []}));

        // A status of one template line, its one value the text "willows"; a log entry of tick 7.
        let mut line = vec![0u8, 0, 0, 0, 1, bot_lang::notes::TEXT, 0, 7];
        line.extend_from_slice(b"willows");
        let status = [&[0u8, 1][..], &line].concat();
        let entry = [&7u32.to_be_bytes()[..], &[0], &line].concat();
        hub.notes("Wren", 7, Some(&status), false, &[entry]);
        let (e, s) = next(&mut r);
        assert_eq!(e, "botStatus");
        assert_eq!(s["status"], json!({"md": false, "lines": [{"t": 0, "v": ["willows"]}]}));
        let (_, n) = next(&mut r);
        assert_eq!(n["tick"], json!(7));
        assert_eq!(n["log"]["entries"][0]["tick"], json!(7));

        hub.cpu("wren", 8, TURN_RAN, 1234);
        assert_eq!(next(&mut r).1["cpu"], json!({"turn": "ran", "taken": 1234}));
        hub.heard("Wren", 8, &[("Otto".into(), "hi".into())]);
        assert_eq!(next(&mut r).1["lines"], json!([{"kind": "public", "from": "Otto", "text": "hi"}]));
        hub.vars("Wren", 8, r#"{"main.ts#n":3}"#);
        assert_eq!(next(&mut r).1["vars"], json!({"main.ts#n": 3}));
        hub.state("Wren", "parked", "connection lost");
        let (_, s) = next(&mut r);
        assert_eq!((s["state"].as_str(), s["why"].as_str()), (Some("parked"), Some("connection lost")));

        let whole: Value = serde_json::from_str(&hub.whole("WREN").unwrap()).unwrap();
        assert_eq!(whole["status"]["lines"][0]["v"], json!(["willows"]));
        assert_eq!(whole["log"]["entries"].as_array().map(Vec::len), Some(1));
        assert_eq!(whole["tick"], json!(8));
        assert_eq!(
            hub.last_status("wren"),
            Some(json!({"md": false, "lines": [{"parts": ["Chopping ", ""], "v": ["willows"]}]})),
            "its status as the website keeps a bot's last: the template's parts given"
        );
        assert_eq!(hub.last_status("Otto"), None);
    }
}
