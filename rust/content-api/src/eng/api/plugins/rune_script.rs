//! `RuneScript` (plugins/RuneScript.java): the script's own player and NPC, unnamed.

use crate::api::model::container::carried_items::CarriedItems;
use crate::api::model::container::equipment::Equipment;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::point::Point;
use crate::api::model::shop::Shop;
use crate::api::util::rsc::message_type::MessageType;
use crate::cx::Cx;
use crate::eng::api::model::cache;
use crate::eng::api::model::entity::player::player::{server_message, set_busy};
use crate::eng::api::plugins::functions;
use crate::eng::handles::Tag;
use crate::eng::objects::item_made;
use crate::eng::{engine, handles, world};
use crate::fault::{Fault, Result, Throwable};
use crate::lang::NullableStr;
use fastrsc_server::model::{GameWorld, MobRef, NpcId, PlayerId};

/// `RuneScript.mes` (RuneScript.java:213-231): game messages, the NPC looked up again before each line.
pub fn mes(cx: &Cx, messages: &[impl AsRef<str>]) -> Result<()> {
    let context = cx.context()?.clone();
    let owner = context.owner;
    for message in messages {
        if !message.as_ref().eq_ignore_ascii_case("null") {
            if world(cx, |w| context.interacting_npc(w).is_some_and(|n| w.npc(n).mob.removed)) {
                world(cx, |w| set_busy(w, owner, false));
                return Ok(());
            }
            engine(cx, |w| server_message(w, owner, MessageType::GAME, message.as_ref()))?;
        }
    }
    Ok(())
}

/// `RuneScript.say` (RuneScript.java:46-58): the owner's lines to the script's NPC.
pub async fn say(cx: &Cx, messages: &[impl NullableStr]) -> Result<()> {
    let owner = cx.context()?.owner;
    functions::say(cx, Some(handles::player(owner)), None, messages).await
}

/// `RuneScript.npcsay` (RuneScript.java:282-301): the script's NPC's lines to the owner.
pub async fn npcsay(cx: &Cx, messages: &[impl NullableStr]) -> Result<()> {
    let context = cx.context()?.clone();
    let npc = world(cx, |w| context.interacting_npc(w));
    functions::npcsay(cx, Some(handles::player(context.owner)), npc.map(handles::npc), messages).await
}

pub async fn multi(cx: &Cx, options: &[impl NullableStr]) -> Result<i32> {
    multi_bool_strs(cx, true, options).await
}

/// `RuneScript.multi` (RuneScript.java:277-333): `Functions.multi`'s loop over the script's NPC.
pub async fn multi_bool_strs(cx: &Cx, send_to_client: bool, options: &[impl NullableStr]) -> Result<i32> {
    let context = cx.context()?.clone();
    let npc = world(cx, |w| context.interacting_npc(w));
    functions::multi_loop(cx, handles::player(context.owner), npc, send_to_client, options, true).await
}

/// `RuneScript.setcoord` (RuneScript.java:98-102).
pub fn setcoord(cx: &Cx, coordinate: Option<Point>) -> Result<()> {
    let at = coordinate.map(crate::eng::api::model::point::xy).transpose()?;
    cx.context()?.set_interacting_coordinate(at);
    Ok(())
}

/// The script's answer to a test, kept as its execution flag.
fn flag(cx: &Cx, answer: bool) -> Result<bool> {
    cx.context()?.execution_flag.set(answer);
    Ok(answer)
}

/// `RuneScript.ifheld`: un-noted in the inventory, at least `count`.
pub fn ifheld(cx: &Cx, object: i32, count: i32) -> Result<bool> {
    let owner = cx.context()?.owner;
    let held = world(cx, |w| crate::eng::api::model::container::inventory::count(w, owner, object, Some(false)));
    flag(cx, held >= count)
}

/// `RuneScript.ifworn`.
pub fn ifworn(cx: &Cx, object: i32) -> Result<bool> {
    let owner = handles::player(cx.context()?.owner);
    let worn = handles::part::<Equipment>(owner, Tag::Equipment).has_catalog_id(cx, object)?;
    flag(cx, worn)
}

