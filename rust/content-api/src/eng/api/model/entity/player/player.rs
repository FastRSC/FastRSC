//! `Player` (model/entity/player/Player.java): the engine's player.

use crate::api::constants::appearance_id::AppearanceId;
use crate::api::model::cache::Cache;
use crate::api::model::container::bank::Bank;
use crate::api::model::container::carried_items::CarriedItems;
use crate::api::model::entity::entity::Entity;
use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::api::model::skills::Skills;
use crate::api::model::world::world::World;
use crate::api::plugins::quest_interface::QuestInterface;
use crate::api::server_configuration::ServerConfiguration;
use crate::api::util::rsc::message_type::MessageType;
use crate::cx::Cx;
use crate::eng::api::model::entity::entity;
use crate::eng::api::model::point;
use crate::eng::api::model::skills;
use crate::eng::handles::{self, Tag};
use crate::eng::{engine, world};
use crate::fault::{Fault, Result};
use crate::handle::{FromObj, Obj};
use fastrsc_server::action::actions;
use fastrsc_server::combat;
use fastrsc_server::login::world_entry;
use fastrsc_server::model::{GameWorld, MobRef, PlayerId};
use fastrsc_server::player::{experience, items, walking};
use fastrsc_server::protocol::outbound;
use std::rc::Rc;

/// `ActionSender.sendMessage(player, type, message)` (ActionSender.java:1241-1263) with no sender, icon or colour.
pub(crate) fn server_message(
    w: &mut GameWorld,
    p: PlayerId,
    kind: MessageType,
    message: &str,
) -> std::result::Result<(), fastrsc_server::fault::Fault> {
    actions::send(w, p, outbound::ServerMessage { icon: 0, r#type: kind.get_rs_id(), message: message.to_string() })
}

/// `Player.message` (Player.java:2350-2354): a game message.
pub fn player_message(cx: &Cx, this: Player, string: Option<&str>) -> Result<()> {
    let p = handles::player_id(this)?;
    let string = string.ok_or_else(Fault::null)?;
    engine(cx, |w| server_message(w, p, MessageType::GAME, string))
}

/// `Player.playerServerMessage` (Player.java:2356-2358).
pub fn player_player_server_message(cx: &Cx, this: Player, kind: MessageType, string: Option<&str>) -> Result<()> {
    let p = handles::player_id(this)?;
    let string = string.ok_or_else(Fault::null)?;
    engine(cx, |w| server_message(w, p, kind, string))
}

pub fn player_get_cache(_cx: &Cx, this: Player) -> Result<Cache> {
    handles::player_id(this)?;
    Ok(handles::part(this, Tag::Cache))
}

pub fn player_get_carried_items(_cx: &Cx, this: Player) -> Result<CarriedItems> {
    handles::player_id(this)?;
    Ok(handles::part(this, Tag::CarriedItems))
}

pub fn player_get_location(cx: &Cx, this: Player) -> Result<Option<Point>> {
    let p = handles::player_id(this)?;
    Ok(Some(world(cx, |w| point::of(w.player(p).mob.x, w.player(p).mob.y))))
}

pub fn player_get_x(cx: &Cx, this: Player) -> Result<i32> {
    let p = handles::player_id(this)?;
    Ok(world(cx, |w| w.player(p).mob.x))
}

pub fn player_get_y(cx: &Cx, this: Player) -> Result<i32> {
    let p = handles::player_id(this)?;
    Ok(world(cx, |w| w.player(p).mob.y))
}

pub fn player_get_index(cx: &Cx, this: Player) -> Result<i32> {
    let p = handles::player_id(this)?;
    Ok(world(cx, |w| w.player(p).index))
}

pub fn player_get_world(_cx: &Cx, this: Player) -> Result<World> {
    handles::player_id(this)?;
    Ok(World(handles::make(Tag::World, 0)))
}

pub fn player_get_username(cx: &Cx, this: Player) -> Result<String> {
    let p = handles::player_id(this)?;
    Ok(world(cx, |w| w.player(p).username.clone()))
}

pub fn player_get_username_hash(cx: &Cx, this: Player) -> Result<i64> {
    let p = handles::player_id(this)?;
    Ok(world(cx, |w| w.player(p).username_hash))
}

/// `Player.getQuestStage(int)`: 0 for a quest never started.
pub fn player_get_quest_stage(cx: &Cx, this: Player, id: i32) -> Result<i32> {
    let p = handles::player_id(this)?;
    Ok(world(cx, |w| w.player(p).quests().get(&id).copied().unwrap_or(0)))
}

/// `Player.getQuestStage(QuestInterface)` (Player.java:1419-1424).
pub fn player_get_quest_stage_quest_interface(cx: &Cx, this: Player, q: Rc<dyn QuestInterface>) -> Result<i32> {
    let id = q.get_quest_id(cx)?;
    player_get_quest_stage(cx, this, id)
}

pub fn player_in_combat(cx: &Cx, this: Player) -> Result<bool> {
    let p = handles::player_id(this)?;
    Ok(world(cx, |w| w.player(p).mob.in_combat()))
}

pub fn player_is_busy(cx: &Cx, this: Player) -> Result<bool> {
    let p = handles::player_id(this)?;
    Ok(world(cx, |w| w.player(p).mob.busy))
}

/// `Mob.setBusy` of a player (Mob.java:1103-1105): a script's own free leaves the player busy while another script
/// of its runs (`GameWorld.free`).
pub fn player_set_busy(cx: &Cx, this: Player, busy: bool) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w| set_busy(w, p, busy));
    Ok(())
}

pub(crate) fn set_busy(w: &mut GameWorld, p: PlayerId, busy: bool) {
    if busy {
        w.player_mut(p).mob.busy = true;
    } else {
        w.free(p, 1);
    }
}

/// `Player.setAccessingShop` (Player.java:2795-2800): the engine's, the player among the shop's viewers.
pub fn player_set_accessing_shop(cx: &Cx, this: Player, shop: Option<crate::api::model::shop::Shop>) -> Result<()> {
    let p = handles::player_id(this)?;
    let at = shop.map(|s| crate::eng::objects::shop(cx, s)?.registered()).transpose()?;
    world(cx, |w| fastrsc_server::player::shops::set_accessing_shop(w, p, at));
    Ok(())
}

/// `Player.resetShop` (Player.java:2690-2696): the engine's, with its 137.
pub fn player_reset_shop(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| actions::reset_shop(w, p))
}

/// `Player.sendQuestComplete` (Player.java:2770-2782).
pub async fn player_send_quest_complete(cx: &Cx, this: Player, quest_id: i32) -> Result<()> {
    crate::eng::registered::send_quest_complete(cx, this, quest_id).await
}

/// `Player.sendMiniGameComplete` (Player.java:2784-2789).
pub fn player_send_mini_game_complete(cx: &Cx, this: Player, mini_game_id: i32, message: Option<String>) -> Result<()> {
    crate::eng::registered::send_mini_game_complete(cx, this, mini_game_id, message)
}

/// A read of the engine's player.
fn read<R>(cx: &Cx, this: Player, f: impl FnOnce(&fastrsc_server::model::Player, &GameWorld) -> R) -> Result<R> {
    let p = handles::player_id(this)?;
    Ok(world(cx, |w: &mut GameWorld| f(w.player(p), w)))
}

pub fn player_teleport(cx: &Cx, this: Player, x: i32, y: i32) -> Result<()> {
    player_teleport_i32_i32_bool(cx, this, x, y, false)
}

/// `Player.teleport(x, y, bubble)` (Player.java:2932-2950), the engine's.
pub fn player_teleport_i32_i32_bool(cx: &Cx, this: Player, x: i32, y: i32, bubble: bool) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| walking::teleport(w, p, x, y, bubble))
}

pub fn player_get_skills(_cx: &Cx, this: Player) -> Result<Skills> {
    handles::player_id(this)?;
    Ok(handles::part(this, Tag::Skills))
}

pub fn player_get_bank(_cx: &Cx, this: Player) -> Result<Option<Bank>> {
    handles::player_id(this)?;
    Ok(Some(handles::part(this, Tag::Bank)))
}

pub fn player_get_config(_cx: &Cx, this: Player) -> Result<ServerConfiguration> {
    handles::player_id(this)?;
    Ok(ServerConfiguration(handles::make(Tag::Config, 0)))
}

