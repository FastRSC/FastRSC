//! Melee combat: `Mob.startCombat` (Mob.java:726-822), the `CombatEvent` that swings its rounds in the event phase
//! (event/rsc/impl/combat/CombatEvent.java), the damage and its update, and the reset; ranged damage and
//! projectiles ([`projectiles`]).

pub mod dragon_breath;
pub mod formula;
pub mod gear;
pub mod npc_ranging;
pub mod npc_retreats;
pub mod osrs_formula;
pub mod poison;
pub mod projectiles;
pub mod scripts;

use crate::action::{actions, movement};
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::{Fault, Kind};
use crate::model::npc::Interaction;
use crate::model::player::CacheValue;
use crate::model::{CombatState, GameWorld, MobRef, NpcId, PlayerId};
use crate::npc::{npc_ai, npc_death};
use crate::player::{experience, skulls, walking};
use crate::rng::{StreamId, purpose};
use crate::view;

pub const ATTACK: usize = 0;
pub const DEFENSE: usize = 1;
pub const STRENGTH: usize = 2;
pub const HITS: usize = 3;
pub const RANGED: usize = 4;
/// `Skill.PRAYER` on a world with one prayer skill.
pub const PRAYER: usize = 5;
/// `Skills.CONTROLLED_MODE` and the rest (constants/Skills.java:22).
const CONTROLLED_MODE: i32 = 0;
const AGGRESSIVE_MODE: i32 = 1;
const ACCURATE_MODE: i32 = 2;
const DEFENSIVE_MODE: i32 = 3;
/// `NpcId.DRAGON`, `KING_BLACK_DRAGON`; `ItemId.ANTI_DRAGON_BREATH_SHIELD`.
const DRAGON: i32 = 196;
const KING_BLACK_DRAGON: i32 = 477;
const ANTI_DRAGON_BREATH_SHIELD: i32 = 420;
/// `Prayers.PARALYZE_MONSTER`.
const PARALYZE_MONSTER: usize = 12;
/// `ItemId.RING_OF_RECOIL`, `RING_OF_LIFE`.
pub const RING_OF_RECOIL: i32 = 1314;
const RING_OF_LIFE: i32 = 1317;
/// `Constants.GLORY_TELEPORT_LIMIT`.
const GLORY_TELEPORT_LIMIT: i32 = 30;
pub const ATTACK_CAPE: i32 = 1374;
pub const STRENGTH_CAPE: i32 = 1381;
pub const DEFENSE_CAPE: i32 = 1519;
/// `Constants.ARMOR_NPCS` and `UNDEAD_NPCS` (Constants.java:65-69), the first's typo included.
const ARMOR_NPCS: [i32; 9] = [66, 102, 189, 277, 322, 401324, 323, 632, 633];
const UNDEAD_NPCS: [i32; 19] = [15, 53, 80, 178, 664, 41, 52, 68, 180, 214, 319, 40, 45, 46, 50, 179, 195, 516, 542];

/// A combat event's two mobs, kept while either still has the event as its `combatEvent`; the fight holds both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fight {
    pub attacker: MobRef,
    pub defender: MobRef,
}

/// A combat stream: a player's under the bare purpose, an NPC's under `purpose@npc` (rng-streams §3).
pub fn stream(world: &mut GameWorld, purpose: &purpose::Combat, m: MobRef) -> StreamId {
    match m {
        MobRef::Player(p) => {
            let hash = world.player(p).username_hash;
            world.streams.stream(purpose.player, hash)
        }
        MobRef::Npc(n) => {
            let index = i64::from(world.npc(n).index);
            world.streams.stream(purpose.npc, index)
        }
    }
}

/// `SkillCapes.shouldActivate` (SkillCapes.java:27-59): on custom-sprite worlds without OpenPK points, worn, one
/// U[1,99] roll on the cape's stream (SkillCapes.java:249-251), at most `chance`.
pub fn cape(
    world: &mut GameWorld,
    p: PlayerId,
    cape_id: i32,
    purpose: &'static str,
    chance: i32,
) -> Result<bool, Fault> {
    if !cape_worn(world, p, cape_id) {
        return Ok(false);
    }
    Ok(wearer_roll(world, p, purpose) <= chance)
}

/// `SkillCapes.shouldActivate`'s gate (SkillCapes.java:9-16, :27-34, :62-69): a custom-sprite world without OpenPK
/// points, the cape worn.
pub fn cape_worn(world: &GameWorld, p: PlayerId, cape_id: i32) -> bool {
    world.config.custom.want_custom_sprites
        && !world.config.custom.want_openpk_points
        && gear::equipped(world, p, cape_id)
}

