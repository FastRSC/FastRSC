//! The events a player carries while online, and the timeouts its update checks. `setLoggedIn` starts the prayer
//! drain and the stat restoration as the login is answered, before the join (reference Player.java:2077-2092,
//! LoginRequest.java:139-140), so they run from the join tick on; the logout save's success stops them all
//! (reference PlayerSaveRequest.java:63-65).

use super::items;
use super::player_stat_restore::PlayerStatRestore;
use super::walking;
use crate::content::{Trigger, TriggerKind};
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::{Fault, Kind};
use crate::model::player::player::Force;
use crate::model::player::{CacheValue, ItemRef};
use crate::model::{GameWorld, MobRef, Player, PlayerId};
use crate::protocol::outbound::{Outbound, ServerMessage};
use fastrsc_java::number;

/// The activity time-out: a player with no packet read for this long is asked to leave once any fight ends
/// (GameStateUpdater.java:116-118).
pub const CLIENT_TIMEOUT_MS: i64 = 30_000;
/// The authentic confs' `game_tick` and `idle_timer` (preservation.conf:15, :19), and Jagex's movement counts at
/// them.
const JAGEX_TICK: i32 = 640;
const JAGEX_IDLE_LIMIT: i32 = 300_000;
const JAGEX_WARNING_TICKS: i32 = 500;
const JAGEX_TIME_OUT_TICKS: i32 = 600;
/// On every other world, the time-out a minute after the warning (GameStateUpdater.java:121).
const TIME_OUT_AFTER_WARNING_MS: i32 = 60_000;

/// A world's movement timer as its players meet it: whether a fight's ticks count towards the time-out, and the
/// ticks from the warning to the time-out of a player who does not move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleTimer {
    pub counts_fights: bool,
    pub time_out_ticks: i32,
}

/// The movement timer of a world at `game_tick` ms a tick and an `idle_timer` of `idle_limit` ms.
pub fn idle_timer(game_tick: i32, idle_limit: i32) -> IdleTimer {
    if jagex_count(game_tick, idle_limit) {
        return IdleTimer { counts_fights: false, time_out_ticks: JAGEX_TIME_OUT_TICKS - JAGEX_WARNING_TICKS };
    }
    // Game time moves a tick at a time, so each limit is met on the first tick at or past it.
    let warned = idle_limit.wrapping_add(game_tick).wrapping_sub(1) / game_tick;
    let timed_out =
        idle_limit.wrapping_add(TIME_OUT_AFTER_WARNING_MS).wrapping_add(game_tick).wrapping_sub(1) / game_tick;
    IdleTimer { counts_fights: true, time_out_ticks: timed_out.wrapping_sub(warned) }
}

fn jagex_count(game_tick: i32, idle_limit: i32) -> bool {
    game_tick == JAGEX_TICK && idle_limit == JAGEX_IDLE_LIMIT
}

