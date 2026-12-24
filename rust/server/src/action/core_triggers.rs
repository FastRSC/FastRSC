//! The triggers whose default handler is core, run as upstream runs them when no plugin blocks: the default's action
//! queued as its plugin event. A trigger a plugin might block, by the plugins' own tests, needs content and is
//! logged, as [`NoContent`] does with every other trigger. The engine's own plugin classes (the test fixtures) block
//! as theirs do. What the server runs without the content.

use super::actions;
use crate::content::{Content, Datum, NoContent, Trigger, TriggerKind};
use crate::event::PluginEvent;
use crate::event::plugin_event::Task;
use crate::fault::Fault;
use crate::model::{GameWorld, ItemId, MobRef, PlayerId};
use crate::not_built;
use crate::player::items;
use std::rc::Rc;

/// Every NPC an `AttackNpcTrigger` plugin's block names (GnomeNpcs, VampireSlayer, PkBot, WitchesHouse, LostCity, the
/// Legends Quest NPCs, GrandTree, DemonSlayer, WatchTowerGorad, WeaponMaster, TempleOfIkov, TouristTrap,
/// Necromancer, Zamorak, MageArena, HerosQuest), whatever its other conditions: the tutorial's chicken is left out,
/// since CombatInstructor never blocks it.
const ATTACK_BLOCKED: &[i32] = &[
    35, 37, 96, 139, 140, 216, 244, 259, 358, 364, 473, 550, 561, 663, 668, 669, 670, 683, 690, 692, 702, 713, 757,
    758, 759, 760, 761, 762, 766, 767, 769, 772, 789, 790, 791, 816,
];

/// Every NPC a `PlayerRangeNpcTrigger` plugin's block names, whatever its other conditions (the Legends Quest NPCs,
/// TempleOfIkov, GnomeNpcs, HerosQuest, DemonSlayer, Necromancer, TouristTrap, Zamorak).
const RANGE_BLOCKED: &[i32] = &[
    35, 139, 140, 259, 358, 361, 364, 595, 597, 598, 599, 600, 602, 603, 604, 605, 606, 607, 608, 663, 668, 669, 670,
    690, 692, 702, 761, 762, 766, 767, 769, 772,
];

/// Every NPC a `SpellNpcTrigger` plugin's block names, whatever its other conditions (PkBot, MageArena, GnomeNpcs,
/// HerosQuest, TempleOfIkov, ShiloVillageNazastarool, TouristTrap, the Legends Quest NPCs, SalarinTheTwistedMageAI,
/// Necromancer, Zamorak); CombatInstructor's tutorial block as [`attack_blocked`] takes it.
const SPELL_BLOCKED: &[i32] = &[
    139, 140, 259, 358, 361, 567, 595, 597, 598, 599, 600, 602, 603, 604, 605, 606, 607, 608, 613, 614, 615, 663, 668,
    669, 670, 690, 692, 702, 713, 757, 758, 759, 760, 761, 762, 766, 767, 769, 772, 789, 790, 791, 816,
];

/// Every NPC an `EscapeNpcTrigger` plugin's block names (ShiloVillageNazastarool, the Legends Quest NPCs).
const ESCAPE_BLOCKED: &[i32] = &[613, 614, 615, 663, 761, 762, 766, 769];

/// `ItemId.SLEEPING_BAG`, `DRAGONSTONE_RING`, `DRAGONSTONE_CROWN`.
const SLEEPING_BAG: i32 = 1263;
const DRAGONSTONE_RING: i32 = 543;
const DRAGONSTONE_CROWN: i32 = 1508;
/// `ItemId.KITTEN`.
const KITTEN: i32 = 1096;
/// `ItemId.BAD_OR_UNFERMENTED_WINE`.
const UNFERMENTED_WINE: i32 = 180;
/// `LegendsQuestDarkMetalGate.DARK_METAL_GATE`.
const DARK_METAL_GATE: i32 = 1165;
/// `ItemId.SLAVES_ROBE_BOTTOM`, `SLAVES_ROBE_TOP`; `Quests.TOURIST_TRAP`.
const SLAVES_ROBE_BOTTOM: i32 = 1022;
const SLAVES_ROBE_TOP: i32 = 1023;
const TOURIST_TRAP: i32 = 43;

