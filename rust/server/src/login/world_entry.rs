//! `ActionSender.sendLogin` for a custom client (ActionSender.java:2066-2161), packet by packet in upstream's
//! order, and the player-state packets it and others send.

use crate::fault::{Fault, Kind};
use crate::model::player::player::BANK_PRESETS;
use crate::model::player::{CacheValue, Item, ItemRef};
use crate::model::{GameWorld, Player, PlayerId};
use crate::not_built;
use crate::npc::npc_ai;
use crate::protocol::outbound::{
    BankPreset, Box as MessageBox, Built, CombatStyle, Equipment, EquipmentStats, ExperienceToggle, Fatigue,
    FriendList, FriendUpdate, GameSettings, IgnoreList, Inventory, IronMan, NpcKills, OnBlackHole, OnTutorial,
    OpenPkPoints, Outbound, PrayersActive, PrivacySettings, QuestUpdate, Quests, ServerMessage, Shown, Stats,
    StopSleep, UnlockedAppearances, WelcomeInfo, WorldInfo,
};
use fastrsc_java::{number, string as jstr};
use fastrsc_prelogin::usernames;
use fastrsc_world::config::ServerConfig;
use fastrsc_world::defs::ItemDef;

/// `Quests.PEELING_THE_ONION`.
const PEELING_THE_ONION: i32 = 51;

/// The global friend's hash (Social.java:152).
const GLOBAL: i64 = i64::MIN;

/// A player online somewhere in the deployment as a friend's update reads it, `Backbone.online`'s `Peer`: its
/// private-block setting, whether it lists the viewer as a friend, and its world's name and number when that is
/// another world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    pub block_private: i32,
    pub friends_with_viewer: bool,
    pub world: Option<(String, i32)>,
}

/// What `WorldEntry` is constructed with or reaches through the world that this crate has not built: each member's
/// default is the refusal of the port, but where the world's own default is to do nothing.
pub trait Seams {
    /// `ViewUpdater.sendUpdatePackets` (GameStateUpdater.java:60-91), the join's first view.
    fn send_update_packets(&mut self, _world: &mut GameWorld, _p: PlayerId) -> Result<(), Fault> {
        Err(Fault::not_built("ViewUpdater.sendUpdatePackets: the view is not built"))
    }

    /// `GameWorld.holidayDropOccurring`, content's; false on a world without content.
    fn holiday_drop_occurring(&mut self, _world: &GameWorld) -> bool {
        false
    }

    /// `GameWorld.checkEquipment`, content's (Player.java:1117-1171).
    fn check_equipment(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        world.check_equipment(p)
    }

    /// `Market.addCollectableItemsNotificationTask`, on a world with a market.
    fn collectable_items_notice(&mut self, _world: &mut GameWorld, _p: PlayerId) -> Result<(), Fault> {
        Err(Fault::not_built("Market.addCollectableItemsNotificationTask: the market is not built"))
    }

    /// `Backbone.online(hash)` as `viewer` reads it; none for a player online nowhere.
    fn online(&mut self, _world: &GameWorld, _viewer: PlayerId, _hash: i64) -> Result<Option<Peer>, Fault> {
        Err(Fault::not_built("Backbone.online: the backbone is not built"))
    }

    /// `GameWorld.socialsChanged`, the backbone's.
    fn socials_changed(&mut self, _world: &mut GameWorld, _hash: i64) -> Result<(), Fault> {
        Err(Fault::not_built("Backbone.socialsChanged: the backbone is not built"))
    }

    /// `Friends.privacyChanged`.
    fn privacy_changed(&mut self, _world: &mut GameWorld, _p: PlayerId, _i: usize, _value: i32) -> Result<(), Fault> {
        Err(Fault::not_built("Friends.privacyChanged: the friends are not built"))
    }

    /// `Friends.privateBlockChanged`.
    fn private_block_changed(&mut self, _world: &mut GameWorld, _p: PlayerId, _index: i32) -> Result<(), Fault> {
        Err(Fault::not_built("Friends.privateBlockChanged: the friends are not built"))
    }
}

/// The seams a world answers on its own, for a caller inside it: the socials'. The rest are at their defaults.
pub struct OfWorld;

impl Seams for OfWorld {
    fn socials_changed(&mut self, world: &mut GameWorld, hash: i64) -> Result<(), Fault> {
        world.social.backbone.socials_changed(hash);
        Ok(())
    }

    fn privacy_changed(&mut self, world: &mut GameWorld, p: PlayerId, i: usize, value: i32) -> Result<(), Fault> {
        crate::player::friends::privacy_changed(world, p, i as i32, value);
        Ok(())
    }

    fn private_block_changed(&mut self, world: &mut GameWorld, p: PlayerId, index: i32) -> Result<(), Fault> {
        crate::player::friends::private_block_changed(world, p, index)
    }
}

/// Every seam at its default.
pub struct NotBuilt;

impl Seams for NotBuilt {}

/// `Player.send`.
fn send_to(world: &mut GameWorld, p: PlayerId, packet: impl Into<Outbound>) -> Result<(), Fault> {
    world.player_mut(p).send(&packet.into())
}

/// `Skills.getSkillName` (constants/Skills.java:266-268): the short name.
pub fn skill_name(world: &GameWorld, skill: usize) -> &'static str {
    world.skills.short_names[skill]
}