/// `Player.message`: a game message, type 0.
fn message(world: &mut GameWorld, p: PlayerId, text: impl Into<String>) -> Result<(), Fault> {
    let message = ServerMessage { icon: 0, r#type: 0, message: text.into() };
    world.player_mut(p).send(&Outbound::ServerMessage(message))
}

fn no_such_element(key: &str) -> Fault {
    Fault::new(Kind::Runtime, "java.util.NoSuchElementException", Some(format!("No object found for that key: {key}")))
}

/// `Cache.getInt` (Cache.java:87-102): a missing key or one neither an Integer nor a String throws, a String is
/// parsed.
pub(crate) fn cache_int(p: &Player, key: &str) -> Result<i32, Fault> {
    match p.cache.get(key) {
        None | Some(CacheValue::Null) => Err(no_such_element(key)),
        Some(CacheValue::Str(s)) => number::parse_int(s, 10).map_err(|_| {
            Fault::new(Kind::Runtime, "java.lang.NumberFormatException", Some(number::parse_message(s, 10)))
        }),
        Some(CacheValue::Int(i)) => Ok(*i),
        Some(_) => Err(Fault::illegal_argument(format!("Object found, but not an Integer: {key}"))),
    }
}

/// `Cache.getLong` (Cache.java:148-158).
fn cache_long(p: &Player, key: &str) -> Result<i64, Fault> {
    match p.cache.get(key) {
        None | Some(CacheValue::Null) => Err(no_such_element(key)),
        Some(CacheValue::Long(l)) => Ok(*l),
        Some(_) => Err(Fault::illegal_argument(format!("Object found, but not a Long: {key}"))),
    }
}

/// `Parties.update` (Party.java:175-182): nothing for a player in no party.
fn party_update(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    super::parties::update(world, p)
}

/// `Player.setLoggedIn(true)`.
pub fn logged_in(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let now = world.game_time();
    let player = world.player_mut(p);
    player.current_login = now;
    if player.cache.contains_key("poisoned") {
        let power = cache_int(player, "poisoned")?;
        crate::combat::poison::start(world, MobRef::Player(p));
        crate::combat::poison::set_power(world, MobRef::Player(p), power)?;
    }
    if !world.config.retro.lacks_prayers {
        let player = world.player_mut(p);
        player.prayer_drain = 0;
        let hash = player.username_hash;
        let drain = GameEvent::new(
            Some(MobRef::Player(p)),
            "PrayerDrainEvent",
            Dedup::AllowMultiple,
            1,
            Box::new(PrayerDrain(p)),
        );
        world.add_event(drain.of_player(hash));
    }
    let restore = PlayerStatRestore::start(world, p);
    world.add_event(restore);
    Ok(())
}

/// The reads of [`logged_in`] that throw on what the character holds, made before its login is answered.
pub fn validate_login(p: &Player) -> Result<(), Fault> {
    if p.cache.contains_key("poisoned") {
        cache_int(p, "poisoned")?;
    }
    Ok(())
}

/// The reads of [`registered`] that throw on what the character holds, made before its admission publishes it.
pub fn validate(p: &Player) -> Result<(), Fault> {
    if p.cache.contains_key("skull_remaining") {
        cache_long(p, "skull_remaining")?;
    }
    if p.cache.contains_key("charge_remaining") {
        cache_long(p, "charge_remaining")?;
    }
    Ok(())
}

/// What `World.registerPlayer` starts, before `sendLogin`'s packets (ActionSender.java:2066-2068): a skull or charge
/// carried over, for the time its key saved (World.java:686-694).
pub fn registered(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if world.player(p).cache.contains_key("skull_remaining") {
        let l = cache_long(world.player(p), "skull_remaining")?;
        if l > 0 {
            add_skull(world, p, l)?;
        }
    }
    if world.player(p).cache.contains_key("charge_remaining") {
        let l = cache_long(world.player(p), "charge_remaining")?;
        if l > 0 {
            add_charge(world, p, l);
        }
    }
    Ok(())
}

/// A `DelayedEvent`'s milliseconds, as ticks rounded up (DelayedEvent.java:15-17).
fn delay_ticks(world: &GameWorld, ms: i64) -> i64 {
    i64::from((ms as f64 / f64::from(world.game_tick)).ceil() as i32)
}

/// `Skulls.addSkull` (Player.java:740-761): a skull already worn keeps its event; a new one changes the appearance.
/// The party is told either way, and again as the skull comes off (Player.java:745-750, :756-760).
pub fn add_skull(world: &mut GameWorld, p: PlayerId, time_left_ms: i64) -> Result<(), Fault> {
    if world.player(p).skull_event.is_none() {
        let ticks = delay_ticks(world, time_left_ms);
        let hash = world.player(p).username_hash;
        let event = GameEvent::new(
            Some(MobRef::Player(p)),
            "Player Add Skull",
            Dedup::AllowMultiple,
            ticks,
            Box::new(Skull(p)),
        );
        let id = world.events.make(event.of_player(hash));
        world.player_mut(p).skull_event = Some(id);
        world.add_made_event(id);
        world.player_mut(p).appearance_changed = true;
    }
    party_update(world, p)
}

/// `Skulls.removeSkull` (Player.java:2570-2577): the event stopped, the saved time gone, the appearance changed
/// either way.
pub fn remove_skull(world: &mut GameWorld, p: PlayerId) {
    if let Some(e) = world.player_mut(p).skull_event.take() {
        world.stop_event(e);
        world.events.release(e);
    }
    let player = world.player_mut(p);
    player.cache.remove("skull_remaining");
    player.appearance_changed = true;
}

/// The "Player Add Skull" event, which takes the skull off when it runs.
struct Skull(PlayerId);

impl Body for Skull {
    fn run(&mut self, _id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        remove_skull(world, self.0);
        party_update(world, self.0)
    }
}

/// `Magic.addCharge` (Player.java:772-788): a charge already on restarts its count; a new one is the "Charge Spell
/// Removal" event, which takes the charge and its saved time off when it runs.
pub fn add_charge(world: &mut GameWorld, p: PlayerId, time_left_ms: i64) {
    if let Some(e) = world.player(p).charge_event {
        world.events.reset_countdown(e);
        return;
    }
    let ticks = delay_ticks(world, time_left_ms);
    let hash = world.player(p).username_hash;
    let event = GameEvent::new(
        Some(MobRef::Player(p)),
        "Charge Spell Removal",
        Dedup::AllowMultiple,
        ticks,
        Box::new(Charge(p)),
    );
    let id = world.events.make(event.of_player(hash));
    world.player_mut(p).charge_event = Some(id);
    world.add_made_event(id);
}

struct Charge(PlayerId);

impl Body for Charge {
    /// `removeCharge` (Player.java:764-770).
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        world.stop_event(id);
        let player = world.player_mut(self.0);
        if let Some(e) = player.charge_event.take() {
            world.events.release(e);
        }
        world.player_mut(self.0).cache.remove("charge_remaining");
        message(world, self.0, "@red@Your magic charge fades")
    }
}

