//! The model's facade members against the Java content API: tests/vectors/FacadeModelVectors.java built players directly,
//! placed them in a world of the data root with the content API's world over it, made each call of a script and wrote
//! its answer or the class it threw, then every player's and every made NPC's line where it changed, what each outbox
//! took as the client's bytes, the watched tiles' ground items and the streams drawn. The same script runs here
//! through the Rust facade, and every line is compared.

#[path = "../../server/tests/support/mod.rs"]
mod support;

use fastrsc_content_api::api::constants::skill::{self, Skill};
use fastrsc_content_api::api::external::game_object_loc::GameObjectLoc;
use fastrsc_content_api::api::external::item_loc::ItemLoc;
use fastrsc_content_api::api::model::container::equipment::EquipmentSlot;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::entity::Entity;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::mob::Mob;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::npc::npc_interaction::NpcInteraction;
use fastrsc_content_api::api::model::entity::player::group;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::player::player_settings::BlockingMode;
use fastrsc_content_api::api::model::entity::unregister_forcefulness::UnregisterForcefulness;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::model::entity::update::damage::Damage;
use fastrsc_content_api::api::model::entity::update::hp_update::HpUpdate;
use fastrsc_content_api::api::model::path::{Path, PathType};
use fastrsc_content_api::api::model::player_appearance::PlayerAppearance;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::model::skills::Skills;
use fastrsc_content_api::api::model::struct_::equip_request::{EquipRequest, RequestType as EquipType};
use fastrsc_content_api::api::model::struct_::unequip_request::{RequestType as UnequipType, UnequipRequest};
use fastrsc_content_api::api::model::time_point::TimePoint;
use fastrsc_content_api::api::model::world::area::Area;
use fastrsc_content_api::api::model::world::areas;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::util::languages::preferred_language::PreferredLanguage;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::cx::{Cx, WorldContent};
use fastrsc_content_api::eng::context::{EntityType, ScriptContext};
use fastrsc_content_api::eng::handles;
use fastrsc_content_api::fault::{Fault, Result};
use fastrsc_content_api::handle::{Handle, HandleType, Obj};
use fastrsc_content_api::lang::List;
use fastrsc_content_api::script::{NoHooks, Script};
use fastrsc_prelogin::isaac::Isaac;
use fastrsc_server::model::player::{CacheValue, Item as EngineItem};
use fastrsc_server::model::{GameWorld, MobRef, NpcId, PlayerId};
use fastrsc_server::npc::npc_ai::State;
use fastrsc_server::player::player_stat_restore::PlayerStatRestore;
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::rng::Streams;
use fastrsc_world::map::world_area;
use fastrsc_world::spawn::{NpcLoc, SceneryLoc};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use support::Out;

const PLAYERS: usize = 8;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> String {
    let bytes = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex")).collect();
    String::from_utf8(bytes).expect("UTF-8")
}

fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

fn flag(s: &str) -> bool {
    s == "t"
}

fn item(line: &mut String, i: &EngineItem) {
    line.push_str(&format!(
        "{}*{}{}{}.",
        i.id(),
        i.amount(),
        if i.noted() { "n" } else { "" },
        if i.wielded() { "w" } else { "" }
    ));
}

/// What a script's calls made or looked up, which later calls name by their place.
#[derive(Default)]
struct Tables {
    players: [Option<PlayerId>; PLAYERS],
    npcs: BTreeMap<i32, NpcId>,
    items: Vec<Option<Item>>,
    objects: Vec<GameObject>,
    grounds: Vec<GroundItem>,
    /// The saves the world's `queueSave` was asked for since the script's `saves`.
    saves_asked: std::rc::Rc<std::cell::Cell<i32>>,
}

impl Tables {
    fn player(&self, s: &str) -> Option<Player> {
        (s != "-").then(|| handles::player(self.players[s[1..].parse::<usize>().unwrap()].expect("a player made")))
    }

    fn npc(&self, s: &str) -> Option<Npc> {
        (s != "-").then(|| handles::npc(self.npcs[&int(&s[1..])]))
    }

    fn mob(&self, s: &str) -> Option<Mob> {
        match s.as_bytes()[0] {
            b'-' => None,
            b'p' => self.player(s).map(|p| Mob(p.0)),
            _ => self.npc(s).map(|n| Mob(n.0)),
        }
    }

    fn entity(&self, s: &str) -> Option<Entity> {
        match s.as_bytes()[0] {
            b'-' => None,
            b'p' | b'n' => self.mob(s).map(|m| Entity(m.0)),
            b'o' => Some(Entity(self.objects[s[1..].parse::<usize>().unwrap()].0)),
            _ => Some(Entity(self.grounds[s[1..].parse::<usize>().unwrap()].0)),
        }
    }

    fn item(&self, s: &str) -> Option<Item> {
        if s == "-" { None } else { self.items[s[1..].parse::<usize>().unwrap()] }
    }

    fn skills(&self, cx: &Cx, s: &str) -> Result<Skills> {
        if s.starts_with('p') { self.player(s).unwrap().get_skills(cx) } else { self.npc(s).unwrap().get_skills(cx) }
    }

    fn object(&self, s: &str) -> GameObject {
        self.objects[s.parse::<usize>().unwrap()]
    }

    fn ground(&self, s: &str) -> GroundItem {
        self.grounds[s.parse::<usize>().unwrap()]
    }
}

fn point(cx: &Cx, s: &str) -> Option<Point> {
    let (x, y) = s.split_once(',')?;
    Some(Point::new(cx, int(x), int(y)).expect("a point"))
}

/// A skill's constant, as the facade names it.
type SkillConstant = fn(&Cx) -> Result<Skill>;

const SKILLS: [(&str, SkillConstant); 26] = [
    ("NONE", skill::none),
    ("ATTACK", skill::attack),
    ("DEFENSE", skill::defense),
    ("STRENGTH", skill::strength),
    ("HITS", skill::hits),
    ("RANGED", skill::ranged),
    ("PRAYER", skill::prayer),
    ("MAGIC", skill::magic),
    ("COOKING", skill::cooking),
    ("WOODCUTTING", skill::woodcutting),
    ("FLETCHING", skill::fletching),
    ("FISHING", skill::fishing),
    ("FIREMAKING", skill::firemaking),
    ("CRAFTING", skill::crafting),
    ("SMITHING", skill::smithing),
    ("MINING", skill::mining),
    ("HERBLAW", skill::herblaw),
    ("AGILITY", skill::agility),
    ("THIEVING", skill::thieving),
    ("RUNECRAFT", skill::runecraft),
    ("HARVESTING", skill::harvesting),
    ("PRAYGOOD", skill::praygood),
    ("PRAYEVIL", skill::prayevil),
    ("GOODMAGIC", skill::goodmagic),
    ("EVILMAGIC", skill::evilmagic),
    ("INFLUENCE", skill::influence),
];

fn skill_of(cx: &Cx, s: &str) -> Result<Skill> {
    SKILLS.iter().find(|(name, _)| *name == &s[1..]).expect("a skill constant").1(cx)
}

fn text(s: impl AsRef<str>) -> String {
    format!("s{}", hex(s.as_ref().as_bytes()))
}

fn void(_: ()) -> String {
    text("void")
}

fn present<T>(x: Option<T>) -> String {
    if x.is_some() { "ok" } else { "null" }.to_string()
}

fn ok<T>(_: T) -> String {
    "ok".to_string()
}

fn at(cx: &Cx, p: Option<Point>) -> Result<String> {
    Ok(match p {
        None => "null".to_string(),
        Some(p) => format!("({},{})", p.get_x(cx)?, p.get_y(cx)?),
    })
}

fn shown_item(cx: &Cx, i: Option<Item>) -> Result<String> {
    let Some(i) = i else { return Ok("null".to_string()) };
    Ok(format!(
        "item {}*{}{}{}",
        i.get_catalog_id(cx)?,
        i.get_amount(cx)?,
        if i.get_noted(cx)? { "n" } else { "" },
        if i.is_wielded(cx)? { "w" } else { "" }
    ))
}

fn list(all: Vec<String>) -> String {
    format!("[{}]", all.join(", "))
}

fn world_handle(cx: &Cx, t: &Tables) -> World {
    t.player("p0").expect("player 0").get_world(cx).expect("the world")
}

/// One facade call, by the member's name and its overload's argument count where a name has several.
enum Who {
    Player(Player),
    Npc(Npc),
}

/// A boxed value as Java prints it, null for none.
fn present_as<T: ToString>(x: Option<T>) -> String {
    x.map_or("null".to_string(), |x| x.to_string())
}

