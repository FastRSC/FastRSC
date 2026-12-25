//! `Skills` (model/Skills.java): a mob's levels, the engine's: a player's current levels, maxima and experience, an
//! NPC's levels and maxima.

use crate::api::constants::skill::Skill;
use crate::api::model::skills::Skills;
use crate::cx::Cx;
use crate::eng::api::constants::skill::{constant, index_of};
use crate::eng::handles::{self, Tag};
use crate::eng::{engine, world};
use crate::fault::{Fault, Result, Throwable};
use crate::lang::Arr;
use fastrsc_server::model::{GameWorld, NpcId, PlayerId};
use fastrsc_server::player::{experience, xp};

/// Whose levels a handle names.
#[derive(Clone, Copy)]
pub(crate) enum Of {
    Player(PlayerId),
    Npc(NpcId),
}

pub(crate) fn of(this: Skills) -> Result<Of> {
    if handles::is(this.0, Tag::Skills) {
        Ok(Of::Player(handles::part_owner(this.0)))
    } else if handles::is(this.0, Tag::NpcSkills) {
        Ok(Of::Npc(NpcId(handles::payload(this.0) as u32)))
    } else {
        Err(Fault::null())
    }
}

fn levels(w: &GameWorld, of: Of) -> &[i32] {
    match of {
        Of::Player(p) => &w.player(p).level,
        Of::Npc(n) => &w.npc(n).level,
    }
}

fn levels_mut(w: &mut GameWorld, of: Of) -> &mut [i32] {
    match of {
        Of::Player(p) => &mut w.player_mut(p).level,
        Of::Npc(n) => &mut w.npc_mut(n).level,
    }
}

fn maxima(w: &GameWorld, of: Of) -> &[i32] {
    match of {
        Of::Player(p) => &w.player(p).max_level,
        Of::Npc(n) => &w.npc(n).max_level,
    }
}

/// An array's index, or the `ArrayIndexOutOfBoundsException` of a read past it.
pub(crate) fn index(skill: i32, length: usize) -> Result<usize> {
    usize::try_from(skill).ok().filter(|i| *i < length).ok_or_else(|| {
        Fault::with(
            Throwable::ArrayIndexOutOfBoundsException,
            format!("Index {skill} out of bounds for length {length}"),
        )
    })
}

pub(crate) fn level(w: &GameWorld, of: Of, skill: i32) -> Result<i32> {
    let levels = levels(w, of);
    Ok(levels[index(skill, levels.len())?])
}

pub fn skills_get_level(cx: &Cx, this: Skills, skill: i32) -> Result<i32> {
    let of = of(this)?;
    world(cx, |w| level(w, of, skill))
}

/// `Skills.getMaxStat` (Skills.java:330-340).
pub fn skills_get_max_stat(cx: &Cx, this: Skills, skill: i32) -> Result<i32> {
    let of = of(this)?;
    world(cx, |w| {
        let maxima = maxima(w, of);
        Ok(maxima[index(skill, maxima.len())?])
    })
}

/// `Skills.getMaxStats` (Skills.java:322-328): a copy.
pub fn skills_get_max_stats(cx: &Cx, this: Skills) -> Result<Arr<i32>> {
    let of = of(this)?;
    Ok(world(cx, |w| Arr::of(maxima(w, of))))
}

/// `Skills.getExperience`: a player's, through the int upstream holds (`Xp.asInt`).
pub fn skills_get_experience(cx: &Cx, this: Skills, skill: i32) -> Result<i32> {
    match of(this)? {
        Of::Player(p) => world(cx, |w| {
            let all = &w.player(p).xp;
            Ok(xp::as_int(all[index(skill, all.len())?]))
        }),
        Of::Npc(_) => Err(fastrsc_server::not_built::unreachable(
            "content reads the experience of players only (Skills.java:44-50)",
        )
        .into()),
    }
}

pub fn skills_set_level(cx: &Cx, this: Skills, skill: i32, level: i32) -> Result<()> {
    skills_set_level_i32_i32_bool(cx, this, skill, level, true)
}

/// `Skills.setLevel` (Skills.java:106-122), the engine's for a player. An NPC's is floored at 0 and, for any skill
/// but hits and prayer, resyncs its stat restoration. Prayer keeps the engine's drain count,
/// a deliberate deviation (design §2, U200).
pub fn skills_set_level_i32_i32_bool(cx: &Cx, this: Skills, skill: i32, level: i32, send_update: bool) -> Result<()> {
    let of = of(this)?;
    let at = world(cx, |w| index(skill, levels(w, of).len()))?;
    match of {
        Of::Player(p) => engine(cx, |w| experience::set_level(w, p, at, level, send_update)),
        Of::Npc(n) => engine(cx, |w| {
            w.npc_mut(n).level[at] = level.max(0);
            if skill != index_of(w, "PRAYER") && skill != index_of(w, "HITS") {
                let now = w.game_time();
                if let Some(restore) = &mut w.stat_restore {
                    restore.resync_stat(&w.npc_arena[n.0 as usize], now);
                }
            }
            Ok(())
        }),
    }
}

