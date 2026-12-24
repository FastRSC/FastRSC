//! A character as the bot lab's character panel reads and edits it, under the test capability: what the staff
//! character page shows of one online (the map's `CharacterLive`), read from the player itself, and a staff edit's
//! JSON object read back into its edit; `fastrsc.server.player.LabCharacter`.

use super::json;
use crate::fault::Fault;
use crate::model::player::player_cache::RESUMABLE_CROSSING;
use crate::model::player::{CacheValue, ItemRef};
use crate::model::{GameWorld, PlayerId};
use crate::staff::staff_edit::StaffEdit;
use crate::view;
use fastrsc_world::quests::QuestList;

/// The edit `text`, a staff edit's JSON object, names; an `IllegalArgumentException` for anything else.
pub fn edit(text: &str) -> Result<StaffEdit, Fault> {
    match json::object(text) {
        Ok(o) => StaffEdit::of(&o),
        Err(e) if e.exception == json::JSON_EXCEPTION => Err(Fault::illegal_argument(e.message.unwrap_or_default())),
        Err(e) => Err(e),
    }
}

/// `p` as JSON: `{"x", "y", "fatigue", "hp", "maxHp", "combat", "questPoints", "inventory", "bank", "equipment",
/// "skills", "quests", "cache"}`, `y` with its floor's 944s, each stack `{"item", "amount", "noted", "worn"}`, each
/// item worn in the equipment tab `{"slot", "item", "amount", "noted"}`, each skill `{"current", "max",
/// "experience"}`, its experience whole, each quest `{"id", "stage"}`, each cache entry `{"key", "type", "value"}`
/// by key, its value as text, as the stored character's.
pub fn state(world: &GameWorld, p: PlayerId) -> Result<String, Fault> {
    let p = world.player(p);
    let mut o = format!(
        "{{\"x\":{},\"y\":{},\"fatigue\":{},\"hp\":{},\"maxHp\":{},\"combat\":{},\"questPoints\":{},\"inventory\":",
        p.mob.x,
        p.mob.y,
        p.fatigue,
        p.level[3],
        p.max_level[3],
        view::combat_level(world, &p.max_level)?,
        p.quest_points
    );
    stacks(&mut o, p.inventory.iter());
    o.push_str(",\"bank\":");
    stacks(&mut o, p.bank.iter());
    o.push_str(",\"equipment\":[");
    let mut first = true;
    for (slot, i) in p.equipment.iter().enumerate() {
        let Some(i) = i else { continue };
        o.push_str(&format!(
            "{}{{\"slot\":{slot},\"item\":{},\"amount\":{},\"noted\":{}}}",
            if first { "" } else { "," },
            i.id(),
            i.amount(),
            i.noted()
        ));
        first = false;
    }
    o.push_str("],\"skills\":[");
    for k in 0..p.level.len() {
        o.push_str(&format!(
            "{}{{\"current\":{},\"max\":{},\"experience\":{}}}",
            if k == 0 { "" } else { "," },
            p.level[k],
            p.max_level[k],
            p.xp[k] / 4
        ));
    }
    o.push_str("],\"quests\":[");
    first = true;
    for (id, stage) in p.quests() {
        o.push_str(&format!("{}{{\"id\":{id},\"stage\":{stage}}}", if first { "" } else { "," }));
        first = false;
    }
    o.push_str("],\"cache\":[");
    first = true;
    for (key, v) in p.cache.iter() {
        if *v == CacheValue::Null || key == RESUMABLE_CROSSING {
            continue;
        }
        let (r#type, value) = match v {
            CacheValue::Int(i) => ("int", i.to_string()),
            CacheValue::Bool(b) => ("boolean", b.to_string()),
            CacheValue::Long(l) => ("long", l.to_string()),
            CacheValue::Str(s) | CacheValue::Other(s) => ("string", s.clone()),
            CacheValue::Null => continue,
        };
        o.push_str(if first { "" } else { "," });
        o.push_str("{\"key\":");
        quote(&mut o, key);
        o.push_str(&format!(",\"type\":\"{type}\",\"value\":"));
        quote(&mut o, &value);
        o.push('}');
        first = false;
    }
    o.push_str("]}");
    Ok(o)
}

/// The quests a character's stages are of, as JSON: `[{"quest", "name", "members", "questPoints"}]`.
pub fn quests() -> String {
    let mut o = "[".to_string();
    for q in QuestList::plugins() {
        o.push_str(if o.len() == 1 { "" } else { "," });
        o.push_str(&format!("{{\"quest\":{},\"name\":", q.id));
        quote(&mut o, &q.name);
        o.push_str(&format!(",\"members\":{},\"questPoints\":{}}}", q.members, q.quest_points));
    }
    o.push(']');
    o
}

fn stacks<'a>(o: &mut String, items: impl Iterator<Item = &'a ItemRef>) {
    o.push('[');
    let mut first = true;
    for i in items {
        o.push_str(&format!(
            "{}{{\"item\":{},\"amount\":{},\"noted\":{},\"worn\":{}}}",
            if first { "" } else { "," },
            i.id(),
            i.amount(),
            i.noted(),
            i.wielded()
        ));
        first = false;
    }
    o.push(']');
}

pub(crate) fn quote(o: &mut String, s: &str) {
    o.push('"');
    for c in s.chars() {
        match c {
            '\0'..='\u{1f}' => o.push_str(&format!("\\u{:04x}", c as u32)),
            '"' | '\\' => {
                o.push('\\');
                o.push(c);
            }
            c => o.push(c),
        }
    }
    o.push('"');
}