/// `SkillCapes.rand1to100` and `EnchantedCrowns.rand1to100` (SkillCapes.java:249-251, EnchantedCrowns.java:194-196): one
/// U[1,99] roll on the wearer's stream of the cape or crown.
pub fn wearer_roll(world: &mut GameWorld, p: PlayerId, purpose: &'static str) -> i32 {
    let hash = world.player(p).username_hash;
    let s = world.streams.stream(purpose, hash);
    (world.streams.next_double(s) * 99.0) as i32 + 1
}

/// `Mob.resetRange` of either.
pub fn reset_range(world: &mut GameWorld, m: MobRef) {
    match m {
        MobRef::Player(p) => world.reset_range_player(p),
        MobRef::Npc(n) => world.reset_range_npc(n),
    }
}

/// `Combat.Deaths.killed`: `killedBy` on the dead mob; a player's by the world's own death, if it has one.
pub fn kill(world: &mut GameWorld, killed: MobRef, killer: Option<MobRef>) -> Result<(), Fault> {
    match killed {
        MobRef::Npc(n) => npc_death::killed_by(world, n, killer),
        MobRef::Player(p) => match world.deaths.player.clone() {
            Some(death) => death(world, p, killer),
            None => crate::player::death::killed_by(world, p, killer),
        },
    }
}

/// `Mob.damage` for a player (Mob.java:910-926): hits down, SEND_STAT from the level's change and again after it,
/// the damage shown. Hits run out kill the player, whose hits are left as they were for the death to restore; the
/// damage is still shown, past the death's flag reset.
pub fn damage_player(world: &mut GameWorld, p: PlayerId, damage: i32) -> Result<(), Fault> {
    let player = world.player(p);
    let new_hp = player.level[HITS].wrapping_sub(damage);
    if new_hp <= 0 {
        let opponent = player.mob.opponent;
        kill(world, MobRef::Player(p), opponent)?;
    } else {
        experience::set_level(world, p, HITS, new_hp, true)?;
    }
    experience::send_one_stat(world, p, HITS)?;
    world.player_mut(p).mob.damage_update = damage;
    Ok(())
}

/// `Mob.damage` for an NPC (Mob.java:910-926): hits down, or a death with its hits left as they were.
pub fn damage_npc(world: &mut GameWorld, n: NpcId, damage: i32) -> Result<(), Fault> {
    let npc = world.npc(n);
    let new_hp = npc.level[HITS].wrapping_sub(damage);
    if new_hp <= 0 {
        let opponent = npc.mob.opponent;
        kill(world, MobRef::Npc(n), opponent)?;
    } else {
        world.npc_mut(n).level[HITS] = new_hp;
    }
    world.npc_mut(n).mob.damage_update = damage;
    Ok(())
}

/// The breath of the dragon and the King Black Dragon at a player who shoots or casts at them
/// (`RangeUtils.applyDragonFireBreath`, RangeUtils.java:156-183; SpellHandler.java:1431-1456): a fifth of the hits
/// left, a tenth or a twenty-fifth behind the shield; the King Black Dragon also takes ranged levels.
pub fn breathe_at_shooter(world: &mut GameWorld, p: PlayerId, npc: NpcId) -> Result<(), Fault> {
    let id = world.npc(npc).id;
    if id != DRAGON && id != KING_BLACK_DRAGON {
        return Ok(());
    }
    actions::quest_message(world, p, "The dragon breathes fire at you")?;
    let mut percentage = 20;
    let shield = gear::equipped(world, p, ANTI_DRAGON_BREATH_SHIELD);
    if shield {
        percentage = if id == DRAGON { 10 } else { 4 };
        actions::quest_message(world, p, "Your shield prevents some of the damage from the flames")?;
    }
    let hits = world.player(p).level[HITS];
    damage_player(world, p, (f64::from(hits.wrapping_mul(percentage)) / 100.0).floor() as i32)?;
    // a deliberate deviation (design §2, U229): the levels Jagex's breath lowers here, each by a share of its current
    // level rounded down, as the recordings show: at the King Black Dragon, without the shield defence, attack and
    // strength by 2% and ranged by half, behind it prayer by 96% and ranged by 30%; at Elvarg behind it prayer by 80%.
    if id == KING_BLACK_DRAGON {
        if !shield {
            for stat in [DEFENSE, ATTACK, STRENGTH] {
                dragon_breath::lower(world, p, stat, 2)?;
            }
        } else {
            dragon_breath::lower(world, p, PRAYER, 96)?;
        }
        dragon_breath::lower(world, p, RANGED, if shield { 30 } else { 50 })?;
    } else if shield {
        dragon_breath::lower(world, p, PRAYER, 80)?;
    }
    Ok(())
}

