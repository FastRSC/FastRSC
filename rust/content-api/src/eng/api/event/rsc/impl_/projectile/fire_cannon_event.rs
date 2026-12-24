//! `FireCannonEvent` (event/rsc/impl/projectile/FireCannonEvent.java): one cannon ball a tick at the first target
//! clockwise from north, up to 20 rounds. The damage draws on (cannon-damage, the player), as the reference scopes it
//! (reference FireCannonEvent.java:84-87).

use crate::api::constants::item_id::ItemId;
use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::impl_::projectile::fire_cannon_event::FireCannonEvent;
use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::{self as event, FacadeRun, Run};
use crate::eng::{engine, handles, world};
use crate::fault::Result;
use crate::handle::Handle;
use fastrsc_server::event::Dedup;
use fastrsc_server::model::{GameWorld, MobRef, NpcId, PlayerId};
use std::cell::Cell;
use std::rc::Rc;

/// FireCannonEvent.java:28-29.
const MAX_DISTANCE: i32 = 8;
const MAX_SHOTS: i32 = 20;

struct Cannon {
    player: PlayerId,
    /// The comparator's centre: the player's tile as the event was made.
    center: (i32, i32),
    target: Cell<Option<NpcId>>,
    shots: Cell<i32>,
}

/// `new FireCannonEvent(world, player)` (FireCannonEvent.java:36-41): every tick, one per player.
pub fn fire_cannon_event_new(cx: &Cx, _world: World, player: Player) -> Result<FireCannonEvent> {
    let p = handles::player_id(player)?;
    let center = world(cx, |w| (w.player(p).mob.x, w.player(p).mob.y));
    let run = Rc::new(Cannon { player: p, center, target: Cell::new(None), shots: Cell::new(0) });
    event::make(cx, Some(MobRef::Player(p)), 1, "Fire Canon Event", DuplicationStrategy::ONE_PER_MOB, Run::Facade(run))
}

/// `Player.resetCannonEvent` (Player.java:598-603): stopped and let go.
fn reset_cannon_event(w: &mut GameWorld, p: PlayerId) {
    if let Some(e) = w.player_mut(p).cannon_event.take() {
        w.stop_event(e);
        w.events.release(e);
    }
}

impl Cannon {
    /// `isValidTarget` (FireCannonEvent.java:96-105): the NPCs' identity, as upstream compares their UUIDs by reference.
    fn valid_target(&self, w: &GameWorld, n: NpcId) -> std::result::Result<bool, fastrsc_server::fault::Fault> {
        let (x, y) = (w.player(self.player).mob.x, w.player(self.player).mob.y);
        let npc = w.npc(n);
        let (nx, ny) = (npc.mob.x, npc.mob.y);
        Ok(self.target.get() != Some(n)
            && w.npc_def(n).attackable
            && fastrsc_server::combat::hits(w, MobRef::Npc(n)) > 0
            && nx >= x - MAX_DISTANCE
            && nx <= x + MAX_DISTANCE
            && ny >= y - MAX_DISTANCE
            && ny <= y + MAX_DISTANCE
            && fastrsc_server::action::reach::path(w, x, y, nx, ny)?)
    }

    /// `MobClockwiseComparator.compare` (FireCannonEvent.java:107-157): clockwise from north around the cannon's tile,
    /// nearer first on one bearing.
    fn compare(&self, a: (i32, i32), b: (i32, i32)) -> i32 {
        let (cx, cy) = self.center;
        let (adx, ady, bdx, bdy) = (a.0 - cx, a.1 - cy, b.0 - cx, b.1 - cy);
        if adx < 0 && bdx >= 0 {
            return -1;
        }
        if adx >= 0 && bdx < 0 {
            return 1;
        }
        if adx == 0 && bdx == 0 {
            if ady >= 0 || bdy >= 0 {
                return a.1.wrapping_sub(b.1);
            }
            return b.1.wrapping_sub(a.1);
        }
        let det = adx.wrapping_mul(bdy).wrapping_sub(bdx.wrapping_mul(ady));
        if det < 0 {
            return -1;
        }
        if det > 0 {
            return 1;
        }
        let d1 = adx.wrapping_mul(adx).wrapping_add(ady.wrapping_mul(ady));
        let d2 = bdx.wrapping_mul(bdx).wrapping_add(bdy.wrapping_mul(bdy));
        d1.wrapping_sub(d2)
    }
}

impl FacadeRun for Cannon {
    fn java_class(&self) -> &'static str {
        "fastrsc.content.api.event.rsc.impl.projectile.FireCannonEvent"
    }

    fn rng_name(&self) -> &'static str {
        "FireCannonEvent"
    }

    /// FireCannonEvent.java:43-94. The targets are the NPCs the player's client was told of, in the order it was
    /// told (`Player.getLocalNpcs`, Player.java:702-704); the sort is `List.sort`'s, Java's TimSort.
    fn run(&self, cx: &Cx, _this: Handle) -> Result<()> {
        let p = self.player;
        let player = handles::player(p);
        self.shots.set(self.shots.get().wrapping_add(1));
        if self.shots.get() >= MAX_SHOTS {
            world(cx, |w| reset_cannon_event(w, p));
            return Ok(());
        }
        let carried = player.get_carried_items(cx)?;
        if !carried.has_catalog_id_i32(cx, ItemId::MULTI_CANNON_BALL.id())? {
            player.message(cx, Some("you're out of ammo"))?;
            world(cx, |w| reset_cannon_event(w, p));
            return Ok(());
        }
        player.message(cx, Some("searching for targets"))?;
        let mut valid = engine(cx, |w| {
            let seen: Vec<NpcId> = w.player(p).view.npcs().collect();
            let mut valid = Vec::new();
            for n in seen {
                if self.valid_target(w, n)? {
                    valid.push((n, (w.npc(n).mob.x, w.npc(n).mob.y)));
                }
            }
            Ok(valid)
        })?;
        if valid.is_empty() {
            player.message(cx, Some("there are no available creatures to target"))?;
            world(cx, |w| reset_cannon_event(w, p));
            return Ok(());
        }
        if carried.remove(cx, Some(Item::new(cx, ItemId::MULTI_CANNON_BALL.id())?))? == -1 {
            return Ok(());
        }
        // The comparator is no total order: Java's TimSort gives Java's order, or its IllegalArgumentException.
        let sorted = fastrsc_java::tim_sort::sort::<_, ()>(&mut valid, &mut |a, b| Ok(self.compare(a.1, b.1)));
        if sorted.is_err() {
            return Err(crate::fault::Fault::with(
                crate::fault::Throwable::IllegalArgumentException,
                fastrsc_java::tim_sort::CONTRACT,
            ));
        }
        let target = valid[0].0;
        self.target.set(Some(target));
        player.face(cx, Some(handles::npc(target).into()))?;
        let ranged = crate::eng::api::constants::skill::id_of(cx, "RANGED");
        let max_hit = player.get_skills(cx)?.get_max_stat(cx, ranged)? / 3 + 2;
        engine(cx, |w| {
            let hash = w.player(p).username_hash;
            let s = w.streams.stream("cannon-damage", hash);
            let damage = w.streams.next_int_below(s, max_hit.wrapping_add(1))?;
            fastrsc_server::combat::projectiles::fire(
                w,
                MobRef::Player(p),
                MobRef::Npc(target),
                damage,
                5,
                false,
                Dedup::AllowMultiple,
            )
        })?;
        player.play_sound(cx, "shoot")
    }
}