/// `Skills.sendUpdate` (Skills.java:299-308): a player's only.
fn send_update(w: &mut GameWorld, of: Of, skill: usize) -> std::result::Result<(), fastrsc_server::fault::Fault> {
    match of {
        Of::Player(p) => experience::send_stat(w, p, skill),
        Of::Npc(_) => Ok(()),
    }
}

/// `Skills.sendUpdateAll` (Skills.java:317-320).
pub fn skills_send_update_all(cx: &Cx, this: Skills) -> Result<()> {
    match of(this)? {
        Of::Player(p) => engine(cx, |w| experience::send_stats(w, p)),
        Of::Npc(_) => Ok(()),
    }
}

/// `Skills.subtractLevel(skill, amount)` (Skills.java:187-199): floored at 0, sent, with no resync.
pub fn skills_subtract_level(cx: &Cx, this: Skills, skill: i32, amount: i32) -> Result<()> {
    let of = of(this)?;
    let at = world(cx, |w| index(skill, levels(w, of).len()))?;
    engine(cx, |w| {
        let levels = levels_mut(w, of);
        levels[at] = levels[at].wrapping_sub(amount).max(0);
        send_update(w, of, at)
    })
}

/// `Skills.decrementLevel` (Skills.java:168-174).
pub fn skills_decrement_level(cx: &Cx, this: Skills, skill: i32) -> Result<()> {
    skills_subtract_level(cx, this, skill, 1)
}

/// `Skills.normalize` (Skills.java:343-355): back to the maximum, sent, with no resync. Prayer keeps the engine's
/// drain count, a deliberate deviation (design §2, U200).
pub fn skills_normalize(cx: &Cx, this: Skills, skill: i32) -> Result<()> {
    let of = of(this)?;
    let at = world(cx, |w| index(skill, levels(w, of).len()))?;
    engine(cx, |w| {
        let max = maxima(w, of)[at];
        levels_mut(w, of)[at] = max;
        send_update(w, of, at)
    })
}

/// `Skills.setExperience(int, int)` (Skills.java:132-151), the engine's: the int as the world holds experience, on an
/// uncapped world (`xp::uncapped`) read unsigned and set whole as a long,
/// a deliberate deviation (design §2, D-uncapped-experience).
pub fn skills_set_experience(cx: &Cx, this: Skills, skill: i32, exp: i32) -> Result<()> {
    let uncapped = world(cx, |w: &mut GameWorld| xp::uncapped(&w.config));
    skills_set_experience_i32_i64(cx, this, skill, xp::from_int(uncapped, exp))
}

pub fn skills_set_experience_i32_i64(cx: &Cx, this: Skills, skill: i32, exp: i64) -> Result<()> {
    match of(this)? {
        Of::Player(p) => {
            let at = world(cx, |w| index(skill, w.player(p).xp.len()))?;
            engine(cx, |w| experience::set_experience(w, p, at, exp))
        }
        Of::Npc(_) => {
            Err(fastrsc_server::not_built::unreachable("content sets the experience of players only (Skills.java:40)")
                .into())
        }
    }
}

fn divided(cx: &Cx) -> bool {
    world(cx, |w: &mut GameWorld| w.config.retro.divided_good_evil)
}

/// `Skills.getMagicSkills` (Skills.java:440-443).
pub fn skills_get_magic_skills(cx: &Cx, this: Skills) -> Result<Arr<Skill>> {
    of(this)?;
    Ok(if divided(cx) {
        Arr::of(&[constant("GOODMAGIC"), constant("EVILMAGIC")])
    } else {
        Arr::of(&[constant("MAGIC")])
    })
}

/// `Skills.getPrayerSkills` (Skills.java:445-448).
pub fn skills_get_prayer_skills(cx: &Cx, this: Skills) -> Result<Arr<Skill>> {
    of(this)?;
    Ok(if divided(cx) {
        Arr::of(&[constant("PRAYGOOD"), constant("PRAYEVIL")])
    } else {
        Arr::of(&[constant("PRAYER")])
    })
}

/// `Skills.setLevelTo` (Skills.java:185-195): a player's experience that of the level, its maximum and level the
/// level, the maximum asked saved; an NPC's maximum and level. Nothing is sent.
pub fn skills_set_level_to(cx: &Cx, this: Skills, skill: i32, level: i32) -> Result<()> {
    let of = of(this)?;
    world(cx, |w: &mut GameWorld| match of {
        Of::Player(p) => {
            let at = index(skill, w.player(p).xp.len())?;
            let uncapped = fastrsc_server::player::xp::uncapped(&w.config);
            let xp = fastrsc_server::login::skill_table::experience_for_level(level);
            let player = w.player_mut(p);
            player.xp[at] = fastrsc_server::player::xp::from_int(uncapped, xp);
            player.max_level[at] = level;
            w.max_skills_asked.push((p, skill, level));
            w.player_mut(p).level[at] = level;
            Ok(())
        }
        Of::Npc(n) => {
            let at = index(skill, w.npc(n).max_level.len())?;
            let npc = w.npc_mut(n);
            npc.max_level[at] = level;
            npc.level[at] = level;
            Ok(())
        }
    })
}