/// `Formulae.getLevelsToReduceAttackKBD` (Formulae.java:620-646): the King Black Dragon's drain, on the ranged
/// levels.
pub fn levels_to_reduce_attack_kbd(world: &GameWorld, p: PlayerId) -> Result<i32, Fault> {
    let player = world.player(p);
    let curr = player.level[RANGED];
    let max = player.max_level[RANGED];
    if max == 0 {
        return Err(Fault::new(Kind::Runtime, "java.lang.ArithmeticException", Some("/ by zero".to_string())));
    }
    let ratio = curr.wrapping_mul(100).wrapping_div(max);
    if curr <= 3 {
        return Ok(0);
    }
    let share = |part: f64| (f64::from(max) * part) as i32;
    Ok(if ratio >= 81 {
        share(0.3)
    } else if ratio >= 61 {
        share(0.2)
    } else if ratio >= 41 {
        share(0.15)
    } else if ratio >= 31 {
        share(0.1)
    } else if ratio >= 21 {
        share(0.075)
    } else if ratio >= 16 {
        share(0.05)
    } else if ratio >= 11 {
        share(0.025)
    } else {
        1
    })
}

pub fn hits(world: &GameWorld, m: MobRef) -> i32 {
    level(world, m, HITS)
}

pub fn level(world: &GameWorld, m: MobRef, skill: usize) -> i32 {
    match m {
        MobRef::Player(p) => world.player(p).level[skill],
        MobRef::Npc(n) => world.npc(n).level[skill],
    }
}

pub fn subtract_hits(world: &mut GameWorld, m: MobRef, amount: i32) {
    let level = match m {
        MobRef::Player(p) => &mut world.player_mut(p).level,
        MobRef::Npc(n) => &mut world.npc_mut(n).level,
    };
    level[HITS] = 0.max(level[HITS].wrapping_sub(amount));
}

/// The fight's entry gone, its event and its mobs let go, once neither mob has the event.
fn forget_fight(world: &mut GameWorld, e: EventId) {
    let Some(f) = world.fights.get(&e).copied() else { return };
    if world.mob(f.attacker).combat_event != Some(e) && world.mob(f.defender).combat_event != Some(e) {
        world.fights.remove(&e);
        world.events.release(e);
        world.release_mob(Some(f.attacker));
        world.release_mob(Some(f.defender));
    }
}

/// `Mob.combatEvent` set.
fn set_combat_event(world: &mut GameWorld, m: MobRef, e: Option<EventId>) {
    let old = std::mem::replace(&mut world.mob_mut(m).combat_event, e);
    if let Some(old) = old
        && Some(old) != e
    {
        forget_fight(world, old);
    }
}

/// `Mob.resetCombatEvent` (Mob.java:824-828).
pub fn reset_combat_event(world: &mut GameWorld, m: MobRef) -> Result<(), Fault> {
    let Some(e) = world.mob(m).combat_event else { return Ok(()) };
    let Some(f) = world.fights.get(&e).copied() else { return Ok(()) };
    reset_combat(world, e, f)
}

/// `CombatEvent.resetCombat` (CombatEvent.java:311-364).
pub fn reset_combat(world: &mut GameWorld, e: EventId, f: Fight) -> Result<(), Fault> {
    let running = world.events.running(e);
    for m in [f.defender, f.attacker] {
        if running && let MobRef::Player(p) = m {
            actions::reset_all(world, p)?;
        }
        world.set_opponent(m, None);
        set_combat_event(world, m, None);
        let now = world.game_time();
        let mob = world.mob_mut(m);
        mob.hits_made = 0;
        if running {
            mob.set_sprite(4);
            mob.combat_timer = now;
            mob.face(mob.x, mob.y - 1);
        } else if mob.sprite > 7 {
            mob.set_sprite(4);
            mob.face(mob.x, mob.y - 1);
        }
    }
    world.stop_event(e);
    Ok(())
}