fn call(cx: &Cx, t: &mut Tables, m: &str, a: &[&str]) -> Result<String> {
    let n = |i: usize| int(a[i]);
    let b = |i: usize| flag(a[i]);
    let p = |i: usize| t.player(a[i]).expect("a receiver");
    let c = |i: usize| t.npc(a[i]).expect("a receiver");
    let inv = |i: usize| p(i).get_carried_items(cx)?.get_inventory(cx);
    let eq = |i: usize| p(i).get_carried_items(cx)?.get_equipment(cx);
    let bank = |i: usize| Ok::<_, Fault>(p(i).get_bank(cx)?.expect("a bank"));
    let who = |i: usize| if a[i].starts_with('p') { Who::Player(p(i)) } else { Who::Npc(c(i)) };
    Ok(match m {
        "Player.isUsing38CompatibleClient" => p(0).is_using38_compatible_client(cx)?.to_string(),
        "Player.isUsing39CompatibleClient" => p(0).is_using39_compatible_client(cx)?.to_string(),
        "Player.isUsing69CompatibleClient" => p(0).is_using69_compatible_client(cx)?.to_string(),
        "Player.getBankPinOptOut" => p(0).get_bank_pin_opt_out(cx)?.to_string(),
        "Player.getBankPinOption" => p(0).get_bank_pin_option(cx)?.to_string(),
        "Player.getDatabaseID" => p(0).get_database_id(cx)?.to_string(),
        "Player.getID" => p(0).get_id(cx)?.to_string(),
        "Player.getGlobalBlock" => p(0).get_global_block(cx)?.to_string(),
        "Player.getShowReceipts" => p(0).get_show_receipts(cx)?.to_string(),
        "Player.toggleCacheInvisible" => p(0).toggle_cache_invisible(cx)?.to_string(),
        "Player.toggleCacheInvulnerable" => p(0).toggle_cache_invulnerable(cx)?.to_string(),
        "Player.setCacheInvisible" => p(0).set_cache_invisible(cx, b(1))?.to_string(),
        "Player.setCacheInvulnerable" => p(0).set_cache_invulnerable(cx, b(1))?.to_string(),
        "Player.setShowReceipts" => void(p(0).set_show_receipts(cx, b(1))?),
        "Player.setChangingAppearance" => void(p(0).set_changing_appearance(cx, b(1))?),
        "Player.setIronMan" => void(p(0).set_iron_man(cx, n(1))?),
        "Player.setIronManRestriction" => void(p(0).set_iron_man_restriction(cx, n(1))?),
        "Player.setQolOptOut" => void(p(0).set_qol_opt_out(cx)?),
        "Player.setCertOptOut" => void(p(0).set_cert_opt_out(cx)?),
        "Player.isIronMan0" => p(0).is_iron_man_none(cx)?.to_string(),
        "Player.equals" => p(0).equals(cx, t.entity(a[1]).map_or(Obj::Null, |e| Obj::Handle(e.0)))?.to_string(),
        "Skills.setLevelTo" => void(t.skills(cx, a[0])?.set_level_to(cx, n(1), n(2))?),
        "Player.sendMemberErrorMessage" => void(p(0).send_member_error_message(cx)?),
        "Player.getBankPinOptIn" => p(0).get_bank_pin_opt_in(cx)?.to_string(),
        "Player.isJailed" => p(0).is_jailed(cx)?.to_string(),
        "Mob.setAttribute" => {
            let value = match a[2].as_bytes()[0] {
                b'-' => Obj::Null,
                b'i' => Obj::Int(int(&a[2][2..])),
                b'l' => Obj::Long(a[2][2..].parse().expect("a long")),
                b'b' => Obj::Bool(a[2].ends_with('t')),
                _ => Obj::Str(a[2][2..].to_string()),
            };
            {
                match who(0) {
                    Who::Player(p) => p.set_attribute(cx, a[1], value)?,
                    Who::Npc(c) => c.set_attribute(cx, a[1], value)?,
                }
                void(())
            }
        }
        "Mob.removeAttribute" => {
            match who(0) {
                Who::Player(p) => p.remove_attribute(cx, a[1])?,
                Who::Npc(_) => panic!("content takes no attribute off an NPC"),
            }
            void(())
        }
        "Mob.getAttributeInt" => present_as(match who(0) {
            Who::Player(p) => p.get_attribute::<i32>(cx, a[1], Some(n(2)))?,
            Who::Npc(c) => c.get_attribute::<i32>(cx, a[1], Some(n(2)))?,
        }),
        "Mob.getAttributeBool" => present_as(match who(0) {
            Who::Player(p) => p.get_attribute::<bool>(cx, a[1], Some(b(2)))?,
            Who::Npc(c) => c.get_attribute::<bool>(cx, a[1], Some(b(2)))?,
        }),
        "Mob.getAttributeString" => match who(0) {
            Who::Player(p) => p.get_attribute_str::<String>(cx, a[1])?,
            Who::Npc(c) => c.get_attribute_str::<String>(cx, a[1])?,
        }
        .map_or("null".to_string(), text),
        "Mob.getAttribute" => {
            let held = match who(0) {
                Who::Player(p) => p.get_attribute_str::<Obj>(cx, a[1])?,
                Who::Npc(c) => c.get_attribute_str::<Obj>(cx, a[1])?,
            };
            text(match held {
                None => "null".to_string(),
                Some(Obj::Int(x)) => format!("Integer:{x}"),
                Some(Obj::Long(x)) => format!("Long:{x}"),
                Some(Obj::Bool(x)) => format!("Boolean:{x}"),
                Some(Obj::Str(x)) => format!("String:{x}"),
                Some(other) => panic!("an attribute the script never sets: {other:?}"),
            })
        }
        "Mob.setChat" => {
            let line = if a[1] == "-" {
                None
            } else {
                Some(ChatMessage::new(cx, t.mob(a[0]), &unhex(&a[1][1..]), t.mob(a[2]))?)
            };
            {
                match who(0) {
                    Who::Player(p) => p.get_update_flags(cx)?.set_chat_message(cx, line)?,
                    Who::Npc(c) => c.get_update_flags(cx)?.set_chat_message(cx, line)?,
                }
                void(())
            }
        }
        "Player.setTypedChat" => {
            let line = ChatMessage::new_player_str(cx, Some(p(0)), &unhex(&a[1][1..]))?;
            void(p(0).get_update_flags(cx)?.set_chat_message(cx, Some(line))?)
        }
        "Mob.setDamage" => {
            let flags = match who(0) {
                Who::Player(p) => p.get_update_flags(cx)?,
                Who::Npc(c) => c.get_update_flags(cx)?,
            };
            void(flags.set_damage(cx, Damage::new(cx, t.mob(a[1]), n(2))?)?)
        }
        "Player.setAppearanceChanged" => void(p(0).get_update_flags(cx)?.set_appearance_changed(cx, b(1))?),
        "View.objects" | "View.npcs" | "View.players" | "View.objectAt" | "View.objectOf" | "View.groundItem" => {
            let view = match who(0) {
                Who::Player(p) => p.get_view_area(cx)?,
                Who::Npc(c) => c.get_view_area(cx)?,
            }
            .expect("a mob has its view");
            let object = |o: Option<GameObject>| match o {
                None => Ok("null".to_string()),
                Some(o) => Ok::<_, Fault>(format!("{}@{},{}", o.get_id(cx)?, o.get_x(cx)?, o.get_y(cx)?)),
            };
            let mut all = Vec::new();
            let shown = match m {
                "View.objects" => {
                    for o in view.get_game_objects_in_view(cx)?.to_vec() {
                        all.push(object(Some(o))?);
                    }
                    None
                }
                "View.npcs" => {
                    for c in view.get_npcs_in_view(cx)?.to_vec() {
                        all.push(format!("n{}:{}", c.get_index(cx)?, c.get_id(cx)?));
                    }
                    None
                }
                "View.players" => {
                    for p in view.get_players_in_view(cx)?.to_vec() {
                        all.push(format!("p{}", p.get_index(cx)?));
                    }
                    None
                }
                "View.objectAt" => Some(object(view.get_game_object_point(cx, point(cx, a[1]))?)?),
                "View.objectOf" => Some(object(view.get_game_object(cx, n(1), n(2), n(3))?)?),
                _ => Some(match view.get_ground_item(cx, point(cx, a[1]).ok_or_else(Fault::null)?)? {
                    None => "null".to_string(),
                    Some(g) => {
                        format!("{}*{}@{},{}", g.get_id(cx)?, g.get_amount(cx)?, g.get_x(cx)?, g.get_y(cx)?)
                    }
                }),
            };
            text(shown.unwrap_or_else(|| format!("[{}]", all.iter().map(|s| format!("{s} ")).collect::<String>())))
        }
        "Skill.id" => skill_of(cx, a[0])?.id(cx)?.to_string(),
        "Skill.name" => text(skill_of(cx, a[0])?.name(cx)?),
        "Skill.equals" => skill_of(cx, a[0])?.equals(cx, Obj::Handle(skill_of(cx, a[1])?.0))?.to_string(),
        "Skills.getLevel" => t.skills(cx, a[0])?.get_level(cx, n(1))?.to_string(),
        "Skills.getMaxStat" => t.skills(cx, a[0])?.get_max_stat(cx, n(1))?.to_string(),
        "Skills.getMaxStats" => {
            list(t.skills(cx, a[0])?.get_max_stats(cx)?.to_vec().iter().map(i32::to_string).collect())
        }
        "Skills.getExperience" => t.skills(cx, a[0])?.get_experience(cx, n(1))?.to_string(),
        "Skills.setLevel" => void(t.skills(cx, a[0])?.set_level(cx, n(1), n(2))?),
        "Skills.setLevel3" => void(t.skills(cx, a[0])?.set_level_i32_i32_bool(cx, n(1), n(2), b(3))?),
        "Skills.sendUpdateAll" => void(t.skills(cx, a[0])?.send_update_all(cx)?),
        "Skills.subtractLevel" => void(t.skills(cx, a[0])?.subtract_level(cx, n(1), n(2))?),
        "Skills.decrementLevel" => void(t.skills(cx, a[0])?.decrement_level(cx, n(1))?),
        "Skills.normalize" => void(t.skills(cx, a[0])?.normalize(cx, n(1))?),
        "Skills.setExperience" => void(t.skills(cx, a[0])?.set_experience(cx, n(1), n(2))?),
        "Skills.setExperienceLong" => {
            void(t.skills(cx, a[0])?.set_experience_i32_i64(cx, n(1), a[2].parse().unwrap())?)
        }
        "Skills.getMagicSkills" => {
            let all = t.skills(cx, a[0])?.get_magic_skills(cx)?.to_vec();
            list(all.iter().map(|s| s.name(cx)).collect::<Result<_>>()?)
        }
        "Skills.getPrayerSkills" => {
            let all = t.skills(cx, a[0])?.get_prayer_skills(cx)?.to_vec();
            list(all.iter().map(|s| s.name(cx)).collect::<Result<_>>()?)
        }
        "Player.teleport" => void(p(0).teleport(cx, n(1), n(2))?),
        "Player.teleport3" => void(p(0).teleport_i32_i32_bool(cx, n(1), n(2), b(3))?),
        "Player.getSkills" => ok(p(0).get_skills(cx)?),
        "Player.getBank" => present(p(0).get_bank(cx)?),
        "Player.getConfig" => ok(p(0).get_config(cx)?),
        "Player.setQuestStage" => void(p(0).set_quest_stage(cx, n(1), n(2))?),
        "Player.updateQuestStage" => void(p(0).update_quest_stage(cx, n(1), n(2))?),
        "Player.incExp" => void(p(0).inc_exp(cx, n(1), n(2), b(3))?),
        "Player.damage" => void(p(0).damage(cx, n(1))?),
        "Player.startCombat" => void(p(0).start_combat(cx, t.mob(a[1]))?),
        "Player.updateWornItems2" => void(p(0).update_worn_items_i32_i32(cx, n(1), n(2))?),
        "Player.updateWornItems4" => void(p(0).update_worn_items_i32_i32_i32_bool(cx, n(1), n(2), n(3), b(4))?),
        "Player.getGroupID" => p(0).get_group_id(cx)?.to_string(),
        "Player.getFatigue" => p(0).get_fatigue(cx)?.to_string(),
        "Player.isIronMan" => p(0).is_iron_man(cx, n(1))?.to_string(),
        "Player.getIronMan" => p(0).get_iron_man(cx)?.to_string(),
        "Player.isUsingClientBeforeQP" => p(0).is_using_client_before_qp(cx)?.to_string(),
        "Player.getClientVersion" => p(0).get_client_version(cx)?.to_string(),
        "Player.isAdmin" => p(0).is_admin(cx)?.to_string(),
        "Player.isSuperMod" => p(0).is_super_mod(cx)?.to_string(),
        "Player.isMod" => p(0).is_mod(cx)?.to_string(),
        "Player.isDev" => p(0).is_dev(cx)?.to_string(),
        "Player.isDefaultUser" => p(0).is_default_user(cx)?.to_string(),
        "Player.hasElevatedPriveledges" => p(0).has_elevated_priveledges(cx)?.to_string(),
        "Player.isRemoved" => p(0).is_removed(cx)?.to_string(),
        "Player.isMale" => p(0).is_male(cx)?.to_string(),
        "Player.isPlayer" => p(0).is_player(cx)?.to_string(),
        "Player.getQuestPoints" => p(0).get_quest_points(cx)?.to_string(),
        "Player.getCombatTimer" => p(0).get_combat_timer(cx)?.to_string(),
        "Player.isUnregistering" => p(0).is_unregistering(cx)?.to_string(),
        "Player.getLastMoved" => p(0).get_last_moved(cx)?.to_string(),
        "Player.getQolOptOut" => p(0).get_qol_opt_out(cx)?.to_string(),
        "Player.getCertOptOut" => p(0).get_cert_opt_out(cx)?.to_string(),
        "Player.playSound" => void(p(0).play_sound(cx, &unhex(&a[1][1..]))?),
        "Player.getLevel" => p(0).get_level(cx, n(1))?.to_string(),
        "Player.face" => void(p(0).face(cx, t.entity(a[1]))?),
        "Player.face2" => void(p(0).face_i32_i32(cx, n(1), n(2))?),
        "Player.withinRangeEntity" => p(0).within_range_entity_i32(cx, t.entity(a[1]), n(2))?.to_string(),
        "Player.withinRangePoint" => p(0).within_range_point_i32(cx, point(cx, a[1]), n(2))?.to_string(),
        "Player.withinRange90Deg" => {
            p(0).within_range90_deg(cx, t.entity(a[1]).unwrap_or(Entity(Handle::UNSET)), n(2))?.to_string()
        }
        "Player.resetPath" => void(p(0).reset_path(cx)?),
        "Player.resetCombatEvent" => void(p(0).reset_combat_event(cx)?),
        "Player.isEvent" => p(0).is_event(cx)?.to_string(),
        "Player.isPlayerMod" => p(0).is_player_mod(cx)?.to_string(),
        "Player.isInBank" => p(0).is_in_bank(cx)?.to_string(),
        "Player.isLoggedIn" => p(0).is_logged_in(cx)?.to_string(),
        "Player.getOpenPkPoints" => p(0).get_open_pk_points(cx)?.to_string(),
        "Player.getNpcKills" => p(0).get_npc_kills(cx)?.to_string(),
        "Player.getDeaths" => p(0).get_deaths(cx)?.to_string(),
        "Player.getCombatStyle" => p(0).get_combat_style(cx)?.to_string(),
        "Player.isUsingCustomClient" => p(0).is_using_custom_client(cx)?.to_string(),
        "Player.isSkulled" => p(0).is_skulled(cx)?.to_string(),
        "Player.getTotalLevel" => p(0).get_total_level(cx)?.to_string(),
        "Player.stateIsInvisible" => p(0).state_is_invisible(cx)?.to_string(),
        "Player.getCombatLevel" => p(0).get_combat_level(cx)?.to_string(),
        "Player.setAccessingBank" => void(p(0).set_accessing_bank(cx, b(1))?),
        "Player.isInvisibleTo" => p(0).is_invisible_to(cx, t.entity(a[1]))?.to_string(),
        "Npc.getCombatLevel" => c(0).get_combat_level(cx)?.to_string(),
        "Npc.getSkills" => ok(c(0).get_skills(cx)?),
        "Npc.getConfig" => ok(c(0).get_config(cx)?),
        "Npc.getDef" => present(c(0).get_def(cx)?),
        "Npc.damage" => void(c(0).damage(cx, n(1))?),
        "Npc.startCombat" => void(c(0).start_combat(cx, t.mob(a[1]))?),
        "Npc.remove" => void(c(0).remove(cx)?),
        "Npc.teleport" => void(c(0).teleport(cx, n(1), n(2))?),
        "Npc.setLocation" => void(c(0).set_location_point_bool(cx, point(cx, a[1]), b(2))?),
        "Npc.face" => void(c(0).face(cx, t.entity(a[1]))?),
        "Npc.isBusy" => c(0).is_busy(cx)?.to_string(),
        "Npc.setBusy" => void(c(0).set_busy(cx, b(1))?),
        "Npc.inCombat" => c(0).in_combat(cx)?.to_string(),
        "Npc.getCombatStyle" => c(0).get_combat_style(cx)?.to_string(),
        "Npc.setCombatStyle" => void(c(0).set_combat_style(cx, n(1))?),
        "Npc.setCombatTimer" => void(c(0).set_combat_timer(cx, n(1))?),
        "Npc.resetPath" => void(c(0).reset_path(cx)?),
        "Npc.resetCombatEvent" => void(c(0).reset_combat_event(cx)?),
        "Npc.withinRange" => c(0).within_range_entity(cx, t.entity(a[1]))?.to_string(),
        "Npc.withinRangeEntity" => c(0).within_range_entity_i32(cx, t.entity(a[1]), n(2))?.to_string(),
        "Npc.withinRangePoint" => c(0).within_range_point_i32(cx, point(cx, a[1]), n(2))?.to_string(),
        "Npc.setShouldRespawn" => void(c(0).set_should_respawn(cx, b(1))?),
        "Npc.setChasing" => void(c(0).set_chasing(cx, t.player(a[1]))?),
        "Npc.isChasing" => c(0).is_chasing(cx)?.to_string(),
        "Npc.setUnregistering" => void(c(0).set_unregistering(cx, b(1))?),
        "Npc.setInteractingPlayer" => void(c(0).set_interacting_player(cx, t.player(a[1]))?),
        "Mob.getIndex" => t.mob(a[0]).unwrap().get_index(cx)?.to_string(),
        "Mob.getLocation" => at(cx, t.mob(a[0]).unwrap().get_location(cx)?)?,
        "Mob.isNpc" => t.mob(a[0]).unwrap().is_npc(cx)?.to_string(),
        "Mob.resetPath" => void(t.mob(a[0]).unwrap().reset_path(cx)?),
        "Mob.setLocation" => void(t.mob(a[0]).unwrap().set_location_point_bool(cx, point(cx, a[1]), b(2))?),
        "CarriedItems.remove" => p(0).get_carried_items(cx)?.remove(cx, t.item(a[1]))?.to_string(),
        "CarriedItems.remove2" => p(0).get_carried_items(cx)?.remove_item_bool(cx, t.item(a[1]), b(2))?.to_string(),
        "CarriedItems.removeItems" => {
            // A null element is met where the search comes to it.
            let all: Vec<Item> = a[1..].iter().map(|s| t.item(s).unwrap_or(Item(Handle::UNSET))).collect();
            p(0).get_carried_items(cx)?.remove_items(cx, &all)?.to_string()
        }
        "CarriedItems.shatter" => void(p(0).get_carried_items(cx)?.shatter(cx, t.item(a[1]).ok_or_else(Fault::null)?)?),
        "Inventory.contains" => inv(0)?.contains(cx, t.item(a[1]).ok_or_else(Fault::null)?)?.to_string(),
        "Inventory.full" => inv(0)?.full(cx)?.to_string(),
        "Inventory.getFreeSlots" => inv(0)?.get_free_slots(cx)?.to_string(),
        "Inventory.getLastIndexById" => inv(0)?.get_last_index_by_id_i32(cx, n(1))?.to_string(),
        "Inventory.hasInInventory" => inv(0)?.has_in_inventory(cx, n(1))?.to_string(),
        "Inventory.getItems" => {
            let all = inv(0)?.get_items(cx)?.to_vec();
            list(all.into_iter().map(|i| shown_item(cx, Some(i))).collect::<Result<_>>()?)
        }
        "Equipment.hasEquipped" => eq(0)?.has_equipped(cx, n(1))?.to_string(),
        "Equipment.searchEquipmentForItem" => eq(0)?.search_equipment_for_item(cx, n(1))?.to_string(),
        "Equipment.hasCatalogID" => eq(0)?.has_catalog_id(cx, n(1))?.to_string(),
        "Equipment.get" => shown_item(cx, eq(0)?.get(cx, n(1))?)?,
        "Equipment.remove" => eq(0)?.remove(cx, t.item(a[1]), n(2))?.to_string(),
        "Bank.countId" => bank(0)?.count_id(cx, n(1))?.to_string(),
        "Bank.hasItemId" => bank(0)?.has_item_id(cx, n(1))?.to_string(),
        "Bank.size" => bank(0)?.size(cx)?.to_string(),
        "Bank.get" => shown_item(cx, bank(0)?.get(cx, n(1))?)?,
        "Item.getDef" => {
            let world = world_handle(cx, t);
            present(t.item(a[0]).ok_or_else(Fault::null)?.get_def(cx, world)?)
        }
        "GameObject.new" => {
            let made = GameObject::new(cx, world_handle(cx, t), point(cx, a[0]), n(1), n(2), n(3))?;
            t.objects.push(made);
            text(format!("o{}", t.objects.len() - 1))
        }
        "GameObject.getID" => t.object(a[0]).get_id(cx)?.to_string(),
        "GameObject.getX" => t.object(a[0]).get_x(cx)?.to_string(),
        "GameObject.getY" => t.object(a[0]).get_y(cx)?.to_string(),
        "GameObject.getLocation" => at(cx, t.object(a[0]).get_location(cx)?)?,
        "GameObject.getDirection" => t.object(a[0]).get_direction(cx)?.to_string(),
        "GameObject.getType" => t.object(a[0]).get_type(cx)?.to_string(),
        "GameObject.isRemoved" => t.object(a[0]).is_removed(cx)?.to_string(),
        "GameObject.getConfig" => ok(t.object(a[0]).get_config(cx)?),
        "GroundItem.new" => {
            let made = GroundItem::new(cx, world_handle(cx, t), n(0), n(1), n(2), n(3), t.player(a[4]))?;
            t.grounds.push(made);
            text(format!("g{}", t.grounds.len() - 1))
        }
        "GroundItem.new7" => {
            let world = world_handle(cx, t);
            let made = GroundItem::new_world_i32_i32_i32_i32_player_bool(
                cx,
                world,
                n(0),
                n(1),
                n(2),
                n(3),
                t.player(a[4]),
                b(5),
            )?;
            t.grounds.push(made);
            text(format!("g{}", t.grounds.len() - 1))
        }
        "GroundItem.getID" => t.ground(a[0]).get_id(cx)?.to_string(),
        "GroundItem.getX" => t.ground(a[0]).get_x(cx)?.to_string(),
        "GroundItem.getY" => t.ground(a[0]).get_y(cx)?.to_string(),
        "GroundItem.getLocation" => at(cx, t.ground(a[0]).get_location(cx)?)?,
        "GroundItem.getAmount" => t.ground(a[0]).get_amount(cx)?.to_string(),
        "GroundItem.isRemoved" => t.ground(a[0]).is_removed(cx)?.to_string(),
        "GroundItem.getDef" => present(t.ground(a[0]).get_def(cx)?),
        "GroundItem.remove" => void(t.ground(a[0]).remove(cx)?),
        "Point.equals" => {
            let other = point(cx, a[1]).map_or(Obj::Null, |o| Obj::Handle(o.handle()));
            point(cx, a[0]).unwrap().equals(cx, other)?.to_string()
        }
        "Point.toString" => text(point(cx, a[0]).unwrap().to_string(cx)?),
        "Point.wildernessLevel" => point(cx, a[0]).unwrap().wilderness_level(cx)?.to_string(),
        "Point.inWilderness" => point(cx, a[0]).unwrap().in_wilderness(cx)?.to_string(),
        "Point.inFreeWild" => point(cx, a[0]).unwrap().in_free_wild(cx)?.to_string(),
        "Point.withinRange" => point(cx, a[0]).unwrap().within_range(cx, point(cx, a[1]), n(2))?.to_string(),
        other => return more(cx, t, other, a),
    })
}