/// `Player.setQuestStage` (Player.java:2845-2850): nothing on a world of OpenPK points.
pub fn player_set_quest_stage(cx: &Cx, this: Player, q: i32, stage: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| if w.config.custom.want_openpk_points { Ok(()) } else { w.player_mut(p).set_quest_stage(q, stage) })
}

/// `Player.updateQuestStage` (Player.java:2852-2858): the stage set and sent.
pub fn player_update_quest_stage(cx: &Cx, this: Player, q: i32, stage: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| {
        if w.config.custom.want_openpk_points {
            return Ok(());
        }
        w.player_mut(p).set_quest_stage(q, stage)?;
        world_entry::send_quest_info(w, p, q, stage)
    })
}

pub fn player_update_quest_stage_quest_interface_i32(
    cx: &Cx,
    this: Player,
    q: Rc<dyn QuestInterface>,
    stage: i32,
) -> Result<()> {
    let id = q.get_quest_id(cx)?;
    player_update_quest_stage(cx, this, id, stage)
}

/// `Player.incExp(skill, xp, useFatigue)` (Player.java:1753-1918), the engine's award, not a quest's.
pub fn player_inc_exp(cx: &Cx, this: Player, skill: i32, orig_skill_xp: i32, use_fatigue: bool) -> Result<()> {
    let p = handles::player_id(this)?;
    let at = world(cx, |w: &mut GameWorld| skills::index(skill, w.player(p).level.len()))?;
    engine(cx, |w| experience::award(w, p, at, orig_skill_xp, use_fatigue, false))
}

/// `Mob.damage` of a player (Mob.java:910-926), the engine's.
pub fn player_damage(cx: &Cx, this: Player, damage: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| combat::damage_player(w, p, damage))
}

/// `Mob.startCombat` (Mob.java:726-822), the engine's.
pub fn player_start_combat(cx: &Cx, this: Player, victim: Option<Mob>) -> Result<()> {
    let p = handles::player_id(this)?;
    let victim = handles::mob_ref(victim.ok_or_else(Fault::null)?)?;
    engine(cx, |w| combat::start_combat(w, MobRef::Player(p), victim))
}

pub fn player_update_worn_items(cx: &Cx, this: Player, appearance_id: AppearanceId) -> Result<()> {
    player_update_worn_items_i32_i32(cx, this, appearance_id.get_suggested_wield_position(), appearance_id.id())
}

pub fn player_update_worn_items_i32_appearance_id(
    cx: &Cx,
    this: Player,
    index_position: i32,
    appearance_id: AppearanceId,
) -> Result<()> {
    player_update_worn_items_i32_i32(cx, this, index_position, appearance_id.id())
}

pub fn player_update_worn_items_i32_i32(cx: &Cx, this: Player, index_position: i32, appearance_id: i32) -> Result<()> {
    player_update_worn_items_i32_i32_i32_bool(cx, this, index_position, appearance_id, 0, false)
}

/// `Player.updateWornItems` (Player.java:3016-3043), the engine's.
pub fn player_update_worn_items_i32_i32_i32_bool(
    cx: &Cx,
    this: Player,
    index_position: i32,
    appearance_id: i32,
    wearable_id: i32,
    is_equipped: bool,
) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| items::update_worn_items(w, p, index_position, appearance_id, wearable_id, is_equipped))
}

pub fn player_get_group_id(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, _| p.group_id)
}

/// `Player.getFatigue` (Player.java:1326-1332): 0 on a world without fatigue.
pub fn player_get_fatigue(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, w| if w.config.game.want_fatigue { p.fatigue } else { 0 })
}

/// `Player.isIronMan(mode)` (Player.java:880-882).
pub fn player_is_iron_man(cx: &Cx, this: Player, mode: i32) -> Result<bool> {
    read(cx, this, |p, _| (1..=4).contains(&mode) && p.iron_man == mode)
}

pub fn player_get_iron_man(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, _| p.iron_man)
}

/// `Player.isUsingClientBeforeQP` (Player.java:3540-3542).
pub fn player_is_using_client_before_qp(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| (14..=38).contains(&p.client_version))
}

pub fn player_get_client_version(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, _| p.client_version)
}

/// `Player.isAdmin` (Player.java:1971-1973): an owner or an admin.
pub fn player_is_admin(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.group_id == 1 || p.group_id == 0)
}

pub fn player_is_super_mod(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| (0..=2).contains(&p.group_id))
}

pub fn player_is_mod(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| (0..=3).contains(&p.group_id))
}

pub fn player_is_dev(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.group_id == 5 || p.group_id == 1 || p.group_id == 0)
}

pub fn player_is_default_user(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.group_id == 10)
}

pub fn player_has_elevated_priveledges(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| (0..=3).contains(&p.group_id))
}

pub fn player_is_removed(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.mob.removed)
}

pub fn player_is_male(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.male)
}

pub fn player_is_player(_cx: &Cx, this: Player) -> Result<bool> {
    handles::player_id(this)?;
    Ok(true)
}

pub fn player_get_quest_points(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, _| p.quest_points)
}

pub fn player_get_combat_timer(cx: &Cx, this: Player) -> Result<i64> {
    read(cx, this, |p, _| p.mob.combat_timer)
}

pub fn player_is_unregistering(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.unregistering)
}

pub fn player_get_last_moved(cx: &Cx, this: Player) -> Result<i64> {
    read(cx, this, |p, _| p.last_moved)
}

/// `Player.getQolOptOut` (Player.java:852-854).
pub fn player_get_qol_opt_out(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.cache.contains_key("qol_optout"))
}

/// `Player.getCertOptOut` (Player.java:864-866).
pub fn player_get_cert_opt_out(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.cache.contains_key("cert_optout"))
}

/// `Player.playSound` (Player.java:2437-2439): `ActionSender.sendSound`, the engine's.
pub fn player_play_sound(cx: &Cx, this: Player, sound: &str) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| items::play_sound(w, p, sound))
}

/// `Mob.getLevel` (Mob.java:960-962).
pub fn player_get_level(cx: &Cx, this: Player, skill_id: i32) -> Result<i32> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| skills::level(w, skills::Of::Player(p), skill_id))
}

/// `Mob.face(Entity)` (Mob.java:401-412).
pub fn player_face(cx: &Cx, this: Player, entity: Option<Entity>) -> Result<()> {
    let p = handles::player_id(this)?;
    if let Some((x, y)) = entity::facing(cx, entity)? {
        world(cx, |w: &mut GameWorld| w.player_mut(p).mob.face(x, y));
    }
    Ok(())
}

/// `Mob.face(x, y)` (Mob.java:414-419).
pub fn player_face_i32_i32(cx: &Cx, this: Player, x: i32, y: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| w.player_mut(p).mob.face(x, y));
    Ok(())
}

pub fn player_within_range_entity_i32(cx: &Cx, this: Player, e: Option<Entity>, radius: i32) -> Result<bool> {
    handles::player_id(this)?;
    entity::within_range_entity(cx, this.0, e, radius)
}

pub fn player_within_range_point_i32(cx: &Cx, this: Player, point: Option<Point>, radius: i32) -> Result<bool> {
    handles::player_id(this)?;
    entity::within_range_point(cx, this.0, point, radius)
}

pub fn player_within_range90_deg(cx: &Cx, this: Player, e: Entity, radius: i32) -> Result<bool> {
    handles::player_id(this)?;
    entity::within_range_90_deg(cx, this.0, e, radius)
}

/// `Mob.resetPath` (Mob.java:1117-1119), the engine's.
pub fn player_reset_path(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| fastrsc_server::action::movement::reset_path(w, MobRef::Player(p)))
}

/// `Player.resetCombatEvent` (Player.java:947-951), the engine's: only in combat.
pub fn player_reset_combat_event(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| if w.player(p).mob.in_combat() { w.reset_combat(MobRef::Player(p)) } else { Ok(()) })
}

pub fn player_is_event(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| matches!(p.group_id, 7 | 5 | 0..=3))
}

pub fn player_is_player_mod(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| matches!(p.group_id, 8 | 0..=3))
}

pub fn player_is_in_bank(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.accessing_bank)
}

pub fn player_set_accessing_bank(cx: &Cx, this: Player, b: bool) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| w.player_mut(p).accessing_bank = b);
    Ok(())
}