/// A new combat event of `f`, its constructor run, the event of both mobs and in the store.
fn begin(world: &mut GameWorld, f: Fight) -> Result<(), Fault> {
    let body = CombatEvent::new(world, f)?;
    let e = world.events.make(GameEvent::new(None, "CombatEvent", Dedup::OnePerMob, 0, Box::new(body)));
    world.fights.insert(e, f);
    world.hold_mob(Some(f.attacker));
    world.hold_mob(Some(f.defender));
    set_combat_event(world, f.attacker, Some(e));
    set_combat_event(world, f.defender, Some(e));
    world.add_made_event(e);
    Ok(())
}

/// `Mob.startCombat` (Mob.java:726-822). The under-attack maps only feed plugins, so they are not kept.
pub fn start_combat(world: &mut GameWorld, attacker: MobRef, victim: MobRef) -> Result<(), Fault> {
    if world.mob(attacker).in_combat() || world.mob(victim).in_combat() {
        return Ok(());
    }
    if let MobRef::Player(p) = attacker {
        actions::reset_all(world, p)?;
    }
    movement::reset_path(world, attacker)?;
    movement::reset_path(world, victim)?;
    // Mob.java:745-748: an NPC's ranging stops too; a player's stops with its resetAll.
    if let MobRef::Npc(n) = attacker {
        world.reset_range_npc(n);
    }
    if let MobRef::Npc(n) = victim {
        world.reset_range_npc(n);
    }
    let (victim_sprite, our_sprite) = if attacker.is_player() { (8, 9) } else { (9, 8) };
    let now = world.game_time();
    world.mob_mut(victim).set_sprite(victim_sprite);
    world.set_opponent(victim, Some(attacker));
    world.mob_mut(victim).combat_timer = now;
    if let MobRef::Player(pv) = victim {
        if let MobRef::Player(pa) = attacker {
            skulls::set_skulled_on(world, pa, pv)?;
        }
        actions::reset_all(world, pv)?;
        if world.player(pv).sleeping {
            // Mob.java:771-774: woken, its fatigue left as it was, and told so again.
            crate::player::sleep::wake_up(world, pv, false, false)?;
            let fatigue = world.player(pv).fatigue;
            actions::send(world, pv, crate::protocol::outbound::Fatigue { server_fatigue: fatigue })?;
        }
    }
    let (vx, vy) = (world.mob(victim).x, world.mob(victim).y);
    movement::set_location(world, attacker, vx, vy)?;
    world.mob_mut(attacker).set_sprite(our_sprite);
    world.set_opponent(attacker, Some(victim));
    world.mob_mut(attacker).combat_timer = world.game_time();
    if let (MobRef::Player(pv), MobRef::Npc(n)) = (victim, attacker) {
        actions::set_interactions(world, n, pv, Interaction::NpcAttack);
    }
    begin(world, Fight { attacker, defender: victim })?;
    if let MobRef::Player(pv) = victim {
        actions::message(world, pv, "You are under attack!")?;
        actions::sound(world, pv, "underattack")?;
    }
    Ok(())
}

/// The duel's fight (PlayerDuelHandler.java:298-304): both duels active, then a combat event with no `startCombat`,
/// whose sprites, opponents and timers the duel has set.
pub fn start_duel_fight(world: &mut GameWorld, attacker: PlayerId, opponent: PlayerId) -> Result<(), Fault> {
    world.player_mut(attacker).duel.active = true;
    world.player_mut(opponent).duel.active = true;
    begin(world, Fight { attacker: MobRef::Player(attacker), defender: MobRef::Player(opponent) })
}

/// `CombatEvent`: an event of no mob's, so it runs in the event phase, every combat its own.
struct CombatEvent {
    fight: Fight,
    round_number: i32,
    force_two_tick_rounds: bool,
}

impl CombatEvent {
    /// `CombatEvent(world, attacker, defender)` (CombatEvent.java:32-83).
    fn new(world: &mut GameWorld, fight: Fight) -> Result<CombatEvent, Fault> {
        let Fight { attacker, defender } = fight;
        world.mob_mut(attacker).ran_away_timer = 0;
        world.mob_mut(defender).ran_away_timer = 0;
        let mut force_two_tick_rounds = !attacker.is_player() && defender.is_player();
        if let (MobRef::Player(a), MobRef::Player(d)) = (attacker, defender) {
            // A duel is always 2-2; else the PID order decides (CombatEvent.java:43-73).
            let duel = &world.player(a).duel;
            let dueling = duel.dueling(duel.recipient.map(|r| &world.player(r).duel));
            force_two_tick_rounds = dueling || attacker_first_in_pid(world, a, d);
        }
        scripts::on_start(world, attacker, defender)?;
        if let MobRef::Npc(n) = attacker {
            world.npc_mut(n).executed_aggro_script = false;
        } else if let MobRef::Npc(n) = defender {
            world.npc_mut(n).executed_aggro_script = false;
        }
        Ok(CombatEvent { fight, round_number: 0, force_two_tick_rounds })
    }