/// A Rust variant's name as Java's enum constant: `WaitUntilCombatEnds`, `WAIT_UNTIL_COMBAT_ENDS`.
fn constant(name: &str) -> String {
    let mut s = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            s.push('_');
        }
        s.push(c.to_ascii_uppercase());
    }
    s
}

fn value(s: &str) -> Obj {
    match s.as_bytes()[0] {
        b'-' => Obj::Null,
        b'i' => Obj::Int(int(&s[2..])),
        b'l' => Obj::Long(s[2..].parse().expect("a long")),
        b'b' => Obj::Bool(s.ends_with('t')),
        _ => Obj::Str(s[2..].to_string()),
    }
}

/// A script's text argument: none for `-`.
fn words(s: &str) -> Option<String> {
    (s != "-").then(|| unhex(&s[1..]))
}

fn interaction(s: &str) -> Option<NpcInteraction> {
    Some(match s {
        "-" => return None,
        "kNPC_ATTACK" => NpcInteraction::NPC_ATTACK,
        "kNPC_TALK_TO" => NpcInteraction::NPC_TALK_TO,
        "kNPC_OP" => NpcInteraction::NPC_OP,
        "kNPC_USE_ITEM" => NpcInteraction::NPC_USE_ITEM,
        "kNPC_KILL" => NpcInteraction::NPC_KILL,
        "kNPC_CAST_SPELL" => NpcInteraction::NPC_CAST_SPELL,
        _ => NpcInteraction::NPC_GNOMEBALL_OP,
    })
}