/// The items a `UseObjTrigger` plugin's block uses on a ground item: Eak's and Firemaking's tinderbox, Gertrude's
/// cat's milk, sardine and kittens, the Clock Tower's bucket of water, PotFlour's pot.
const USE_OBJ_BLOCKED: &[i32] = &[166, 22, 1094, 1095, 50, 135];

/// Every NPC a `KillNpcTrigger` plugin's block names, whatever its other conditions (ABoneToPick, BioHazard,
/// CombatInstructor, DemonSlayer, DragonSlayer, FamilyCrest, FightArena, GrandTree, HazeelCult, HerosQuest, the
/// Legends Quest NPCs, LostCity, MageArena, MerlinsCrystal, Necromancer, PeterSkippin, PkBot, ShieldOfArrav,
/// ShiloVillageNazastarool, TempleOfIkov, TheHolyGrail, TouristTrap, TreeGnomeVillage, the Underground Pass NPCs,
/// VampireSlayer, WatchTowerGorad, WitchesHouse, WitchesPotion).
const KILL_BLOCKED: &[i32] = &[
    25, 29, 35, 96, 177, 178, 179, 180, 181, 182, 192, 196, 216, 244, 245, 246, 247, 259, 276, 315, 358, 361, 364, 383,
    384, 386, 388, 401, 410, 427, 473, 495, 561, 568, 613, 614, 615, 632, 633, 641, 645, 646, 647, 658, 663, 669, 683,
    713, 757, 758, 759, 760, 761, 762, 769, 816, 822, 827, 828,
];

/// Every item a `TakeObjTrigger` plugin's block names wherever it lies, whatever its other conditions (SwampToads,
/// SeaSlug, Death, GertrudesCat, TheRestlessGhost, GnomeBall, DwarfCannon, MageArena, Tourist_Trap_Mechanism,
/// TempleOfIkov, MurderMystery, ShantayPassNpcs, UndergroundPassOrbs, ClockTower, WatchTowerMechanism, HerosQuest,
/// UndergroundPassKardiaTheWitch, ThessaliasClothes, IronMan, TeaSeller, PotFlour).
const TAKE_BLOCKED: &[i32] = &[
    23, 27, 422, 557, 583, 723, 725, 727, 728, 729, 730, 769, 895, 981, 991, 992, 993, 994, 1003, 1037, 1039, 1046,
    1087, 1093, 1099, 1152, 1153, 1154, 1156, 1204, 1205, 1213, 1214, 1215, 1285, 1289, 1290, 1291, 1292, 1293, 1294,
    1295, 1296, 1297, 1298, 1486, 1487, 1516, 1554, 1555, 1556, 1557, 1558, 1559,
];

/// Each item a `TakeObjTrigger` plugin's block names on one tile, as id, x, y (WitchesHouse, LegendsQuestViyeldi,
/// TheHolyGrail, LegendsQuestGameObjects, ShiloVillageUtils, WeaponMaster, Zamorak).
const TAKE_BLOCKED_AT: &[[i32; 3]] = &[
    [539, 351, 491],
    [1264, 426, 3708],
    [746, 418, 1924],
    [894, 471, 3722],
    [163, 474, 3730],
    [162, 471, 3734],
    [161, 466, 3739],
    [164, 460, 3737],
    [892, 464, 3730],
    [893, 469, 3728],
    [10, 358, 3626],
    [59, 105, 1476],
    [59, 107, 1476],
    [501, 333, 434],
    [246, 333, 434],
];

/// Every item a `DropObjTrigger` plugin's block names, whatever its other conditions (CombatOdyssey, WitchesHouse,
/// GertrudesCat, KittenToCat, ShiloVillageUtils, MerlinsCrystal, Tourist_Trap_Mechanism, LegendsQuestOnDrop,
/// DigsiteMiscs); GnomeBar's and GnomeRestaurant's never block.
const DROP_BLOCKED: &[i32] = &[
    319, 604, 835, 852, 958, 959, 960, 961, 962, 972, 973, 974, 976, 977, 1039, 1095, 1096, 1161, 1176, 1178, 1180,
    1189, 1219, 1220, 1221, 1222, 1231, 1232, 1267, 1286, 1287, 1553,
];