/// `ActionSender.sendWorldInfo` (ActionSender.java:1871-1879): the index, the plane geometry, the player's floor.
pub fn send_world_info(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let info = world_info(world.player(p));
    send_to(world, p, info)
}

/// [`send_world_info`]'s packet.
pub fn world_info(player: &Player) -> WorldInfo {
    WorldInfo {
        server_index: player.index,
        plane_width: 2304,
        plane_height: 1776,
        plane_floor: player.mob.y / 944,
        distance_between_floors: 944,
    }
}

/// `Cache.getInt` of the stored hide-status value (Cache.java:76-88): a String is parsed, any other value that is
/// not an Integer throws.
fn stored_hide_online(p: &Player) -> Result<Option<i32>, Fault> {
    match p.cache.get(HIDE_ONLINE) {
        None | Some(CacheValue::Null) => Ok(None),
        Some(CacheValue::Int(i)) => Ok(Some(*i)),
        Some(CacheValue::Str(text)) => number::parse_int(text, 10).map(Some).map_err(|_| {
            Fault::new(Kind::Runtime, "java.lang.NumberFormatException", Some(number::parse_message(text, 10)))
        }),
        Some(_) => Err(Fault::illegal_argument(format!("Object found, but not an Integer: {HIDE_ONLINE}"))),
    }
}

/// The reads of [`send`] that throw on what the character holds or on what the port refuses, made on the plain data
/// before its admission publishes it, so that `send` does not throw on them.
pub fn validate(world: &GameWorld, p: &Player) -> Result<(), Fault> {
    let config = &world.config;
    stored_hide_online(p)?;
    if p.last_login == 0 && config.retro.uses_classes {
        return Err(Fault::not_built("the player classes' first login is not modelled"));
    }
    if p.cache.contains_key("openpk_points") {
        cache_long(p, "openpk_points")?;
    }
    if config.custom.want_experience_elixirs {
        return Err(not_built::unreachable("want_experience_elixirs is refused at a live boot (UnsupportedSettings)"));
    }
    quests(world, p)?;
    stats(config, p)?;
    Ok(())
}

/// Everything after `registerPlayer`: the player is in the world list and its region.
pub fn send(world: &mut GameWorld, p: PlayerId, seams: &mut dyn Seams) -> Result<(), Fault> {
    send_login(world, p, false, seams)
}

/// The login state, as [`send`] sends it, to a bot channel's reattached player (docs/bot-transport.md §3.10): a
/// character's first login granted its starter items and opened its appearance screen once, so a reattach in its
/// first session reopens the screen only while it is still open, and a sleeping player stays asleep.
/// A deliberate deviation (design §2, D-bot-reattach).
pub fn send_reattached(world: &mut GameWorld, p: PlayerId, seams: &mut dyn Seams) -> Result<(), Fault> {
    send_login(world, p, true, seams)
}