    /// `combatCanContinue` (CombatEvent.java:366-377).
    fn combat_can_continue(&self, world: &GameWorld, id: EventId) -> bool {
        let Fight { attacker, defender } = self.fight;
        let (a, d) = (world.mob(attacker), world.mob(defender));
        let removed = a.removed || d.removed;
        let on_tile = a.x == d.x && a.y == d.y;
        let running = world.events.running(id);
        if !defender.is_player() && !attacker.is_player() {
            return !removed && on_tile && running;
        }
        let in_world = |m: MobRef| matches!(m, MobRef::Player(p) if world.player(p).logged_in);
        let coming_back = |m: MobRef| matches!(m, MobRef::Npc(n) if world.npc(n).respawning);
        let logged_in = in_world(attacker) || in_world(defender);
        let respawning = coming_back(attacker) || coming_back(defender);
        logged_in && !removed && !respawning && on_tile && running
    }

    /// The ring of recoil (CombatEvent.java:191-211): a tenth of the round's damage, plus one for a hit, back on the
    /// hitter; its "ringofrecoil" cache key counts what it has sent, and the ring shatters at
    /// `ring_of_recoil_limit`, sending only what is left of it.
    fn recoil(&self, world: &mut GameWorld, p: PlayerId, hitter: MobRef, damage: i32) -> Result<(), Fault> {
        let Some(reflected) = recoil_share(world, p, damage)? else { return Ok(()) };
        inflict_damage(world, MobRef::Player(p), hitter, reflected, self.round_number)
    }
}

/// What a ring of recoil sends back of `damage`, its count kept and the ring shattered at its limit; none for no
/// damage to send (CombatEvent.java:191-211, ProjectileEvent.java:77-96).
pub(crate) fn recoil_share(world: &mut GameWorld, p: PlayerId, damage: i32) -> Result<Option<i32>, Fault> {
    let mut reflected = damage / 10 + i32::from(damage > 0);
    if reflected == 0 {
        return Ok(None);
    }
    let limit = world.config.game.ring_of_recoil_limit;
    if world.player(p).cache.contains_key("ringofrecoil") {
        let sent = world.player(p).cache_int("ringofrecoil", 0);
        if limit.wrapping_sub(sent) <= reflected {
            reflected = limit.wrapping_sub(sent);
            world.player_mut(p).cache.remove("ringofrecoil");
            shatter(world, p, RING_OF_RECOIL)?;
        } else {
            world.player_mut(p).cache.put("ringofrecoil", CacheValue::Int(sent.wrapping_add(reflected)));
        }
    } else {
        world.player_mut(p).cache.put("ringofrecoil", CacheValue::Int(reflected));
        actions::message(world, p, "You start a new ring of recoil")?;
    }
    Ok(Some(reflected))
}

/// Rounds go 2-2 when the attacker comes first in the order players are processed (CombatEvent.java:47-73).
fn attacker_first_in_pid(world: &GameWorld, a: PlayerId, d: PlayerId) -> bool {
    let first = |index: i32| match world.roster.slot(index) {
        Some(p) if p == a => Some(true),
        Some(p) if p == d => Some(false),
        _ => None,
    };
    if world.shuffle_pid_order {
        return world.pid.order().iter().find_map(|&pid| first(pid)).unwrap_or(false);
    }
    (0..2000).find_map(first).unwrap_or(false)
}

