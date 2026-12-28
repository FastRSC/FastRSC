//! The local page's source (docs/self-hosted-bots.md §5.1): the website's `/api/me/hosted` and `/api/me/scripts` in their
//! shapes, of the engine's bots and the scripts folder, so the website's bots pages read them as they read the
//! website's; and `/api/me`, the user and their characters as the launcher's sign-in has them, with the realms this
//! engine runs.
//!
//! - `GET /api/me` and `GET /api/realms`: the user, its accounts and their characters, and the realms this engine runs,
//!   as the website's; `GET /api/site`, the site's facts, none.
//! - `GET /api/me/hosted`: `{"bots": [bot], "running"}`, each bot `{"realm", "character", "world", "entry", "files",
//!   "program", "running", "generation", "state", "reason", "stateMs", "api", "updateError", "lastStatus"}` as the
//!   website's (`HostedBots.Bot`), its state one of `starting`, `running`, `parked`, `faulted` and `stopped`.
//! - `PUT /api/me/hosted/<realm>/<name>`, `{entry, world}`: the bot assigned; `POST …/start`, `…/stop`, `…/remove`.
//!   Each answers the bot as the list has it (`{}` for one removed); 400 `refused` with why, 404 for no such bot.
//! - `GET /api/me/scripts/file?path=<path>`: `{"text"}`, a script's.
//! - `GET /api/me/scripts`: `{"files": [{"path", "version", "bytes", "updatedMs", "api", "stuck"}], "bytes",
//!   "fileMost", "userMost", "userFiles"}`, the folder's scripts as the website lists an account's.

use super::driver::{Engine, Shown};
use super::folder::ScriptsFolder;
use super::keep::Wanted;
use crate::serve::{FOLDER_BYTES, FOLDER_FILES};
use bot_lang_compile::migrate::API_VERSION;
use serde_json::{Value, json};

/// A bot's state as the bots page shows it: the website's, and `parked` for one waiting to log in again.
pub fn page_state(s: &Shown) -> &'static str {
    match s.state {
        "starting" => "starting",
        "running" => "running",
        "waiting" => "parked",
        _ if s.faulted => "faulted",
        _ => "stopped",
    }
}

/// Bot `w`, `s` what became of it, as the website's `/api/me/hosted` lists one, `last` its status (`Hub::last_status`).
pub fn bot(w: &Wanted, s: &Shown, last: Option<Value>) -> Value {
    let reason = if s.state == "stopped" && s.why == "stopped" { "" } else { s.why.as_str() };
    json!({
        "realm": w.realm, "character": w.character, "world": w.world, "entry": w.script, "files": {}, "program": "",
        "running": w.running, "generation": 0, "state": page_state(s), "reason": reason, "stateMs": 0,
        "api": API_VERSION, "updateError": "", "lastStatus": last.map(|v| v.to_string()),
    })
}

/// The engine's bots as `/api/me/hosted` lists them.
pub fn hosted(e: &Engine) -> Value {
    let list = e.list();
    let running = list.iter().filter(|(w, _)| w.running).count();
    let bots: Vec<Value> = list.iter().map(|(w, s)| bot(w, s, e.hub().last_status(&w.character))).collect();
    json!({ "bots": bots, "running": running })
}

/// The scripts folder's scripts as `/api/me/scripts` lists an account's.
pub fn scripts(f: &ScriptsFolder) -> Value {
    let (files, _) = f.listing();
    let bytes: u64 = files.iter().map(|f| f.bytes).sum();
    let files: Vec<Value> = files
        .iter()
        .map(|f| {
            json!({"path": f.path, "version": 1, "bytes": f.bytes, "updatedMs": f.modified_ms, "api": API_VERSION,
                "stuck": ""})
        })
        .collect();
    json!({"files": files, "bytes": bytes, "fileMost": FOLDER_BYTES, "userMost": FOLDER_BYTES,
        "userFiles": FOLDER_FILES})
}

