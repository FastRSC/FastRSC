//! The per-player categories 0 to 8 of digest v2 (record/replay §10.6), field by field.

use super::Fields;
use super::digest::{
    PLAYERS_BANK, PLAYERS_CACHE, PLAYERS_INTERACTION, PLAYERS_INV, PLAYERS_POS, PLAYERS_PROGRESS, PLAYERS_STATS,
    PLAYERS_VITALS, PLAYERS_WORN,
};
use crate::model::player::player::{BANK_PRESETS, EQUIPMENT_SLOTS};
use crate::model::player::player_cache::RESUMABLE_CROSSING;
use crate::model::player::{CacheValue, ItemRef, PlayerCache};
use crate::model::{GameWorld, MobRef, Player};
use std::borrow::Cow;
use std::collections::BTreeMap;

const CACHE_INT: i64 = 0;
const CACHE_STRING: i64 = 1;
const CACHE_BOOLEAN: i64 = 2;
const CACHE_LONG: i64 = 3;
const CACHE_OTHER: i64 = 4;

pub(super) fn write(category: usize, p: &Player, world: &GameWorld, o: &mut impl Fields) {
    o.str("key", &p.username);
    match category {
        PLAYERS_POS => {
            o.num(Some("index"), i64::from(p.index));
            o.num(Some("x"), i64::from(p.mob.x));
            o.num(Some("y"), i64::from(p.mob.y));
            o.num(Some("direction"), i64::from(p.mob.sprite));
        }
        PLAYERS_STATS => {
            o.list("skills", p.level.len() as i32);
            for i in 0..p.level.len() {
                o.item();
                o.num(Some("current"), i64::from(p.level[i]));
                o.num(Some("max"), i64::from(p.max_level[i]));
                o.num(Some("xp"), p.xp[i]);
                o.close();
            }
            o.close();
        }
        PLAYERS_VITALS => {
            o.num(Some("fatigue"), i64::from(p.fatigue));
            o.num(Some("combatStyle"), i64::from(p.combat_style));
            let mut bits: i64 = 0;
            for (i, on) in p.prayers.iter().enumerate() {
                if *on {
                    // A `long` shift takes its count mod 64.
                    bits |= 1i64.wrapping_shl(i as u32);
                }
            }
            o.num(Some("prayers"), bits);
            let skull = match p.skull_event {
                Some(e) => world.events.ticks_before_run(e).expect("the skull event is in hand").max(0),
                None => 0,
            };
            o.num(Some("skullMs"), skull.wrapping_mul(i64::from(world.game_tick)));
            o.num(Some("poison"), i64::from(world.current_poison_power(&p.mob)));
        }
        PLAYERS_INV => {
            o.list("slots", p.inventory.len() as i32);
            for item in p.inventory.iter() {
                o.item();
                o.num(Some("id"), i64::from(item.id()));
                o.num(Some("amount"), i64::from(item.amount()));
                o.bool("noted", item.noted());
                o.bool("wielded", item.wielded());
                o.close();
            }
            o.close();
        }
        PLAYERS_WORN => {
            o.list("slots", EQUIPMENT_SLOTS as i32);
            for item in &p.equipment {
                o.item();
                o.num(Some("id"), item.as_ref().map_or(-1, |i| i64::from(i.id())));
                o.num(Some("amount"), item.as_ref().map_or(0, |i| i64::from(i.amount())));
                o.close();
            }
            o.close();
        }
        PLAYERS_BANK => {
            o.list("slots", p.bank.len() as i32);
            for item in p.bank.iter() {
                o.item();
                o.num(Some("id"), i64::from(item.id()));
                o.num(Some("amount"), i64::from(item.amount()));
                o.close();
            }
            o.close();
            if world.config.custom.want_bank_presets {
                o.list("presets", 2);
                for k in 0..BANK_PRESETS {
                    o.item();
                    preset("inventory", &p.preset_inventory[k], o);
                    preset("equipment", &p.preset_equipment[k], o);
                    o.close();
                }
                o.close();
            }
        }
        PLAYERS_PROGRESS => {
            pairs("quests", "stage", p.quests(), o);
            o.num(Some("questPoints"), i64::from(p.quest_points));
            pairs("kills", "count", p.kills(), o);
        }
        PLAYERS_CACHE => {
            let cache = upstreams(p);
            let live = cache.iter().filter(|(_, v)| **v != CacheValue::Null).count();
            o.list("cache", live as i32);
            for (k, v) in cache.iter() {
                if *v == CacheValue::Null {
                    continue;
                }
                o.item();
                o.str("key", k);
                match v {
                    CacheValue::Int(i) => {
                        o.num(Some("type"), CACHE_INT);
                        o.num(Some("value"), i64::from(*i));
                    }
                    CacheValue::Str(s) => {
                        o.num(Some("type"), CACHE_STRING);
                        o.str("value", s);
                    }
                    CacheValue::Bool(b) => {
                        o.num(Some("type"), CACHE_BOOLEAN);
                        o.bool("value", *b);
                    }
                    CacheValue::Long(l) => {
                        o.num(Some("type"), CACHE_LONG);
                        o.num(Some("value"), *l);
                    }
                    CacheValue::Other(s) => {
                        o.num(Some("type"), CACHE_OTHER);
                        o.str("value", s);
                    }
                    CacheValue::Null => {}
                }
                o.close();
            }
            o.close();
        }
        PLAYERS_INTERACTION => {
            o.bool("busy", p.mob.busy);
            o.bool("inCombat", p.mob.in_combat());
            mob("opponentKind", "opponentIndex", p.mob.opponent, world, o);
            o.bool("bank", p.accessing_bank);
            o.bool("shop", p.shop.is_some());
            o.bool("trade", p.trade.active);
            o.num(Some("tradePartner"), p.trade.recipient.map_or(-1, |r| i64::from(world.player(r).index)));
            o.bool("duel", p.duel.active);
            o.num(Some("duelPartner"), p.duel.recipient.map_or(-1, |r| i64::from(world.player(r).index)));
            // Reference Digest.java:605-623: the open menu's options. The older menu kind is never open (TaskPlugin's, dead upstream).
            let options = p.menu_handler.as_ref().and_then(|m| m.options());
            o.list("menu", options.as_ref().map_or(0, |v| v.len() as i32));
            if let Some(options) = &options {
                for option in options {
                    o.opt_str(None, option.as_deref());
                }
            }
            o.close();
            o.bool("sleeping", p.sleeping);
            mob("followingKind", "followingIndex", if p.mob.is_following() { p.mob.following } else { None }, world, o);
        }
        _ => panic!("not a player category: {category}"),
    }
}