fn appearance(cx: &Cx, pa: PlayerAppearance) -> Result<String> {
    let sprites: Vec<String> = pa.get_sprites(cx)?.to_vec().iter().map(|s| s.to_string()).collect();
    Ok(format!(
        "{} {} {} {} {} {} {} {}",
        pa.get_skin_colour(cx)?,
        pa.get_top_colour(cx)?,
        pa.get_trouser_colour(cx)?,
        pa.get_sprite(cx, 0)?,
        pa.get_sprite(cx, 1)?,
        pa.get_sprite(cx, 2)?,
        pa.get_sprite(cx, 5)?,
        list(sprites)
    ))
}

fn thing_object(cx: &Cx, o: Option<GameObject>) -> Result<String> {
    Ok(match o {
        None => "null".to_string(),
        Some(o) => format!("{}@{},{}", o.get_id(cx)?, o.get_x(cx)?, o.get_y(cx)?),
    })
}

fn view_players(cx: &Cx, all: Vec<Player>) -> Result<String> {
    let mut line = String::from("[");
    for p in all {
        line.push_str(&format!("p{} ", p.get_index(cx)?));
    }
    line.push(']');
    Ok(line)
}

/// The members of the model and the senders after the first round's.
// A group of setters answers as one void.
#[allow(clippy::unit_arg)]
fn more(cx: &Cx, t: &mut Tables, m: &str, a: &[&str]) -> Result<String> {
    let n = |i: usize| int(a[i]);
    let b = |i: usize| flag(a[i]);
    let l = |i: usize| a[i].parse::<i64>().expect("a long");
    let p = |i: usize| t.player(a[i]).expect("a receiver");
    let c = |i: usize| t.npc(a[i]).expect("a receiver");
    let eq = |i: usize| p(i).get_carried_items(cx)?.get_equipment(cx);
    let bank = |i: usize| Ok::<_, Fault>(p(i).get_bank(cx)?.expect("a bank"));
    let pt = |i: usize| point(cx, a[i]).expect("a point");
    let world = world_handle(cx, t);
    let it = |i: usize| t.item(a[i]).ok_or_else(Fault::null);
    Ok(match m {
        "Point.is" => {
            let at = pt(1);
            match a[0] {
                "aroundTutorialRatZone" => at.around_tutorial_rat_zone(cx)?,
                "fromHopper" => at.from_hopper(cx)?,
                "inArdougne" => at.in_ardougne(cx)?,
                "inDwarfArea" => at.in_dwarf_area(cx)?,
                "inHeroQuestRangeRoom" => at.in_hero_quest_range_room(cx)?,
                "inKaramja" => at.in_karamja(cx)?,
                "inMageArena" => at.in_mage_arena(cx)?,
                "inModRoom" => at.in_mod_room(cx)?,
                "inPlatformArea" => at.in_platform_area(cx)?,
                "inTouristTrapCave" => at.in_tourist_trap_cave(cx)?,
                "inVarrock" => at.in_varrock(cx)?,
                "isAroundBoulderRock" => at.is_around_boulder_rock(cx)?,
                "isAroundTotemPole" => at.is_around_totem_pole(cx)?,
                "isInFisherKingRealm" => at.is_in_fisher_king_realm(cx)?,
                "isInSaradominMonksPlace" => at.is_in_saradomin_monks_place(cx)?,
                "isInSeersPartyHall" => at.is_in_seers_party_hall(cx)?,
                "isInSeersPartyHallDownstairs" => at.is_in_seers_party_hall_downstairs(cx)?,
                "isInSeersPartyHallUpstairs" => at.is_in_seers_party_hall_upstairs(cx)?,
                "isInWatchtowerPedestal" => at.is_in_watchtower_pedestal(cx)?,
                "isInZamorakMonksPlace" => at.is_in_zamorak_monks_place(cx)?,
                "isInsideFlameWall" => at.is_inside_flame_wall(cx)?,
                "isInsideGrandTreeGround" => at.is_inside_grand_tree_ground(cx)?,
                "onBlackHole" => at.on_black_hole(cx)?,
                "onTutorialIsland" => at.on_tutorial_island(cx)?,
                other => panic!("no such predicate: {other}"),
            }
            .to_string()
        }
        "Point.isInBank" => pt(0).is_in_bank(cx, n(1))?.to_string(),
        "Point.returnLocationName" => text(pt(0).return_location_name(cx)?),
        "Point.pointToJagexPoint" => text(pt(0).point_to_jagex_point(cx)?),
        "Point.jagexPointToPoint" => {
            at(cx, Some(fastrsc_content_api::api::model::point::jagex_point_to_point(cx, words(a[0]).as_deref())?))?
        }
        "Area.inBounds" => {
            let area = Area::new(cx, n(0), n(1), n(2), n(3))?;
            text(format!(
                "{} {} {} {} {}",
                area.get_min_x(cx)?,
                area.get_max_x(cx)?,
                area.get_min_y(cx)?,
                area.get_max_y(cx)?,
                area.in_bounds(cx, point(cx, a[4]))?
            ))
        }
        "Areas.getArea" => text(match areas::get_area(cx, &words(a[0]).expect("a name"))? {
            None => "none".to_string(),
            Some(area) => format!("{} {}", area.get_min_x(cx)?, area.in_bounds(cx, point(cx, a[1]))?),
        }),
        "GameObject.newLoc" => {
            let loc = GameObjectLoc::new(cx, n(1), pt(0), n(2), n(3))?;
            let made = GameObject::new_world_game_object_loc(cx, world, loc)?;
            t.objects.push(made);
            text(format!("o{}", t.objects.len() - 1))
        }
        "GameObject.newOwned" => {
            let owner = words(a[4]);
            let made = GameObject::new_world_point_i32_i32_i32_str(
                cx,
                world,
                Some(pt(0)),
                n(1),
                n(2),
                n(3),
                owner.as_deref(),
            )?;
            t.objects.push(made);
            text(format!("o{}", t.objects.len() - 1))
        }
        "GameObject.getLoc" => {
            let loc = t.object(a[0]).get_loc(cx)?;
            text(format!("{} {} {}", loc.get_x(cx)?, loc.get_y(cx)?, at(cx, loc.get_location(cx)?)?))
        }
        "GameObject.getOwner" => t.object(a[0]).get_owner(cx)?.map_or("null".to_string(), text),
        "GameObject.getGameObjectDef" => t.object(a[0]).get_game_object_def(cx)?.is_some().to_string(),
        "GameObject.getDoorDef" => t.object(a[0]).get_door_def(cx)?.is_some().to_string(),
        "GameObject.setAttribute" => void(t.object(a[0]).set_attribute(cx, a[1], value(a[2]))?),
        "GameObject.removeAttribute" => void(t.object(a[0]).remove_attribute(cx, a[1])?),
        "GameObject.getAttributeInt" => present_as(t.object(a[0]).get_attribute::<i32>(cx, a[1], Some(n(2)))?),
        "GameObject.getAttribute" => text(match t.object(a[0]).get_attribute::<Obj>(cx, a[1], None)? {
            None => "null".to_string(),
            Some(Obj::Int(x)) => x.to_string(),
            Some(Obj::Long(x)) => x.to_string(),
            Some(Obj::Bool(x)) => x.to_string(),
            Some(Obj::Str(x)) => x,
            Some(other) => panic!("an attribute the script never sets: {other:?}"),
        }),
        "World.registerGameObject" => void(world.register_game_object(cx, Some(t.object(a[0])))?),
        "World.unregisterGameObject" => void(world.unregister_game_object(cx, Some(t.object(a[0])))?),
        "Player.withinRangeObject" => p(0).within_range(cx, t.object(a[1]), n(2))?.to_string(),
        "GroundItem.newLoc" => {
            let loc = ItemLoc::new(cx, n(0), n(1), n(2), n(3), n(4))?;
            let made = GroundItem::new_world_item_loc(cx, world, loc)?;
            t.grounds.push(made);
            text(format!("g{}", t.grounds.len() - 1))
        }
        "GroundItem.setAttribute" => void(t.ground(a[0]).set_attribute(cx, a[1], value(a[2]))?),
        "GroundItem.getAttributeInt" => present_as(t.ground(a[0]).get_attribute::<i32>(cx, a[1], Some(n(2)))?),
        "GroundItem.getAttributeBool" => present_as(t.ground(a[0]).get_attribute::<bool>(cx, a[1], Some(b(2)))?),
        "GroundItem.getLoc" => t.ground(a[0]).get_loc(cx)?.ok_or_else(Fault::null)?.get_id(cx)?.to_string(),
        "Player.groundItemTake" => p(0).ground_item_take(cx, t.ground(a[1]))?.to_string(),
        "ActionSender.sendBox" => void(action_sender::send_box(cx, t.player(a[0]), &words(a[1]).unwrap(), b(2))?),
        "ActionSender.sendTeleBubble" => void(action_sender::send_tele_bubble(cx, t.player(a[0]), n(1), n(2), b(3))?),
        "ActionSender.sendMessage" => {
            let kind = match a[2] {
                "-" => None,
                "kGAME" => Some(MessageType::GAME),
                "kQUEST" => Some(MessageType::QUEST),
                "kCHAT" => Some(MessageType::CHAT),
                "kPRIVATE_RECIEVE" => Some(MessageType::PRIVATE_RECIEVE),
                "kTRADE" => Some(MessageType::TRADE),
                _ => Some(MessageType::INVENTORY),
            };
            let (message, colour) = (words(a[3]), words(a[5]));
            void(action_sender::send_message(
                cx,
                t.player(a[0]),
                t.player(a[1]),
                kind,
                message.as_deref(),
                n(4),
                colour.as_deref(),
            )?)
        }
        "ActionSender.sendSound" => void(action_sender::send_sound(cx, p(0), words(a[1]).as_deref())?),
        "ActionSender.sendInventory" => void(action_sender::send_inventory(cx, t.player(a[0]))?),
        "ActionSender.sendInventoryUpdateItem" => {
            void(action_sender::send_inventory_update_item(cx, t.player(a[0]), n(1))?)
        }
        "ActionSender.sendEquipmentStats" => void(action_sender::send_equipment_stats(cx, p(0))?),
        "ActionSender.sendEquipmentStats2" => void(action_sender::send_equipment_stats_player_i32(cx, p(0), n(1))?),
        "ActionSender.sendAppearanceScreen" => void(action_sender::send_appearance_screen(cx, t.player(a[0]))?),
        "ActionSender.sendYoptinScreen" => void(action_sender::send_yoptin_screen(cx, t.player(a[0]))?),
        "ActionSender.sendPlayerOnBlackHole" => void(action_sender::send_player_on_black_hole(cx, p(0))?),
        "ActionSender.sendPlayerOnTutorial" => void(action_sender::send_player_on_tutorial(cx, p(0))?),
        "ActionSender.showBank" => void(action_sender::show_bank(cx, p(0))?),
        "ActionSender.showBankOther" => {
            let items = bank(1)?.get_items(cx)?;
            void(action_sender::show_bank_other(cx, p(0), items)?)
        }
        "ActionSender.sendOpenAuctionHouse" => void(action_sender::send_open_auction_house(cx, t.player(a[0]))?),
        "ActionSender.sendParty" => void(action_sender::send_party(cx, t.player(a[0]))?),
        "ActionSender.showPointsToGp" => void(action_sender::show_points_to_gp(cx, p(0))?),
        "ActionSender.sendRemoveProgressBar" => void(action_sender::send_remove_progress_bar(cx, p(0))?),
        "ActionSender.hideFishingTrawlerInterface" => {
            void(action_sender::hide_fishing_trawler_interface(cx, t.player(a[0]))?)
        }
        "ActionSender.sendIronManMode" => void(action_sender::send_iron_man_mode(cx, p(0))?),
        "ActionSender.sendIronManInterface" => void(action_sender::send_iron_man_interface(cx, p(0))?),
        "ActionSender.sendOnlineList" => {
            let (listed, locations) = (List::new(), List::new());
            for k in 0..n(1) {
                listed.add(t.player(&format!("p{k}")).unwrap());
                locations.add(if b(4) { format!("Place {k}") } else { String::new() });
            }
            void(action_sender::send_online_list(cx, p(0), listed, locations, n(2), b(3))?)
        }
        "Limits.read" => {
            let l = p(0).get_client_limitations(cx)?;
            text(format!(
                "{} {} {} {} {} {} {} {} {} {} {} {}",
                l.max_animation_id(cx)?,
                l.max_boundary_id(cx)?,
                l.max_item_id(cx)?,
                l.max_npc_id(cx)?,
                l.max_scenery_id(cx)?,
                l.supports_click_fish(cx)?,
                l.supports_click_mine(cx)?,
                l.supports_click_woodcut(cx)?,
                l.supports_item_bank(cx)?,
                l.supports_message_box(cx)?,
                l.supports_skill_update(cx)?,
                l.supports_typed_pickaxes(cx)?
            ))
        }
        "Player.read" => {
            let q = p(1);
            match a[0] {
                "MAX_FATIGUE" => q.max_fatigue(cx)?.to_string(),
                "MEMBER_MESSAGE" => text(q.member_message(cx)?),
                "click" => q.click(cx)?.to_string(),
                "speakTongues" => q.speak_tongues(cx)?.to_string(),
                "preferredIcon" => q.preferred_icon(cx)?.to_string(),
                "accessingShop" => q.accessing_shop(cx)?.to_string(),
                "canUsePool" => q.can_use_pool(cx)?.to_string(),
                "secondsUntillPool" => q.seconds_untill_pool(cx)?.to_string(),
                "getCertOptOutWarned" => q.get_cert_opt_out_warned(cx)?.to_string(),
                "getQolOptOutWarned" => q.get_qol_opt_out_warned(cx)?.to_string(),
                "getCurrentLogin" => q.get_current_login(cx)?.to_string(),
                "getFormerName" => text(q.get_former_name(cx)?),
                "getLastIP" => text(q.get_last_ip(cx)?),
                "getSessionPlay" => q.get_session_play(cx)?.to_string(),
                "getMuteExpires" => q.get_mute_expires(cx)?.to_string(),
                "getMinutesMuteLeft" => q.get_minutes_mute_left(cx)?.to_string(),
                "getGlobalMuteExpires" => q.get_global_mute_expires(cx)?.to_string(),
                "isMuted" => q.is_muted(cx)?.to_string(),
                "isGlobalMuted" => q.is_global_muted(cx)?.to_string(),
                "isShadowMuted" => q.is_shadow_muted(cx)?.to_string(),
                "getIcon" => q.get_icon(cx)?.to_string(),
                "getIconAuthentic" => q.get_icon_authentic(cx)?.to_string(),
                "getKillCache" => {
                    let kills: BTreeMap<i32, i32> = q.get_kill_cache(cx)?.entries().into_iter().collect();
                    let shown: Vec<String> = kills.iter().map(|(k, v)| format!("{k}={v}")).collect();
                    text(format!("{{{}}}", shown.join(", ")))
                }
                "getPossessing" => text(match q.get_possessing(cx)? {
                    None => "null".to_string(),
                    Some(m) if m.is_npc(cx)? => format!("n{}", m.get_index(cx)?),
                    Some(m) => format!("p{}", m.get_index(cx)?),
                }),
                "isLain" => q.is_lain(cx)?.to_string(),
                "getWornItems" => list(q.get_worn_items(cx)?.to_vec().iter().map(|i| i.to_string()).collect()),
                "isCannonEventActive" => q.is_cannon_event_active(cx)?.to_string(),
                "isElligibleToGlobalChat" => q.is_elligible_to_global_chat(cx)?.to_string(),
                "wasSummoned" => q.was_summoned(cx)?.to_string(),
                "getPreferredLanguage" => text(format!("{:?}", q.get_preferred_language(cx)?)),
                "tellCoordinates" => void(q.tell_coordinates(cx)?),
                "getCurrentIP" => q.get_current_ip(cx)?.map_or("null".to_string(), text),
                other => panic!("no such read: {other}"),
            }
        }
        "Player.setFlag" => {
            let q = p(1);
            match a[0] {
                "speakTongues" => void(q.set_speak_tongues(cx, b(2))?),
                "setCertOptOutWarned" => void(q.set_cert_opt_out_warned(cx, b(2))?),
                "setQolOptOutWarned" => void(q.set_qol_opt_out_warned(cx, b(2))?),
                "setShadowMute" => void(q.set_shadow_mute(cx, b(2))?),
                "setMapHidden" => void(q.set_map_hidden(cx, b(2))?),
                "setFreezeXp" => q.set_freeze_xp(cx, b(2))?.to_string(),
                other => panic!("no such flag: {other}"),
            }
        }
        "Player.setInt" => {
            let q = p(1);
            void(match a[0] {
                "click" => q.set_click(cx, n(2))?,
                "preferredIcon" => q.set_preferred_icon(cx, n(2))?,
                "setOption" => q.set_option(cx, n(2))?,
                "setCombatStyle" => q.set_combat_style(cx, n(2))?,
                "setFatigue" => q.set_fatigue(cx, n(2))?,
                "setGroupID" => q.set_group_id(cx, n(2))?,
                other => panic!("no such int: {other}"),
            })
        }
        "Player.setLong" => {
            let q = p(1);
            void(match a[0] {
                "setMuteExpires" => q.set_mute_expires(cx, l(2))?,
                "setGlobalMuteExpires" => q.set_global_mute_expires(cx, l(2))?,
                "setOpenPkPoints" => q.set_open_pk_points(cx, l(2))?,
                other => panic!("no such long: {other}"),
            })
        }
        "Player.setDo" => {
            let q = p(1);
            match a[0] {
                "removeSkull" => void(q.remove_skull(cx)?),
                "cure" => void(q.cure(cx)?),
                "startPoisonEvent" => void(q.start_poison_event(cx)?),
                "resetLain" => void(q.reset_lain(cx)?),
                "resetFollowing" => void(q.reset_following(cx)?),
                "resetMenuHandler" => void(q.reset_menu_handler(cx)?),
                "setAntidoteProtection" => void(q.set_antidote_protection(cx)?),
                "setCurePoisonProtection" => void(q.set_cure_poison_protection(cx)?),
                "toggleFreezeXp" => q.toggle_freeze_xp(cx)?.to_string(),
                "setSummonReturnPoint" => void(q.set_summon_return_point(cx)?),
                "returnFromSummon" => at(cx, q.return_from_summon(cx)?)?,
                "jail" => at(cx, q.jail(cx)?)?,
                "releaseFromJail" => at(cx, q.release_from_jail(cx)?)?,
                "toggleDenyAllLogoutRequests" => void(q.toggle_deny_all_logout_requests(cx)?),
                other => panic!("no such act: {other}"),
            }
        }
        "Player.addSkull" => void(p(0).add_skull(cx, l(1))?),
        "Player.setLastTileClicked" => void(p(0).set_last_tile_clicked(cx, point(cx, a[1]))?),
        "Player.setLocation" => void(p(0).set_location(cx, pt(1))?),
        "Player.setLocation2" => void(p(0).set_location_point_bool(cx, point(cx, a[1]), b(2))?),
        "Player.walk" => void(p(0).walk(cx, n(1), n(2))?),
        "Player.summon" => at(cx, p(0).summon(cx, p(1))?)?,
        "Player.summonPoint" => at(cx, p(0).summon_point(cx, point(cx, a[1]))?)?,
        "Player.setInteractingNpc" => void(p(0).set_interacting_npc(cx, t.npc(a[1]))?),
        "Player.setNpcInteraction" => void(p(0).set_npc_interaction(cx, interaction(a[1]))?),
        "Player.killedBy" => void(p(0).killed_by(cx, t.mob(a[1]))?),
        "Player.startSleepEvent" => void(p(0).start_sleep_event(cx, b(1))?),
        "Player.setPreferredLanguage" => {
            let language = if a[1] == "kENGLISH_UK_MALE" {
                PreferredLanguage::ENGLISH_UK_MALE
            } else {
                PreferredLanguage::ENGLISH_UK_FEMALE
            };
            void(p(0).set_preferred_language(cx, language)?)
        }
        "Player.getStaffName" => text(p(0).get_staff_name(cx)?),
        "Player.getRegion" => text(view_players(cx, p(0).get_region(cx)?.get_players(cx)?.to_vec())?),
        "Player.walkingFinished" => t.mob(a[0]).unwrap().get_walking_queue(cx)?.finished(cx)?.to_string(),
        "Settings.getPrivacySetting" => p(0).get_settings(cx)?.get_privacy_setting(cx, n(1), b(2))?.to_string(),
        "Settings.toggle" => {
            let settings = p(1).get_settings(cx)?;
            void(match a[0] {
                "Chat" => settings.toggle_block_chat(cx, p(2))?,
                "Private" => settings.toggle_block_private(cx, p(2))?,
                "Trade" => settings.toggle_block_trade(cx, p(2))?,
                _ => settings.toggle_block_duel(cx, p(2))?,
            })
        }
        "Settings.appearance" => text(appearance(cx, p(0).get_settings(cx)?.get_appearance(cx)?)?),
        "Settings.setAppearance" => {
            let pa = PlayerAppearance::new(cx, n(1), n(2), n(3), n(4), n(5), n(6))?;
            if n(7) >= 0 {
                let def = world.get_server(cx)?.get_entity_handler(cx)?.get_npc_def(cx, n(7))?;
                pa.set_npc_appearance(cx, def)?;
            }
            let made = appearance(cx, pa)?;
            p(0).get_settings(cx)?.set_appearance(cx, pa)?;
            text(format!("{made} / {}", appearance(cx, p(0).get_settings(cx)?.get_appearance(cx)?)?))
        }
        "Social.isFriendsWith" => p(0).get_social(cx)?.unwrap().is_friends_with(cx, l(1))?.to_string(),
        "Social.isIgnoring" => p(0).get_social(cx)?.unwrap().is_ignoring(cx, l(1))?.to_string(),
        "Social.toggleGlobalFriend" => void(p(0).get_social(cx)?.unwrap().toggle_global_friend(cx, p(1))?),
        "Social.messageOffTutorial" => void(
            p(0).get_social(cx)?
                .unwrap()
                .message_player_off_tutorial_if_they_are_eligible_for_global_chat(cx, t.player(a[1]))?,
        ),
        "Group.names" => {
            let names: BTreeMap<i32, String> = group::group_names(cx)?.entries().into_iter().collect();
            let shown: Vec<String> = names.iter().map(|(k, v)| format!("{k}={v}")).collect();
            text(format!("{{{}}}", shown.join(", ")))
        }
        "Group.getStaffPrefix" => text(group::get_staff_prefix(cx, world, n(0))?),
        "BlockingMode.id" => match a[0] {
            "kNone" => BlockingMode::None,
            "kNonFriends" => BlockingMode::NonFriends,
            _ => BlockingMode::All,
        }
        .id(cx)?
        .to_string(),
        "EquipmentSlot.getIndex" => match a[0] {
            "kSLOT_LARGE_HELMET" => EquipmentSlot::SLOT_LARGE_HELMET,
            "kSLOT_MAINHAND" => EquipmentSlot::SLOT_MAINHAND,
            "kSLOT_NECK" => EquipmentSlot::SLOT_NECK,
            "kSLOT_RING" => EquipmentSlot::SLOT_RING,
            _ => EquipmentSlot::SLOT_BOOTS,
        }
        .get_index(cx)?
        .to_string(),
        "Item.getItemStatus" => it(0)?.get_item_status(cx)?.get_noted(cx)?.to_string(),
        "Item.setNoted" => {
            it(0)?.get_item_status(cx)?.set_noted(cx, b(1))?;
            shown_item(cx, t.item(a[0]))?
        }
        "Item.setAmount" => {
            it(0)?.get_item_status(cx)?.set_amount(cx, n(1))?;
            shown_item(cx, t.item(a[0]))?
        }
        "Item.setCatalogId" => {
            it(0)?.set_catalog_id(cx, n(1))?;
            shown_item(cx, t.item(a[0]))?
        }
        "Item.isEdible" => it(0)?.is_edible(cx, world)?.to_string(),
        "Item.eatingHeals" => it(0)?.eating_heals(cx, world)?.to_string(),
        "Item.canLevelDependentHeal" => it(0)?.can_level_dependent_heal(cx, world)?.to_string(),
        "Item.getCookingDef" => it(0)?.get_cooking_def(cx, world)?.is_some().to_string(),
        "Item.getUnIdentHerbDef" => it(0)?.get_un_ident_herb_def(cx, world)?.is_some().to_string(),
        "Item.getItemId" => it(0)?.get_item_id(cx)?.to_string(),
        "Bank.add" => bank(0)?.add(cx, it(1)?)?.to_string(),
        "Bank.add2" => bank(0)?.add_item_bool(cx, it(1)?, b(2))?.to_string(),
        "Bank.removeItem" => bank(0)?.remove_item(cx, it(1)?)?.to_string(),
        "Bank.removeItem2" => bank(0)?.remove_item_bool(cx, t.item(a[1]), b(2))?.to_string(),
        "Bank.remove2" => bank(0)?.remove_i32_i32(cx, n(1), n(2))?.to_string(),
        "Bank.remove3" => bank(0)?.remove(cx, n(1), n(2), b(3))?.to_string(),
        "Bank.canHold" => bank(0)?.can_hold(cx, it(1)?)?.to_string(),
        "Bank.contains" => bank(0)?.contains(cx, t.item(a[1]))?.to_string(),
        "Bank.getItems" => {
            let mut all = Vec::new();
            for i in bank(0)?.get_items(cx)?.expect("a bank's items").to_vec() {
                all.push(shown_item(cx, Some(i))?);
            }
            list(all)
        }
        "Equipment.getNeckItem" => shown_item(cx, eq(0)?.get_neck_item(cx)?)?,
        "Equipment.add" => eq(0)?.add(cx, it(1)?)?.to_string(),
        "Equipment.equipItem" => {
            let kind = if a[2] == "kFROM_BANK" { EquipType::FROM_BANK } else { EquipType::FROM_INVENTORY };
            let request = EquipRequest::new(cx, p(0), t.item(a[1]), kind, b(3))?;
            let same = request.player(cx)? == Some(p(0));
            text(format!("{same} {}", eq(0)?.equip_item(cx, request)?))
        }
        "Equipment.unequipItem" | "Equipment.unequipItem2" => {
            let kind = match a[3] {
                "kFROM_INVENTORY" => UnequipType::FROM_INVENTORY,
                "kFROM_EQUIPMENT" => UnequipType::FROM_EQUIPMENT,
                "kFROM_BANK" => UnequipType::FROM_BANK,
                _ => UnequipType::CHECK_IF_EQUIPMENT_TAB,
            };
            let request = UnequipRequest::new(cx, t.player(a[1]), t.item(a[2]), kind, b(4))?;
            if m == "Equipment.unequipItem2" {
                eq(0)?.unequip_item(cx, request, b(5))?.to_string()
            } else {
                let (none, bare) = (request.player(cx)?.is_none(), request.item(cx)?.is_none());
                text(format!("{none} {bare} {}", eq(0)?.unequip_item_unequip_request(cx, request)?))
            }
        }
        "Inventory.add" => p(0).get_carried_items(cx)?.get_inventory(cx)?.add(cx, t.item(a[1]))?.to_string(),
        "HpUpdate.set" => {
            let update = HpUpdate::new(cx, p(1), n(2))?;
            void(p(0).get_update_flags(cx)?.set_hp_update(cx, update)?)
        }
        "Region.getPlayers" | "Region.getGameObject" | "Region.getGameObject2" | "Region.at" => {
            let manager = world.get_region_manager(cx)?.expect("the regions");
            match m {
                "Region.at" => manager.get_region_i32_i32(cx, n(0), n(1))?.get_players(cx)?.size().to_string(),
                "Region.getPlayers" => {
                    text(view_players(cx, manager.get_region(cx, Some(pt(0)))?.get_players(cx)?.to_vec())?)
                }
                "Region.getGameObject" => {
                    text(thing_object(cx, manager.get_region(cx, Some(pt(0)))?.get_game_object_point(cx, pt(1))?)?)
                }
                _ => {
                    let entity = Entity(p0(t).0);
                    text(thing_object(cx, manager.get_region(cx, Some(pt(0)))?.get_game_object(cx, pt(1), entity)?)?)
                }
            }
        }
        "TimePoint.new" => {
            let made = TimePoint::new(cx, n(0), n(1), l(2))?;
            text(format!("{} {}", at(cx, made.get_location(cx)?)?, made.get_timestamp(cx)?))
        }
        "Npc.new" | "Npc.new8" => {
            let made = if m == "Npc.new" {
                Npc::new(cx, world, n(0), n(1), n(2), n(3))?
            } else {
                Npc::new_world_i32_i32_i32_i32_i32_i32_i32(cx, world, n(0), n(1), n(2), n(3), n(4), n(5), n(6))?
            };
            let loc = made.get_loc(cx)?.expect("a spawn");
            text(format!(
                "{} {} {} {} {}",
                made.get_id(cx)?,
                made.get_x(cx)?,
                made.get_y(cx)?,
                loc.start_x(cx)?,
                loc.start_y(cx)?
            ))
        }
        "Npc.getLoc" => {
            let loc = c(0).get_loc(cx)?.expect("a spawn");
            text(format!("{} {}", loc.start_x(cx)?, loc.start_y(cx)?))
        }
        "Npc.killedBy" => void(c(0).killed_by(cx, t.mob(a[1]))?),
        "Npc.displayNpcTeleportBubble" => void(c(0).display_npc_teleport_bubble(cx, n(1), n(2))?),
        "Npc.setNpcInteraction" => void(c(0).set_npc_interaction(cx, interaction(a[1]))?),
        "Npc.walk" => void(c(0).walk(cx, n(1), n(2))?),
        "Npc.path" => {
            let walker = c(0);
            let path = Path::new(cx, Mob(walker.0), PathType::WALK_TO_POINT)?;
            path.add_step(cx, n(1), n(2))?;
            path.add_step(cx, n(1) + n(3), n(2) + n(4))?;
            path.finish(cx)?;
            let queue = Mob(walker.0).get_walking_queue(cx)?;
            queue.set_path(cx, Some(path))?;
            queue.finished(cx)?.to_string()
        }
        "Seams.exitMorph" => void(p(0).exit_morph(cx)?),
        "Seams.setSceneryMorph" => void(p(0).set_scenery_morph(cx, n(1))?),
        "Seams.resetSceneryMorph" => void(p(0).reset_scenery_morph(cx)?),
        "Seams.resetScenery" => {
            let area = p(0).get_view_area(cx)?.expect("a view");
            void(p(0).reset_scenery(cx, area.get_game_object_point(cx, point(cx, a[1]))?)?)
        }
        "Seams.setSuspiciousPlayer" => void(p(0).set_suspicious_player(cx, b(1), &words(a[2]).expect("a reason"))?),
        "Seams.setClientVersion" => {
            p(0).set_client_version(cx, n(1))?;
            p(0).get_client_version(cx)?.to_string()
        }
        "Seams.getMenuHandler" => p(0).get_menu_handler(cx)?.is_some().to_string(),
        "Seams.skipTutorial" => p(0).skip_tutorial(cx)?.to_string(),
        "Seams.checkEquipment" => void(fastrsc_content_api::lang::detached(p(0).check_equipment(cx))?),
        "Seams.combatEvent" => {
            let e = if a[0].starts_with('p') { p(0).get_combat_event(cx)? } else { c(0).get_combat_event(cx)? };
            match e {
                None => text("none"),
                Some(e) => {
                    let name = |m: Option<Mob>| -> Result<String> {
                        let m = m.expect("a mob");
                        Ok(format!("{}{}", if m.is_npc(cx)? { "n" } else { "p" }, m.get_index(cx)?))
                    };
                    text(format!("{}>{}", name(e.get_attacker(cx)?)?, name(e.get_victim(cx)?)?))
                }
            }
        }
        "Seams.resetCombat" => {
            let e = if a[0].starts_with('p') { p(0).get_combat_event(cx)? } else { c(0).get_combat_event(cx)? };
            void(e.ok_or_else(Fault::null)?.reset_combat(cx)?)
        }
        "Seams.uuid" => text(c(0).get_uuid(cx)?.expect("a UUID").to_java_string(cx)?),
        "Seams.uuidSame" => (c(0).get_uuid(cx)? == c(1).get_uuid(cx)?).to_string(),
        "Seams.retreat" => void(c(0).get_behavior(cx)?.expect("a behaviour").retreat(cx)?),
        "Seams.walkToRespawn" => {
            c(0).walk_to_respawn(cx)?;
            let id = t.npcs[&int(&a[0][1..])];
            let mut line = String::from("path");
            cx.with_world(|w: &mut GameWorld| {
                let npc = w.npc(id);
                for k in npc.path_head..npc.path_len {
                    let (x, y) = (world_area::x(npc.path[k]), world_area::y(npc.path[k]));
                    line.push_str(&format!(" {x},{y}"));
                }
            });
            text(line)
        }
        "Seams.unregister" => {
            let force = match a[1] {
                "FAIL_IN_COMBAT" => UnregisterForcefulness::FAIL_IN_COMBAT,
                "WAIT_UNTIL_COMBAT_ENDS" => UnregisterForcefulness::WAIT_UNTIL_COMBAT_ENDS,
                _ => UnregisterForcefulness::FORCED,
            };
            p(0).unregister(cx, force, &words(a[2]).expect("a reason"))?;
            let id = t.players[int(&a[0][1..]) as usize].expect("a player made");
            text(cx.with_world(|w: &mut GameWorld| {
                let q = w.player(id);
                format!(
                    "{} {} {} {}",
                    q.unregister_requested,
                    q.unregister_force.map_or("null".to_string(), |f| constant(&format!("{f:?}"))),
                    q.request_end.map_or("null".to_string(), |e| constant(&format!("{e:?}"))),
                    q.request_detail.clone().unwrap_or_else(|| "null".to_string())
                )
            }))
        }
        "Seams.save" => {
            p(0).save(cx, b(1), b(2))?;
            let id = t.players[int(&a[0][1..]) as usize].expect("a player made");
            text(cx.with_world(|w: &mut GameWorld| format!("{} {}", w.player(id).saving, t.saves_asked.get())))
        }
        other => panic!("no such member: {other}"),
    })
}