pub fn player_is_logged_in(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.logged_in)
}

pub fn player_get_open_pk_points(cx: &Cx, this: Player) -> Result<i64> {
    read(cx, this, |p, _| p.open_pk_points)
}

pub fn player_get_npc_kills(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, _| p.npc_kills)
}

pub fn player_get_deaths(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, _| p.pk_deaths)
}

pub fn player_get_combat_style(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, _| p.combat_style)
}

pub fn player_is_using_custom_client(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.profile.custom_client())
}

pub fn player_is_skulled(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.skulled())
}

pub fn player_get_total_level(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, _| p.total_level())
}

/// `Player.stateIsInvisible` (Player.java:3687-3696): the cache's "invisible".
pub fn player_state_is_invisible(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.cache_bool("invisible", false))
}

/// `Player.isInvisibleTo` (Player.java:3667-3696), the engine's: invisible, and to a player only of a lower rank.
pub fn player_is_invisible_to(cx: &Cx, this: Player, observer: Option<Entity>) -> Result<bool> {
    let p = handles::player_id(this)?;
    let observer = observer.filter(|o| handles::is(o.0, Tag::Player)).map(handles::player_id).transpose()?;
    Ok(world(cx, |w: &mut GameWorld| match observer {
        Some(o) => fastrsc_server::view::invisible_to(w, p, MobRef::Player(o)),
        None => w.player(p).cache_bool("invisible", false),
    }))
}

/// `Mob.getCombatLevel` of a player (Mob.java:1177-1179), the engine's, of the maximum levels.
pub fn player_get_combat_level(cx: &Cx, this: Player) -> Result<i32> {
    let p = handles::player_id(this)?;
    engine(cx, |w| fastrsc_server::view::combat_level(w, &w.player(p).max_level))
}

pub fn player_get_attribute<T: FromObj>(cx: &Cx, this: Player, string: &str, fail: Option<T>) -> Result<Option<T>> {
    entity::get_attribute(cx, MobRef::Player(handles::player_id(this)?), string, fail)
}

pub fn player_get_attribute_str<T: FromObj>(cx: &Cx, this: Player, string: &str) -> Result<Option<T>> {
    entity::get_attribute(cx, MobRef::Player(handles::player_id(this)?), string, None)
}

pub fn player_set_attribute(cx: &Cx, this: Player, string: &str, object: Obj) -> Result<()> {
    entity::set_attribute(cx, MobRef::Player(handles::player_id(this)?), string, object);
    Ok(())
}

pub fn player_remove_attribute(cx: &Cx, this: Player, string: &str) -> Result<()> {
    entity::remove_attribute(cx, MobRef::Player(handles::player_id(this)?), string);
    Ok(())
}

/// `Player.MEMBER_MESSAGE` (Player.java:346).
const MEMBER_MESSAGE: &str = "This feature is only available for members only";

/// `Player.sendMemberErrorMessage` (Player.java:1695-1697).
pub fn player_send_member_error_message(cx: &Cx, this: Player) -> Result<()> {
    player_message(cx, this, Some(MEMBER_MESSAGE))
}

/// `Player.getBankPinOptIn` (Player.java:1439-1441).
pub fn player_get_bank_pin_opt_in(cx: &Cx, this: Player) -> Result<bool> {
    let cache = player_get_cache(cx, this)?;
    Ok(cache.has_key(cx, Some("bankpin_optin"))? || cache.has_key(cx, Some("bank_pin"))?)
}

/// `Player.isJailed` (Player.java:1205-1210).
pub fn player_is_jailed(cx: &Cx, this: Player) -> Result<bool> {
    let cache = player_get_cache(cx, this)?;
    if !cache.has_key(cx, Some("is_jailed"))? {
        return Ok(false);
    }
    cache.get_boolean(cx, Some("is_jailed"))
}

/// `Player.getCurrentIP` (Player.java:584-589): set as the player joins, so content never finds it unset.
pub fn player_get_current_ip(cx: &Cx, this: Player) -> Result<Option<String>> {
    match read(cx, this, |p, _| p.login_ip.clone())? {
        Some(ip) => Ok(Some(ip)),
        None => Err(fastrsc_server::not_built::unreachable(
            "content reaches only players that have joined, whose address is set",
        )
        .into()),
    }
}

pub fn player_get_update_flags(
    _cx: &Cx,
    this: Player,
) -> Result<crate::api::model::entity::update::update_flags::UpdateFlags> {
    Ok(crate::eng::api::model::entity::update::update_flags::of(MobRef::Player(handles::player_id(this)?)))
}

pub fn player_get_view_area(_cx: &Cx, this: Player) -> Result<Option<crate::api::model::view_area::ViewArea>> {
    Ok(Some(crate::eng::api::model::view_area::of(MobRef::Player(handles::player_id(this)?))))
}

/// `Player.isIronMan()` (Player.java:522-526): an Ironman, Ultimate or Hardcore, not a Transfer.
pub fn player_is_iron_man_none(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| (1..=3).contains(&p.iron_man))
}

/// `Player.equals` (the facade's Player.java:338-340): a player of the same username hash.
pub fn player_equals(cx: &Cx, this: Player, o: Obj) -> Result<bool> {
    let p = handles::player_id(this)?;
    let Obj::Handle(other) = o else { return Ok(false) };
    if !handles::is(other, Tag::Player) {
        return Ok(false);
    }
    let other = handles::player_id(other)?;
    Ok(world(cx, |w: &mut GameWorld| w.player(other).username_hash == w.player(p).username_hash))
}

fn write(cx: &Cx, this: Player, f: impl FnOnce(&mut fastrsc_server::model::Player)) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| f(w.player_mut(p)));
    Ok(())
}

/// `Player.isUsing38CompatibleClient` (the facade's Player.java:1252-1254).
pub fn player_is_using38_compatible_client(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.client_version == 38)
}

/// `Player.isUsing39CompatibleClient` (the facade's Player.java:1257-1259).
pub fn player_is_using39_compatible_client(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.client_version == 39 || p.client_version == 40)
}

/// `Player.isUsing69CompatibleClient` (the facade's Player.java:1262-1264).
pub fn player_is_using69_compatible_client(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.client_version == 69)
}

/// `Player.getBankPinOptOut` (the facade's Player.java:1434-1436).
pub fn player_get_bank_pin_opt_out(cx: &Cx, this: Player) -> Result<bool> {
    player_get_cache(cx, this)?.has_key(cx, Some("bankpin_optout"))
}

/// `Player.getBankPinOption` (the facade's Player.java:1652-1654).
pub fn player_get_bank_pin_option(cx: &Cx, this: Player) -> Result<bool> {
    let (want, tolerate) = read(cx, this, |_, w| (w.config.bank.want_bank_pins, w.config.bank.tolerate_bank_pins))?;
    Ok((want && !player_get_bank_pin_opt_out(cx, this)?) || (tolerate && player_get_bank_pin_opt_in(cx, this)?))
}

/// `Player.setCacheInvisible` (the facade's Player.java:1048-1052).
pub fn player_set_cache_invisible(cx: &Cx, this: Player, invisible: bool) -> Result<bool> {
    write(cx, this, |p| p.appearance_changed = true)?;
    player_get_cache(cx, this)?.store(cx, Some("invisible"), invisible)?;
    Ok(invisible)
}

/// `Player.toggleCacheInvisible` (the facade's Player.java:1022-1024).
pub fn player_toggle_cache_invisible(cx: &Cx, this: Player) -> Result<bool> {
    let invisible = player_state_is_invisible(cx, this)?;
    player_set_cache_invisible(cx, this, !invisible)
}

/// `Player.setCacheInvulnerable` (the facade's Player.java:1055-1059).
pub fn player_set_cache_invulnerable(cx: &Cx, this: Player, invulnerable: bool) -> Result<bool> {
    write(cx, this, |p| p.appearance_changed = true)?;
    player_get_cache(cx, this)?.store(cx, Some("invulnerable"), invulnerable)?;
    Ok(invulnerable)
}

/// `Player.toggleCacheInvulnerable` (the facade's Player.java:1062-1065).
pub fn player_toggle_cache_invulnerable(cx: &Cx, this: Player) -> Result<bool> {
    let cache = player_get_cache(cx, this)?;
    let invulnerable = cache.has_key(cx, Some("invulnerable"))? && cache.get_boolean(cx, Some("invulnerable"))?;
    player_set_cache_invulnerable(cx, this, !invulnerable)
}