/// Every item a `UsePlayerTrigger` plugin's block names, whatever its other conditions (ArravInvUseOnPlayer,
/// ChristmasCracker, Present, GnomeBall, Fluffs, HalloweenCracker, EakTheMouse, CombatOdyssey).
const USE_PLAYER_BLOCKED: &[i32] = &[48, 53, 54, 61, 575, 582, 585, 980, 981, 1093, 1330, 1495, 1553];

/// A plugin class the engine implements itself, which takes its place in the order like any other: its block, on the
/// game thread, and its action, run as its plugin event.
pub trait Native {
    fn block(&self, world: &mut GameWorld, trigger: &Trigger<'_>) -> Result<bool, Fault>;

    fn run(&self, world: &mut GameWorld, trigger: &Trigger<'_>) -> Result<(), Fault>;

    /// The action as the plugin task of a content runs it, where what it calls of the content may wait (a quest's
    /// reward): what is left of it when it waits, none when it has run.
    fn start(&self, world: &mut GameWorld, trigger: &Trigger<'_>) -> Result<Option<Box<dyn Waiting>>, Fault> {
        self.run(world, trigger).map(|()| None)
    }
}

/// A native action that waits on the content ([`Native::start`]).
pub trait Waiting {
    /// Runs on, once the plugin task does: true when the action has run to its end.
    fn resume(&mut self, world: &mut GameWorld) -> Result<bool, Fault>;
}

/// The core's stand-in for the content: the engine's own plugin classes by their class's binary name, in their
/// order, then the defaults.
#[derive(Default)]
pub struct CoreTriggers {
    pub natives: Vec<(String, Rc<dyn Native>)>,
}

/// The players a trigger's data names: an event that keeps the data holds them until it has run.
fn players(data: &[Datum]) -> Vec<PlayerId> {
    data.iter()
        .filter_map(|d| match d {
            Datum::Player(p) => Some(*p),
            _ => None,
        })
        .collect()
}

/// `world.events.add(new PluginEvent(player, name, action))`: the action as the player's plugin event, which keeps
/// `held` until it has run; whether the store took it.
fn queue(
    world: &mut GameWorld,
    player: PlayerId,
    name: &str,
    held: Vec<PlayerId>,
    action: impl FnOnce(&mut GameWorld) -> Result<(), Fault> + 'static,
) -> bool {
    for p in &held {
        world.hold_player(*p);
    }
    let let_go = held.clone();
    let hash = world.player(player).username_hash;
    let added = world.add_event(PluginEvent::once(player, hash, name, move |w| {
        let result = action(w);
        for p in let_go {
            w.release_player(p);
        }
        result
    }));
    if !added {
        for p in held {
            world.release_player(p);
        }
    }
    added
}

/// A default that does nothing.
fn nothing(world: &mut GameWorld, player: PlayerId, name: &str) {
    queue(world, player, name, Vec::new(), |_| Ok(()));
}

/// A default whose action answers whether it is done: its plugin event runs it again each tick until it answers
/// true, and until then a second one under the same name is refused.
struct Until<A> {
    action: A,
    /// The ground item the event holds until it has stopped.
    held: Option<ItemId>,
}

impl<A: FnMut(&mut GameWorld) -> Result<bool, Fault> + 'static> Task for Until<A> {
    fn tick(&mut self, world: &mut GameWorld) -> Result<bool, Fault> {
        (self.action)(world)
    }

    fn stop(&mut self, world: &mut GameWorld) {
        if let Some(g) = self.held.take() {
            world.ground.release(g);
        }
    }
}

/// `world.events.add(new PluginEvent(player, name, task))` of an [`Until`] that holds nothing.
fn queue_until(
    world: &mut GameWorld,
    player: PlayerId,
    name: &str,
    action: impl FnMut(&mut GameWorld) -> Result<bool, Fault> + 'static,
) {
    let hash = world.player(player).username_hash;
    world.add_event(PluginEvent::of(player, hash, name, Box::new(Until { action, held: None })));
}

fn carries(world: &GameWorld, p: PlayerId, id: i32) -> bool {
    world.player(p).inventory.iter().any(|i| i.id() == id)
}

fn taken_by_content(trigger: &str, what: &str) -> Fault {
    not_built::unreachable(&format!("{trigger}: {what} content's, which every jar ships and which takes this trigger"))
}

impl Content for CoreTriggers {
    fn natives(&self) -> Vec<(String, Rc<dyn Native>)> {
        self.natives.clone()
    }