/// The user and their characters as the launcher's sign-in has them, and the realms this engine runs.
#[derive(Clone, Debug, Default)]
pub struct Me {
    pub user: String,
    /// Each character's account, realm, combat level, total level and the world it is online on.
    pub characters: Vec<(String, String, i32, i32, Option<i32>)>,
    /// Each realm's key and its worlds.
    pub realms: Vec<(String, Vec<u16>)>,
}

impl Me {
    /// Of the website's word on the session, `me`, the realms of `runs`.
    pub fn of(me: &fastrsc_cli::site::Me, runs: &[String]) -> Me {
        let mut realms: Vec<(String, Vec<u16>)> = runs.iter().map(|r| (r.clone(), Vec::new())).collect();
        realms.sort();
        for w in &me.worlds {
            if let (Some(r), Ok(n)) = (realms.iter_mut().find(|r| r.0 == w.realm), u16::try_from(w.world)) {
                r.1.push(n);
                r.1.sort_unstable();
            }
        }
        let characters = me
            .characters
            .iter()
            .map(|c| (c.account.clone(), c.realm.clone(), c.combat_level, c.total_level, c.online))
            .collect();
        Me { user: me.user.clone(), characters, realms }
    }

    /// As the website's `/api/me` answers: the user, its accounts each with its characters, by realm.
    pub fn json(&self) -> Value {
        let mut accounts: Vec<(String, Vec<Value>)> = Vec::new();
        for (name, realm, combat, total, online) in &self.characters {
            let c = json!({
                "realm": realm, "totalLevel": total, "combatLevel": combat, "questPoints": 0,
                "online": online.map(|w| json!({"world": w, "worldName": format!("World {w}")})),
                "lastSeenMs": 0, "lastWorld": online,
            });
            match accounts.iter_mut().find(|a| a.0.eq_ignore_ascii_case(name)) {
                Some(a) => a.1.push(c),
                None => accounts.push((name.clone(), vec![c])),
            }
        }
        json!({
            "user": {
                "label": self.user, "rank": 0, "groupName": "", "bannedUntil": 0, "banReason": null, "muteExpires": 0,
                "globalMute": 0, "createdMs": 0, "onlineLimit": {"online": {}, "limit": 0, "override": null},
                "nextCreateMs": 0, "logins": [],
                "accounts": accounts.iter().map(|(n, c)| json!({"name": n, "createdMs": 0, "characters": c}))
                    .collect::<Vec<_>>(),
            },
            "needsFirstCharacter": false,
            "session": {"via": "engine", "staff": false, "capabilities": [], "expiresMs": 0},
        })
    }

    /// As the website's `/api/realms` answers, of the realms this engine runs; their assets are none.
    pub fn realms_json(&self) -> Value {
        let name = |k: &str| {
            let mut c = k.chars();
            c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
        };
        Value::Array(
            self.realms
                .iter()
                .map(|(k, w)| json!({"key": k, "name": name(k), "root": "", "baked": false, "worlds": w}))
                .collect(),
        )
    }
}

fn refused(why: &str) -> (u16, String) {
    (400, json!({"error": "refused", "message": why}).to_string())
}