/// `Player.setQolOptOut` (the facade's Player.java:1281-1283).
pub fn player_set_qol_opt_out(cx: &Cx, this: Player) -> Result<()> {
    player_get_cache(cx, this)?.store(cx, Some("qol_optout"), true)
}

/// `Player.setCertOptOut` (the facade's Player.java:1296-1298).
pub fn player_set_cert_opt_out(cx: &Cx, this: Player) -> Result<()> {
    player_get_cache(cx, this)?.store(cx, Some("cert_optout"), true)
}

/// `Player.getDatabaseID` (the facade's Player.java:995-997): the id's low 32 bits.
pub fn player_get_database_id(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, _| p.database_id() as i32)
}

/// `Player.getID` (the facade's Player.java:1001-1003).
pub fn player_get_id(cx: &Cx, this: Player) -> Result<i32> {
    player_get_database_id(cx, this)
}

/// `Player.getGlobalBlock` (the facade's Player.java:910-915).
pub fn player_get_global_block(cx: &Cx, this: Player) -> Result<i32> {
    let cache = player_get_cache(cx, this)?;
    if cache.has_key(cx, Some("setting_block_global"))? { cache.get_int(cx, "setting_block_global") } else { Ok(1) }
}

/// `Player.setIronMan` (the facade's Player.java:1544-1546).
pub fn player_set_iron_man(cx: &Cx, this: Player, i: i32) -> Result<()> {
    write(cx, this, |p| p.iron_man = i)
}

/// `Player.setIronManRestriction` (the facade's Player.java:1554-1556).
pub fn player_set_iron_man_restriction(cx: &Cx, this: Player, i: i32) -> Result<()> {
    write(cx, this, |p| p.iron_man_restriction = i)
}

/// `Player.getShowReceipts` (the facade's Player.java:420-422).
pub fn player_get_show_receipts(cx: &Cx, this: Player) -> Result<bool> {
    let cache = player_get_cache(cx, this)?;
    if cache.has_key(cx, Some("show_receipts"))? { cache.get_boolean(cx, Some("show_receipts")) } else { Ok(false) }
}

/// `Player.setShowReceipts` (the facade's Player.java:415-417).
pub fn player_set_show_receipts(cx: &Cx, this: Player, show: bool) -> Result<()> {
    player_get_cache(cx, this)?.store(cx, Some("show_receipts"), show)
}

/// `Player.setChangingAppearance` (the facade's Player.java:743-745).
pub fn player_set_changing_appearance(cx: &Cx, this: Player, b: bool) -> Result<()> {
    write(cx, this, |p| p.changing_appearance = b)
}

pub fn player_get_client_limitations(
    _cx: &Cx,
    this: Player,
) -> Result<crate::api::net::rsc::client_limitations::ClientLimitations> {
    handles::player_id(this)?;
    Ok(handles::part(this, Tag::ClientLimitations))
}

pub fn player_get_settings(
    _cx: &Cx,
    this: Player,
) -> Result<crate::api::model::entity::player::player_settings::PlayerSettings> {
    handles::player_id(this)?;
    Ok(handles::part(this, Tag::PlayerSettings))
}

pub fn player_get_social(_cx: &Cx, this: Player) -> Result<Option<crate::api::model::entity::player::social::Social>> {
    handles::player_id(this)?;
    Ok(Some(handles::part(this, Tag::Social)))
}

/// `Player.MAX_FATIGUE` (Player.java:109).
pub fn player_max_fatigue(_cx: &Cx, this: Player) -> Result<i32> {
    handles::player_id(this)?;
    Ok(150000)
}

/// `Player.MEMBER_MESSAGE` (Player.java:110).
pub fn player_member_message(_cx: &Cx, this: Player) -> Result<String> {
    handles::player_id(this)?;
    Ok("This feature is only available for members only".to_string())
}

/// `Player.click` (Player.java:117), the engine's.
pub fn player_click(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, _| p.click)
}

pub fn player_set_click(cx: &Cx, this: Player, value: i32) -> Result<()> {
    write(cx, this, |p| p.click = value)
}

/// `Player.speakTongues` (Player.java:141), the engine's.
pub fn player_speak_tongues(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.speak_tongues)
}

pub fn player_set_speak_tongues(cx: &Cx, this: Player, value: bool) -> Result<()> {
    write(cx, this, |p| p.speak_tongues = value)
}

/// `Player.preferredIcon` (Player.java:137), the engine's.
pub fn player_preferred_icon(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, _| p.preferred_icon)
}

/// `Player.preferredIcon` set: the icon is in the player's presence on the other worlds, which hear of a change.
pub fn player_set_preferred_icon(cx: &Cx, this: Player, value: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| {
        if w.player(p).preferred_icon != value {
            w.player_mut(p).preferred_icon = value;
            let hash = w.player(p).username_hash;
            w.social.backbone.socials_changed(hash);
        }
    });
    Ok(())
}

/// `Player.accessingShop` (Player.java:2791-2793).
pub fn player_accessing_shop(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.shop.is_some())
}

/// `Player.addSkull` (Player.java:697-717), the engine's.
pub fn player_add_skull(cx: &Cx, this: Player, time_left: i64) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| fastrsc_server::player::skulls::add_skull(w, p, time_left))
}

/// `Player.removeSkull` (Player.java:2581-2592), the engine's.
pub fn player_remove_skull(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| fastrsc_server::player::skulls::remove_skull(w, p));
    Ok(())
}

/// The wall time since the player's last death, by its cache (Player.java:4291-4298).
fn since_last_death(cx: &Cx, this: Player) -> Result<i64> {
    let cache = player_get_cache(cx, this)?;
    let last = if cache.has_key(cx, Some("last_death"))? { cache.get_long(cx, "last_death")? } else { 0 };
    Ok(world(cx, |w: &mut GameWorld| w.wall_time()).wrapping_sub(last))
}

/// `Player.canUsePool` (Player.java:4296-4298).
pub fn player_can_use_pool(cx: &Cx, this: Player) -> Result<bool> {
    let elapsed = since_last_death(cx, this)?;
    Ok(elapsed > world(cx, |w: &mut GameWorld| w.scaled_game_ms(90000)))
}

/// `Player.secondsUntillPool` (Player.java:4291-4294).
pub fn player_seconds_untill_pool(cx: &Cx, this: Player) -> Result<i64> {
    let elapsed = since_last_death(cx, this)?;
    Ok(world(cx, |w: &mut GameWorld| w.scaled_game_ms(90000)) / 1000 - elapsed / 1000)
}

/// `Mob.cure` (Mob.java:1129-1134), the engine's.
pub fn player_cure(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| combat::poison::cure(w, MobRef::Player(p)));
    Ok(())
}

/// `Mob.startPoisonEvent` (Mob.java:1114-1127), the engine's.
pub fn player_start_poison_event(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| combat::poison::start(w, MobRef::Player(p)));
    Ok(())
}

pub fn player_get_cert_opt_out_warned(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.cert_opt_out_warned)
}

pub fn player_set_cert_opt_out_warned(cx: &Cx, this: Player, warned: bool) -> Result<()> {
    write(cx, this, |p| p.cert_opt_out_warned = warned)
}

pub fn player_get_qol_opt_out_warned(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.qol_opt_out_warned)
}

pub fn player_set_qol_opt_out_warned(cx: &Cx, this: Player, warned: bool) -> Result<()> {
    write(cx, this, |p| p.qol_opt_out_warned = warned)
}

pub fn player_get_current_login(cx: &Cx, this: Player) -> Result<i64> {
    read(cx, this, |p, _| p.current_login)
}

/// `Player.getDaysSinceLastLogin` (Player.java:1298-1301): whole days of wall time since the stored login.
pub fn player_get_days_since_last_login(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, w| ((w.wall_time() / 1000).wrapping_sub(p.last_login) / 86400) as i32)
}

pub fn player_get_former_name(cx: &Cx, this: Player) -> Result<String> {
    read(cx, this, |p, _| p.former_name.clone())
}

pub fn player_get_last_ip(cx: &Cx, this: Player) -> Result<String> {
    read(cx, this, |p, _| p.last_ip.clone())
}