fn p0(t: &Tables) -> Player {
    t.player("p0").expect("player 0")
}

/// The class Java threw: the engine's own for a fault of its, else the content fault's.
fn thrown(f: &Fault) -> String {
    match &f.engine {
        Some(e) => e.exception.to_string(),
        None => f.kind.java_name().to_string(),
    }
}

struct Run {
    world: GameWorld,
    cx: Cx,
    content: Rc<WorldContent>,
    /// The player the calls act for, as the script of a plugin's task of that player does; none for none.
    acting: Option<PlayerId>,
    tables: Tables,
    written: HashMap<String, String>,
    watched: Vec<(i32, i32)>,
}

fn build(a: &[&str], out: &Out) -> Option<Run> {
    let data_root = support::common::data_root()?;
    let mut overrides = BTreeMap::new();
    for pair in &a[3..] {
        let (key, value) = pair.split_once('=').unwrap();
        overrides.insert(key.to_string(), value.to_string());
    }
    let loaded = fastrsc_server::boot::load(&data_root, a[1], &overrides).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let mut world = GameWorld::new(
        loaded.config,
        loaded.image,
        Streams::seeded(support::SEED),
        support::CLOCK_ORIGIN,
        duration_tick,
    );
    support::log_to(&mut world, out);
    if a[2] == "1" {
        world.populate().expect("the world populates");
    }
    let content = Rc::new(WorldContent::default());
    Some(Run {
        world,
        cx: Cx::new(content.clone()),
        content,
        acting: None,
        tables: Tables::default(),
        written: HashMap::new(),
        watched: Vec::new(),
    })
}