/// What the join's "Login Player" event starts after `sendLogin`: the desert heat for a player without elevated
/// privileges where broken mechanics are fixed (LoginRequest.java:148, Player.java:4274-4281).
pub fn joined(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if world.config.game.want_fixed_broken_mechanics && !world.player(p).has_elevated_privileges() {
        let mut heat = DesertHeat { player: p, messaged: false, counter: i32::MIN };
        if world.player(p).cache.contains_key("desert_heat_counter") {
            heat.counter = cache_long(world.player(p), "desert_heat_counter")? as i32;
            world.player_mut(p).cache.remove("desert_heat_counter");
        }
        let hash = world.player(p).username_hash;
        let event = GameEvent::new(Some(MobRef::Player(p)), "DesertHeatEvent", Dedup::OnePerMob, 0, Box::new(heat));
        world.add_event(event.of_player(hash));
    }
    Ok(())
}

/// `DesertHeatEvent` (event/rsc/impl/DesertHeatEvent.java), every tick of the player's own. In the desert a counter
/// from the worn gear's delay counts down, the water carried evaporating as it starts; at zero the heat takes a
/// mouthful from a water skin, or U[1, 10] hits. Out of it, the counter and the thirst line are forgotten. The
/// counter the cache may carry is taken out of it; the save never puts one back, as it looks for the event under an
/// attribute nothing sets (PlayerService.java:436-440).
struct DesertHeat {
    player: PlayerId,
    messaged: bool,
    counter: i32,
}

/// `ItemId`: the water skins from full to empty, the water containers and the desert clothes.
const WATER_SKINS: [i32; 5] = [1016, 1082, 1083, 1084, 1085];
const JUG_OF_WATER: i32 = 141;
const JUG: i32 = 140;
const BOWL_OF_WATER: i32 = 342;
const BOWL: i32 = 341;
const BUCKET_OF_WATER: i32 = 50;
const BUCKET: i32 = 21;
const DESERT_SHIRT: i32 = 1020;
const DESERT_ROBE: i32 = 1019;
const DESERT_BOOTS: i32 = 990;
/// `Equipment.EquipmentSlot`.
const LARGE_HELMET: usize = 0;
const PLATE_BODY: usize = 1;
const PLATE_LEGS: usize = 2;
const MEDIUM_HELMET: usize = 5;
const CHAIN_BODY: usize = 6;
const SKIRT: usize = 7;
const GLOVES: usize = 8;
const BOOTS: usize = 9;

impl Body for DesertHeat {
    /// `doDesertHeat` (DesertHeatEvent.java:35-52).
    fn run(&mut self, _id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let p = self.player;
        if in_desert(world.player(p)) {
            if self.counter == i32::MIN {
                self.counter = heat_delay(world, p)?;
                evaporate(world, p)?;
            }
            self.counter = self.counter.wrapping_sub(1);
            if self.counter <= 0 {
                self.heat_stroke(world, p)?;
                self.counter = heat_delay(world, p)?;
            }
        } else if self.counter != i32::MIN {
            self.counter = i32::MIN;
            self.messaged = false;
        }
        Ok(())
    }
}