/// `Player.getSessionPlay` (Player.java:2752-2754): game time since the session began.
pub fn player_get_session_play(cx: &Cx, this: Player) -> Result<i64> {
    read(cx, this, |p, w| w.game_time().wrapping_sub(p.session_start))
}

/// `Player.getMuteExpires` (Player.java:1346-1352), the engine's.
pub fn player_get_mute_expires(cx: &Cx, this: Player) -> Result<i64> {
    read(cx, this, |p, _| fastrsc_server::player::mutes::mute_expires(p))
}

/// `Player.setMuteExpires` (Player.java:1354-1358): the global mute's end with it.
pub fn player_set_mute_expires(cx: &Cx, this: Player, l: i64) -> Result<()> {
    write(cx, this, |p| {
        p.flags.mute_expires = Some(l);
        p.flags.global_mute = Some(l);
    })
}

/// `Player.getMinutesMuteLeft` (Player.java:1340-1344).
pub fn player_get_minutes_mute_left(cx: &Cx, this: Player) -> Result<i32> {
    read(cx, this, |p, w| (fastrsc_server::player::mutes::mute_expires(p).wrapping_sub(w.wall_time()) / 60000) as i32)
}

/// `Player.getGlobalMuteExpires` (Player.java:1360-1365): 0 without one.
pub fn player_get_global_mute_expires(cx: &Cx, this: Player) -> Result<i64> {
    read(cx, this, |p, _| p.flags.global_mute.unwrap_or(0))
}

pub fn player_set_global_mute_expires(cx: &Cx, this: Player, l: i64) -> Result<()> {
    write(cx, this, |p| p.flags.global_mute = Some(l))
}

pub fn player_set_shadow_mute(cx: &Cx, this: Player, n: bool) -> Result<()> {
    write(cx, this, |p| p.flags.shadow_mute = Some(n))
}

pub fn player_set_map_hidden(cx: &Cx, this: Player, hidden: bool) -> Result<()> {
    write(cx, this, |p| p.flags.map_hidden = hidden)
}

/// `Player.isMuted` (Player.java:2120-2128), the engine's.
pub fn player_is_muted(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, w| fastrsc_server::player::mutes::is_muted(w, p))
}

/// `Player.isGlobalMuted` (Player.java:2130-2136), the engine's.
pub fn player_is_global_muted(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, w| fastrsc_server::player::mutes::is_global_muted(w, p))
}

/// `Player.isShadowMuted` (Player.java:1372-1376), the engine's.
pub fn player_is_shadow_muted(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| fastrsc_server::player::mutes::is_shadow_muted(p))
}

/// `Player.getIcon` (Player.java:1373-1410): an admin's chosen icon, else the group's by the world's rank display.
pub fn player_get_icon(cx: &Cx, this: Player) -> Result<i32> {
    let (admin, moderator, dev, event, player_mod) = (
        player_is_admin(cx, this)?,
        player_is_mod(cx, this)?,
        player_is_dev(cx, this)?,
        player_is_event(cx, this)?,
        player_is_player_mod(cx, this)?,
    );
    let (preferred, custom_ranks) =
        read(cx, this, |p, w| (p.preferred_icon, w.config.custom.want_custom_rank_display))?;
    if preferred != -1 && admin {
        return Ok(preferred);
    }
    Ok(if custom_ranks {
        if admin {
            0x0100FF00
        } else if moderator {
            0x010000FF
        } else if dev {
            0x01FF0000
        } else if event {
            0x014D33BD
        } else if player_mod {
            0x03FFFFFF
        } else {
            0
        }
    } else if admin {
        0x02FFFFFF
    } else if moderator || player_mod {
        0x03FFFFFF
    } else {
        0
    })
}

/// `Player.getIconAuthentic` (Player.java:1412-1441): a staff member's chosen icon, a player moderator's unless
/// it is the crown of the staff; else 2 for staff, 1 for a player moderator.
pub fn player_get_icon_authentic(cx: &Cx, this: Player) -> Result<i8> {
    let staff = player_is_admin(cx, this)?
        || player_is_mod(cx, this)?
        || player_is_dev(cx, this)?
        || player_is_event(cx, this)?;
    let player_mod = player_is_player_mod(cx, this)?;
    let preferred = read(cx, this, |p, _| p.preferred_icon)?;
    if preferred != -1 {
        if staff {
            return Ok(preferred as i8);
        }
        if player_mod && preferred as i8 != 2 {
            return Ok(preferred as i8);
        }
    }
    Ok(if staff {
        2
    } else if player_mod {
        1
    } else {
        0
    })
}

/// `Player.getKillCache` (Player.java:1257-1259): a map of the kills, each id in the order it was first put.
pub fn player_get_kill_cache(cx: &Cx, this: Player) -> Result<crate::lang::Map<i32, i32>> {
    let kills: Vec<(i32, i32)> = read(cx, this, |p, _| p.kills_put().iter().map(|id| (*id, p.kills()[id])).collect())?;
    let map = crate::lang::Map::hash();
    for (id, count) in kills {
        map.put(id, count);
    }
    Ok(map)
}

/// `Player.getPossessing` (Mob.java:479-481).
pub fn player_get_possessing(cx: &Cx, this: Player) -> Result<Option<Mob>> {
    Ok(read(cx, this, |p, _| p.mob.possessing)?.map(handles::mob))
}

/// `Mob.isLain` (Mob.java:581-583).
pub fn player_is_lain(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.mob.lain_event.is_some())
}

/// `Mob.resetLain` (Mob.java:574-579): the event stopped.
pub fn player_reset_lain(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| {
        if let Some(e) = w.player_mut(p).mob.lain_event.take() {
            w.stop_event(e);
            w.events.release(e);
        }
    });
    Ok(())
}

/// `Mob.resetFollowing()` (Mob.java:452-454), the engine's, the followed told.
pub fn player_reset_following(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| fastrsc_server::action::following::reset_telling(w, MobRef::Player(p), true))
}

/// `Player.getWornItems` (Player.java:1648-1650): the appearance ids by sprite slot, as they are now.
pub fn player_get_worn_items(cx: &Cx, this: Player) -> Result<crate::lang::Arr<i32>> {
    Ok(crate::lang::Arr::from_vec(read(cx, this, |p, _| p.worn_items.to_vec())?))
}

/// `Player.groundItemTake` (Player.java:1736-1751), the engine's.
pub fn player_ground_item_take(
    cx: &Cx,
    this: Player,
    item: crate::api::model::entity::ground_item::GroundItem,
) -> Result<bool> {
    let p = handles::player_id(this)?;
    let g = handles::ground_item_id(item).ok_or_else(Fault::null)?;
    engine(cx, |w| items::ground_item_take(w, p, g))
}

pub fn player_is_cannon_event_active(cx: &Cx, this: Player) -> Result<bool> {
    read(cx, this, |p, _| p.cannon_event.is_some())
}

/// `Player.isElligibleToGlobalChat` (Player.java:4485-4541), the engine's.
pub fn player_is_elligible_to_global_chat(cx: &Cx, this: Player) -> Result<bool> {
    let p = handles::player_id(this)?;
    engine(cx, |w| fastrsc_server::player::global_chat::eligible(w, p))
}

/// `Player.killedBy` (Player.java:2139-2283), the engine's death.
pub fn player_killed_by(cx: &Cx, this: Player, mob: Option<Mob>) -> Result<()> {
    let p = handles::player_id(this)?;
    let killer = mob.map(handles::mob_ref).transpose()?;
    engine(cx, |w| fastrsc_server::player::death::killed_by(w, p, killer))
}

/// `Player.resetMenuHandler()` (Player.java:2659-2669), the engine's: the menu hidden.
pub fn player_reset_menu_handler(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| actions::reset_menu_handler(w, p))
}

/// `Player.setOption` (Player.java:2838-2843): no option is no menu.
pub fn player_set_option(cx: &Cx, this: Player, option: i32) -> Result<()> {
    write(cx, this, |p| {
        p.option = option;
        if option == -1 {
            p.menu_handler = None;
        }
    })
}

/// `Player.setAntidoteProtection` (Player.java:4319-4322): six minutes from now.
pub fn player_set_antidote_protection(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| {
        let now = w.game_time();
        let player = w.player_mut(p);
        player.last_antidote = now;
        player.poison_protection_time = 360000;
    });
    Ok(())
}