/// A mob as the digest names it: kind 0 none, 1 player, 2 NPC, and its server index.
pub(super) fn mob(kind: &str, index: &str, m: Option<MobRef>, world: &GameWorld, o: &mut impl Fields) {
    o.num(
        Some(kind),
        match m {
            None => 0,
            Some(MobRef::Player(_)) => 1,
            Some(MobRef::Npc(_)) => 2,
        },
    );
    o.num(Some(index), m.map_or(-1, |m| i64::from(world.mob_index(m))));
}

/// A preset's slots; an empty one is written as (-1, 0, false).
fn preset(name: &str, slots: &[Option<ItemRef>], o: &mut impl Fields) {
    o.list(name, slots.len() as i32);
    for item in slots {
        o.item();
        o.num(Some("id"), item.as_ref().map_or(-1, |i| i64::from(i.id())));
        o.num(Some("amount"), item.as_ref().map_or(0, |i| i64::from(i.amount())));
        o.bool("noted", item.as_ref().is_some_and(|i| i.noted()));
        o.close();
    }
    o.close();
}

fn pairs(name: &str, value: &str, map: &BTreeMap<i32, i32>, o: &mut impl Fields) {
    o.list(name, map.len() as i32);
    for (k, v) in map {
        o.item();
        o.num(Some("id"), i64::from(*k));
        o.num(Some(value), i64::from(*v));
        o.close();
    }
    o.close();
}

/// The player's cache as upstream's holds it: with the user's mutes, without the crossing record
/// ([`RESUMABLE_CROSSING`]).
fn upstreams(p: &Player) -> Cow<'_, PlayerCache> {
    let mut cache = with_mutes(p);
    if cache.contains_key(RESUMABLE_CROSSING) {
        cache.to_mut().remove(RESUMABLE_CROSSING);
    }
    cache
}

/// The player's cache as the reference's holds it: with the user's mutes under their keys, which upstream's cache
/// keeps (Player.java:1346-1376), sorted as the cache's keys are.
fn with_mutes(p: &Player) -> Cow<'_, PlayerCache> {
    let f = &p.flags;
    if f.mute_expires.is_none() && f.global_mute.is_none() && f.shadow_mute.is_none() {
        return Cow::Borrowed(&p.cache);
    }
    let mut out = p.cache.clone();
    if let Some(v) = f.mute_expires {
        out.put("mute_expires", CacheValue::Long(v));
    }
    if let Some(v) = f.global_mute {
        out.put("global_mute", CacheValue::Long(v));
    }
    if let Some(v) = f.shadow_mute {
        out.put("shadow_mute", CacheValue::Bool(v));
    }
    Cow::Owned(out)
}