fn send_login(world: &mut GameWorld, p: PlayerId, reattach: bool, seams: &mut dyn Seams) -> Result<(), Fault> {
    let config = world.config.clone();
    load_hide_online(world, p, seams)?;
    send_privacy_settings(world, p)?;
    // The welcome line, a QUEST message with no sender (ActionSender.java:2070).
    let welcome = format!("Welcome to {}!", config.game.server_name);
    send_to(world, p, ServerMessage { icon: 0, r#type: 3, message: welcome })?;
    // While a holiday drop runs, its notice (ActionSender.java:2072-2074).
    if seams.holiday_drop_occurring(world) {
        let notice = "@mag@There is a Holiday Drop Event going on now! Type @gre@::drop@mag@ for more information.";
        send_to(world, p, ServerMessage { icon: 0, r#type: 3, message: notice.to_string() })?;
    }
    let settings = game_settings(world, world.player(p));
    send_to(world, p, settings)?;
    send_world_info(world, p)?;
    let list = quests(world, world.player(p))?;
    send_to(world, p, list)?;
    let on_tutorial = world.player(p).in_bounds(190, 720, 240, 770) && world.show_tutorial_skip_option;
    send_on_tutorial(world, p, on_tutorial)?;
    let welcome_info = welcome_info(world, world.player(p));
    send_to(world, p, welcome_info)?;
    let on_black_hole = world.player(p).in_bounds(303, 3298, 307, 3302);
    send_on_black_hole(world, p, on_black_hole)?;
    let skin_colours = world.player(p).unlocked_skin_colours.clone();
    send_to(world, p, UnlockedAppearances { skin_colours })?;
    let tutorial_landing = world.player(p).in_bounds(214, 739, 221, 747);
    if reattach {
        if world.player(p).changing_appearance {
            send_appearance_screen(world, p)?;
        }
    } else if world.player(p).last_login == 0 {
        world.player_mut(p).cache.put("tutorial_appearance", CacheValue::Bool(false));
        send_appearance_screen(world, p)?;
        if config.retro.uses_classes {
            return Err(Fault::not_built("the player classes' first login is not modelled"));
        }
        if config.custom.want_openpk_points {
            for (id, amount, noted) in OPENPK_STARTER_ITEMS {
                world.player_mut(p).inventory.push(Item::new(id, amount, noted, false));
                world.audit_moved(p, crate::audit::audit_log::INVENTORY, id, noted, i64::from(amount));
            }
        } else {
            // Constants.STARTER_ITEMS (Constants.java:50): a bronze axe, a tinderbox, cooked meat.
            for id in STARTER_ITEMS {
                world.player_mut(p).inventory.push(Item::new(id, 1, false, false));
                world.audit_moved(p, crate::audit::audit_log::INVENTORY, id, false, 1);
            }
        }
        // Block PK chat by default.
        world.player_mut(p).cache.put("setting_block_global", CacheValue::Int(3));
    }
    send_inventory(world, p)?;
    check_equipment(world, p, seams)?;
    let all = stats(&config, world.player(p))?;
    send_to(world, p, all)?;
    send_equipment_stats(world, p)?;
    let active = world.player(p).prayers.clone();
    send_to(world, p, PrayersActive { active })?;
    let server_fatigue = world.player(p).fatigue;
    send_to(world, p, Fatigue { server_fatigue })?;
    if world.player(p).cache.contains_key("openpk_points") && cache_long(world.player(p), "openpk_points")? > 0 {
        // Player.setOpenPkPoints (Player.java:3079-3082).
        let amount = cache_long(world.player(p), "openpk_points")?;
        world.player_mut(p).open_pk_points = amount;
        send_to(world, p, OpenPkPoints { amount })?;
    }
    // A hosted bot's view begins at the end of the tick it joins, as its engine's does, not part-way through it: a
    // deliberate deviation (design §2, D-hosted-engine).
    if !world.player(p).hosted {
        seams.send_update_packets(world, p)?;
    }
    // getElixir is 0 with no elixir running, so the timer goes out whenever the world has elixirs.
    if config.custom.want_experience_elixirs {
        return Err(not_built::unreachable("want_experience_elixirs is refused at a live boot (UnsupportedSettings)"));
    }
    if !reattach {
        world.player_mut(p).sleeping = false;
        send_to(world, p, StopSleep {})?;
    }
    if !world.player(p).changing_appearance && world.player(p).cache.contains_key("tutorial_appearance") {
        send_appearance_screen(world, p)?;
    }
    if tutorial_landing {
        let message = format!(
            "@gre@Welcome to the {} tutorial.% %Most actions are performed with the mouse. To walk around left click \
             on the ground where you want to walk. To interact with something, first move your mouse pointer over it. \
             Then left click or right click to perform different actions% %Try left clicking on one of the guides to \
             talk to her. She will tell you more about how to play",
            config.game.server_name
        );
        send_to(world, p, MessageBox { big: true, message })?;
    }
    let player = world.player(p);
    let kills = NpcKills { total: player.npc_kills, recent_npc_id: -1, recent_kills: 0 };
    let style = CombatStyle { style: player.combat_style };
    let iron_man =
        IronMan { interface_id: 2, action: 0, r#type: player.iron_man, restriction: player.iron_man_restriction };
    send_to(world, p, kills)?;
    send_to(world, p, style)?;
    send_to(world, p, iron_man)?;
    if config.custom.want_bank_presets {
        for slot in 0..BANK_PRESETS {
            let preset = bank_preset(world, world.player(p), slot)?;
            send_to(world, p, preset)?;
        }
    }
    if !config.game.want_fatigue {
        let frozen = experience_frozen(world.player(p));
        send_to(world, p, ExperienceToggle { frozen })?;
    }
    // Off the wilderness, the auction house's notice of what it holds for the player (ActionSender.java:2153-2157),
    // a task its next pass runs. The server makes a market exactly where the world spawns its NPCs.
    if config.custom.spawn_auction_npcs && !npc_ai::in_wilderness(world.player(p).mob.x, world.player(p).mob.y) {
        seams.collectable_items_notice(world, p)?;
    }
    crate::player::friends::new_client(world.player_mut(p));
    send_friend_list(world, p, seams)?;
    send_ignore_list(world, p)
}

/// `Player.sendOnTutorial`: 111, whether the player is on tutorial island with its skip option, as the outbox keeps
/// it.
pub fn send_on_tutorial(world: &mut GameWorld, p: PlayerId, on: bool) -> Result<(), Fault> {
    world.player_mut(p).told_on_tutorial(on);
    send_to(world, p, OnTutorial { on_tutorial: on })
}

/// `Player.sendOnBlackHole`: 115, whether the player stands on the black hole, as the outbox keeps it.
pub fn send_on_black_hole(world: &mut GameWorld, p: PlayerId, on: bool) -> Result<(), Fault> {
    world.player_mut(p).told_on_black_hole(on);
    send_to(world, p, OnBlackHole { on_black_hole: on })
}

/// `Constants.OPENPK_STARTER_ITEMS` (Constants.java:51), each its id, amount and whether noted: iron gear, a ruby
/// amulet of strength, a hundred of each elemental and mind rune, a shortbow and iron arrows, ten thousand noted
/// lobsters and sharks.
const OPENPK_STARTER_ITEMS: [(i32, i32, bool); 15] = [
    (77, 1, false),
    (316, 1, false),
    (6, 1, false),
    (8, 1, false),
    (7, 1, false),
    (9, 1, false),
    (33, 100, false),
    (35, 100, false),
    (32, 100, false),
    (34, 100, false),
    (31, 100, false),
    (189, 1, false),
    (638, 100, false),
    (373, 10000, true),
    (546, 10000, true),
];

/// `Cache.getLong` (Cache.java:149-158): a missing key or one that is not a Long throws.
fn cache_long(p: &Player, key: &str) -> Result<i64, Fault> {
    match p.cache.get(key) {
        Some(CacheValue::Long(l)) => Ok(*l),
        _ => Err(Fault::illegal_argument(format!("Object found, but not a Long: {key}"))),
    }
}

/// `Constants.STARTER_ITEMS`: `BRONZE_AXE`, `TINDERBOX`, `COOKEDMEAT`.
const STARTER_ITEMS: [i32; 3] = [87, 166, 132];

/// `ActionSender.sendAppearanceScreen` (ActionSender.java:169-174): the screen open, the unlocked skin colours
/// worked out again and, the player being logged in, sent (`setUnlockedSkinColours`, Player.java:4268-4272), then
/// the screen itself.
pub fn send_appearance_screen(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player_mut(p);
    player.changing_appearance = true;
    player.unlocked_skin_colours = unlocked_skin_colours(player);
    if player.logged_in {
        let skin_colours = player.unlocked_skin_colours.clone();
        send_to(world, p, UnlockedAppearances { skin_colours })?;
    }
    send_to(world, p, Built { opcode: 59, payload: Vec::new() })
}

/// `Player.isExperienceFrozen`: the `freezexp` cache flag (Player.java:3729-3734).
fn experience_frozen(p: &Player) -> bool {
    p.cache_bool("freezexp", false)
}

/// `sendQuestInfo(player, id, stage)` (ActionSender.java:1183-1198): the stage, and once complete the whole list.
pub fn send_quest_info(world: &mut GameWorld, p: PlayerId, id: i32, stage: i32) -> Result<(), Fault> {
    let list = if stage < 0 { Some(quests(world, world.player(p))?) } else { None };
    send_to(world, p, QuestUpdate { id, stage, list })
}

/// `sendQuestInfo` (ActionSender.java:1158-1178).
pub fn quests(world: &GameWorld, p: &Player) -> Result<Quests, Fault> {
    let qs = world.image.quests.quests();
    let n = qs.len();
    let mut ids = Vec::with_capacity(n);
    let mut stages = Vec::with_capacity(n);
    let mut names = Vec::with_capacity(n);
    for q in qs {
        // The completed flags are an array as long as the list, indexed by quest id (:1172).
        if q.id >= n as i32 {
            return Err(Fault::index_out_of_bounds(format!("quest id {} past the list of {n}", q.id)));
        }
        ids.push(q.id);
        stages.push(p.quests().get(&q.id).copied().unwrap_or(0));
        names.push(q.name.clone());
    }
    Ok(Quests { ids, stages, names })
}

/// `sendLoginBox` (ActionSender.java:1111-1123): the days since the last login and since a pending recovery change,
/// on wall time. With `account_recovery` off no change is kept, so the load gives none (0) and every login is sent
/// -1, a deliberate deviation (design §2, D-security-details-unkept).
fn welcome_info(world: &GameWorld, p: &Player) -> WelcomeInfo {
    let now = world.wall_time();
    WelcomeInfo {
        last_ip: p.last_ip.clone(),
        days_since_login: ((now / 1000).wrapping_sub(p.last_login) / 86400) as i32,
        days_since_recovery_change: days_since_recovery_change(now, p.last_recovery_change_request),
    }
}

/// `daysSinceRecoveryChange` as `sendLoginBox` works it out (ActionSender.java:1115-1117, Player.java:1261-1264):
/// the whole days since `change_set`, or -1 when they are as many as the days since the epoch, which a change never
/// asked (0) gives.
pub fn days_since_recovery_change(now_ms: i64, change_set: i64) -> i32 {
    let days = ((now_ms / 1000).wrapping_sub(change_set) / 86400) as i32;
    let currently = now_ms / (1000 * 86400);
    if i64::from(days) - currently == 0 { -1 } else { days }
}

/// `PlayerSettings.BLOCK_ALL_CACHES` (PlayerSettings.java:23-29).
const BLOCK_ALL_CACHES: [&str; 5] = [
    "setting_block_all_chat",
    "setting_block_all_private",
    "setting_block_all_trade",
    "setting_block_all_duel",
    "setting_hide_all_status",
];

/// `PlayerSettings.setPrivacySetting` (PlayerSettings.java:46-68): nothing for the value it has; else the value, its
/// block-all cache key, for private messages a friend update to every player who has this one as a friend, and for
/// the hide-status one the value in the cache unless it is 2.
pub fn set_privacy_setting(
    world: &mut GameWorld,
    p: PlayerId,
    i: usize,
    value: i32,
    seams: &mut dyn Seams,
) -> Result<(), Fault> {
    if !privacy(world, p, i, value, seams)? {
        return Ok(());
    }
    // The four stored settings are the name's, in every realm (D-socials-every-realm).
    if i < 4 {
        seams.privacy_changed(world, p, i, value)?;
    }
    Ok(())
}

/// Privacy setting `i` the name's session in another realm set, set here as [`set_privacy_setting`] sets it and sent
/// to the client, which did not set it. A deliberate deviation (design §2, D-socials-every-realm).
pub fn twin_privacy(
    world: &mut GameWorld,
    p: PlayerId,
    i: usize,
    value: i32,
    seams: &mut dyn Seams,
) -> Result<(), Fault> {
    if privacy(world, p, i, value, seams)? {
        send_privacy_settings(world, p)?;
    }
    Ok(())
}

/// `setPrivacySetting`'s change; false for the value it has.
fn privacy(world: &mut GameWorld, p: PlayerId, i: usize, value: i32, seams: &mut dyn Seams) -> Result<bool, Fault> {
    let player = world.player_mut(p);
    if player.privacy[i] == value {
        return Ok(false);
    }
    player.privacy[i] = value;
    let hash = player.username_hash;
    seams.socials_changed(world, hash)?;
    let block_all = value == 2;
    let player = world.player_mut(p);
    if player.cache.get(BLOCK_ALL_CACHES[i]) != Some(&CacheValue::Bool(block_all)) {
        player.cache.put(BLOCK_ALL_CACHES[i], CacheValue::Bool(block_all));
    }
    if i == 1 {
        let index = player.index;
        seams.private_block_changed(world, p, index)?;
    } else if i == 4 && !block_all {
        // Player.setHideOnline (Player.java:582-584). Only a 38 to 69 client's packet carries the byte
        // (Payload38Parser.java:485, Payload69Parser.java:485).
        player.cache.put(HIDE_ONLINE, CacheValue::Int(value));
    }
    Ok(true)
}

const HIDE_ONLINE: &str = "setting_hide_online";

/// The last line of `PlayerService.loadPlayer` (PlayerService.java:69), which runs once the cache is loaded: the
/// stored hide-status value set as a privacy setting. `Player.getHideOnline` (Player.java:586-588) reads it as
/// `Cache.getInt` does ([`stored_hide_online`]).
fn load_hide_online(world: &mut GameWorld, p: PlayerId, seams: &mut dyn Seams) -> Result<(), Fault> {
    let stored = stored_hide_online(world.player(p))?;
    set_privacy_setting(world, p, 4, stored.map_or(0, |v| i32::from(v as i8)), seams)
}

/// `sendPrivacySettings` (ActionSender.java:1277-1287): the settings as stored.
pub fn send_privacy_settings(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let settings = privacy_settings(world.player(p));
    send_to(world, p, settings)
}

pub fn privacy_settings(p: &Player) -> PrivacySettings {
    PrivacySettings {
        block_chat: p.privacy[0],
        block_private: p.privacy[1],
        block_trade: p.privacy[2],
        block_duel: p.privacy[3],
        hide_status: p.privacy[4],
    }
}

/// `sendGameSettings` (ActionSender.java:640-687): the three game settings, the custom client's options in its
/// order, and the PK mode and its changes left as `getPkMode` and `getPkChanges` read the cache
/// (Player.java:554-579). PK mode is not modelled (Packets.authenticGameSetting): with it on, the first read of the
/// changes stores 2, which is the value carried here without the store.
pub fn game_settings(world: &GameWorld, p: &Player) -> GameSettings {
    let config = &world.config;
    let custom = custom_options(world, p);
    let pk_changes = if p.cache.contains_key("pk_changes_left") {
        p.cache_int("pk_changes_left", 0)
    } else if config.retro.uses_pk_mode {
        2
    } else {
        0
    };
    GameSettings {
        camera: i32::from(p.game_settings[0]),
        mouse: i32::from(p.game_settings[1]),
        sound: i32::from(p.game_settings[2]),
        custom,
        pk_mode: p.cache_int("pk_mode", 0),
        pk_changes,
    }
}

fn custom_options(world: &GameWorld, p: &Player) -> Vec<u8> {
    let cl = &world.config.client;
    let cu = &world.config.custom;
    let mut o: Vec<u8> = Vec::with_capacity(35);
    let mut byte = |v: i32| o.push(v as u8);
    byte(p.combat_style);
    byte(p.cache_int("setting_block_global", 1));
    let clan_invite = cu.want_clans && p.cache_bool("p_block_invites", true);
    byte(if clan_invite { 0 } else { 1 });
    byte(p.cache_int("setting_volume_function", 0));
    byte(p.cache_int("setting_swipe_rotate_mode", 1));
    byte(p.cache_int("setting_swipe_scroll_mode", 1));
    byte(p.cache_int("setting_press_delay", 5));
    byte(p.cache_int("setting_font_size", 3));
    byte(bit(p.cache_bool("setting_hold_choose", true)));
    byte(p.cache_int("setting_swipe_zoom_mode", 1));
    byte(p.cache_int("setting_last_zoom", 125));
    byte(bit(toggled(cu.batch_progression, p, "setting_batch_progressbar")));
    byte(bit(toggled(cl.experience_drops_toggle, p, "setting_experience_drops")));
    byte(bit(toggled(cl.show_roof_toggle, p, "setting_showroof")));
    byte(bit(toggled(cl.fog_toggle, p, "setting_showfog")));
    byte(if cl.ground_item_toggle { p.cache_int("setting_ground_items", 0) } else { 0 });
    byte(bit(toggled(cu.auto_message_switch_toggle, p, "setting_auto_messageswitch")));
    byte(bit(toggled(cu.side_menu_toggle, p, "setting_side_menu")));
    byte(bit(toggled(cu.want_kill_feed, p, "setting_kill_feed")));
    byte(if cl.fightmode_selector_toggle { p.cache_int("setting_fightmode_selector", 1) } else { 1 });
    byte(if cl.experience_counter_toggle { p.cache_int("setting_experience_counter", 1) } else { 0 });
    byte(bit(toggled(cu.inventory_count_toggle, p, "setting_inventory_count")));
    byte(bit(toggled(cu.show_floating_nametags, p, "setting_floating_nametags")));
    byte(bit(p.cache_bool("party_block_invites", false)));
    byte(bit(p.cache_bool("android_inv_toggle", false)));
    byte(bit(p.cache_bool("show_npc_kc", false)));
    byte(bit(cu.want_custom_ui && p.cache_bool("custom_ui", false)));
    byte(bit(cu.hide_login_box_toggle && p.cache_bool("setting_hide_login_box", false)));
    byte(bit(block_global_friend(world, p)));
    // Upstream reads the roof toggle here, not the flicker one (Player.java:3416-3425).
    byte(bit(toggled(cl.show_roof_toggle, p, "setting_showunderground_flicker")));
    byte(p.cache_int("setting_status_bar", 0));
    byte(bit(p.cache_bool("show_recent_npc_kc", false)));
    byte(bit(cl.ground_item_names && p.cache_bool("setting_ground_item_names", false)));
    byte(bit(cl.want_nature_rune_protection && p.cache_bool("want_nature_rune_protection", false)));
    o
}

/// A setting the server offers only with its toggle: the player's choice, true by default; false without the toggle.
fn toggled(offered: bool, p: &Player, key: &str) -> bool {
    offered && p.cache_bool(key, true)
}

/// `Player.getBlockGlobalFriend` (Player.java:3334-3347).
pub fn block_global_friend(world: &GameWorld, p: &Player) -> bool {
    let config = &world.config;
    if !config.custom.want_global_friend {
        return false;
    }
    let tutorial_island = p.in_bounds(190, 720, 240, 770);
    if tutorial_island && !p.is_mod() {
        return true;
    }
    if p.total_level() < config.game.global_message_reading_total_level_req && !p.is_player_mod() {
        return true;
    }
    p.cache_bool("setting_block_global_friend", false)
}

/// `EntityHandler.getItemDef` dereferenced: a null for an id outside the list.
fn item_def(world: &GameWorld, id: i32) -> Result<&ItemDef, Fault> {
    world.image.definitions.item(id).ok_or_else(Fault::null_pointer)
}

/// An item as a container packet shows it to `p`: the amount only for a stack or a note.
pub fn shown(world: &GameWorld, p: &Player, i: &ItemRef) -> Result<Shown, Fault> {
    let def = item_def(world, i.id())?;
    let amount = if def.is_stackable || i.noted() { displayable_stack(i.amount()) } else { 0 };
    Ok(Shown { id: safe_item_id(world, p, i.id(), i.noted())?, amount, noted: i.noted(), wielded: i.wielded() })
}

/// `ItemId.SHANTAY_DESERT_PASS`, `BRONZE_ARROWS`, `IRON_MACE`, `UNOBTANIUM`, `UNOBTANIUM_STACKABLE`.
const SHANTAY_DESERT_PASS: i32 = 1030;
const BRONZE_ARROWS: i32 = 11;
const IRON_MACE: i32 = 0;
pub const UNOBTANIUM: i32 = 1544;
pub const UNOBTANIUM_STACKABLE: i32 = 1545;

/// `Item.getSafeItemId` (Item.java:154-165): a client that draws notes sees the catalog id, or past its highest item
/// the unobtanium placeholder; any other sees a note as a desert pass where it has one, the stack that looks most
/// like a note, and an id past its items as bronze arrows when it stacks, else an iron mace
/// (`getCatalogIdAuthenticNoting`, Item.java:119-143).
pub fn safe_item_id(world: &GameWorld, p: &Player, id: i32, noted: bool) -> Result<i32, Fault> {
    let max = p.profile.max_item_id;
    if p.profile.noted_items {
        if id <= max {
            return Ok(id);
        }
        return Ok(if item_def(world, id)?.is_stackable || noted { UNOBTANIUM_STACKABLE } else { UNOBTANIUM });
    }
    if noted {
        return Ok(if max >= SHANTAY_DESERT_PASS { SHANTAY_DESERT_PASS } else { BRONZE_ARROWS });
    }
    if id <= max {
        return Ok(id);
    }
    Ok(if item_def(world, id)?.is_stackable { BRONZE_ARROWS } else { IRON_MACE })
}

/// `ActionSender.displayableStack`: a custom client takes the whole amount.
fn displayable_stack(amount: i32) -> i32 {
    amount
}

/// `sendInventory` (ActionSender.java:967-998).
pub fn send_inventory(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let list = inventory(world, world.player(p))?;
    send_to(world, p, list)
}

/// The inventory as `p` is shown it.
pub fn inventory(world: &GameWorld, p: &Player) -> Result<Inventory, Fault> {
    let mut items = Vec::with_capacity(p.inventory.len());
    for i in p.inventory.iter() {
        items.push(shown(world, p, i)?);
    }
    Ok(Inventory { items })
}

/// `Player.checkEquipment` and `checkEquipment2` (Player.java:1047-1171): each worn item's level requirements, read
/// on the max levels. Where one fails the whole check is content's, which tells the player and takes the item off,
/// to the inventory, else the bank, else the ground (Player.java:1081-1114, :1157-1168).
pub fn check_equipment(world: &mut GameWorld, p: PlayerId, seams: &mut dyn Seams) -> Result<(), Fault> {
    if world.config.retro.no_level_requirement_wield {
        return Ok(());
    }
    let player = world.player(p);
    for i in worn(&world.config, player) {
        let d = item_def(world, i.id())?;
        if !meets_login_levels(&world.config, d, i.id(), &player.max_level)? {
            return seams.check_equipment(world, p);
        }
    }
    Ok(())
}

/// `Wield.meetsLoginLevels`, the level half of the login's check of what is worn (Player.java:1047-1171): the item's
/// own requirement on the max levels, and the spear, throwing knife, Staff of Iban and battlestaff one, which the
/// equipment-tab check reads on agility and the inventory one on attack (Player.java:1064-1078, :1141-1153); a
/// poisoned dart, knife or spear passes unless the strict checks say not.
pub fn meets_login_levels(config: &ServerConfig, d: &ItemDef, id: i32, max_level: &[i32]) -> Result<bool, Fault> {
    let required_level = d.required_level;
    let lower = jstr::to_lower_case(d.name.as_deref().ok_or_else(Fault::null_pointer)?);
    let c = &config.checks;
    let bypass = !c.strict_check_all
        && lower.starts_with("poisoned")
        && ((lower.ends_with("throwing dart") && !c.strict_pdart_check)
            || (lower.ends_with("throwing knife") && !c.strict_pknife_check)
            || (lower.ends_with("spear") && !c.strict_pspear_check));
    if bypass {
        return Ok(true);
    }
    let mut optional_level = None;
    if lower.ends_with("spear") || lower.ends_with("throwing knife") {
        optional_level = Some(if required_level <= 10 { required_level } else { required_level + 5 });
    }
    if id == 1000 || lower.contains("battlestaff") {
        optional_level = Some(required_level);
    }
    let optional_skill = if config.custom.want_equipment_tab { 16 } else { 0 };
    let level = |skill: i32| {
        usize::try_from(skill).ok().and_then(|s| max_level.get(s)).copied().ok_or_else(|| {
            Fault::index_out_of_bounds(format!("Index {skill} out of bounds for length {}", max_level.len()))
        })
    };
    if level(d.required_skill_index)? < required_level {
        return Ok(false);
    }
    match optional_level {
        None => Ok(true),
        Some(optional) => Ok(level(optional_skill)? >= optional),
    }
}

/// `sendStats` (ActionSender.java:1382-1657): the authentic eighteen, then runecraft and harvesting; the prayer
/// drain where the world has prayers, and the influence the quest points make under its level limit (:1648-1653).
pub fn stats(config: &ServerConfig, p: &Player) -> Result<Stats, Fault> {
    if config.retro.influence_instead_qp || config.retro.divided_good_evil {
        return Err(Fault::not_built("the retro skill sets are not modelled"));
    }
    Ok(Stats {
        current: p.level.clone(),
        max: p.max_level.clone(),
        xp: p.xp.clone(),
        quest_points: p.quest_points,
        pray_drain: !config.retro.lacks_prayers,
        influence: influence(p.quest_points, config.game.player_level_limit),
    })
}

/// `DataConversions.questPointsToInfluence` (DataConversions.java:63-66): three quarters of the points, 1 to the
/// limit.
pub fn influence(quest_points: i32, level_limit: i32) -> i32 {
    ((f64::from(quest_points) * 0.75).floor() as i32).max(1).min(level_limit)
}

/// `sendEquipmentStats` (ActionSender.java:432-458), with the whole equipment on tab worlds.
pub fn send_equipment_stats(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let bonuses = equipment_stats(world, world.player(p))?;
    send_to(world, p, bonuses)?;
    if world.config.custom.want_equipment_tab {
        send_equipment(world, p)?;
    }
    Ok(())
}

pub fn equipment_stats(world: &GameWorld, p: &Player) -> Result<EquipmentStats, Fault> {
    let mut armour = 1i32;
    let mut aim = 1i32;
    let mut power = 1i32;
    let mut magic = 1i32;
    let mut prayer = 1i32;
    // Equipment.getArmour and its siblings (Equipment.java:773-877): 1 plus each worn item's bonus.
    for i in worn(&world.config, p) {
        let d = item_def(world, i.id())?;
        armour = armour.wrapping_add(d.armour_bonus as i32);
        aim = aim.wrapping_add(d.weapon_aim_bonus);
        power = power.wrapping_add(d.weapon_power_bonus);
        magic = magic.wrapping_add(d.magic_bonus);
        prayer = prayer.wrapping_add(d.prayer_bonus);
    }
    Ok(EquipmentStats {
        armour: armour.max(1),
        aim: aim.max(1),
        power: power.max(1),
        magic: magic.max(1),
        prayer: prayer.max(1),
    })
}

/// What the player wears: the equipment tab's slots, or the wielded inventory items.
fn worn<'a>(config: &ServerConfig, p: &'a Player) -> Vec<&'a ItemRef> {
    if config.custom.want_equipment_tab {
        p.equipment.iter().flatten().collect()
    } else {
        p.inventory.iter().filter(|i| i.wielded()).collect()
    }
}

/// `sendEquipment` (ActionSender.java:1053-1088).
pub fn send_equipment(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let worn = equipment(world, world.player(p))?;
    send_to(world, p, worn)
}

pub fn equipment(world: &GameWorld, p: &Player) -> Result<Equipment, Fault> {
    let mut worn = Vec::new();
    for i in p.equipment.iter().flatten() {
        let d = item_def(world, i.id())?;
        worn.push(vec![d.worn_item_index, i.id(), if d.is_stackable { i.amount() } else { 0 }]);
    }
    Ok(Equipment { count: worn.len() as i32, worn })
}

/// `sendBankPreset` (ActionSender.java:1014-1050).
pub fn bank_preset(world: &GameWorld, p: &Player, slot: usize) -> Result<BankPreset, Fault> {
    Ok(BankPreset {
        slot: slot as i32,
        inventory: preset_slots(world, &p.preset_inventory[slot])?,
        equipment: preset_slots(world, &p.preset_equipment[slot])?,
    })
}

fn preset_slots(world: &GameWorld, items: &[Option<ItemRef>]) -> Result<Vec<Option<Shown>>, Fault> {
    let mut out = Vec::with_capacity(items.len());
    for slot in items {
        let Some(i) = slot.as_ref().filter(|i| i.id() != -1) else {
            out.push(None);
            continue;
        };
        let d = item_def(world, i.id())?;
        let amount = if d.is_stackable || i.noted() { i.amount() } else { 0 };
        out.push(Some(Shown { id: i.id(), amount, noted: i.noted(), wielded: false }));
    }
    Ok(out)
}

/// `PlayerService.updateUnlockedPlayerSkins` (PlayerService.java:478-517).
pub fn unlocked_skin_colours(p: &Player) -> Vec<bool> {
    let mut c = vec![false; 43];
    for unlocked in c.iter_mut().take(5) {
        *unlocked = true;
    }
    if p.quests().get(&PEELING_THE_ONION).copied().unwrap_or(0) == -1 {
        c[35] = true;
        c[37] = true;
        c[38] = true;
        c[40] = true;
    }
    c
}

fn bit(b: bool) -> i32 {
    i32::from(b)
}

/// `Friends.sendFriendList` (ActionSender.java:510-573): each friend as its update has it, in hash order, the global
/// friend left out while blocked; one packet up to 204, an update per friend past it, which is the generator's.
pub fn send_friend_list(world: &mut GameWorld, p: PlayerId, seams: &mut dyn Seams) -> Result<(), Fault> {
    crate::player::friends::listing(world.player_mut(p));
    let list = friend_list(world, p, seams)?;
    send_to(world, p, list)
}

pub fn friend_list(world: &GameWorld, p: PlayerId, seams: &mut dyn Seams) -> Result<FriendList, Fault> {
    let player = world.player(p);
    let held = crate::player::friends::held(player);
    let mut friends = Vec::with_capacity(player.friends.len().min(held.len()));
    for (hash, name) in &player.friends {
        if !held.contains(hash) {
            continue;
        }
        let former = player.friend_former_names.get(hash).map_or("", String::as_str);
        if let Some(u) = friend_update(world, p, *hash, name, former, seams)? {
            friends.push(u);
        }
    }
    Ok(FriendList { friends })
}

/// `Friends.sendIgnoreList`: each name and former name from its hash, a former name equal to the name left out.
pub fn send_ignore_list(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    crate::player::friends::ignore_listing(world.player_mut(p));
    let list = ignore_list(world.player(p))?;
    send_to(world, p, list)
}

pub fn ignore_list(p: &Player) -> Result<IgnoreList, Fault> {
    let shown = crate::player::friends::ignores_sent(p);
    let mut names = Vec::with_capacity(shown);
    let mut former_names = Vec::with_capacity(shown);
    for hash in p.ignores.iter().take(shown) {
        let name = usernames::hash_to_username(*hash);
        let former = usernames::hash_to_username(*p.ignore_former_hashes.get(hash).ok_or_else(Fault::null_pointer)?);
        former_names.push(if jstr::equals_ignore_case(&former, &name) { String::new() } else { former });
        names.push(name);
    }
    Ok(IgnoreList { names, former_names })
}

/// The update `Friends.sendFriendUpdate` sends (ActionSender.java:597-637): the global friend as online here, none
/// while it is blocked; another as `getPlayerOnlineStatus` has it, with this world's name when it shows, or the
/// name and number of the other world of the deployment it is on.
fn friend_update(
    world: &GameWorld,
    p: PlayerId,
    hash: i64,
    username: &str,
    former_name: &str,
    seams: &mut dyn Seams,
) -> Result<Option<FriendUpdate>, Fault> {
    let viewer = world.player(p);
    let mut status = 0;
    let mut world_name = String::new();
    let mut world_number = 0;
    let mut username = username;
    if hash == GLOBAL && world.config.custom.want_global_friend {
        if block_global_friend(world, viewer) {
            return Ok(None);
        }
        status = 6;
        username = "Global$";
    } else {
        let other = seams.online(world, p, hash)?;
        if let Some(other) = &other {
            status = online_status(viewer, other);
            if status != 0
                && let Some((name, number)) = &other.world
            {
                status = 4;
                world_name = name.clone();
                world_number = *number;
            }
        }
    }
    if (status & 4) != 0 && world_name.is_empty() {
        world_name = world.config.game.server_name.clone();
    }
    let former = if jstr::equals_ignore_case(former_name, username) { "" } else { former_name };
    Ok(Some(FriendUpdate {
        name: username.to_string(),
        former_name: former.to_string(),
        online_status: status,
        world_name,
        world_number,
    }))
}

/// `getPlayerOnlineStatus` (ActionSender.java:575-590): online and on this world, 4 and 2, or 0.
fn online_status(viewer: &Player, other: &Peer) -> i32 {
    let block_all = other.block_private == 2;
    let block_none = other.block_private == 0;
    if block_none || (other.friends_with_viewer && !block_all) || viewer.is_mod() { 6 } else { 0 }
}