/// `Player.setCurePoisonProtection` (Player.java:4309-4317): three minutes from now, unless more is left.
pub fn player_set_cure_poison_protection(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| {
        let now = w.game_time();
        let player = w.player_mut(p);
        if player.last_antidote.wrapping_add(player.poison_protection_time).wrapping_sub(now) > 180000 {
            return;
        }
        player.last_antidote = now;
        player.poison_protection_time = 180000;
    });
    Ok(())
}

/// `Player.setCombatStyle` (Player.java:1289-1292): set and sent.
pub fn player_set_combat_style(cx: &Cx, this: Player, style: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| {
        w.player_mut(p).combat_style = style;
        actions::send(w, p, outbound::CombatStyle { style })
    })
}

/// `Player.setFatigue` (Player.java:1334-1341): set and sent on a world with fatigue, else none.
pub fn player_set_fatigue(cx: &Cx, this: Player, fatigue: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| {
        if !w.config.game.want_fatigue {
            w.player_mut(p).fatigue = 0;
            return Ok(());
        }
        w.player_mut(p).fatigue = fatigue;
        actions::send(w, p, outbound::Fatigue { server_fatigue: fatigue })
    })
}

/// `Player.setOpenPkPoints` (Player.java:1012-1015): set and sent.
pub fn player_set_open_pk_points(cx: &Cx, this: Player, open_pk_points: i64) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| {
        w.player_mut(p).open_pk_points = open_pk_points;
        actions::send(w, p, outbound::OpenPkPoints { amount: open_pk_points })
    })
}

/// `Player.isExperienceFrozen` (Player.java:685-690).
fn experience_frozen(cx: &Cx, this: Player) -> Result<bool> {
    let cache = player_get_cache(cx, this)?;
    if !cache.has_key(cx, Some("freezexp"))? {
        return Ok(false);
    }
    cache.get_boolean(cx, Some("freezexp"))
}

/// `Player.setFreezeXp` (Player.java:1068-1071).
pub fn player_set_freeze_xp(cx: &Cx, this: Player, freeze_xp: bool) -> Result<bool> {
    player_get_cache(cx, this)?.store(cx, Some("freezexp"), freeze_xp)?;
    Ok(freeze_xp)
}

/// `Player.toggleFreezeXp` (Player.java:1074-1076).
pub fn player_toggle_freeze_xp(cx: &Cx, this: Player) -> Result<bool> {
    let frozen = experience_frozen(cx, this)?;
    player_set_freeze_xp(cx, this, !frozen)
}

/// `Player.setGroupID` (Player.java:1389-1392): the group shows, and is in the player's presence on the other
/// worlds.
pub fn player_set_group_id(cx: &Cx, this: Player, id: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    world(cx, |w: &mut GameWorld| {
        let player = w.player_mut(p);
        player.appearance_changed = true;
        player.group_id = id;
        let hash = player.username_hash;
        w.social.backbone.socials_changed(hash);
    });
    Ok(())
}

/// `Player.setInteractingNpc` (Mob.java:1107-1109).
pub fn player_set_interacting_npc(
    cx: &Cx,
    this: Player,
    npc: Option<crate::api::model::entity::npc::npc::Npc>,
) -> Result<()> {
    let n = npc.map(handles::npc_id).transpose()?;
    write(cx, this, |p| p.interacting_npc = n)
}

/// `Player.setLastTileClicked` (Player.java:645-651): the tile packed, -1 for none.
pub fn player_set_last_tile_clicked(cx: &Cx, this: Player, last_tile_clicked: Option<Point>) -> Result<()> {
    let packed = match last_tile_clicked {
        None => -1,
        Some(at) => {
            let (x, y) = point::xy(at)?;
            fastrsc_world::map::world_area::pack(x, y)
        }
    };
    write(cx, this, |p| p.last_tile_clicked = packed)
}

pub fn player_set_location(cx: &Cx, this: Player, at: Point) -> Result<()> {
    player_set_location_point_bool(cx, this, Some(at), false)
}

/// `Player.setLocation(point, teleported)` (Player.java:2953-2967) over `Mob.setLocation` (Mob.java:665-677), the
/// engine's step; a teleport shows the appearance whatever the skull, and is no step even to a tile beside.
pub fn player_set_location_point_bool(cx: &Cx, this: Player, at: Option<Point>, teleported: bool) -> Result<()> {
    let p = handles::player_id(this)?;
    let Some(at) = at else {
        // What is set before the point is read (Player.java:2953-2967).
        world(cx, |w: &mut GameWorld| {
            let now = w.game_time();
            let player = w.player_mut(p);
            if teleported || !player.skulled() {
                player.appearance_changed = true;
            }
            if teleported {
                player.mob.teleporting = true;
                player.last_moved = now;
                player.warned_to_move = false;
            }
        });
        return Err(Fault::null());
    };
    let (x, y) = point::xy(at)?;
    engine(cx, |w| {
        let player = w.player_mut(p);
        let moved = player.mob.has_moved;
        player.warned_to_move = false;
        if teleported {
            player.appearance_changed = true;
            player.mob.teleporting = true;
        }
        walking::set_location(w, p, x, y)?;
        if teleported {
            w.player_mut(p).mob.has_moved = moved;
        }
        Ok(())
    })
}

/// `Mob.walk` of a player (Mob.java:1000-1002), the engine's.
pub fn player_walk(cx: &Cx, this: Player, x: i32, y: i32) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| walking::walk(w, p, x, y))
}

/// `Player.startSleepEvent` (Player.java:2879-2904), the engine's.
pub fn player_start_sleep_event(cx: &Cx, this: Player, bed: bool) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| fastrsc_server::player::sleep::start_sleep_event(w, p, bed))
}

/// `Player.wasSummoned` (Player.java:3180-3185).
pub fn player_was_summoned(cx: &Cx, this: Player) -> Result<bool> {
    let cache = player_get_cache(cx, this)?;
    if !cache.has_key(cx, Some("was_summoned"))? {
        return Ok(false);
    }
    cache.get_boolean(cx, Some("was_summoned"))
}

/// `Player.setSummonReturnPoint` (Player.java:3133-3140): where the player stands, unless one is kept.
pub fn player_set_summon_return_point(cx: &Cx, this: Player) -> Result<()> {
    if player_was_summoned(cx, this)? {
        return Ok(());
    }
    let cache = player_get_cache(cx, this)?;
    cache.set(cx, "return_x", player_get_x(cx, this)?)?;
    cache.set(cx, "return_y", player_get_y(cx, this)?)?;
    cache.store(cx, Some("was_summoned"), true)
}

/// A cache key's int, -1 for none (Player.java:3148-3160).
fn kept(cx: &Cx, this: Player, key: &str) -> Result<i32> {
    let cache = player_get_cache(cx, this)?;
    if !cache.has_key(cx, Some(key))? {
        return Ok(-1);
    }
    cache.get_int(cx, key)
}

fn forget(cx: &Cx, this: Player, keys: [&str; 3]) -> Result<()> {
    let cache = player_get_cache(cx, this)?;
    for key in keys {
        cache.remove(cx, Some(key))?;
    }
    Ok(())
}

const SUMMON_KEYS: [&str; 3] = ["return_x", "return_y", "was_summoned"];
const JAIL_KEYS: [&str; 3] = ["jail_return_x", "jail_return_y", "is_jailed"];

/// `Player.summon(Point)` (Player.java:3119-3126): the return point kept is this summon's own.
pub fn player_summon_point(cx: &Cx, this: Player, summon_location: Option<Point>) -> Result<Option<Point>> {
    let original = player_get_location(cx, this)?;
    forget(cx, this, SUMMON_KEYS)?;
    player_set_summon_return_point(cx, this)?;
    let (x, y) = point::xy(summon_location.ok_or_else(Fault::null)?)?;
    player_teleport_i32_i32_bool(cx, this, x, y, true)?;
    Ok(original)
}

/// `Player.summon(Player)` (Player.java:3128-3130).
pub fn player_summon(cx: &Cx, this: Player, summon_to: Player) -> Result<Option<Point>> {
    let to = player_get_location(cx, summon_to)?;
    player_summon_point(cx, this, to)
}