impl Run {
    fn name(&self, m: Option<MobRef>) -> String {
        match m {
            None => "-".to_string(),
            Some(MobRef::Player(p)) => format!("p{}", self.world.player(p).index),
            Some(MobRef::Npc(n)) => format!("n{}", self.world.npc(n).index),
        }
    }

    fn chat(&self, m: MobRef) -> String {
        match &self.world.mob(m).chat {
            None => "-".to_string(),
            Some(c) => {
                format!("{}>{}{}", hex(c.message.as_bytes()), self.name(c.recipient), if c.typed { "t" } else { "" })
            }
        }
    }

    fn player_line(&self, p: PlayerId) -> String {
        let q = self.world.player(p);
        let mut line = format!(
            "p{} at={},{} sprite={} busy={} tele={} app={} fat={} grp={} opp={} ce={} ct={} dmg={} q={} worn=",
            q.index,
            q.mob.x,
            q.mob.y,
            q.mob.sprite,
            q.mob.busy,
            q.mob.teleporting,
            q.appearance_changed,
            q.fatigue,
            q.group_id,
            self.name(q.mob.opponent),
            q.mob.combat_event.is_some(),
            q.mob.combat_timer,
            q.mob.damage_update,
            q.walk_queue.len(),
        );
        for w in &q.worn_items {
            line.push_str(&format!("{w},"));
        }
        line.push_str(" inv=");
        for i in q.inventory.iter() {
            item(&mut line, i);
        }
        line.push_str(" eq=");
        for (slot, i) in q.equipment.iter().enumerate() {
            if let Some(i) = i {
                line.push_str(&format!("{slot}:"));
                item(&mut line, i);
            }
        }
        line.push_str(" bank=");
        for i in q.bank.iter() {
            item(&mut line, i);
        }
        line.push_str(" lv=");
        for s in 0..q.level.len() {
            line.push_str(&format!("{}/{}/{}.", q.level[s], q.max_level[s], q.xp[s]));
        }
        line.push_str(" quests=");
        for (id, stage) in q.quests() {
            line.push_str(&format!("{id}={stage};"));
        }
        line.push_str(" ev=");
        for e in self.world.events.player_events(p) {
            line.push_str(&self.world.events.get(e).expect("listed").name().replace(' ', "_"));
            line.push(';');
        }
        // The first of the run's players whose saves commit with this one's.
        let joint = match q.joint {
            None => "-".to_string(),
            Some(j) => {
                let mut members =
                    self.tables.players.into_iter().flatten().filter(|r| self.world.player(*r).joint == Some(j));
                let first = members.next().expect("a joint has its own member");
                if members.next().is_none() { "-".to_string() } else { format!("p{}", self.world.player(first).index) }
            }
        };
        line.push_str(&format!(" im={}/{} ca={}", q.iron_man, q.iron_man_restriction, q.changing_appearance));
        line.push_str(&format!(" chat={} joint={joint} ho=", self.chat(MobRef::Player(p))));
        for h in &q.handovers {
            line.push_str(&format!(
                "{}:{}>{}:{}*{}{}:{};",
                h.pair,
                h.giver,
                h.taker,
                h.item,
                h.amount,
                if h.noted { "n" } else { "" },
                h.cause
            ));
        }
        line
    }