impl DesertHeat {
    /// `doHeatStroke` (DesertHeatEvent.java:133-159): a water skin drunk a mouthful, or thirst.
    fn heat_stroke(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        for i in (0..WATER_SKINS.len() - 1).rev() {
            if items::carried_remove(world, p, WATER_SKINS[i], 1, false, true)? {
                let _ = items::inventory_add(world, p, WATER_SKINS[i + 1], 1, false, true)?;
                self.messaged = false;
                return Ok(());
            }
        }
        if !self.messaged {
            items::message(world, p, "You start dying of thirst while you're in the desert.")?;
            self.messaged = true;
        }
        let s = world.streams.stream("desert-heat", world.player(p).username_hash);
        let damage = world.streams.next_int_below(s, 10)?;
        crate::combat::damage_player(world, p, damage.wrapping_add(1))
    }
}

/// `calculateHeatDelay` (DesertHeatEvent.java:84-130): 140 ticks, more for the desert clothes, less for any other
/// armour on the chest, legs, feet, hands and head.
fn heat_delay(world: &GameWorld, p: PlayerId) -> Result<i32, Fault> {
    let mut delay = 140;
    if let Some(item) = worn(world, p, PLATE_BODY, CHAIN_BODY)? {
        if item.id() == DESERT_SHIRT {
            delay += 20;
        } else if armour(world, &item)? {
            delay -= 40;
        }
    }
    if let Some(item) = worn(world, p, PLATE_LEGS, SKIRT)? {
        if item.id() == DESERT_ROBE {
            delay += 20;
        } else if armour(world, &item)? {
            delay -= 30;
        }
    }
    if let Some(item) = worn(world, p, BOOTS, BOOTS)? {
        if item.id() == DESERT_BOOTS {
            delay += 10;
        } else if armour(world, &item)? {
            delay -= 10;
        }
    }
    if let Some(item) = worn(world, p, GLOVES, GLOVES)?
        && armour(world, &item)?
    {
        delay -= 10;
    }
    if let Some(item) = worn(world, p, LARGE_HELMET, MEDIUM_HELMET)?
        && armour(world, &item)?
    {
        delay -= 10;
    }
    Ok(delay)
}

fn armour(world: &GameWorld, item: &ItemRef) -> Result<bool, Fault> {
    Ok(items::def_of(world, item.id())?.armour_bonus > 0)
}

/// `Player.getEquippedChest` and the rest (Player.java:4283-4392): on a tab world the first slot, else the second;
/// without the tab, the first wielded wearable item worn in either.
fn worn(world: &GameWorld, p: PlayerId, first: usize, second: usize) -> Result<Option<ItemRef>, Fault> {
    let player = world.player(p);
    if world.config.custom.want_equipment_tab {
        return Ok(player.equipment[first].clone().or_else(|| player.equipment[second].clone()));
    }
    for i in player.inventory.iter() {
        if i.wielded() {
            let d = items::def_of(world, i.id())?;
            let at = d.worn_item_index;
            if d.is_wearable && (at == first as i32 || at == second as i32) {
                return Ok(Some(i.clone()));
            }
        }
    }
    Ok(None)
}

/// `doEvaporate` (DesertHeatEvent.java:161-199): every jug, bowl and bucket of water emptied.
fn evaporate(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let jugs = empty(world, p, JUG_OF_WATER, JUG)?;
    let bowls = empty(world, p, BOWL_OF_WATER, BOWL)?;
    let buckets = empty(world, p, BUCKET_OF_WATER, BUCKET)?;
    for (n, many, one) in [
        (
            jugs,
            "The water in your jugs evaporates in the desert heat.",
            "The water in your jug evaporates in the desert heat.",
        ),
        (
            bowls,
            "The water in your bowls evaporates in the desert heat.",
            "The water in your bowl evaporates in the desert heat.",
        ),
        (
            buckets,
            "The water in your buckets evaporates in the desert heat.",
            "The water in your bucket evaporates in the desert heat.",
        ),
    ] {
        if n > 1 {
            items::message(world, p, many)?;
        } else if n > 0 {
            items::message(world, p, one)?;
        }
    }
    if jugs > 0 || bowls > 0 || buckets > 0 {
        crate::login::world_entry::send_inventory(world, p)?;
    }
    Ok(())
}

fn empty(world: &mut GameWorld, p: PlayerId, full: i32, emptied: i32) -> Result<i32, Fault> {
    let mut n = 0;
    while items::carried_remove(world, p, full, 1, false, false)? {
        n += 1;
        let _ = items::inventory_add(world, p, emptied, 1, false, false)?;
    }
    Ok(n)
}

