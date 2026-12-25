//! `ItemViews`: the items as the pages read them: each id's name, and each id's full view.

use fastrsc_game_data::defs::{ItemDef, ItemDefs};
use fastrsc_map::json::Value;

pub const SLOT_OF_POSITION: [&str; 14] = [
    "head", "body", "legs", "shield", "weapon", "head", "body", "legs", "gloves", "boots", "amulet", "cape", "ammo",
    "ring",
];

/// Each item's name, by id.
pub fn names(defs: &ItemDefs) -> Value {
    Value::Object(
        (0..defs.size())
            .filter(|&id| defs.get(id).is_some())
            .map(|id| (id.to_string(), Value::str(defs.name_of(id))))
            .collect(),
    )
}

/// Each item's name, price and the flags it has, and for a wearable item its slot and the slots wearing it empties:
/// those every type of which `affected` says clashes with it.
pub fn full(defs: &ItemDefs, affected: impl Fn(i32) -> Vec<i32>) -> Value {
    // The wearable types each slot holds, both in the order first seen.
    let mut types_of: Vec<(&str, Vec<i32>)> = Vec::new();
    for id in 0..defs.size() {
        let Some(e) = defs.get(id).filter(|e| e.wearable) else { continue };
        let Some(slot) = slot_of(e) else { continue };
        let at = match types_of.iter().position(|(s, _)| *s == slot) {
            Some(at) => at,
            None => {
                types_of.push((slot, Vec::new()));
                types_of.len() - 1
            }
        };
        if !types_of[at].1.contains(&e.wearable_id) {
            types_of[at].1.push(e.wearable_id);
        }
    }
    let clash = |a: i32, b: i32| affected(a).contains(&b) || affected(b).contains(&a);
    let mut out = Vec::new();
    for id in 0..defs.size() {
        let Some(e) = defs.get(id) else { continue };
        let mut row = vec![("name", Value::str(defs.name_of(id))), ("basePrice", Value::Int(i64::from(e.base_price)))];
        if e.stackable {
            row.push(("stackable", Value::Bool(true)));
        }
        if e.untradable {
            row.push(("untradeable", Value::Bool(true)));
        }
        if let Some(command) = e.command.as_deref().filter(|c| !fastrsc_java::string::is_blank(c)) {
            row.push(("command", Value::str(command)));
        }
        if e.wearable {
            row.push(("wearable", Value::Bool(true)));
            if e.wearable_id & 24 != 0 {
                row.push(("wield", Value::Bool(true)));
            }
            if let Some(own) = slot_of(e) {
                row.push(("slot", Value::str(own)));
                let blocks: Vec<Value> = types_of
                    .iter()
                    .filter(|(slot, types)| *slot != own && types.iter().all(|&t| clash(e.wearable_id, t)))
                    .map(|(slot, _)| Value::str(*slot))
                    .collect();
                if !blocks.is_empty() {
                    row.push(("blocks", Value::Array(blocks)));
                }
            }
        }
        out.push((id.to_string(), Value::object(row)));
    }
    Value::Object(out)
}

fn slot_of(e: &ItemDef) -> Option<&'static str> {
    usize::try_from(e.wear_slot).ok().and_then(|p| SLOT_OF_POSITION.get(p)).copied()
}