    fn npc_line(&self, n: NpcId) -> String {
        let x = self.world.npc(n);
        let mut line = format!(
            "n{} id={} at={},{} sprite={} busy={} tele={} moved={} aggro={} target={} removed={} respawn={} unreg={} \
             ip={} opp={} ce={} ct={} dmg={} lv=",
            x.index,
            x.id,
            x.mob.x,
            x.mob.y,
            x.mob.sprite,
            x.mob.busy,
            x.mob.teleporting,
            x.mob.has_moved,
            x.state == State::Aggro,
            self.name(x.target),
            x.mob.removed,
            x.should_respawn,
            x.unregistering,
            self.name(x.interacting_player.map(MobRef::Player)),
            self.name(x.mob.opponent),
            x.mob.combat_event.is_some(),
            x.mob.combat_timer,
            x.mob.damage_update,
        );
        for s in 0..x.level.len() {
            line.push_str(&format!("{}/{}.", x.level[s], x.max_level[s]));
        }
        line.push_str(&format!(" chat={}", self.chat(MobRef::Npc(n))));
        line
    }

    fn changed(&mut self, who: String, line: String, out: &Out) {
        if self.written.insert(who, line.clone()).as_ref() != Some(&line) {
            out.borrow_mut().push(line);
        }
    }

