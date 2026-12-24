//! `Mob.setPossessing` and `Mob.becomeLain` (the facade's Mob.java): a moderator's possession, its event every tick
//! following the possessed mob, and the automatic possession that moves it on.

use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::{self as event, FacadeRun, Run};
use crate::eng::api::model::entity::player::player as players;
use crate::eng::api::model::point;
use crate::eng::{engine, handles, world};
use crate::fault::{Fault, Result};
use crate::handle::Handle;
use fastrsc_server::model::{GameWorld, MobRef, PlayerId};
use std::cell::Cell;
use std::rc::Rc;

/// `Mob$1`, a `PossessionEvent` (Mob.java:111-118): one a later possession supersedes runs to the end of `last_tick`.
struct Possession {
    moderator: PlayerId,
    last_tick: Cell<i64>,
}

/// `Mob.setPossessing` (Mob.java:52-104): what is possessed set, and a new possession event of this moderator's every
/// tick from the next. The one before runs out the tick it is superseded in, and then stops, a deliberate deviation
/// (design §2, U117).
pub(crate) fn set_possessing(cx: &Cx, this: Player, target: Option<Mob>) -> Result<()> {
    let p = handles::player_id(this)?;
    let target = handles::mob_ref(target.ok_or_else(Fault::null)?)?;
    let before = world(cx, |w: &mut GameWorld| {
        w.set_possessing(MobRef::Player(p), Some(target));
        let name = match target {
            MobRef::Player(t) => Some(w.player(t).username.clone()),
            MobRef::Npc(n) => w.npc_def(n).name.clone(),
        };
        w.player_mut(p).mob.possessing_username = name;
        w.player(p).mob.possession_event.and_then(|e| event::facade_of::<Possession>(w, e))
    });
    if let Some(before) = before {
        before.last_tick.set(world(cx, |w: &mut GameWorld| w.tick()));
    }
    let run = Rc::new(Possession { moderator: p, last_tick: Cell::new(i64::MAX) });
    let made: GameTickEvent = event::make(
        cx,
        Some(MobRef::Player(p)),
        0,
        "Moderator possessing Mob",
        DuplicationStrategy::ALLOW_MULTIPLE,
        Run::Facade(run),
    )?;
    let id = event::made(cx, made.0)?.id();
    world(cx, |w: &mut GameWorld| w.player_mut(p).mob.possession_event = Some(id));
    event::add(cx, made.0)
}

impl FacadeRun for Possession {
    fn java_class(&self) -> &'static str {
        "fastrsc.content.api.model.entity.Mob$1"
    }

    fn rng_name(&self) -> &'static str {
        "Moderator possessing Mob"
    }

    /// Mob.java:63-100. A player possessed who leaves is looked for by name each tick, the moderator told once; an
    /// NPC possessed that dies ends the possession, the moderator made visible again.
    fn run(&self, cx: &Cx, this: Handle) -> Result<()> {
        if world(cx, |w: &mut GameWorld| w.tick()) > self.last_tick.get() {
            return event::stop(cx, this);
        }
        event::set_delay_ticks(cx, this, 1)?;
        let p = self.moderator;
        let moderator = handles::player(p);
        let (possessee, removed) = world(cx, |w: &mut GameWorld| {
            let possessee = w.player(p).mob.possessing;
            (possessee, possessee.is_some_and(|m| w.mob(m).removed))
        });
        if possessee.is_none() || removed {
            if let Some(MobRef::Player(_)) = possessee {
                if !world(cx, |w: &mut GameWorld| w.player(p).mob.knows_possessee_logged_out) {
                    moderator.message(
                        cx,
                        Some("The body you possessed has left this world, but your spirit still searches for them..."),
                    )?;
                    world(cx, |w: &mut GameWorld| w.player_mut(p).mob.knows_possessee_logged_out = true);
                }
                let name = world(cx, |w: &mut GameWorld| w.player(p).mob.possessing_username.clone());
                let hash = crate::eng::api::util::rsc::data_conversions::username_to_hash(cx, name.as_deref())?;
                let Some(target) = moderator.get_world(cx)?.get_player(cx, hash)? else { return Ok(()) };
                let name = name.unwrap_or_else(|| "null".to_string());
                moderator.message(cx, Some(&format!("Your spirit has found @mag@{name}@whi@ once again.")))?;
                world(cx, |w: &mut GameWorld| w.player_mut(p).mob.knows_possessee_logged_out = false);
                set_possessing(cx, moderator, Some(Mob(target.0)))?;
            } else {
                match world(cx, |w: &mut GameWorld| w.player(p).mob.possessing_username.clone()) {
                    Some(name) => {
                        moderator
                            .message(cx, Some(&format!("Your spirit leaves the @mag@{name}@whi@ as it dies...")))?;
                        players::player_set_cache_invisible(cx, moderator, false)?;
                        engine(cx, |w| fastrsc_server::action::following::reset_telling(w, MobRef::Player(p), false))?;
                    }
                    None => event::stop(cx, this)?,
                }
                return Ok(());
            }
        }
        // Mob.java:516-523: a player found again is followed from the tile it left, this tick.
        let possessee = possessee.ok_or_else(Fault::null)?;
        let cur_y = world(cx, |w: &mut GameWorld| w.player(p).mob.y);
        let (x, y) = engine(cx, |w| fastrsc_server::action::movement::next_movement(w, possessee))?;
        players::player_set_location_point_bool(cx, moderator, Some(point::of(x, y)), false)?;
        if (y - cur_y).abs() >= 16 {
            engine(cx, |w| fastrsc_server::login::world_entry::send_world_info(w, p))?;
        }
        Ok(())
    }
}