/// `RuneScript.give`: `Functions.give` to the script's player, one item a slot for what does not stack.
pub fn give(cx: &Cx, object: i32, count: i32) -> Result<()> {
    let owner = cx.context()?.owner;
    functions::give(cx, Some(handles::player(owner)), object, count)
}

/// `RuneScript.remove`: a stack at once, anything else one at a time.
pub fn remove(cx: &Cx, object: i32, count: i32) -> Result<()> {
    let owner = handles::player(cx.context()?.owner);
    let carried: CarriedItems = handles::part(owner, Tag::CarriedItems);
    let stackable =
        world(cx, |w| fastrsc_server::player::items::def(w, object).map(|d| d.is_stackable)).ok_or_else(Fault::null)?;
    if stackable {
        carried.remove(cx, Some(item_made(cx, object, count, false)))?;
    } else {
        for _ in 0..count {
            carried.remove(cx, Some(item_made(cx, object, 1, false)))?;
        }
    }
    Ok(())
}

const VAR_MIN: i32 = 0;
const VAR_MAX: i32 = 127;

/// `RuneScript.setvar`: a cache integer of the script's player, 0 to 127.
pub fn setvar(cx: &Cx, variable: &str, value: i32) -> Result<()> {
    let owner = handles::player(cx.context()?.owner);
    if !(VAR_MIN..=VAR_MAX).contains(&value) {
        return Err(Fault::with(Throwable::IllegalArgumentException, format!("Value must be {VAR_MIN}-{VAR_MAX}")));
    }
    cache::cache_set(cx, handles::part(owner, Tag::Cache), variable, value)
}

/// `RuneScript.ifvar`.
pub fn ifvar(cx: &Cx, variable: &str, value: i32) -> Result<bool> {
    let owner = handles::player(cx.context()?.owner);
    let is = cache::cache_get_int(cx, handles::part(owner, Tag::Cache), variable)? == value;
    flag(cx, is)
}

/// The first NPC of the id in the owner's view that is not busy and that `also` takes, made the script's
/// interaction; the answer is the execution flag.
fn first_npc(
    cx: &Cx,
    npc: i32,
    also: impl Fn(&GameWorld, PlayerId, NpcId) -> std::result::Result<bool, fastrsc_server::fault::Fault>,
) -> Result<bool> {
    let context = cx.context()?.clone();
    let owner = context.owner;
    let found = engine(cx, |w| {
        for n in fastrsc_server::view::npcs_in_view(w, owner) {
            let is_npc = w.npc(n).id == npc;
            let fits = also(w, owner, n)?;
            if is_npc && fits && !w.npc(n).mob.busy {
                context.set_interacting_npc(w, n);
                return Ok(true);
            }
        }
        Ok(false)
    })?;
    flag(cx, found)
}

/// `RuneScript.ifnearnpc`.
pub fn ifnearnpc(cx: &Cx, npc: i32) -> Result<bool> {
    first_npc(cx, npc, |_, _, _| Ok(true))
}

/// `RuneScript.ifnearvisnpc`: within the square of 8 tiles (`Entity.withinRange(Entity, int)`, Entity.java:58-66) and
/// reachable (`Mob.canReach`, Mob.java:282-291).
pub fn ifnearvisnpc(cx: &Cx, npc: i32) -> Result<bool> {
    first_npc(cx, npc, |w, p, n| {
        let (at, to) = (&w.player(p).mob, &w.npc(n).mob);
        let in_range = to.within_range_of(at, 8);
        let reachable = fastrsc_server::action::reach::can_reach_mob(w, at.x, at.y, to.x, to.y)?;
        Ok(in_range && reachable)
    })
}

/// `RuneScript.ifstatabove`.
pub fn ifstatabove(cx: &Cx, stat_id: i32, value: i32) -> Result<bool> {
    let owner = handles::player(cx.context()?.owner);
    let above = functions::get_current_level(cx, Some(owner), stat_id)? > value;
    flag(cx, above)
}