/// The answer to `method` on `path`, a route of `/api/me`, with `body`: its status and JSON; None for no such route.
pub fn answer(e: &Engine, f: &ScriptsFolder, me: &Me, method: &str, path: &str, body: &[u8]) -> Option<(u16, String)> {
    let get = method == "GET";
    match path {
        "/api/me" if get => return Some((200, me.json().to_string())),
        // The site's facts the pages read: no sign-in of the page's own, nor realm facts beyond `/api/realms`.
        "/api/site" if get => return Some((200, json!({"providers": [], "onlineLimit": 0, "realms": []}).to_string())),
        "/api/realms" if get => return Some((200, me.realms_json().to_string())),
        "/api/me/hosted" if get => return Some((200, hosted(e).to_string())),
        "/api/me/scripts" if get => return Some((200, scripts(f).to_string())),
        "/api/me" | "/api/site" | "/api/realms" | "/api/me/hosted" | "/api/me/scripts" => {
            return Some((405, json!({"error": "method", "message": "GET"}).to_string()));
        }
        _ => {}
    }
    let rest = path.strip_prefix("/api/me/hosted/")?;
    let parts: Vec<String> = rest.split('/').map(decode).collect::<Option<_>>()?;
    let (realm, name, action) = match parts.as_slice() {
        [r, n] => (r.clone(), n.clone(), None),
        [r, n, a] => (r.clone(), n.clone(), Some(a.as_str())),
        _ => return None,
    };
    let find = || e.list().into_iter().find(|(w, _)| w.realm == realm && w.character.eq_ignore_ascii_case(&name));
    let answered = |r: Result<(), String>| -> (u16, String) {
        match r {
            Err(why) => refused(&why),
            Ok(()) => match find() {
                Some((w, s)) => (200, bot(&w, &s, e.hub().last_status(&w.character)).to_string()),
                None => (200, "{}".into()),
            },
        }
    };
    if method != "PUT" && method != "POST" || (method == "PUT") != action.is_none() {
        return Some((405, json!({"error": "method", "message": "PUT a bot, POST an action"}).to_string()));
    }
    match action {
        None => {
            let b: Value = serde_json::from_slice(body).unwrap_or_default();
            let entry = b["entry"].as_str();
            let world = b["world"].as_u64().filter(|w| *w > 0 && *w <= u64::from(u16::MAX));
            let (Some(entry), Some(world)) = (entry, world) else {
                return Some(refused("an entry and a world are wanted"));
            };
            let character = find().map_or(name.clone(), |(w, _)| w.character);
            let w =
                Wanted { character, realm: realm.clone(), world: world as u16, script: entry.into(), running: false };
            Some(answered(e.assign(w)))
        }
        Some(a) => {
            let Some((w, _)) = find() else {
                return Some((404, json!({"error": "not_found", "message": "no such bot"}).to_string()));
            };
            match a {
                "start" => Some(answered(e.run(Wanted { running: true, ..w }))),
                "stop" => Some(answered(e.stop(&w.character))),
                "remove" => Some(answered(e.remove(&w.character))),
                _ => None,
            }
        }
    }
}

/// `GET /api/me/scripts/file?path=<path>`: `{"text"}`, the file's, as the website answers an account's; 404 for none.
pub fn script_text(f: &ScriptsFolder, query: &str) -> (u16, String) {
    let path = query.split('&').find_map(|p| p.strip_prefix("path=")).and_then(|p| decode(&p.replace('+', " ")));
    match path.and_then(|p| f.read(&p)) {
        Some(text) => (200, json!({"text": text}).to_string()),
        None => (404, json!({"error": "not_found", "message": "no such file"}).to_string()),
    }
}

/// A path segment's percent-encoding undone; None for one that is not UTF-8.
pub fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let h = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())?;
            out.push(h);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_segment_is_decoded() {
        assert_eq!(decode("Wren%20Two").as_deref(), Some("Wren Two"));
        assert_eq!(decode("a%2Fb").as_deref(), Some("a/b"));
        assert_eq!(decode("%zz"), None);
        assert_eq!(decode("plain").as_deref(), Some("plain"));
    }

    #[test]
    fn a_waiting_bot_is_parked_and_a_faulted_one_faulted() {
        let s = |state, faulted| Shown { state, why: "x".into(), faulted };
        assert_eq!(page_state(&s("waiting", false)), "parked");
        assert_eq!(page_state(&s("stopped", true)), "faulted");
        assert_eq!(page_state(&s("stopped", false)), "stopped");
        assert_eq!(page_state(&s("running", false)), "running");
    }
}