    fn dump(&mut self, out: &Out) {
        for p in self.tables.players.into_iter().flatten() {
            let index = self.world.player(p).index;
            let line = self.player_line(p);
            self.changed(format!("p{index}"), line, out);
            let sent = self.world.player_mut(p).out.take();
            if !sent.is_empty() {
                out.borrow_mut().push(format!("out p{index} {}", hex(&sent)));
            }
        }
        for (index, n) in self.tables.npcs.clone() {
            let line = self.npc_line(n);
            self.changed(format!("n{index}"), line, out);
        }
        for (x, y) in self.watched.clone() {
            let mut line = format!("ground {x},{y} ");
            for g in self.world.ground.at(x, y) {
                let g = self.world.ground.get(*g);
                line.push_str(&format!(
                    "{}*{}{}/{}{}.",
                    g.id,
                    g.amount,
                    if g.noted { "n" } else { "" },
                    g.owner,
                    if g.from.is_some() { "@" } else { "" }
                ));
            }
            self.changed(format!("g{x},{y}"), line, out);
        }
        for r in self.world.streams.drawn(true) {
            out.borrow_mut().push(format!("rng {} {} {}", r.purpose, r.owner, r.counter));
        }
    }

    fn run(&mut self, a: &[&str], out: &Out) {
        let say = |line: String| out.borrow_mut().push(line);
        match a[0] {
            "player" => {
                let k: usize = a[1].parse().unwrap();
                let prayers = self.world.image.definitions.prayers.len();
                let mut q = fastrsc_server::model::Player::new(
                    format!("p{k}"),
                    500 + k as i64,
                    self.world.skills.count(),
                    prayers,
                );
                q.mob.x = int(a[2]);
                q.mob.y = int(a[3]);
                q.membership.admitted().expect("a loaded player");
                q.logged_in = true;
                q.level.fill(1);
                q.max_level.fill(1);
                let limits = LoginLimits {
                    max_item_id: 1400,
                    max_npc_id: 800,
                    max_scenery_id: 1200,
                    max_boundary_id: 220,
                    max_animation_id: 300,
                    max_skin_color: 10,
                    android_client: false,
                };
                let profile = ClientProfile::of(int(a[4]), limits, false).expect("a client's version");
                let family = profile.family;
                q.profile = Rc::new(profile);
                match codecs::framing(family) {
                    Framing::Custom => {}
                    Framing::Isaac => q.out.authentic(Isaac::new(&[k as i32 + 1, 2, 3, 4]), family),
                    framing => q.out.plain(framing, codecs::generator(family, Some(self.world.image.clone()))),
                }
                let w = &mut self.world;
                let p = w.make_player(q);
                w.hold_player(p);
                w.roster.put(&mut w.players, p, k).expect("a free slot");
                w.regions.moved_player(&mut w.players, p);
                // The restoration alone, as the Java generator makes it: its event is not added.
                let _ = PlayerStatRestore::start(w, p);
                self.tables.players[k] = Some(p);
            }
            "stat" => {
                let q = self.world.player_mut(self.tables.players[a[1].parse::<usize>().unwrap()].unwrap());
                let s: usize = a[2].parse().unwrap();
                q.level[s] = int(a[3]);
                q.max_level[s] = int(a[4]);
                q.xp[s] = a[5].parse().unwrap();
            }
            "inv" | "eq" | "bank" | "set" | "cache" | "friend" | "ignore" => {
                let q = self.world.player_mut(self.tables.players[a[1].parse::<usize>().unwrap()].unwrap());
                match a[0] {
                    "inv" => q.inventory.push(EngineItem::new(int(a[2]), int(a[3]), flag(a[4]), flag(a[5]))),
                    "eq" => {
                        q.equipment[a[2].parse::<usize>().unwrap()] =
                            Some(EngineItem::new(int(a[3]), int(a[4]), false, true));
                    }
                    "bank" => q.bank.push(EngineItem::new(int(a[2]), int(a[3]), false, false)),
                    "cache" => {
                        q.cache.put(a[2], CacheValue::Bool(flag(a[3])));
                    }
                    "friend" => {
                        q.friends.insert(a[2].parse().unwrap(), format!("f{}", a[2]));
                    }
                    "ignore" => q.ignores.push(a[2].parse().unwrap()),
                    _ => match a[2] {
                        "busy" => q.mob.busy = flag(a[3]),
                        "male" => q.male = flag(a[3]),
                        "iron" => q.iron_man = int(a[3]),
                        "group" => q.group_id = int(a[3]),
                        "fatigue" => q.fatigue = int(a[3]),
                        "version" => q.client_version = int(a[3]),
                        "qp" => q.quest_points = int(a[3]),
                        "ip" => q.login_ip = Some(a[3].to_string()),
                        "lastlogin" => q.last_login = a[3].parse().unwrap(),
                        "mute" => q.flags.mute_expires = Some(a[3].parse().unwrap()),
                        other => panic!("no such field: {other}"),
                    },
                }
            }
            "npc" => {
                let (x, y, r) = (int(a[2]), int(a[3]), int(a[4]));
                let loc = NpcLoc {
                    id: int(a[1]),
                    start_x: x,
                    start_y: y,
                    min_x: x - r,
                    max_x: x + r,
                    min_y: y - r,
                    max_y: y + r,
                };
                let n = self.world.register_npc(loc).expect("the NPC registers");
                let index = self.world.npc(n).index;
                self.tables.npcs.insert(index, n);
                say(format!("npc {index}"));
            }
            "npcstat" => {
                let n = self.tables.npcs[&int(a[1])];
                self.world.npc_mut(n).level[a[2].parse::<usize>().unwrap()] = int(a[3]);
            }
            "scenery" => {
                let loc =
                    SceneryLoc { id: int(a[1]), x: int(a[2]), y: int(a[3]), direction: int(a[4]), r#type: int(a[5]) };
                self.world.register_scenery(loc).expect("the scenery registers");
            }
            "obj" => {
                let w = &self.world;
                let o = w.scenery_changes.at(&w.regions, int(a[1]), int(a[2])).expect("an object there");
                self.tables.objects.push(handles::object(o));
            }
            "item" => {
                let Run { world, cx, tables, .. } = self;
                let made = cx.lend(world, || {
                    let of = |i: usize| tables.player(&format!("p{}", a[i])).unwrap();
                    match a[1] {
                        "new" => Item::new_i32_i32_bool(cx, int(a[2]), int(a[3]), flag(a[4])).map(Some),
                        "inv" => of(2).get_carried_items(cx)?.get_inventory(cx)?.get(cx, int(a[3])),
                        "eq" => of(2).get_carried_items(cx)?.get_equipment(cx)?.get(cx, int(a[3])),
                        _ => of(2).get_bank(cx)?.expect("a bank").get(cx, int(a[3])),
                    }
                });
                self.tables.items.push(made.expect("an item looked up"));
            }
            // The saves content asks for, counted.
            "saves" => {
                let asked = self.tables.saves_asked.clone();
                asked.set(0);
                self.world.queue_save = std::rc::Rc::new(move |_, _| {
                    asked.set(asked.get() + 1);
                    Ok(())
                });
            }
            "watch" => self.watched.push((int(a[1]), int(a[2]))),
            "dump" => self.dump(out),
            "as" => self.acting = if a[1] == "-" { None } else { self.tables.players[int(&a[1][1..]) as usize] },
            "c" => {
                let script = self.acting.map(|p| {
                    let rng = self.world.streams.stream("facade", 0);
                    let context = Rc::new(ScriptContext::new("Vectors.onUseNpc".to_string(), p, rng, EntityType::None));
                    Script::with_context(
                        "Vectors.onUseNpc",
                        self.content.clone(),
                        Some(context),
                        Box::new(NoHooks),
                        |_| Box::pin(async { Ok(()) }),
                    )
                });
                let Run { world, cx, tables, .. } = self;
                let cx = script.as_ref().map_or(&*cx, |s| s.cx());
                let answer = cx.lend(world, || call(cx, tables, a[1], &a[2..]));
                say(match answer {
                    Ok(shown) => format!("= {shown}"),
                    Err(f) => {
                        if std::env::var("FV_TRACE").is_ok() {
                            eprintln!("{} threw {f:?}", a[1..].join(" "));
                        }
                        format!("! {}", thrown(&f))
                    }
                });
                self.dump(out);
            }
            other => panic!("no such command: {other}"),
        }
    }
}

fn replay(name: &str, script: &str, expected: &str) {
    let out: Out = Rc::default();
    let mut run: Option<Run> = None;
    // The tables keep the items the script names between its lines.
    let built = fastrsc_content_api::regions::one_region(|| {
        for line in script.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            out.borrow_mut().push(format!("> {line}"));
            let a: Vec<&str> = line.split(' ').collect();
            if a[0] == "world" {
                let Some(built) = build(&a, &out) else { return false };
                run = Some(built);
            } else {
                run.as_mut().expect("a world first").run(&a, &out);
            }
        }
        true
    });
    if !built {
        return;
    }
    if let Ok(dir) = std::env::var("FV_OUT") {
        std::fs::write(format!("{dir}/{name}.rust.txt"), out.borrow().join("\n") + "\n").expect("the lines written");
    }
    support::same(name, expected, &out.borrow());
}

macro_rules! scripts {
    ($($test:ident: $name:literal),* $(,)?) => {
        $(
            #[test]
            fn $test() {
                replay(
                    $name,
                    include_str!(concat!("vectors/", $name, ".script")),
                    include_str!(concat!("vectors/", $name, ".txt")),
                );
            }
        )*
    };
}

scripts! {
    facade_model_cabbage: "facade-model-cabbage",
    facade_model_uranium: "facade-model-uranium",
    facade_model_seams: "facade-model-seams",
}
