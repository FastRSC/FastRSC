//! `ResumableCrossings` (content/ResumableCrossings.java): the record a crossing keeps in its player's cache while
//! it runs, which a login reads to run the crossing on. A deliberate deviation (design §2, D-resumable-crossings).

use crate::api::content::resumable_crossings::Crossing;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::cx::Cx;
use crate::eng::api::model::point;
use crate::eng::{handles, world};
use crate::fault::{Fault, Result, Throwable};
use fastrsc_server::model::PlayerId;
use fastrsc_server::model::player::CacheValue;
use fastrsc_server::model::player::player_cache::RESUMABLE_CROSSING as KEY;

/// The 17 trap grills of SceneryLocs.json, the places the grill trap's record may hold.
const GRILLS: [(i32, i32); 17] = [
    (680, 3445),
    (680, 3449),
    (680, 3451),
    (680, 3453),
    (682, 3445),
    (682, 3451),
    (682, 3453),
    (684, 3445),
    (684, 3447),
    (684, 3451),
    (684, 3453),
    (686, 3445),
    (686, 3447),
    (688, 3445),
    (688, 3447),
    (688, 3449),
    (688, 3451),
];

/// A crossing's name in the record.
pub(crate) fn record_name(c: Crossing) -> &'static str {
    match c {
        Crossing::LAVA_TO_DUNGEON => "lava_to_dungeon",
        Crossing::LAVA_TO_KING_BLACK_DRAGON => "lava_to_kbd",
        Crossing::WILDERNESS_LEDGE => "wilderness_ledge",
        Crossing::GLIDER_TO_KARAMJA => "glider_to_karamja",
        Crossing::GLIDER_TO_VARROCK => "glider_to_varrock",
        Crossing::GLIDER_TO_AL_KHARID => "glider_to_al_kharid",
        Crossing::GLIDER_TO_WHITE_WOLF_MOUNTAIN => "glider_to_white_wolf_mountain",
        Crossing::GLIDER_CRASH_IN_KARAMJA => "glider_crash_in_karamja",
        Crossing::GLIDER_TO_STRONGHOLD => "glider_to_stronghold",
        Crossing::SHILO_RAFT => "shilo_raft",
        Crossing::SHILO_FISSURE_FALL => "shilo_fissure_fall",
        Crossing::BERVIRIUS_HANDHOLDS_FALL => "bervirius_handholds_fall",
        Crossing::SHILO_BRIDGE_FALL => "shilo_bridge_fall",
        Crossing::UNDERGROUND_PASS_GRILL_TRAP => "underground_pass_grill_trap",
        Crossing::UNDERGROUND_PASS_SWINGING_PASSAGE => "underground_pass_swinging_passage",
    }
}

/// The last step a crossing can be resumed at.
pub(crate) fn last_step(c: Crossing) -> i32 {
    match c {
        Crossing::LAVA_TO_DUNGEON | Crossing::LAVA_TO_KING_BLACK_DRAGON => 4,
        Crossing::WILDERNESS_LEDGE => 5,
        Crossing::GLIDER_TO_KARAMJA
        | Crossing::GLIDER_TO_VARROCK
        | Crossing::GLIDER_TO_AL_KHARID
        | Crossing::GLIDER_TO_WHITE_WOLF_MOUNTAIN
        | Crossing::GLIDER_TO_STRONGHOLD => 1,
        Crossing::GLIDER_CRASH_IN_KARAMJA => 9,
        Crossing::SHILO_RAFT => 12,
        Crossing::SHILO_FISSURE_FALL | Crossing::SHILO_BRIDGE_FALL => 7,
        Crossing::BERVIRIUS_HANDHOLDS_FALL | Crossing::UNDERGROUND_PASS_SWINGING_PASSAGE => 3,
        Crossing::UNDERGROUND_PASS_GRILL_TRAP => 4,
    }
}

/// The places a crossing's record may hold: none for a crossing whose record holds no place.
fn places(c: Crossing) -> &'static [(i32, i32)] {
    match c {
        Crossing::UNDERGROUND_PASS_GRILL_TRAP => &GRILLS,
        _ => &[],
    }
}

fn store(cx: &Cx, player: Option<Player>, record: Option<String>) -> Result<()> {
    let p = handles::player_id(player.ok_or_else(Fault::null)?)?;
    world(cx, |w| match record {
        Some(record) => {
            w.player_mut(p).cache.put(KEY, CacheValue::Str(record));
        }
        None => {
            w.player_mut(p).cache.remove(KEY);
        }
    });
    Ok(())
}

/// `reached(player, crossing, step)`: a save from now on resumes `crossing` at `step`.
pub fn reached(cx: &Cx, player: Option<Player>, crossing: Crossing, step: i32) -> Result<()> {
    if !places(crossing).is_empty() {
        return Err(Fault::with(
            Throwable::IllegalArgumentException,
            format!("{} holds a place", record_name(crossing)),
        ));
    }
    store(cx, player, Some(format!("{}:{step}", record_name(crossing))))
}

/// `reached(player, crossing, step, place)`: one at a place its record may not hold resumes nothing.
pub fn reached_player_crossing_i32_point(
    cx: &Cx,
    player: Option<Player>,
    crossing: Crossing,
    step: i32,
    place: Option<Point>,
) -> Result<()> {
    if places(crossing).is_empty() {
        return Err(Fault::with(
            Throwable::IllegalArgumentException,
            format!("{} holds no place", record_name(crossing)),
        ));
    }
    // An immutable set's `contains(null)` throws.
    let at = point::xy(place.ok_or_else(Fault::null)?)?;
    match Some(at).filter(|at| places(crossing).contains(at)) {
        Some((x, y)) => store(cx, player, Some(format!("{}:{step}:{x},{y}", record_name(crossing)))),
        None => crossed(cx, player),
    }
}

/// `crossed`: the crossing is over, nothing to resume.
pub fn crossed(cx: &Cx, player: Option<Player>) -> Result<()> {
    store(cx, player, None)
}

/// A record read back: its crossing, its step, and its place if it holds one.
pub struct Saved {
    pub crossing: Crossing,
    pub step: i32,
    pub place: Option<Point>,
}

/// `Integer.parseInt`, a failure the record's.
fn int(s: &str) -> Option<i32> {
    fastrsc_java::number::parse_int(s, 10).ok()
}

/// `parse`: none for a record malformed, of no crossing, at a step its crossing cannot resume at, or with a place
/// its crossing does not hold, or without one it does.
pub fn parse(value: Option<&CacheValue>) -> Option<Saved> {
    let Some(CacheValue::Str(s)) = value else { return None };
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return None;
    }
    let crossing = Crossing::VALUES.iter().copied().find(|c| record_name(*c) == parts[0])?;
    if places(crossing).is_empty() == (parts.len() == 3) {
        return None;
    }
    let step = int(parts[1])?;
    let mut place = None;
    if parts.len() == 3 {
        let xy: Vec<&str> = parts[2].split(',').collect();
        if xy.len() != 2 {
            return None;
        }
        let at = (int(xy[0])?, int(xy[1])?);
        if !places(crossing).contains(&at) {
            return None;
        }
        place = Some(point::of(at.0, at.1));
    }
    if step < 1 || step > last_step(crossing) {
        return None;
    }
    Some(Saved { crossing, step, place })
}

/// The record in a player's cache, as the log writes it (`String.valueOf` of the cached object).
pub(crate) fn record(w: &fastrsc_server::model::GameWorld, p: PlayerId) -> Option<CacheValue> {
    w.player(p).cache.get(KEY).cloned()
}
