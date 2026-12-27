//! What the self-hosted engine keeps in the scripts folder's `.fastrsc/` (docs/self-hosted-bots.md §4.4): `bots.json`,
//! each character's bot (its realm, world and script's entry, and whether it is wanted running), and `memory/`, its
//! bots' memory (`bot.memory` by character, `bot.worldMemory` by world, `bot.userMemory`) as `mem::Image` and `Kv`
//! write it. Hosted and local memory are separate stores (D4). Each file is written whole beside its place, then moved
//! over it.

use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// A character's bot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub character: String,
    pub realm: String,
    pub world: u16,
    /// Its script's entry, in the scripts folder.
    pub script: String,
    pub running: bool,
}

/// The scripts folder's engine files.
#[derive(Clone, Debug)]
pub struct Keep {
    dir: PathBuf,
}

impl Keep {
    /// Those of scripts folder `folder`.
    pub fn of(folder: &Path) -> Keep {
        Keep { dir: folder.join(".fastrsc") }
    }

    fn bots_file(&self) -> PathBuf {
        self.dir.join("bots.json")
    }

    /// `bots.json`'s bots; none where it is not yet written.
    pub fn bots(&self) -> Result<Vec<Wanted>, String> {
        let f = self.bots_file();
        let text = match std::fs::read_to_string(&f) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("{}: {e}", f.display())),
        };
        let bad = |why: &str| format!("{}: {why}", f.display());
        let v: Value = serde_json::from_str(&text).map_err(|e| bad(&e.to_string()))?;
        let list = v.get("bots").and_then(Value::as_array).ok_or_else(|| bad("no \"bots\" list"))?;
        let mut out: Vec<Wanted> = Vec::new();
        for b in list {
            let s = |k: &str| {
                b.get(k).and_then(Value::as_str).map(str::to_owned).ok_or_else(|| bad(&format!("a bot's {k:?}")))
            };
            let world = b.get("world").and_then(Value::as_u64).filter(|w| *w > 0 && *w <= u64::from(u16::MAX));
            let w = Wanted {
                character: s("character")?,
                realm: s("realm")?,
                world: world.ok_or_else(|| bad("a bot's \"world\""))? as u16,
                script: s("script")?,
                running: b.get("running").and_then(Value::as_bool).ok_or_else(|| bad("a bot's \"running\""))?,
            };
            if out.iter().any(|o| o.character.eq_ignore_ascii_case(&w.character)) {
                return Err(bad(&format!("{} twice", w.character)));
            }
            out.push(w);
        }
        Ok(out)
    }

    pub fn save_bots(&self, bots: &[Wanted]) -> Result<(), String> {
        let list: Vec<Value> = bots
            .iter()
            .map(|b| {
                json!({
                    "character": b.character, "realm": b.realm, "world": b.world, "script": b.script,
                    "running": b.running,
                })
            })
            .collect();
        let mut top = Map::new();
        top.insert("bots".into(), Value::Array(list));
        let text = serde_json::to_string_pretty(&Value::Object(top)).expect("JSON of strings, numbers and booleans");
        self.write(&self.bots_file(), format!("{text}\n").as_bytes())
    }

    fn memory(&self, kind: &str, name: &str) -> PathBuf {
        self.dir.join("memory").join(kind).join(file_name(name))
    }

    /// Bot `character`'s `bot.memory`, as `Image::to_bytes` wrote it; None for none kept.
    pub fn bot_memory(&self, character: &str) -> Result<Option<Vec<u8>>, String> {
        read(&self.memory("bot", &character.to_ascii_lowercase()))
    }

    pub fn save_bot_memory(&self, character: &str, bytes: &[u8]) -> Result<(), String> {
        self.write(&self.memory("bot", &character.to_ascii_lowercase()), bytes)
    }

    /// World `world` of realm `realm`'s `bot.worldMemory`.
    pub fn world_memory(&self, realm: &str, world: u16) -> Result<Option<Vec<u8>>, String> {
        read(&self.memory("world", &format!("{realm}-{world}")))
    }

    pub fn save_world_memory(&self, realm: &str, world: u16, bytes: &[u8]) -> Result<(), String> {
        self.write(&self.memory("world", &format!("{realm}-{world}")), bytes)
    }

    /// `bot.userMemory`, as `Kv::to_bytes` wrote it.
    pub fn user_memory(&self) -> Result<Option<Vec<u8>>, String> {
        read(&self.dir.join("memory").join("user"))
    }

    pub fn save_user_memory(&self, bytes: &[u8]) -> Result<(), String> {
        self.write(&self.dir.join("memory").join("user"), bytes)
    }

    fn write(&self, f: &Path, bytes: &[u8]) -> Result<(), String> {
        let r = (|| {
            if let Some(dir) = f.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let part = f.with_extension("part");
            std::fs::write(&part, bytes)?;
            std::fs::rename(&part, f)
        })();
        r.map_err(|e| format!("{}: {e}", f.display()))
    }
}

fn read(f: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(f) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", f.display())),
    }
}

/// A name as a file's: its letters, digits, `-` and `_` as they are, every other byte `%XX`.
fn file_name(name: &str) -> String {
    let mut s = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bots_and_their_memory_are_kept_as_written() {
        let dir = std::env::temp_dir().join(format!("fastrsc-keep-test-{}", std::process::id()));
        let k = Keep::of(&dir);
        assert_eq!(k.bots().unwrap(), Vec::new(), "none yet");
        let bots = vec![
            Wanted { character: "Wren".into(), realm: "kimchi".into(), world: 1, script: "a.ts".into(), running: true },
            Wanted {
                character: "Ro bin".into(),
                realm: "coleslaw".into(),
                world: 2,
                script: "b/c.ts".into(),
                running: false,
            },
        ];
        k.save_bots(&bots).unwrap();
        assert_eq!(k.bots().unwrap(), bots);
        k.save_bot_memory("Ro bin", &[1, 2]).unwrap();
        k.save_world_memory("kimchi", 1, &[3]).unwrap();
        k.save_user_memory(&[4]).unwrap();
        assert_eq!(k.bot_memory("ro bin").unwrap(), Some(vec![1, 2]), "by the name as the world knows it");
        assert_eq!(k.bot_memory("Wren").unwrap(), None);
        assert_eq!((k.world_memory("kimchi", 1).unwrap(), k.user_memory().unwrap()), (Some(vec![3]), Some(vec![4])));
        assert!(dir.join(".fastrsc/memory/bot/ro%20bin").is_file());
        std::fs::write(dir.join(".fastrsc/bots.json"), r#"{"bots":[{"character":"A"}]}"#).unwrap();
        assert!(k.bots().is_err(), "a bot with no world");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
