//! `NpcLootEvent` (event/custom/NpcLootEvent.java): NPCs spawned round a point, one of them the prize, whose killer
//! wins the loot. The lifetime is in minutes, multiplied in `int` as upstream does (:162, :175).

use crate::api::event::custom::npc_loot_event::NpcLootEvent;
use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::single_event::{SingleEvent, SingleEventHooks};
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::api::model::world::world::World;
use crate::cx::{Cx, WorldContent};
use crate::eng::api::event::delayed_event;
use crate::eng::api::event::rsc::game_tick_event::{self as event, FacadeRun, Run};
use crate::eng::{engine, handles, world};
use crate::fault::{Fault, Result};
use crate::handle::Handle;
use crate::lang::jstr;
use fastrsc_server::model::{GameWorld, NpcId, PlayerId};
use std::cell::Cell;
use std::rc::Rc;

struct Loot {
    location: Option<Point>,
    npc_id: i32,
    npc_amount: i32,
    item_id: i32,
    item_amount: i32,
    npc_lifetime: i32,
    loot_npc: Cell<Option<NpcId>>,
}

/// `new NpcLootEvent(world, location, npcId, npcAmount, itemId, itemAmount, npcLifeTime)` (NpcLootEvent.java:30-38):
/// a `SingleEvent` of no owner, due at once.
#[allow(clippy::too_many_arguments)]
pub fn npc_loot_event_new(
    cx: &Cx,
    _world: World,
    location: Option<Point>,
    npc_id: i32,
    npc_amount: i32,
    item_id: i32,
    item_amount: i32,
    npc_life_time: i32,
) -> Result<NpcLootEvent> {
    let run = Rc::new(Loot {
        location,
        npc_id,
        npc_amount,
        item_id,
        item_amount,
        npc_lifetime: npc_life_time,
        loot_npc: Cell::new(None),
    });
    delayed_event::new(cx, None, 0, "NPC Loot Event", DuplicationStrategy::ALLOW_MULTIPLE, Run::Facade(run))
}

impl Loot {
    /// `onLootNpcDeath` (NpcLootEvent.java:41-63): the prize NPC's killer gets the loot under it, one stack or
    /// `itemAmount` piles of `itemAmount` each, and every player hears who won.
    fn on_loot_npc_death(&self, cx: &Cx, this: Handle, player: Player, n: NpcId) -> Result<()> {
        if self.loot_npc.get() != Some(n) {
            return Ok(());
        }
        let npc = handles::npc(n);
        let w = crate::eng::api::model::world::world::handle();
        let npc_name = jstr(&npc.get_def(cx)?.ok_or_else(Fault::null)?.get_name(cx)?);
        let server = w.get_server(cx)?;
        let item_def = server.get_entity_handler(cx)?.get_item_def(cx, self.item_id)?.ok_or_else(Fault::null)?;
        let (x, y) = (npc.get_x(cx)?, npc.get_y(cx)?);
        let piles = if item_def.is_stackable(cx)? { 1 } else { self.item_amount };
        for _ in 0..piles {
            w.register_item(cx, GroundItem::new(cx, w, self.item_id, x, y, self.item_amount, Some(player))?)?;
        }
        let item_name = item_def.get_name(cx)?;
        let prefix = jstr(&server.get_config(cx)?.message_prefix(cx)?);
        let username = player.get_username(cx)?;
        for informee in w.get_players(cx)?.to_vec() {
            informee.message(
                cx,
                Some(&format!(
                    "{prefix}{username} has killed the special {npc_name} and won: {item_name} x{}",
                    self.item_amount
                )),
            )?;
        }
        crate::api::net::rsc::action_sender::send_box(
            cx,
            Some(player),
            &format!(
                "You have killed the special {npc_name}! % Remember to loot your winnings of {} {item_name}",
                self.item_amount
            ),
            false,
        )?;
        self.loot_npc.set(None);
        event::stop(cx, this)
    }

    /// The next tile of the square spiral out from the point (NpcLootEvent.java:94-158).
    fn spiral(s: &mut Spiral) {
        if s.dx < 0 {
            s.x -= 1;
            if s.x == s.min_x {
                s.dx = 0;
                s.dy = s.next_y;
                if s.dy < 0 {
                    s.min_y -= 1;
                } else {
                    s.max_y += 1;
                }
                s.next_x = 1;
            }
        } else if s.dx > 0 {
            s.x += 1;
            if s.x == s.max_x {
                s.dx = 0;
                s.dy = s.next_y;
                if s.dy < 0 {
                    s.min_y -= 1;
                } else {
                    s.max_y += 1;
                }
                s.next_x = -1;
            }
        } else if s.dy < 0 {
            s.y -= 1;
            if s.y == s.min_y {
                s.dy = 0;
                s.dx = s.next_x;
                if s.dx < 0 {
                    s.min_x -= 1;
                } else {
                    s.max_x += 1;
                }
                s.next_y = 1;
            }
        } else if s.dy > 0 {
            s.y += 1;
            if s.y == s.max_y {
                s.dy = 0;
                s.dx = s.next_x;
                if s.dx < 0 {
                    s.min_x -= 1;
                } else {
                    s.max_x += 1;
                }
                s.next_y = -1;
            }
        } else {
            s.min_y -= 1;
            s.dy = -1;
            s.next_x = 1;
        }
    }
}