    fn dispatch(&self, world: &mut GameWorld, t: &Trigger<'_>) -> Result<bool, Fault> {
        let player = t.player;
        let mut native_blocked = false;
        for (class, native) in &self.natives {
            if native.block(world, t)? {
                native_blocked = true;
                let simple = class.rsplit('.').next().unwrap_or(class);
                let (native, kind, data) = (native.clone(), t.kind, t.data.to_vec());
                queue(world, player, &format!("{simple}.on{}", t.kind.name()), players(t.data), move |w| {
                    native.run(w, &Trigger { kind, player, data: &data })
                });
            }
        }
        if native_blocked {
            return Ok(true);
        }
        match t.kind {
            TriggerKind::WearObj => {
                // WearObjTrigger: only the default handler has it (Default.java:403-411).
                let item = t.item(2)?;
                let from = t.source(3)?;
                queue_until(world, player, "Default.onWearObj", move |w| {
                    items::equip(w, player, &item, from, true, true)
                });
                return Ok(false);
            }
            TriggerKind::RemoveObj => {
                let item = t.item(2)?;
                let to = t.source(3)?;
                // RemoveObjTrigger: Tourist Trap blocks the slave robes in its cave
                // (Tourist_Trap_Mechanism.java:38-41).
                let p = world.player(player);
                if (item.id() == SLAVES_ROBE_BOTTOM || item.id() == SLAVES_ROBE_TOP)
                    && p.in_bounds(49, 3600, 95, 3647)
                    && p.quests().get(&TOURIST_TRAP).copied().unwrap_or(0) != -1
                {
                    return Err(taken_by_content("RemoveObjTrigger", "Tourist_Trap_Mechanism is"));
                }
                queue_until(world, player, "Default.onRemoveObj", move |w| {
                    items::unequip(w, player, &item, to, true, true)
                });
                return Ok(false);
            }
            TriggerKind::AttackNpc => {
                let target = t.npc(0)?;
                let npc = world.npc(target).id;
                if !attack_blocked(world, player, npc) {
                    // Default.onAttackNpc (Default.java:248-256). The event keeps the NPC until it has run.
                    world.hold_mob(Some(MobRef::Npc(target)));
                    let added = queue(world, player, "Default.onAttackNpc", Vec::new(), move |w| {
                        let started = crate::combat::start_combat(w, MobRef::Player(player), MobRef::Npc(target));
                        w.release_mob(Some(MobRef::Npc(target)));
                        started
                    });
                    if !added {
                        world.release_mob(Some(MobRef::Npc(target)));
                    }
                    return Ok(false);
                }
            }
            TriggerKind::AttackPlayer => {
                // No plugin but the default blocks AttackPlayerTrigger.
                let victim = t.other_player(0)?;
                queue(world, player, "Default.onAttackPlayer", vec![victim], move |w| {
                    on_attack_player(w, player, victim)
                });
                return Ok(false);
            }
            TriggerKind::EscapeNpc => {
                if !ESCAPE_BLOCKED.contains(&world.npc(t.npc(0)?).id) {
                    // Default.onEscapeNpc does nothing (Default.java:354-356).
                    nothing(world, player, "Default.onEscapeNpc");
                    return Ok(false);
                }
            }
            TriggerKind::TimedEvent => {
                // TimedEventTrigger: ABoneToPick blocks only with its event on (ABoneToPick.java:605-620).
                if world.config.events.a_bone_to_pick {
                    return Err(taken_by_content("TimedEventTrigger", "ABoneToPick is"));
                }
                // Default.onTimedEvent does nothing (Default.java:414-416).
                nothing(world, player, "Default.onTimedEvent");
                return Ok(false);
            }
            TriggerKind::CatGrowth => {
                // CatGrowthTrigger: KittenToCat blocks while a kitten is carried (KittenToCat.java:195-197).
                if carries(world, player, KITTEN) {
                    return Err(taken_by_content("CatGrowthTrigger", "KittenToCat is"));
                }
                // Default.onCatGrowth does nothing (Default.java:118-120).
                nothing(world, player, "Default.onCatGrowth");
                return Ok(false);
            }
            TriggerKind::WineFerment => {
                // WineFermentTrigger: WineFermentation blocks while unfermented wine is carried
                // (WineFermentation.java:33-36).
                if carries(world, player, UNFERMENTED_WINE) {
                    return Err(taken_by_content("WineFermentTrigger", "WineFermentation is"));
                }
                // Default.onWineFerment does nothing (Default.java:128-130).
                nothing(world, player, "Default.onWineFerment");
                return Ok(false);
            }
            TriggerKind::PlayerRangeNpc => {
                if !RANGE_BLOCKED.contains(&world.npc(t.npc(0)?).id) {
                    // Default.onPlayerRangeNpc does nothing (Default.java:374-376).
                    nothing(world, player, "Default.onPlayerRangeNpc");
                    return Ok(false);
                }
            }
            TriggerKind::PlayerRangePlayer => {
                // RangePlayer blocks only in PK mode (RangePlayer.java:12-14, AttackPlayer.java:11-28).
                if world.config.retro.uses_pk_mode {
                    return Err(taken_by_content("PlayerRangePlayerTrigger", "RangePlayer's PK mode tests are"));
                }
                // Default.onPlayerRangePlayer does nothing (Default.java:364-366).
                nothing(world, player, "Default.onPlayerRangePlayer");
                return Ok(false);
            }
            TriggerKind::SpellNpc => {
                if !SPELL_BLOCKED.contains(&world.npc(t.npc(0)?).id)
                    && !world.player(player).cache.contains_key("tutorial")
                {
                    // Default.onSpellNpc does nothing (Default.java:334-336).
                    nothing(world, player, "Default.onSpellNpc");
                    return Ok(false);
                }
            }
            TriggerKind::TakeObj => {
                let g = t.ground_item(0)?;
                let item = world.ground.get(g);
                if !take_blocked(item.id, item.x, item.y) {
                    // Default.onTakeObj (Default.java:212-215); the last tile clicked it clears is set only under
                    // player_blocking 2.
                    // The event holds the item until it has stopped.
                    world.ground.hold(g);
                    let hash = world.player(player).username_hash;
                    let task =
                        Until { action: move |w: &mut GameWorld| items::ground_item_take(w, player, g), held: Some(g) };
                    if !world.add_event(PluginEvent::of(player, hash, "Default.onTakeObj", Box::new(task))) {
                        world.ground.release(g);
                    }
                    return Ok(false);
                }
            }
            TriggerKind::KillNpc => {
                let npc = world.npc(t.npc(0)?).id;
                if !kill_blocked(world, player, npc) {
                    // Default.onKillNpc does nothing (Default.java:274-276).
                    nothing(world, player, "Default.onKillNpc");
                    return Ok(false);
                }
            }
            TriggerKind::DropObj => {
                let item = t.item(1)?;
                if !DROP_BLOCKED.contains(&item.id()) {
                    let index = t.int(0)?;
                    let from_inventory = t.bool(2)?;
                    // Default.onDropObj (Default.java:148-154): DropObject.batchDrop, whose later passes wait a
                    // tick each.
                    queue(world, player, "Default.onDropObj", Vec::new(), move |w| {
                        if !items::drop_object(w, player, index, &item, from_inventory)? {
                            return Err(not_built::unreachable(
                                "a batched drop of several items (DropObject.java:97-101) is content's, which every \
                                 jar ships and which takes this trigger",
                            ));
                        }
                        Ok(())
                    });
                    return Ok(false);
                }
            }
            TriggerKind::UseObj => {
                if !USE_OBJ_BLOCKED.contains(&t.item(1)?.id()) {
                    // Default.onUseObj (Default.java:171-174).
                    queue(world, player, "Default.onUseObj", Vec::new(), move |w| {
                        actions::message(w, player, "Nothing interesting happens")
                    });
                    return Ok(false);
                }
            }
            TriggerKind::SpellInv => {
                let item_id = t.int(1)?;
                // EnchantDragonstoneJewellery takes the fifth enchantment of a dragonstone ring or crown on a tab
                // world (EnchantDragonstoneJewellery.java:15-17).
                if world.config.custom.want_equipment_tab
                    && (item_id == DRAGONSTONE_RING || item_id == DRAGONSTONE_CROWN)
                    && t.text(2) == Some("ENCHANT_LVL5_AMULET")
                {
                    return NoContent.dispatch(world, t);
                }
                // Default.onSpellInv does nothing (Default.java:314-316).
                nothing(world, player, "Default.onSpellInv");
                return Ok(false);
            }
            TriggerKind::SpellPlayer => {
                // MagePlayer blocks only in PK mode (MagePlayer.java, AttackPlayer.java:11-28).
                if world.config.retro.uses_pk_mode {
                    return NoContent.dispatch(world, t);
                }
                // Default.onSpellPlayer does nothing (Default.java:324-326).
                nothing(world, player, "Default.onSpellPlayer");
                return Ok(false);
            }
            TriggerKind::SpellLoc => {
                // LegendsQuestDarkMetalGate takes its gate (LegendsQuestDarkMetalGate.java).
                if world.scenery_changes.get(t.object(0)?).id() == DARK_METAL_GATE {
                    return NoContent.dispatch(world, t);
                }
                // Default.onSpellLoc does nothing (Default.java:344-346).
                nothing(world, player, "Default.onSpellLoc");
                return Ok(false);
            }
            TriggerKind::UsePlayer => {
                if !USE_PLAYER_BLOCKED.contains(&t.item(1)?.id()) {
                    // Default.onUsePlayer (Default.java:192-194).
                    queue(world, player, "Default.onUsePlayer", Vec::new(), move |w| {
                        actions::message(w, player, "Nothing interesting happens")
                    });
                    return Ok(false);
                }
            }
            TriggerKind::OpInv if t.item(1)?.id() == SLEEPING_BAG => {
                // Sleeping is the one OpInvTrigger plugin that blocks the bag (Sleeping.java:47-50); what it runs is
                // core (Sleeping.java:39-45), so it stands in here until the content takes OpInv.
                queue(world, player, "Sleeping.onOpInv", Vec::new(), move |w| {
                    crate::player::sleep::enter_sleep(w, player)?;
                    crate::player::sleep::start_sleep_event(w, player, false)
                });
                return Ok(true);
            }
            _ => {}
        }
        NoContent.dispatch(world, t)
    }
}

/// `Default.onAttackPlayer` (Default.java:223-240): Kolodion guards the Mage Arena's floor.
fn on_attack_player(world: &mut GameWorld, player: PlayerId, victim: PlayerId) -> Result<(), Fault> {
    let v = world.player(victim);
    if v.in_bounds(220, 107, 224, 111) {
        let (vx, vy) = (v.mob.x, v.mob.y);
        let sent = actions::message(world, player, "Here kolodion protects all from your attack");
        world.player_mut(player).mob.face(vx, vy);
        return sent;
    }
    if world.config.retro.uses_pk_mode {
        return Err(not_built::unreachable(
            "PK mode's bank and guard tests (AttackPlayer.attackPrevented) are content's, which every jar ships and \
             which takes this trigger",
        ));
    }
    crate::combat::start_combat(world, MobRef::Player(player), MobRef::Player(victim))
}

fn take_blocked(id: i32, x: i32, y: i32) -> bool {
    TAKE_BLOCKED.contains(&id) || TAKE_BLOCKED_AT.contains(&[id, x, y])
}

/// CombatOdyssey blocks a kill of its current task's NPCs, a task the player's cache names
/// (CombatOdyssey.java:320-326, :836-847).
fn kill_blocked(world: &GameWorld, p: PlayerId, npc: i32) -> bool {
    if world.config.custom.want_combat_odyssey && world.player(p).cache.contains_key("combat_odyssey") {
        return true;
    }
    KILL_BLOCKED.contains(&npc)
}

/// CombatInstructor blocks for a player on the tutorial (CombatInstructor.java:122-132).
fn attack_blocked(world: &GameWorld, p: PlayerId, npc: i32) -> bool {
    world.player(p).cache.contains_key("tutorial") || ATTACK_BLOCKED.contains(&npc)
}