impl Body for CombatEvent {
    /// `CombatEvent.run` (CombatEvent.java:141-214): the attacker swings on even rounds, then three ticks pass; the
    /// defender on odd ones, then one; two each when an NPC attacks a player.
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let Fight { attacker, defender } = self.fight;
        let even = self.round_number % 2 == 0;
        self.round_number = self.round_number.wrapping_add(1);
        let (hitter, target, mut delay) = if even { (attacker, defender, 3) } else { (defender, attacker, 1) };
        if self.force_two_tick_rounds {
            delay = 2;
        }
        world.events.set_delay_ticks(id, delay);
        if !self.combat_can_continue(world, id) {
            world.mob_mut(hitter).combat_state = CombatState::Error;
            world.mob_mut(target).combat_state = CombatState::Error;
            return reset_combat(world, id, self.fight);
        }
        // The poison test draws last in its chain, so only a player hitter with a poisoned weapon draws.
        if let MobRef::Player(p) = hitter
            && world.config.custom.want_poison_npcs
            && scripts::poisoned_weapon(world, p)
            && world.current_poison_power(world.mob(target)) < 10
        {
            let s = stream(world, &purpose::POISON_PROC, hitter);
            if 1 + world.streams.next_int_below(s, 50)? == 1 {
                world.mob_mut(target).poison_damage = 60;
                poison::start(world, target);
                let MobRef::Npc(tn) = target else {
                    // The cast to Npc for the line throws after the poison is on, and GameTickEvent.call stops the
                    // combat event with nothing reset (CombatEvent.java:170-174, GameTickEvent.java:57-65).
                    return Err(Fault::new(
                        Kind::Runtime,
                        "java.lang.ClassCastException",
                        Some("a Player is not an Npc (CombatEvent.java:173)".to_string()),
                    ));
                };
                let name = npc_name(world, tn);
                actions::message(world, p, &format!("@gr3@You @gr2@have @gr1@poisioned @gr2@the {name}!"))?;
            }
        }
        if let MobRef::Npc(n) = hitter
            && npc_retreats::should_retreat(world, n)
            && world.mob(target).hits_made >= 3
        {
            return npc_ai::retreat(world, n);
        }
        // CombatEvent.java:183-188.
        let damage = if world.config.game.osrs_combat_melee {
            osrs_formula::melee_damage(world, hitter, target)?
        } else {
            formula::do_melee_damage(world, hitter, target)?
        };
        inflict_damage(world, hitter, target, damage, self.round_number)?;
        if let MobRef::Player(pt) = target
            && gear::equipped(world, pt, RING_OF_RECOIL)
        {
            self.recoil(world, pt, hitter, damage)?;
        }
        Ok(())
    }
}

/// The NPC's definition's name, an empty one for none.
pub fn npc_name(world: &GameWorld, n: NpcId) -> String {
    world.npc_def(n).name.clone().unwrap_or_default()
}

/// `Party.sendParty` (Party.java:175-182), for a player in a party: the list to every member still attached.
pub fn party_update(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    crate::player::parties::update(world, p)
}

/// `Combat.shatter`: `CarriedItems.shatter` (CarriedItems.java:67-86) unless the world was given another.
pub fn shatter(world: &mut GameWorld, p: PlayerId, id: i32) -> Result<(), Fault> {
    match world.shatter.clone() {
        Some(shatter) => shatter(world, p, id),
        None => crate::player::crowns::shatter(world, p, id),
    }
}

/// `CombatEvent.inflictDamage` (CombatEvent.java:225-286).
fn inflict_damage(
    world: &mut GameWorld,
    hitter: MobRef,
    target: MobRef,
    mut damage: i32,
    round: i32,
) -> Result<(), Fault> {
    hit_debug(world, hitter, target, damage, round)?;
    let made = &mut world.mob_mut(hitter).hits_made;
    *made = made.wrapping_add(1);
    if let MobRef::Player(tp) = target {
        scripts::side_effects(world, hitter, target)?;
        if !hitter.is_player() {
            if prayer(world, tp, PARALYZE_MONSTER) {
                return Ok(());
            }
            scripts::on_hit(world, hitter, target)?;
        }
    }
    let last_hits = hits(world, target);
    subtract_hits(world, target, damage);
    world.mob_mut(target).damage_update = damage;
    // The clamp to the hits the NPC had reaches the sounds below too (CombatEvent.java:249-253).
    if let (MobRef::Npc(n), MobRef::Player(hp)) = (target, hitter) {
        damage = damage.min(last_hits);
        let hash = world.player(hp).username_hash;
        world.npc_mut(n).add_combat_damage(hash, damage);
    }
    // The sound, then the party (CombatEvent.java:256-264).
    if let MobRef::Player(tp) = target {
        actions::sound(world, tp, combat_sound(world, hitter, damage > 0))?;
        party_update(world, tp)?;
    }
    if let MobRef::Player(hp) = hitter {
        actions::sound(world, hp, combat_sound(world, target, damage > 0))?;
        party_update(world, hp)?;
    }
    if hits(world, target) > 0 {
        let ring_of_life = match target {
            MobRef::Player(tp) if !world.player(tp).duel.active => check_ring_of_life(world, tp, hitter)?,
            _ => false,
        };
        if !target.is_player() || ring_of_life {
            scripts::on_hit(world, hitter, target)?;
        }
        Ok(())
    } else {
        on_death(world, target, hitter)
    }
}