/// `Mob$2` and `Mob$3` (Mob.java:139-175): the automatic possession, of the next player by index or of a random one.
struct Lain {
    lain: PlayerId,
    serial: bool,
    interval: i32,
}

/// `Mob.becomeLain` (Mob.java:123-178): a player's alone, made invisible; an automatic possession every `interval`
/// ticks from the next, of the next player by index (`serial`) or of a random one, up to 30 draws, until there is none
/// but itself. It stops then and is cleared, so the player is lain no more, a deliberate deviation (design §2, U118).
pub(crate) fn become_lain(cx: &Cx, this: Player, serial: bool, interval: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    players::player_set_cache_invisible(cx, this, true)?;
    this.message(cx, Some("@yel@Lain: Hello, Navi."))?;
    this.message(cx, Some("@whi@Navi: Hello, Lain."))?;
    if let Some(e) = world(cx, |w: &mut GameWorld| w.player(p).mob.lain_event) {
        world(cx, |w: &mut GameWorld| w.stop_event(e));
    }
    let run = Rc::new(Lain { lain: p, serial, interval });
    let made: GameTickEvent = event::make(
        cx,
        Some(MobRef::Player(p)),
        0,
        "Lain Automatic Possession",
        DuplicationStrategy::ALLOW_MULTIPLE,
        Run::Facade(run),
    )?;
    let id = event::made(cx, made.0)?.id();
    world(cx, |w: &mut GameWorld| w.player_mut(p).mob.lain_event = Some(id));
    event::add(cx, made.0)
}

impl Lain {
    /// The event stopped and the player's cleared, after the line.
    fn alone(&self, cx: &Cx, this: Handle, line: &str) -> Result<()> {
        handles::player(self.lain).message(cx, Some(line))?;
        event::stop(cx, this)?;
        world(cx, |w: &mut GameWorld| w.player_mut(self.lain).mob.lain_event = None);
        Ok(())
    }

    fn is_lain(&self, cx: &Cx, target: Option<Player>) -> Result<bool> {
        let Some(target) = target else { return Ok(true) };
        Ok(target.get_username(cx)? == handles::player(self.lain).get_username(cx)?)
    }
}

impl FacadeRun for Lain {
    fn java_class(&self) -> &'static str {
        if self.serial { "fastrsc.content.api.model.entity.Mob$2" } else { "fastrsc.content.api.model.entity.Mob$3" }
    }

    fn rng_name(&self) -> &'static str {
        "Lain Automatic Possession"
    }

    /// Mob.java:140-155 (serial), :158-173 (random).
    fn run(&self, cx: &Cx, this: Handle) -> Result<()> {
        event::set_delay_ticks(cx, this, i64::from(self.interval))?;
        let lain = handles::player(self.lain);
        let w: World = lain.get_world(cx)?;
        if self.serial {
            let possessing = world(cx, |w: &mut GameWorld| w.player(self.lain).mob.possessing);
            let preferred_pid = match possessing {
                Some(MobRef::Player(t)) => handles::player(t).get_index(cx)?.wrapping_add(1),
                _ => 0,
            };
            let target = w.get_next_player(cx, preferred_pid, lain.get_index(cx)?)?;
            if self.is_lain(cx, target)? {
                return self.alone(cx, this, "You are alone and disconnected, lain.");
            }
            set_possessing(cx, lain, target.map(|t| Mob(t.0)))
        } else {
            let mut target = None;
            let mut retries = 0;
            while self.is_lain(cx, target)? && {
                retries += 1;
                retries - 1 < 30
            } {
                target = w.get_random_player(cx)?;
            }
            if self.is_lain(cx, target)? {
                return self.alone(cx, this, "Everyone has forgotten you, lain.");
            }
            set_possessing(cx, lain, target.map(|t| Mob(t.0)))
        }
    }
}