/// `RuneScript.ifrandom`: `probability` in 255.
pub fn ifrandom(cx: &Cx, probability: i32) -> Result<bool> {
    cx.context()?;
    let roll = crate::eng::api::util::rsc::data_conversions::random(cx, 1, 255)?;
    flag(cx, probability >= roll)
}

/// `RuneScript.delnpc`: the script's NPC removed, never to respawn.
pub fn delnpc(cx: &Cx) -> Result<()> {
    let context = cx.context()?.clone();
    match world(cx, |w| context.interacting_npc(w)) {
        Some(n) => functions::delnpc(cx, Some(handles::npc(n)), false),
        None => Ok(()),
    }
}

/// `RuneScript.changeleveldown`: the owner a floor down, where there is one.
pub fn changeleveldown(cx: &Cx) -> Result<()> {
    let owner = cx.context()?.owner;
    let (x, y) = world(cx, |w| (w.player(owner).mob.x, w.player(owner).mob.y));
    let new_y = crate::eng::api::util::rsc::formulae::get_new_y(cx, y, false)?;
    if new_y < 0 {
        return Ok(());
    }
    functions::teleport(cx, handles::player(owner), x, new_y)
}

/// `RuneScript.npcattack`: the script's NPC starts a fight with the owner.
pub fn npcattack(cx: &Cx) -> Result<()> {
    let context = cx.context()?.clone();
    match world(cx, |w| context.interacting_npc(w)) {
        Some(n) => handles::npc(n).start_combat(cx, Some(handles::mob(MobRef::Player(context.owner)))),
        None => Ok(()),
    }
}

/// `getInteractingCoordinate` (ScriptContext.java:136-152): the coordinate a script set, else the interacting
/// player's or NPC's place, else the owner's.
fn active_coordinate(cx: &Cx) -> Result<(PlayerId, (i32, i32))> {
    let context = cx.context()?.clone();
    let owner = context.owner;
    if let Some(at) = context.set_coordinate() {
        return Ok((owner, at));
    }
    Ok(world(cx, |w| {
        let mob = match (context.interacting_npc(w), context.interacting_player_index().and_then(|i| w.roster.slot(i)))
        {
            (Some(n), _) => &w.npc(n).mob,
            (None, Some(q)) => &w.player(q).mob,
            (None, None) => &w.player(owner).mob,
        };
        (owner, (mob.x, mob.y))
    }))
}

/// `RuneScript.nodefault` (RuneScript.java:78-82): a flag upstream never reads.
pub fn nodefault(cx: &Cx) -> Result<()> {
    cx.context().map(|_| ())
}

/// `RuneScript.addobject` (RuneScript.java:781-792): the player's, at the active coordinate, for `time` ticks.
pub fn addobject(cx: &Cx, object: i32, count: i32, time: i32) -> Result<()> {
    let (owner, (x, y)) = active_coordinate(cx)?;
    let w = crate::eng::api::model::world::world::handle();
    let item = GroundItem::new(cx, w, object, x, y, count, Some(handles::player(owner)))?;
    let tick = world(cx, |w| w.config.game.game_tick);
    w.register_item_ground_item_i32(cx, item, tick.wrapping_mul(time))
}

/// `RuneScript.addnpc` (RuneScript.java:798-809): at the active coordinate, in the default box, never to respawn.
pub fn addnpc(cx: &Cx, npc: i32) -> Result<()> {
    let (_, (x, y)) = active_coordinate(cx)?;
    functions::addnpc_world_i32_i32_i32(cx, crate::eng::api::model::world::world::handle(), npc, x, y).map(|_| ())
}

/// `RuneScript.teleport` (RuneScript.java:847-856): to the active coordinate.
pub fn teleport(cx: &Cx) -> Result<()> {
    let (owner, (x, y)) = active_coordinate(cx)?;
    handles::player(owner).teleport(cx, x, y)
}

/// `RuneScript.openshop` (RuneScript.java:89-98).
pub fn openshop(cx: &Cx, shop: Option<Shop>) -> Result<()> {
    let player = handles::player(cx.context()?.owner);
    player.set_accessing_shop(cx, shop)?;
    crate::api::net::rsc::action_sender::show_shop(cx, Some(player), shop)
}