/// `inDesert` (DesertHeatEvent.java:54-82): the desert's box, less the pass, the dunes and the camps.
fn in_desert(p: &Player) -> bool {
    if !p.in_bounds(48, 721, 189, 815) {
        return false;
    }
    if p.in_bounds(59, 721, 67, 732) || (p.mob.y <= 722 && p.mob.x <= 82) || p.in_bounds(80, 799, 91, 812) {
        return false;
    }
    !(p.mob.x >= 160 && p.mob.y >= 784)
}

/// `PrayerDrainEvent` (event/rsc/impl/PrayerDrainEvent.java), every tick of the player's own.
struct PrayerDrain(PlayerId);

impl Body for PrayerDrain {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let p = world.player(self.0);
        if p.mob.removed {
            world.stop_event(id);
            return Ok(());
        }
        super::prayers::drain(world, self.0)
    }
}

/// `GameStateUpdater.updateTimeouts` (reference GameStateUpdater.java:101-139), at the end of the player's update:
/// the autosave, custom quests' timed event, the client-activity timeout, the idle warning and the movement
/// time-out, all on game time. `save` is the server's periodic save.
pub fn update_timeouts(
    world: &mut GameWorld,
    p: PlayerId,
    save: &mut dyn FnMut(&mut GameWorld, PlayerId) -> Result<(), Fault>,
) -> Result<(), Fault> {
    if world.player(p).mob.removed {
        return Ok(());
    }
    let now = world.game_time();
    let config = world.config.clone();
    let game = &config.game;
    if now - world.player(p).last_save_time >= i64::from(game.auto_save) && world.player(p).logged_in {
        walking::increment_activity(world, p, 5)?;
        save(world, p)?;
        world.player_mut(p).last_save_time = now;
    }
    if config.custom.want_custom_quests
        && now - world.player(p).last_timed_event >= i64::from(config.custom.timed_event_interval)
        && world.player(p).logged_in
    {
        // The view updates go on around it with the epoch standing: a trigger runs its plugins' blocks and queues
        // their events, which run in a later tick's events phase, and neither changes what a viewer is shown.
        world.dispatch(&Trigger { kind: TriggerKind::TimedEvent, player: p, data: &[] })?;
        world.player_mut(p).last_timed_event = now;
    }
    if now - world.player(p).last_client_activity >= CLIENT_TIMEOUT_MS {
        world.player_mut(p).unregister_with(
            Force::WaitUntilCombatEnds,
            Some(crate::persist::login_history::End::ClientTimeout),
            None,
        );
    }
    let timeout_limit = game.idle_timer;
    // On a world at Jagex's tick and limit (640 ms, 5 minutes) the movement timer is Jagex's, a
    // deliberate deviation (design §2, U202): a count of ticks out of combat since the last move, the warning at 500
    // and the time-out at 600. Every other world compares game time since the last move, fights and all, with the
    // limit and a minute more.
    let counted = jagex_count(world.game_tick, timeout_limit);
    let player = world.player_mut(p);
    if player.last_moved != player.still_since {
        player.still_since = player.last_moved;
        player.still_ticks = 0;
    } else if !player.mob.in_combat() {
        player.still_ticks += 1;
    }
    if player.warned_to_move {
        // The movement time-out: forced, so it does not wait out a fight; only a duel's fight keeps it off
        // (GameStateUpdater.java:121-127).
        let timed_out = if counted {
            player.still_ticks >= JAGEX_TIME_OUT_TICKS
        } else {
            now - player.last_moved >= i64::from(timeout_limit.wrapping_add(TIME_OUT_AFTER_WARNING_MS))
        };
        if timed_out
            && player.logged_in
            && !player.has_elevated_privileges()
            && !(player.mob.in_combat() && player.duel.active)
        {
            player.unregister_with(Force::Forced, Some(crate::persist::login_history::End::Idle), None);
        } else if player.mob.has_moved {
            player.warned_to_move = false;
        }
    } else if timeout_limit > 0
        && !player.is_mod()
        && (if counted {
            player.still_ticks >= JAGEX_WARNING_TICKS
        } else {
            now - player.last_moved >= i64::from(timeout_limit)
        })
    {
        let mins = timeout_limit / 60000;
        message(world, p, format!("@cya@You have been standing here for {mins} mins! Please move to a new area"))?;
        world.player_mut(p).warned_to_move = true;
    }
    Ok(())
}