/// `Player.returnFromSummon` (Player.java:3168-3178): none for a player not summoned.
pub fn player_return_from_summon(cx: &Cx, this: Player) -> Result<Option<Point>> {
    if !player_was_summoned(cx, this)? {
        return Ok(None);
    }
    let original = player_get_location(cx, this)?;
    let (x, y) = (kept(cx, this, "return_x")?, kept(cx, this, "return_y")?);
    player_teleport_i32_i32_bool(cx, this, x, y, true)?;
    forget(cx, this, SUMMON_KEYS)?;
    Ok(original)
}

/// `Player.jail` (Player.java:3187-3193): to the mod room, the place left kept unless one is.
pub fn player_jail(cx: &Cx, this: Player) -> Result<Option<Point>> {
    let original = player_get_location(cx, this)?;
    if !player_is_jailed(cx, this)? {
        let cache = player_get_cache(cx, this)?;
        cache.set(cx, "jail_return_x", player_get_x(cx, this)?)?;
        cache.set(cx, "jail_return_y", player_get_y(cx, this)?)?;
        cache.store(cx, Some("is_jailed"), true)?;
    }
    player_teleport_i32_i32_bool(cx, this, 75, 1641, true)?;
    Ok(original)
}

/// `Player.releaseFromJail` (Player.java:3226-3236): none for a player not jailed.
pub fn player_release_from_jail(cx: &Cx, this: Player) -> Result<Option<Point>> {
    if !player_is_jailed(cx, this)? {
        return Ok(None);
    }
    let original = player_get_location(cx, this)?;
    let (x, y) = (kept(cx, this, "jail_return_x")?, kept(cx, this, "jail_return_y")?);
    player_teleport_i32_i32_bool(cx, this, x, y, true)?;
    forget(cx, this, JAIL_KEYS)?;
    Ok(original)
}

/// `Player.tellCoordinates` (Player.java:4212-4215).
pub fn player_tell_coordinates(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    engine(cx, |w| {
        let (x, y) = (w.player(p).mob.x, w.player(p).mob.y);
        let line =
            format!("@whi@You are at @cya@({x}, {y})@whi@ or in Jagex notation: @cya@{}", point::jagex_point(x, y));
        server_message(w, p, MessageType::QUEST, &line)
    })
}

/// `Player.toggleDenyAllLogoutRequests` (Player.java:1977-1988): staff's alone.
pub fn player_toggle_deny_all_logout_requests(cx: &Cx, this: Player) -> Result<()> {
    let p = handles::player_id(this)?;
    if !(player_is_mod(cx, this)?
        || player_is_admin(cx, this)?
        || player_is_dev(cx, this)?
        || player_is_event(cx, this)?)
    {
        return Ok(());
    }
    engine(cx, |w| {
        let player = w.player_mut(p);
        player.deny_all_logout_requests = !player.deny_all_logout_requests;
        let line = if player.deny_all_logout_requests {
            "All logout requests will now be @red@denied."
        } else {
            "Logout requests will now be @gre@possible to fulfill."
        };
        server_message(w, p, MessageType::QUEST, line)?;
        server_message(w, p, MessageType::QUEST, "Type @or2@::stayin@whi@ to toggle this.")
    })
}

/// `Player.getPreferredLanguage` (Player.java:4217-4219): the session's.
pub fn player_get_preferred_language(
    cx: &Cx,
    this: Player,
) -> Result<crate::api::util::languages::preferred_language::PreferredLanguage> {
    let name = read(cx, this, |p, _| p.preferred_language.clone())?;
    crate::api::util::languages::preferred_language::PreferredLanguage::get_by_locale_name(cx, Some(name))
}

/// `Player.setPreferredLanguage` (Player.java:4221-4224): kept in the cache and for the session.
pub fn player_set_preferred_language(
    cx: &Cx,
    this: Player,
    language: crate::api::util::languages::preferred_language::PreferredLanguage,
) -> Result<()> {
    let name = language.get_locale_name();
    player_get_cache(cx, this)?.store_str_str(cx, Some("preferredLanguage"), Some(name))?;
    write(cx, this, |p| p.preferred_language = name.to_string())
}

/// `Player.getStaffName` (Player.java:1378-1380): the group's prefix before the name.
pub fn player_get_staff_name(cx: &Cx, this: Player) -> Result<String> {
    let (group, name) = read(cx, this, |p, _| (p.group_id, p.username.clone()))?;
    let prefix = crate::api::model::entity::player::group::get_staff_prefix(cx, player_get_world(cx, this)?, group)?;
    Ok(format!("{prefix}{name}"))
}

/// `Entity.withinRange(GameObject, radius)` (Entity.java:54-56): within the square of that radius of the object's
/// tile nearest the player, by the engine's bounds of it (GameObject.java:48-143).
pub fn player_within_range(
    cx: &Cx,
    this: Player,
    game_object: crate::api::model::entity::game_object::GameObject,
    radius: i32,
) -> Result<bool> {
    let p = handles::player_id(this)?;
    let o = crate::eng::api::model::entity::game_object::engine_object(cx, game_object)?.ok_or_else(Fault::null)?;
    let (x, y, bounds) = engine(cx, |w| {
        let bounds = fastrsc_server::action::reach::boundary(w, w.scenery_changes.get(o))?;
        Ok((w.player(p).mob.x, w.player(p).mob.y, bounds))
    })?;
    // The corners are points of the world, which take no negative (Point.java:39-49).
    let (low, high) = (point::location(cx, bounds[0], bounds[1])?, point::location(cx, bounds[2], bounds[3])?);
    let ((x1, y1), (x2, y2)) = (point::xy(low)?, point::xy(high)?);
    let (from_x, from_y) = (x1.min(x2), y1.min(y2));
    let mut covered = Vec::new();
    for dx in 0..=(x1 - x2).abs() {
        for dy in 0..=(y1 - y2).abs() {
            covered.push((from_x + dx, from_y + dy));
        }
    }
    let far = |(tx, ty): (i32, i32)| (tx - x).abs() + (ty - y).abs();
    let mut closest = *covered.last().expect("a boundary covers a tile");
    for tile in covered {
        if far(tile) < far(closest) {
            closest = tile;
        }
    }
    Ok((x - closest.0).abs() <= radius && (y - closest.1).abs() <= radius)
}

/// `Mob.setNpcInteraction` of a player (Mob.java:462-469).
pub fn player_set_npc_interaction(
    cx: &Cx,
    this: Player,
    interaction: Option<crate::api::model::entity::npc::npc_interaction::NpcInteraction>,
) -> Result<()> {
    write(cx, this, |p| p.npc_interaction = interaction.map(crate::eng::api::model::entity::npc::npc::interaction))
}

/// `Entity.getRegion` (Entity.java:86-88): the region of the player's tile.
pub fn player_get_region(cx: &Cx, this: Player) -> Result<crate::api::model::world::region::region::Region> {
    let (x, y) = read(cx, this, |p, _| (p.mob.x, p.mob.y))?;
    Ok(crate::eng::api::model::world::region::region::of(cx, x, y))
}

/// `Mob.getWalkingQueue` (Mob.java:426-428).
pub fn player_get_walking_queue(_cx: &Cx, this: Player) -> Result<crate::api::model::walking_queue::WalkingQueue> {
    Ok(crate::eng::api::model::walking_queue::of(MobRef::Player(handles::player_id(this)?)))
}

/// `I18NService.getMez(key, player)` (I18NService.java:89-103): the player's language, or the likely one of a
/// player who set none (I18NService.java:148-156).
pub(crate) fn mez_of(w: &GameWorld, p: PlayerId, key: &str) -> String {
    use fastrsc_world::languages::Language;
    let player = w.player(p);
    let language = match player.preferred_language.as_str() {
        "en_UK_male" => Language::Male,
        "en_UK_female" => Language::Female,
        "en_UK_female_no_misgender" => Language::FemaleFixed,
        "en_UK_gender_neutral" => Language::GenderNeutral,
        "None" if player.male => Language::Male,
        "None" if w.config.custom.want_custom_sprites => Language::FemaleFixed,
        "None" => Language::Female,
        _ => Language::Other,
    };
    // The install refused a world whose bundles did not load (`exec::Registry::build`).
    w.image.languages.as_ref().expect("an installed content's bundles").mez(key, Some(language))
}