#[derive(Default)]
struct Spiral {
    x: i32,
    y: i32,
    next_x: i32,
    next_y: i32,
    dx: i32,
    dy: i32,
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
}

/// `NpcLootEvent$1`: the NPC removed once the lifetime is up.
struct Remover(Npc);

impl SingleEventHooks for Remover {
    fn java_class(&self) -> &'static str {
        "fastrsc.content.api.event.custom.NpcLootEvent$1"
    }

    fn action(&self, cx: &Cx, _this: SingleEvent) -> Result<()> {
        self.0.remove(cx)
    }
}

/// `NpcLootEvent$2`: the prize let go once the lifetime is up.
struct Stop(Rc<Loot>);

impl SingleEventHooks for Stop {
    fn java_class(&self) -> &'static str {
        "fastrsc.content.api.event.custom.NpcLootEvent$2"
    }

    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        self.0.loot_npc.set(None);
        event::stop(cx, this.0)
    }
}

/// `n.addDeathListener(this)` (Npc.java:142-145): the event told of the prize's killer.
fn listen(cx: &Cx, n: NpcId, loot: Rc<Loot>, this: Handle) {
    let content: Rc<WorldContent> = cx.content().clone();
    // The listener holds the event's objects for as long as the NPC keeps it.
    let regions = crate::regions::held();
    world(cx, |w| {
        w.npc_mut(n).death_listeners.push(Rc::new(move |w: &mut GameWorld, killer: PlayerId, npc: NpcId| {
            let _in = crate::regions::enter_held(&regions);
            let cx = Cx::new(content.clone());
            cx.lend(w, || loot.on_loot_npc_death(&cx, this, handles::player(killer), npc)).map_err(|f| f.to_engine())
        }));
    });
}

impl FacadeRun for Loot {
    fn java_class(&self) -> &'static str {
        "fastrsc.content.api.event.custom.NpcLootEvent"
    }

    fn rng_name(&self) -> &'static str {
        "NpcLootEvent"
    }

    /// `SingleEvent.run` (SingleEvent.java:37-40) of `action` (NpcLootEvent.java:87-177): the NPCs placed on a
    /// square spiral out from the point, each tile in the world and not blocked (traversal bit 64) taking one, which
    /// never respawns and is removed after the lifetime; the prize is the `prizeIndex`th tile scanned, none if that
    /// tile was skipped. The event ends after the lifetime. The prize draws `random(0, npcAmount - 1)` on the world's
    /// npc-loot-event stream, as the reference scopes it (reference NpcLootEvent.java:90-91).
    fn run(&self, cx: &Cx, this: Handle) -> Result<()> {
        let me: Rc<Loot> = event::facade::<Loot>(cx, this)?;
        let w = crate::eng::api::model::world::world::handle();
        let prize_index = engine(cx, |w| {
            let s = w.streams.stream("npc-loot-event", 0);
            w.streams.next_int_below(s, self.npc_amount)
        })?;
        let location = self.location.ok_or_else(Fault::null)?;
        let (base_x, base_y) = (location.get_x(cx)?, location.get_y(cx)?);
        let lifetime = self.npc_lifetime.wrapping_mul(60000);
        let handler = w.get_server(cx)?.get_game_event_handler(cx)?;
        let mut s = Spiral::default();
        for scanned in 0..self.npc_amount {
            Self::spiral(&mut s);
            let (x, y) = (base_x + s.x, base_y + s.y);
            if !w.within_world(cx, x, y)? {
                continue;
            }
            let tile = w.get_tile_point(cx, Some(crate::api::model::point::location(cx, x, y)?))?;
            if tile.ok_or_else(Fault::null)?.traversal_mask(cx)? & 64 != 0 {
                continue;
            }
            let n =
                Npc::new_world_i32_i32_i32_i32_i32_i32_i32(cx, w, self.npc_id, x, y, x - 20, x + 20, y - 20, y + 20)?;
            n.set_should_respawn(cx, false)?;
            w.register_npc(cx, n)?;
            let remover =
                SingleEvent::new_with(cx, w, None, lifetime, "NPC Loot Delayed Remover", Rc::new(Remover(n)))?;
            handler.add(cx, Some(remover.into()))?;
            if scanned == prize_index {
                let id = handles::npc_id(n)?;
                listen(cx, id, me.clone(), this);
                self.loot_npc.set(Some(id));
            }
        }
        let stop = SingleEvent::new_with(cx, w, None, lifetime, "NPC Loot Stop Event", Rc::new(Stop(me)))?;
        handler.add(cx, Some(stop.into()))?;
        event::stop(cx, this)
    }
}