/// `Player.checkRingOfLife` (Player.java:3887-3907): worn out of the wilderness or up to level 30 of it, at a tenth
/// of the hits or under, both fights and shootings ended, the wearer at the respawn point and the ring shattered.
pub fn check_ring_of_life(world: &mut GameWorld, p: PlayerId, hitter: MobRef) -> Result<bool, Fault> {
    if !gear::equipped(world, p, RING_OF_LIFE) {
        return Ok(false);
    }
    let player = world.player(p);
    let wild = npc_ai::wilderness_level(player.mob.x, player.mob.y);
    if wild > GLORY_TELEPORT_LIMIT {
        return Ok(false);
    }
    if player.level[HITS] as f32 / player.max_level[HITS] as f32 > 0.1_f32 {
        return Ok(false);
    }
    // Each fight is reset whatever its mobs' sprites: one turned away by a use on it is out of inCombat with its
    // fight still running (Player.java:3892-3896, Mob.java:824-828).
    reset_combat_event(world, MobRef::Player(p))?;
    world.reset_range_player(p);
    actions::reset_all(world, p)?;
    reset_combat_event(world, hitter)?;
    reset_range(world, hitter);
    if let MobRef::Player(hp) = hitter {
        actions::reset_all(world, hp)?;
    }
    // Player.teleport(x, y, false): out of combat by now (Player.java:2932-2950).
    let (x, y) = (world.config.custom.respawn_location_x, world.config.custom.respawn_location_y);
    walking::morph_walk(world, p, x, y)?;
    let now = world.game_time();
    let player = world.player_mut(p);
    player.appearance_changed = true;
    player.mob.teleporting = true;
    player.last_moved = now;
    player.warned_to_move = false;
    player.mob.x = x;
    player.mob.y = y;
    world.regions.moved_player(&mut world.players, p);
    actions::reset_path(world, p)?;
    crate::login::world_entry::send_world_info(world, p)?;
    actions::message(world, p, "Your ring of Life shines brightly")?;
    shatter(world, p, RING_OF_LIFE)?;
    Ok(true)
}

/// `CombatEvent.onDeath` (CombatEvent.java:85-139).
fn on_death(world: &mut GameWorld, killed: MobRef, killer: MobRef) -> Result<(), Fault> {
    world.mob_mut(killed).combat_state = CombatState::Lost;
    world.mob_mut(killer).combat_state = CombatState::Won;
    if let (MobRef::Player(dead), MobRef::Player(pk)) = (killed, killer) {
        // Formulae.combatExperience of a player: its combat level plus ten (Formulae.java:236-242), by style.
        let mut dist = [0; HITS + 1];
        let exp = view::player_combat_level(world, dead)?.wrapping_add(10);
        match world.player(pk).combat_style {
            CONTROLLED_MODE => {
                dist[ATTACK] = 1;
                dist[DEFENSE] = 1;
                dist[STRENGTH] = 1;
            }
            AGGRESSIVE_MODE => dist[STRENGTH] = 3,
            ACCURATE_MODE => dist[ATTACK] = 3,
            DEFENSIVE_MODE => dist[DEFENSE] = 3,
            _ => {}
        }
        dist[HITS] = 1;
        experience::award_split(world, pk, &dist, exp, true)?;
    }
    world.mob_mut(killer).kill_type = 0;
    kill(world, killed, Some(killer))?;
    if let MobRef::Player(pk) = killer {
        party_update(world, pk)?;
    }
    Ok(())
}

pub(crate) fn prayer(world: &GameWorld, p: PlayerId, id: usize) -> bool {
    world.player(p).prayers.get(id).copied().unwrap_or(false)
}