/// `Player.getText` (Player.java:4248-4250, I18NService.java:70-75): the text after its two-character type prefix,
/// the player's name in. A name holds no `$` or `\`, so `replaceAll`'s replacement is the name as it is.
pub fn player_get_text(cx: &Cx, this: Player, key: &str) -> Result<String> {
    let p = handles::player_id(this)?;
    let (mez, name) = world(cx, |w| (mez_of(w, p, key), w.player(p).username.clone()));
    Ok(crate::lang::text::substring_from(&mez, 2)?.replace("%USERNAME%", &name).replace("&nbsp;", " "))
}

/// `Player.getActivePartyInvite` (Player.java:3627-3629): the engine's invitation, or null for none.
pub fn player_get_active_party_invite(
    cx: &Cx,
    this: Player,
) -> Result<Option<crate::api::content::party::party_invite::PartyInvite>> {
    let invited = read(cx, this, |p, _| p.party_invite.is_some())?;
    Ok(invited.then(|| crate::eng::api::content::party::party_invite::view(cx, this)))
}

/// `Player.getClan` (Player.java:3635-3637): the clan the player is attached to, the engine's `Clans.clanOf`.
pub fn player_get_clan(cx: &Cx, this: Player) -> Result<Option<crate::api::content::clan::clan::Clan>> {
    let p = handles::player_id(this)?;
    let c = world(cx, |w| fastrsc_server::player::clans::clan_of(w, p));
    Ok(c.map(|c| crate::eng::api::content::clan::clan::view(cx, c)))
}

/// `Player.getActiveClanInvite` (Player.java:3644-3646).
pub fn player_get_active_clan_invite(
    cx: &Cx,
    this: Player,
) -> Result<Option<crate::api::content::clan::clan_invite::ClanInvite>> {
    let p = handles::player_id(this)?;
    let invited = world(cx, |w| fastrsc_server::player::clans::invited(w, p));
    Ok(invited.then(|| crate::eng::api::content::clan::clan_invite::view(cx, this)))
}

/// `Player.getParty` (Player.java:3618-3620): the engine's party as content's view, null for none.
pub fn player_get_party(cx: &Cx, this: Player) -> Result<Option<crate::api::content::party::party::Party>> {
    let party = read(cx, this, |p, _| p.party.clone())?;
    Ok(crate::eng::api::content::party::party::of(cx, party))
}

/// `Mob.getCombatEvent` of a player (Mob.java:976-978).
pub fn player_get_combat_event(
    cx: &Cx,
    this: Player,
) -> Result<Option<crate::api::event::rsc::impl_::combat::combat_event::CombatEvent>> {
    let p = handles::player_id(this)?;
    Ok(crate::eng::api::event::rsc::impl_::combat::combat_event::of(cx, MobRef::Player(p)))
}

/// `Player.setCannonEvent` (Player.java:609-611): held on the engine's player, which its resets stop.
pub fn player_set_cannon_event(
    cx: &Cx,
    this: Player,
    event: crate::api::event::rsc::impl_::projectile::fire_cannon_event::FireCannonEvent,
) -> Result<()> {
    let id = crate::eng::api::event::rsc::game_tick_event::made(cx, event.0)?.id();
    write(cx, this, |q| q.cannon_event = Some(id))
}

/// `Mob.setPossessing` of a player ([`super::super::possession::set_possessing`]).
pub fn player_set_possessing(cx: &Cx, this: Player, target: Option<Mob>) -> Result<()> {
    crate::eng::api::model::entity::possession::set_possessing(cx, this, target)
}

/// `Mob.becomeLain` of a player ([`super::super::possession::become_lain`]).
pub fn player_become_lain(cx: &Cx, this: Player, serial: bool, interval: i32) -> Result<()> {
    crate::eng::api::model::entity::possession::become_lain(cx, this, serial, interval)
}

/// [`super::lifecycle::exit_morph`].
pub fn player_exit_morph(cx: &Cx, this: Player) -> Result<()> {
    super::lifecycle::exit_morph(cx, this)
}

/// [`super::lifecycle::set_scenery_morph`].
pub fn player_set_scenery_morph(cx: &Cx, this: Player, id: i32) -> Result<()> {
    super::lifecycle::set_scenery_morph(cx, this, id)
}

/// [`super::lifecycle::reset_scenery_morph`].
pub fn player_reset_scenery_morph(cx: &Cx, this: Player) -> Result<()> {
    super::lifecycle::reset_scenery_morph(cx, this)
}

/// [`super::lifecycle::reset_scenery`]; a null object is the `NullPointerException` of its first read.
pub fn player_reset_scenery(
    cx: &Cx,
    this: Player,
    game_object: Option<crate::api::model::entity::game_object::GameObject>,
) -> Result<()> {
    handles::player_id(this)?;
    super::lifecycle::reset_scenery(cx, game_object.ok_or_else(Fault::null)?)
}

/// [`super::lifecycle::save`].
pub fn player_save(cx: &Cx, this: Player, logout: bool, force: bool) -> Result<()> {
    super::lifecycle::save(cx, this, logout, force)
}

/// [`super::lifecycle::unregister`].
pub fn player_unregister(
    cx: &Cx,
    this: Player,
    force: crate::api::model::entity::unregister_forcefulness::UnregisterForcefulness,
    reason: &str,
) -> Result<()> {
    super::lifecycle::unregister(cx, this, force, reason)
}

/// [`super::lifecycle::set_client_version`].
pub fn player_set_client_version(cx: &Cx, this: Player, cv: i32) -> Result<()> {
    super::lifecycle::set_client_version(cx, this, cv)
}

/// [`super::lifecycle::set_suspicious_player`].
pub fn player_set_suspicious_player(cx: &Cx, this: Player, suspicious: bool, reason: &str) -> Result<()> {
    super::lifecycle::set_suspicious_player(cx, this, suspicious, reason)
}

/// [`super::lifecycle::skip_tutorial`].
pub fn player_skip_tutorial(cx: &Cx, this: Player) -> Result<bool> {
    super::lifecycle::skip_tutorial(cx, this)
}

/// [`super::lifecycle::check_equipment`]; it waits for nothing.
pub async fn player_check_equipment(cx: &Cx, this: Player) -> Result<()> {
    super::lifecycle::check_equipment(cx, this)
}

/// [`super::lifecycle::get_menu_handler`].
pub fn player_get_menu_handler(
    cx: &Cx,
    this: Player,
) -> Result<Option<crate::api::model::menu_option_listener::MenuOptionListener>> {
    super::lifecycle::get_menu_handler(cx, this)
}

/// `Player.setUsernameChangePending` (Player.java:4423-4425): the rename the player's saves try
/// (PlayerService.java:102-105); the last one set wins. It runs after a save, where no script runs.
pub fn player_set_username_change_pending(
    cx: &Cx,
    this: Player,
    username_change_pending: Option<crate::api::util::username_change::UsernameChange>,
) -> Result<()> {
    let content = cx.content().clone();
    let regions = crate::regions::held();
    let pending = username_change_pending.map(|change| {
        let rename: fastrsc_server::model::player::player::UsernameChange = Rc::new(move |w: &mut GameWorld| {
            let _in = crate::regions::enter_held(&regions);
            let cx = Cx::new(content.clone());
            cx.lend(w, || crate::lang::detached(change.do_change_username(&cx))).map_err(|f| f.to_engine())
        });
        rename
    });
    write(cx, this, |p| p.username_change_pending = pending)
}

/// `Player.queuedSleepword` (Player.java:378-379): the word a moderator queued for this player's next sleep.
pub fn player_queued_sleepword(
    cx: &Cx,
    this: Player,
) -> Result<Option<crate::api::util::rsc::prerendered_sleepword::PrerenderedSleepword>> {
    super::sleepword::word(cx, this)
}

pub fn player_set_queued_sleepword(
    cx: &Cx,
    this: Player,
    value: Option<crate::api::util::rsc::prerendered_sleepword::PrerenderedSleepword>,
) -> Result<()> {
    super::sleepword::set_word(cx, this, value)
}

/// `Player.queuedSleepwordSender` (Player.java:381): the moderator who queued it.
pub fn player_queued_sleepword_sender(cx: &Cx, this: Player) -> Result<Option<Player>> {
    super::sleepword::sender(cx, this)
}

pub fn player_set_queued_sleepword_sender(cx: &Cx, this: Player, value: Option<Player>) -> Result<()> {
    super::sleepword::set_sender(cx, this, value)
}