/// `CombatEvent.sendSound` (CombatEvent.java:288-301): armoured NPCs and players clank, the undead rattle.
fn combat_sound(world: &GameWorld, other: MobRef, damaged: bool) -> &'static str {
    let kind = match other {
        MobRef::Npc(n) => {
            let id = world.npc(n).id;
            if ARMOR_NPCS.contains(&id) {
                2
            } else if UNDEAD_NPCS.contains(&id) {
                3
            } else {
                1
            }
        }
        MobRef::Player(_) => 2,
    };
    match (kind, damaged) {
        (1, false) => "combat1a",
        (1, true) => "combat1b",
        (2, false) => "combat2a",
        (2, true) => "combat2b",
        (_, false) => "combat3a",
        (_, true) => "combat3b",
    }
}

/// The reference's hit-debug line (reference CombatEvent.java:308-360): in an embedded server, to each player in the
/// round whose cache holds `hit_debug`, the formula's inputs as read.
fn hit_debug(world: &mut GameWorld, hitter: MobRef, target: MobRef, damage: i32, round: i32) -> Result<(), Fault> {
    emit_hit_debug(world, hitter, target, damage, true, round)?;
    emit_hit_debug(world, target, hitter, damage, false, round)
}

/// The reference's cast-debug line (reference SpellHandler.java:1815-1845): in an embedded server, to a caster whose
/// cache holds `hit_debug`, a damage spell's tick, name, weapon and damage as it takes its runes.
pub fn cast_debug(world: &mut GameWorld, p: PlayerId, spell: &str, damage: i32, target: MobRef) -> Result<(), Fault> {
    if !world.hit_debug || !world.player(p).cache.contains_key("hit_debug") {
        return Ok(());
    }
    let opp = match target {
        MobRef::Npc(n) => world.npc(n).id.to_string(),
        MobRef::Player(_) => "p".to_string(),
    };
    let line = format!(
        "castdebug {{\"tick\":{},\"spell\":\"{spell}\",\"weapon\":{},\"dmg\":{damage},\"opp\":\"{opp}\"}}",
        world.tick(),
        gear::weapon(world, p)?
    );
    actions::message(world, p, &line)
}

fn emit_hit_debug(
    world: &mut GameWorld,
    subject: MobRef,
    other: MobRef,
    damage: i32,
    subject_is_hitter: bool,
    round: i32,
) -> Result<(), Fault> {
    let MobRef::Player(p) = subject else { return Ok(()) };
    if !world.hit_debug || !world.player(p).cache.contains_key("hit_debug") {
        return Ok(());
    }
    let weapon = gear::weapon(world, p)?;
    let prayers: Vec<String> = (0..14).filter(|&id| prayer(world, p, id)).map(|id| id.to_string()).collect();
    let negated = !subject_is_hitter && !other.is_player() && prayer(world, p, PARALYZE_MONSTER);
    let opp = match other {
        MobRef::Npc(n) => world.npc(n).id.to_string(),
        MobRef::Player(o) => format!("p:{}", world.player(o).username),
    };
    let pts = gear::points(world, p)?;
    let line = format!(
        "hitdebug {{\"role\":\"{}\",\"tick\":{},\"round\":{round},\"dmg\":{damage},\"style\":{},\"weapon\":{weapon},\
         \"aim\":{},\"power\":{},\"prayers\":[{}],\"negated\":{negated},\"opp\":\"{opp}\"}}",
        if subject_is_hitter { "attacker" } else { "defender" },
        world.tick(),
        world.player(p).combat_style,
        pts[0],
        pts[1],
        prayers.join(","),
    );
    actions::message(world, p, &line)
}

/// A Rowdy Guard's line alone, `Rowdy.executeScript`'s message without its yell (Rowdy.java:21-22; U231).
pub fn rowdy_spotted(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    scripts::rowdy_spotted(world, p)
}

/// The aggro scripts `new AggroEvent` runs in its constructor (AggroEvent.java:13-19).
pub fn aggro_scripts(world: &mut GameWorld, n: NpcId, victim: MobRef) -> Result<(), Fault> {
    scripts::on_aggro(world, n, victim)
}

/// The tick's combat vacuum for one NPC (Server.java:741-756): a fight whose event has stopped under it
/// with an opponent still set is its death if its hits are gone, then the fight's reset.
pub fn vacuum(world: &mut GameWorld, n: NpcId) -> Result<(), Fault> {
    let m = &world.npc(n).mob;
    if let Some(event) = m.combat_event
        && !world.events.running(event)
        && let Some(opponent) = m.opponent
    {
        if world.npc(n).level[HITS] <= 0 {
            npc_death::killed_by(world, n, Some(opponent))?;
        }
        reset_combat_event(world, MobRef::Npc(n))?;
    }
    Ok(())
}
