//! `Functions` (plugins/Functions.java): what plugin code calls by its bare name.

use crate::api::external::game_object_loc::GameObjectLoc;
use crate::api::model::container::item::Item;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::mob::Mob;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::api::model::world::world::World;
use crate::api::plugins::quest_interface::QuestInterface;
use crate::api::server_configuration::ServerConfiguration;
use crate::api::util::rsc::message_type::MessageType;
use crate::cx::Cx;
use crate::eng::api::model::entity::player::player::{mez_of, server_message, set_busy};
use crate::eng::api::model::world::world::WorldState;
use crate::eng::handles::{self, Tag};
use crate::eng::{engine, world};
use crate::fault::{Fault, Result, Throwable};
use crate::handle::Obj;
use crate::lang::{Arr, NullableStr};
use fastrsc_server::action::actions;
use fastrsc_server::event::{EventId, WorldEvent};
use fastrsc_server::fault::Fault as EngineFault;
use fastrsc_server::login::bank_pins::BankPins as _;
use fastrsc_server::model::mob::ChatLine;
use fastrsc_server::model::npc::Interaction;
use fastrsc_server::model::player::MenuHandler;
use fastrsc_server::model::{GameWorld, MobRef, NpcId, ObjectId, PlayerId};
use fastrsc_server::npc::npc_ai::State;
use fastrsc_server::player::{experience, walking};
use fastrsc_server::protocol::{chat_cipher, outbound};
use fastrsc_world::spawn::{NpcLoc, SceneryLoc};
use std::cell::Cell;
use std::rc::Rc;

const DEFAULT_TICK: i32 = 640;

/// Enciphered lines of 39 bytes and more, as the 235 client is sent them.
const LONG_LINE_BITS: i32 = 38 * 8 + 1;

/// `Functions.normalizeTicks` (Functions.java:38-44).
fn normalize_ticks(ticks: i32, tick_duration: i32) -> i32 {
    if tick_duration == DEFAULT_TICK {
        return ticks;
    }
    let ratio = f64::from(DEFAULT_TICK) / f64::from(tick_duration);
    (ratio * f64::from(ticks)).ceil() as i32
}

/// `Functions.calcDelay` (Functions.java:53-55): the ticks a line said waits, 4 for a line whose 235 chat-cipher
/// encoding is 39 bytes or more, else 3, whichever client the world serves,
/// a deliberate deviation (design §2, U215).
fn calc_delay(message: &str) -> i32 {
    if chat_cipher::bit_length(message) >= LONG_LINE_BITS { 4 } else { 3 }
}

/// The wait after a line, in this world's ticks.
fn line_wait(cx: &Cx, message: &str) -> i32 {
    let tick = world(cx, |w| w.game_tick);
    normalize_ticks(calc_delay(message), tick)
}

fn is_null_word(message: &str) -> bool {
    message.eq_ignore_ascii_case("null")
}

fn line(message: &impl NullableStr) -> Result<&str> {
    message.get().ok_or_else(Fault::null)
}

/// The NPC of an argument, null for none.
fn npc_of(npc: Option<Npc>) -> Result<Option<NpcId>> {
    npc.map(handles::npc_id).transpose()
}

/// `NpcInteraction.setInteractions(npc, player, NPC_TALK_TO)` unless the player is fighting.
fn talk_to(w: &mut GameWorld, npc: Option<NpcId>, p: PlayerId) {
    if let Some(n) = npc
        && !w.player(p).mob.in_combat()
    {
        actions::set_interactions(w, n, p, Interaction::NpcTalkTo);
    }
}

/// `Functions.mes(String...)` (Functions.java:196-206): quest-type messages, the literal "null" skipped.
pub fn mes(cx: &Cx, messages: &[impl AsRef<str>]) -> Result<()> {
    let owner = cx.context()?.owner;
    for message in messages {
        if !is_null_word(message.as_ref()) {
            engine(cx, |w| server_message(w, owner, MessageType::QUEST, message.as_ref()))?;
        }
    }
    Ok(())
}

/// `Functions.mez` (Functions.java:214-247): each key's line in the player's language. A line starts with its
/// message type's digit, then ";" for plain text or "@" for text ending in a five-character colour code.
pub fn mez(cx: &Cx, message_keys: &[impl AsRef<str>]) -> Result<()> {
    let owner = cx.context()?.owner;
    for key in message_keys {
        let key = key.as_ref();
        if key.eq_ignore_ascii_case("null") {
            continue;
        }
        let message = world(cx, |w| mez_of(w, owner, key));
        let info = crate::lang::text::substring(&message, 1, 2)?;
        let mut content = "Cabbage".to_string();
        let mut colour = None;
        let length = crate::lang::text::length(&message);
        match info.as_str() {
            ";" => content = crate::lang::text::substring_from(&message, 2)?,
            "@" => {
                content = crate::lang::text::substring(&message, 2, length - 5)?;
                colour = Some(crate::lang::text::substring_from(&message, length - 5)?);
            }
            _ => {}
        }
        let kind = match crate::lang::text::parse_int(&crate::lang::text::substring(&message, 0, 1)?) {
            Ok(id) => MessageType::lookup(cx, id)?.unwrap_or(MessageType::GAME),
            Err(_) => {
                world(cx, |w| {
                    let locale = w.player(owner).preferred_language.clone();
                    w.log(&format!("Bad message type in mez: \"{message}\";; player language locale: {locale}"));
                });
                MessageType::GAME
            }
        };
        // ActionSender.sendMessage with no sender and no icon (ActionSender.java:1241-1263): a colour that is
        // not empty goes with the message.
        let r#type = kind.get_rs_id();
        engine(cx, |w| match colour.filter(|c| !c.is_empty()) {
            Some(colour) => actions::send(
                w,
                owner,
                outbound::ServerMessageColoured {
                    icon: 0,
                    r#type,
                    message: content,
                    sender: None,
                    colour: Some(colour),
                },
            ),
            None => actions::send(w, owner, outbound::ServerMessage { icon: 0, r#type, message: content }),
        })?;
    }
    Ok(())
}

/// `Functions.mes(Npc, String...)` (Functions.java:173-189): game messages; an NPC that is gone frees the player
/// and ends them.
pub fn mes_npc_strs(cx: &Cx, npc: Option<Npc>, messages: &[impl AsRef<str>]) -> Result<()> {
    let owner = cx.context()?.owner;
    let npc = npc_of(npc)?;
    for message in messages {
        if !is_null_word(message.as_ref()) {
            if let Some(n) = npc
                && world(cx, |w| w.npc(n).mob.removed)
            {
                world(cx, |w| set_busy(w, owner, false));
                return Ok(());
            }
            engine(cx, |w| server_message(w, owner, MessageType::GAME, message.as_ref()))?;
        }
    }
    Ok(())
}

/// `Functions.config` (Functions.java:1878-1884): the context player's config.
pub fn config(cx: &Cx) -> Result<Option<ServerConfiguration>> {
    cx.context()?;
    Ok(Some(ServerConfiguration(handles::make(Tag::Config, 0))))
}

/// `Functions.deliverMessage` (Functions.java:292-312): the player's line, said to the NPC or to itself; whether an
/// NPC that is gone ended the lines, the player freed.
fn deliver_message(w: &mut GameWorld, p: PlayerId, npc: Option<NpcId>, message: &str) -> bool {
    if is_null_word(message) {
        return false;
    }
    if let Some(n) = npc
        && w.npc(n).mob.removed
    {
        set_busy(w, p, false);
        return true;
    }
    let recipient = npc.map_or(MobRef::Player(p), MobRef::Npc);
    let mob = &mut w.player_mut(p).mob;
    mob.chat = Some(ChatLine::said(message.to_string(), Some(recipient)));
    mob.plugin_chat = true;
    false
}

/// The NPC `say` and `qsay` speak to, the script's when none is named, the interaction set
/// (Functions.java:257-261).
fn spoken_to(cx: &Cx, player: Option<Player>, npc: Option<Npc>) -> Result<(Option<PlayerId>, Option<NpcId>)> {
    let context = cx.context()?.clone();
    let npc = match npc_of(npc)? {
        Some(n) => Some(n),
        None => world(cx, |w| context.interacting_npc(w)),
    };
    let player = player.map(handles::player_id).transpose()?;
    if npc.is_some() {
        let p = player.ok_or_else(Fault::null)?;
        world(cx, |w| talk_to(w, npc, p));
    }
    Ok((player, npc))
}

/// `Functions.say(Player, Npc, String...)` (Functions.java:256-269): each line said to the NPC, then as many ticks
/// as its length asks; an NPC that is gone ends it.
pub async fn say(cx: &Cx, player: Option<Player>, npc: Option<Npc>, messages: &[impl NullableStr]) -> Result<()> {
    let (player, npc) = spoken_to(cx, player, npc)?;
    for message in messages {
        let p = player.ok_or_else(Fault::null)?;
        let message = line(message)?;
        if world(cx, |w| deliver_message(w, p, npc, message)) {
            return Ok(());
        }
        crate::pure::delay(cx, line_wait(cx, message)).await?;
    }
    Ok(())
}

/// `Functions.qsay` (Functions.java:278-290): as `say`, with no wait.
pub fn qsay(cx: &Cx, player: Player, npc: Option<Npc>, messages: &[impl AsRef<str>]) -> Result<()> {
    let (player, npc) = spoken_to(cx, Some(player), npc)?;
    for message in messages {
        let p = player.ok_or_else(Fault::null)?;
        if world(cx, |w| deliver_message(w, p, npc, message.as_ref())) {
            return Ok(());
        }
    }
    Ok(())
}

/// `Functions.say(Player, String)` (Functions.java:314-317): no plugin flag, unlike the other `say`.
pub async fn say_player_str(cx: &Cx, player: Player, message: &str) -> Result<()> {
    let p = handles::player_id(player)?;
    world(cx, |w| {
        w.player_mut(p).mob.chat = Some(ChatLine::said(message.to_string(), Some(MobRef::Player(p))));
    });
    crate::pure::delay(cx, line_wait(cx, message)).await
}

/// `Functions.npcsay` (Functions.java:657-678): each line the NPC says to the player, then the wait; the literal
/// "null" says nothing but still waits. An NPC that is gone ends it.
pub async fn npcsay(cx: &Cx, player: Option<Player>, npc: Option<Npc>, messages: &[impl NullableStr]) -> Result<()> {
    let npc = npc_of(npc)?;
    let player = player.map(handles::player_id).transpose()?;
    if npc.is_some() {
        let p = player.ok_or_else(Fault::null)?;
        world(cx, |w| talk_to(w, npc, p));
    }
    for message in messages {
        let message = line(message)?;
        if !is_null_word(message)
            && let Some(n) = npc
        {
            if world(cx, |w| w.npc(n).mob.removed) {
                return Ok(());
            }
            let recipient = player.map(MobRef::Player);
            world(cx, |w| w.npc_mut(n).mob.chat = Some(ChatLine::said(message.to_string(), recipient)));
        }
        player.ok_or_else(Fault::null)?;
        crate::pure::delay(cx, line_wait(cx, message)).await?;
    }
    Ok(())
}

/// `MenuOptionListener` (model/MenuOptionListener.java): the reply is the owner's option.
struct MenuOptionListener {
    owner: PlayerId,
    options: Vec<Option<String>>,
}

impl MenuHandler for MenuOptionListener {
    fn options(&self) -> Option<Vec<Option<String>>> {
        Some(self.options.clone())
    }

    fn option(&self, index: i32) -> Option<String> {
        self.options.get(usize::try_from(index).ok()?)?.clone()
    }

    /// `Player.setOption` (Player.java:1382-1387): an option of -1 drops the menu.
    fn handle_reply(
        &mut self,
        world: &mut GameWorld,
        option: i32,
        _reply: Option<&str>,
    ) -> std::result::Result<(), EngineFault> {
        world.player_mut(self.owner).option = option;
        Ok(())
    }

    fn stays_after_cancel(&self) -> bool {
        false
    }
}

/// `ActionSender.sendMenu` (ActionSender.java:1203-1222): a client that shows fewer options is told of the rest as
/// quest messages first.
fn send_menu(w: &mut GameWorld, p: PlayerId, options: &[String]) -> std::result::Result<(), EngineFault> {
    let shown = usize::try_from(w.player(p).profile.max_menu_options).unwrap_or(0);
    if options.len() > shown {
        actions::quest_message(w, p, "@red@There is a bug in the server which prevented you from seeing all options.")?;
        actions::quest_message(w, p, "@ran@Please report this! @whi@You are missing these options:")?;
        for (i, option) in options.iter().enumerate().skip(shown) {
            actions::quest_message(w, p, &format!("@ora@{}) @whi@{option}", i + 1))?;
        }
    }
    actions::send(w, p, outbound::Menu { options: options.to_vec() })
}

/// `Functions.multiMenuNeedsCancel` (reference Functions.java:375-383): five minutes, an NPC another player wants
/// for 20 s, or the menu gone.
fn multi_menu_needs_cancel(w: &GameWorld, start: i64, p: PlayerId, npc: Option<NpcId>) -> bool {
    let now = w.game_time();
    let tick = w.game_tick;
    let five_minutes = now - start > i64::from(normalize_ticks(500, tick)) * i64::from(tick);
    five_minutes
        || npc.is_some_and(|n| w.npc(n).player_wants_npc && now - start >= w.scaled_game_ms(20000))
        || w.player(p).menu_handler.is_none()
}

pub async fn multi_player_strs(cx: &Cx, player: Player, options: &[impl NullableStr]) -> Result<i32> {
    multi_player_npc_bool_strs(cx, player, None, true, options).await
}

pub async fn multi(cx: &Cx, player: Player, npc: Option<Npc>, options: &[impl NullableStr]) -> Result<i32> {
    multi_player_npc_bool_strs(cx, player, npc, true, options).await
}

/// `Functions.multi` (Functions.java:327-373): the menu, then a poll once a tick, in the plugin's own slot of the
/// tick, until a reply or a cancel. With an NPC: one that is gone cancels at once; it holds the menu's start, and
/// another player who talks to it since takes it. No player is ever marked under attack (Player.java:2980-2988),
/// so the poll ends by no other way.
pub async fn multi_player_npc_bool_strs(
    cx: &Cx,
    player: Player,
    npc: Option<Npc>,
    send_to_client: bool,
    options: &[impl NullableStr],
) -> Result<i32> {
    multi_loop(cx, player, npc_of(npc)?, send_to_client, options, false).await
}

/// The menu and its poll; `context_say` is RuneScript's, whose chosen line is said to the script's NPC as it is
/// then (RuneScript.java:277-333).
pub(crate) async fn multi_loop(
    cx: &Cx,
    player: Player,
    npc: Option<NpcId>,
    send_to_client: bool,
    options: &[impl NullableStr],
    context_say: bool,
) -> Result<i32> {
    let p = handles::player_id(player)?;
    let start = world(cx, |w| w.game_time());
    if let Some(n) = npc {
        if world(cx, |w| w.npc(n).mob.removed) {
            engine(cx, |w| actions::reset_menu_handler(w, p))?;
            return Ok(-1);
        }
        world(cx, |w| {
            talk_to(w, npc, p);
            let npc = w.npc_mut(n);
            npc.multi_timeout = start;
            npc.player_wants_npc = false;
        });
    }
    let listed: Vec<Option<String>> = options.iter().map(|o| o.get().map(str::to_string)).collect();
    engine(cx, |w| {
        actions::reset_menu_handler(w, p)?;
        w.player_mut(p).menu_handler = Some(Box::new(MenuOptionListener { owner: p, options: listed.clone() }));
        Ok(())
    })?;
    // `List.of(options)` (ActionSender.java:1221) takes no null.
    let shown: Vec<String> = listed.iter().cloned().collect::<Option<_>>().ok_or_else(Fault::null)?;
    engine(cx, |w| send_menu(w, p, &shown))?;
    loop {
        if let Some(n) = npc {
            let timeout = world(cx, |w| w.npc(n).multi_timeout);
            if timeout == -1 || timeout > start {
                engine(cx, |w| actions::reset_menu_handler(w, p))?;
                return Ok(-1);
            }
        }
        let option = world(cx, |w| w.player(p).option);
        if option != -1 {
            let chosen = usize::try_from(option).ok().and_then(|i| listed.get(i)).ok_or_else(|| {
                Fault::with(
                    Throwable::ArrayIndexOutOfBoundsException,
                    format!("Index {option} out of bounds for length {}", listed.len()),
                )
            });
            if npc.is_some()
                && let Some(text) = chosen?
                && send_to_client
            {
                let to = if context_say { None } else { npc.map(handles::npc) };
                say(cx, Some(player), to, &[text.as_str()]).await?;
            }
            return Ok(world(cx, |w| w.player(p).option));
        } else if world(cx, |w| multi_menu_needs_cancel(w, start, p, npc)) {
            engine(cx, |w| actions::reset_menu_handler(w, p))?;
            return Ok(-1);
        }
        crate::pure::delay(cx, 1).await?;
    }
}

/// `Functions.give` (Functions.java:372-381): one item a slot for what does not stack.
pub fn give(cx: &Cx, player: Option<Player>, item: i32, amt: i32) -> Result<()> {
    use crate::eng::api::model::container::inventory::add;
    use crate::eng::objects::item_made;
    let p = handles::player_id(player.ok_or_else(Fault::null)?)?;
    let stackable =
        world(cx, |w| fastrsc_server::player::items::def(w, item).map(|d| d.is_stackable)).ok_or_else(Fault::null)?;
    if !stackable && amt > 1 {
        for _ in 0..amt {
            add(cx, p, item_made(cx, item, 1, false), true)?;
        }
    } else {
        add(cx, p, item_made(cx, item, amt, false), true)?;
    }
    Ok(())
}

/// `Functions.ifheld(Player, int)` (Functions.java:562-566).
pub fn ifheld_player_i32(cx: &Cx, player: Player, item: i32) -> Result<bool> {
    use crate::eng::api::model::container::inventory::has;
    let p = handles::player_id(player)?;
    Ok(world(cx, |w| {
        has(w, p, item, Some(false)) || fastrsc_server::player::items::equipment_slot_of(w.player(p), item) != -1
    }))
}

/// `Functions.ifheld(Player, int, int)` (Functions.java:576-585): un-noted in the inventory, and the equipment
/// tab's slot where the world has one.
pub fn ifheld(cx: &Cx, player: Player, id: i32, amt: i32) -> Result<bool> {
    use crate::eng::api::model::container::inventory::count;
    let p = handles::player_id(player)?;
    Ok(world(cx, |w| {
        let mut amount = count(w, p, id, Some(false));
        if w.config.custom.want_equipment_tab {
            let slot = fastrsc_server::player::items::equipment_slot_of(w.player(p), id);
            if let Some(worn) = usize::try_from(slot).ok().and_then(|s| w.player(p).equipment[s].as_ref()) {
                amount = amount.wrapping_add(worn.amount());
            }
        }
        amount >= amt
    }))
}

/// `Functions.startbatch` (Functions.java:1096-1110).
pub fn startbatch(cx: &Cx, total_batch: i32) -> Result<()> {
    crate::eng::batch::start(cx, total_batch)
}

/// `Functions.updatebatch` (Functions.java:1130-1132).
pub fn updatebatch(cx: &Cx) -> Result<()> {
    crate::eng::batch::update(cx)
}

/// `Functions.isbatchcomplete` (Functions.java:1134-1137).
pub fn isbatchcomplete(cx: &Cx) -> Result<bool> {
    crate::eng::batch::is_complete(cx)
}

/// `Functions.stopbatch` (Functions.java:1121-1124).
pub fn stopbatch(cx: &Cx) -> Result<()> {
    crate::eng::batch::stop(cx)
}

/// `Functions.updatebatchlocation` (Functions.java:1126-1128).
pub fn updatebatchlocation(cx: &Cx, location: Option<crate::api::model::point::Point>) -> Result<()> {
    let (x, y) = crate::eng::api::model::point::xy(location.ok_or_else(Fault::null)?)?;
    crate::eng::batch::set_location(cx, x, y)
}

/// `Functions.thinkbubble` (Functions.java:142-154): the player faces the NPC it deals with, and shows the item over
/// its head.
pub fn thinkbubble(cx: &Cx, item: Option<Item>) -> Result<()> {
    let context = cx.context()?.clone();
    let owner = context.owner;
    if let Some(n) = world(cx, |w| context.interacting_npc(w)) {
        world(cx, |w| {
            let (x, y) = (w.npc(n).mob.x, w.npc(n).mob.y);
            w.player_mut(owner).mob.face(x, y);
        });
    }
    let id = crate::eng::objects::item(cx, item.ok_or_else(Fault::null)?)?.item.id();
    world(cx, |w| w.player_mut(owner).action_bubble = id);
    Ok(())
}

/// `Functions.ifinterrupted` (Functions.java:1082-1090): the walk's interruption counts only with batch
/// progression.
pub fn ifinterrupted(cx: &Cx) -> Result<bool> {
    let context = cx.context()?;
    if !world(cx, |w| w.config.custom.batch_progression) {
        return Ok(false);
    }
    Ok(context.interrupted())
}

/// `Functions.resetGnomeCooking` (Functions.java:1866-1868).
pub fn reset_gnome_cooking(cx: &Cx, player: Player) -> Result<()> {
    handles::player_id(player)?;
    crate::eng::api::model::cache::cache_remove(cx, handles::part(player, Tag::Cache), Some("gnome_recipe"))
}

/// `Functions.resetGnomeBartending` (Functions.java:1870-1872).
pub fn reset_gnome_bartending(cx: &Cx, player: Player) -> Result<()> {
    handles::player_id(player)?;
    crate::eng::api::model::cache::cache_remove(cx, handles::part(player, Tag::Cache), Some("cocktail_recipe"))
}

/// `Functions.startsWithVowel` (Functions.java:1260-1263).
pub fn starts_with_vowel(_cx: &Cx, test_string: &str) -> Result<bool> {
    let Some(first) = test_string.encode_utf16().next() else {
        return Err(Fault::with(Throwable::StringIndexOutOfBoundsException, "Index 0 out of bounds for length 0"));
    };
    let lower = fastrsc_java::character::to_lower_case(u32::from(first));
    Ok("aeiou".chars().any(|v| v as u32 == lower))
}

/// `new Npc(world, NPCLoc)`, `setShouldRespawn(false)` and `World.registerNpc` (Npc.java:108-138,
/// World.java:660-670), the engine's.
fn spawn_npc(w: &mut GameWorld, id: i32, x: i32, y: i32, radius: i32) -> std::result::Result<NpcId, EngineFault> {
    // An id with no definition: `new Npc` reads the definition's stats (Npc.java:108-141).
    if w.image.definitions.npc(id).is_none() {
        return Err(EngineFault::null_pointer());
    }
    let n = w.register_npc(NpcLoc {
        id,
        start_x: x,
        start_y: y,
        min_x: x.wrapping_sub(radius),
        max_x: x.wrapping_add(radius),
        min_y: y.wrapping_sub(radius),
        max_y: y.wrapping_add(radius),
    })?;
    w.npc_mut(n).should_respawn = false;
    Ok(n)
}

/// `DelayedEvent`'s delay in ticks: the ms rounded up to whole ticks (DelayedEvent.java:15-17).
pub(crate) fn delayed_event_ticks(w: &GameWorld, ms: i32) -> i64 {
    (f64::from(ms) / f64::from(w.game_tick)).ceil() as i64
}

/// A `SingleEvent` of `time` ms that removes the NPC.
fn remove_npc_after(w: &mut GameWorld, n: NpcId, time: i32, descriptor: &str) {
    let ticks = delayed_event_ticks(w, time);
    w.add_event(WorldEvent::of(descriptor, ticks, move |w: &mut GameWorld| w.remove_npc(n)));
}

fn world_of(world: World) -> Result<()> {
    if handles::is(world.0, Tag::World) { Ok(()) } else { Err(Fault::null()) }
}

/// `Functions.addnpc(World, id, x, y)` (Functions.java:498-503); `new Npc(world, id, x, y)` roams 5 about the tile
/// (Npc.java:96-98).
pub fn addnpc_world_i32_i32_i32(cx: &Cx, world: World, id: i32, x: i32, y: i32) -> Result<Option<Npc>> {
    world_of(world)?;
    Ok(Some(handles::npc(engine(cx, |w| spawn_npc(w, id, x, y, 5))?)))
}

/// `Functions.addnpc(World, id, x, y, time)` (Functions.java:517-527).
pub fn addnpc(cx: &Cx, world: World, id: i32, x: i32, y: i32, time: i32) -> Result<Option<Npc>> {
    world_of(world)?;
    let n = engine(cx, |w| {
        let n = spawn_npc(w, id, x, y, 5)?;
        remove_npc_after(w, n, time, "Spawn NPC Timed");
        Ok(n)
    })?;
    Ok(Some(handles::npc(n)))
}

/// `Functions.addnpc(Player, id, x, y, radius, time)` (Functions.java:505-515).
pub fn addnpc_player_i32_i32_i32_i32_i32(
    cx: &Cx,
    player: Player,
    id: i32,
    x: i32,
    y: i32,
    radius: i32,
    time: i32,
) -> Result<Option<Npc>> {
    handles::player_id(player)?;
    let n = engine(cx, |w| {
        let n = spawn_npc(w, id, x, y, radius)?;
        remove_npc_after(w, n, time, "Spawn Radius NPC Timed");
        Ok(n)
    })?;
    Ok(Some(handles::npc(n)))
}

/// `Functions.changenpc` (Functions.java:701-710): the new NPC registered on the old one's tile with the default
/// box, then the old one removed, which respawns unless only shifted.
pub fn changenpc(cx: &Cx, n: Option<Npc>, new_id: i32, only_shift: bool) -> Result<Option<Npc>> {
    let old = handles::npc_id(n.ok_or_else(Fault::null)?)?;
    let new = engine(cx, |w| {
        let (x, y) = (w.npc(old).mob.x, w.npc(old).mob.y);
        let new = spawn_npc(w, new_id, x, y, 5)?;
        if only_shift {
            w.npc_mut(old).should_respawn = false;
        }
        w.remove_npc(old)?;
        Ok(new)
    })?;
    Ok(Some(handles::npc(new)))
}

/// `Functions.delnpc` (Functions.java:688-691).
pub fn delnpc(cx: &Cx, n: Option<Npc>, should_respawn: bool) -> Result<()> {
    let n = handles::npc_id(n.ok_or_else(Fault::null)?)?;
    engine(cx, |w| {
        w.npc_mut(n).should_respawn = should_respawn;
        w.remove_npc(n)
    })
}

/// `Functions.npcattack` (Functions.java:684-686): `Npc.setChasing` (Npc.java:1082-1084).
pub fn npcattack(cx: &Cx, npc: Option<Npc>, npc2: Option<Npc>) -> Result<()> {
    let n = handles::npc_id(npc.ok_or_else(Fault::null)?)?;
    let target = handles::npc_id(npc2.ok_or_else(Fault::null)?)?;
    world(cx, |w| {
        w.npc_mut(n).state = State::Aggro;
        w.set_npc_target(n, Some(MobRef::Npc(target)));
    });
    Ok(())
}

/// `Functions.npcWalkFromPlayer` (Functions.java:1461-1465): an NPC on the player's tile steps off it.
pub fn npc_walk_from_player(cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
    let p = handles::player_id(player)?;
    let n = handles::npc_id(n.ok_or_else(Fault::null)?)?;
    engine(cx, |w| {
        if (w.player(p).mob.x, w.player(p).mob.y) == (w.npc(n).mob.x, w.npc(n).mob.y) {
            fastrsc_server::npc::npc_ai::move_to_adjacent_tile(w, n)?;
        }
        Ok(())
    })
}

/// The pick of the three `*nearvisnpc`: the script's context read first, the pick made its interaction.
fn pick_npc(cx: &Cx, pick: impl FnOnce(&GameWorld) -> Option<NpcId>) -> Result<Option<Npc>> {
    let context = cx.context()?.clone();
    Ok(world(cx, |w| {
        let picked = pick(w);
        if let Some(n) = picked {
            context.set_interacting_npc(w, n);
        }
        picked.map(handles::npc)
    }))
}

/// Whether the NPC is of an id asked for, not busy and within the square of `radius` about the player
/// (`Entity.withinRange(Point, int)`, Entity.java:62-66).
fn near(w: &GameWorld, p: PlayerId, n: NpcId, ids: &[i32], radius: i32) -> bool {
    let (npc, at) = (w.npc(n), &w.player(p).mob);
    ids.contains(&npc.id) && npc.mob.within_range_of(at, radius) && !npc.mob.busy
}

/// The last match of the last radius below `radius` that has one (Functions.java:609-627).
fn closest(w: &GameWorld, p: PlayerId, ids: &[i32], radius: i32) -> Option<NpcId> {
    let in_view = fastrsc_server::view::npcs_in_view(w, p);
    let mut closest = None;
    for next in 0..radius {
        for &n in &in_view {
            if near(w, p, n, ids, next) {
                closest = Some(n);
            }
        }
    }
    closest
}

/// `Functions.ifnearvisnpc(Player, npcId, radius)` (Functions.java:609-627): an NPC of the id in view, not busy,
/// within each radius below `radius` in turn; the last match in the last pass wins, and becomes the script's
/// interaction.
pub fn ifnearvisnpc(cx: &Cx, player: Option<Player>, npc_id: i32, radius: i32) -> Result<Option<Npc>> {
    cx.context()?;
    let p = handles::player_id(player.ok_or_else(Fault::null)?)?;
    pick_npc(cx, |w| closest(w, p, &[npc_id], radius))
}

/// `Functions.ifnearvisnpc(Player, radius, npcId...)` (Functions.java:629-649): as the other, for any of the ids.
pub fn ifnearvisnpc_player_i32_i32s(cx: &Cx, player: Player, radius: i32, npc_id: &[i32]) -> Result<Option<Npc>> {
    cx.context()?;
    let p = handles::player_id(player)?;
    pick_npc(cx, |w| closest(w, p, npc_id, radius))
}

/// `Functions.lowestnearvisnpc`: of the NPCs of the id in view, not busy, within `reach` tiles, the one of the
/// lowest index, a deliberate deviation (design §2, U189).
pub fn lowestnearvisnpc(cx: &Cx, player: Player, npc_id: i32, reach: i32) -> Result<Option<Npc>> {
    cx.context()?;
    let p = handles::player_id(player)?;
    pick_npc(cx, |w| {
        let mut lowest: Option<NpcId> = None;
        for n in fastrsc_server::view::npcs_in_view(w, p) {
            if near(w, p, n, &[npc_id], reach) && lowest.is_none_or(|l| w.npc(n).index < w.npc(l).index) {
                lowest = Some(n);
            }
        }
        lowest
    })
}

/// `Functions.zonefirstnearvisnpc`: as [`lowestnearvisnpc`], an NPC in the player's own 8×8 zone before any
/// outside it, a deliberate deviation (design §2, U227).
pub fn zonefirstnearvisnpc(cx: &Cx, player: Player, npc_id: i32, reach: i32) -> Result<Option<Npc>> {
    cx.context()?;
    let p = handles::player_id(player)?;
    pick_npc(cx, |w| {
        let (zone_x, zone_y) = (w.player(p).mob.x >> 3, w.player(p).mob.y >> 3);
        let mut best: Option<NpcId> = None;
        let mut best_in_zone = false;
        for n in fastrsc_server::view::npcs_in_view(w, p) {
            if !near(w, p, n, &[npc_id], reach) {
                continue;
            }
            let npc = w.npc(n);
            let in_zone = npc.mob.x >> 3 == zone_x && npc.mob.y >> 3 == zone_y;
            let better = match best {
                None => true,
                Some(b) => in_zone && !best_in_zone || in_zone == best_in_zone && npc.index < w.npc(b).index,
            };
            if better {
                best = Some(n);
                best_in_zone = in_zone;
            }
        }
        best
    })
}

/// `Functions.inArray(int, int[])` (Functions.java:1251-1258).
pub fn in_array(_cx: &Cx, o: i32, o_array: Option<Arr<i32>>) -> Result<bool> {
    Ok(o_array.ok_or_else(Fault::null)?.to_vec().contains(&o))
}

/// `Functions.inArray(Object, Object...)` (Functions.java:1242-1249): the same object, or an equal one.
pub fn in_array_object_objects(cx: &Cx, o: Obj, o_array: &[Obj]) -> Result<bool> {
    for object in o_array {
        if o.equals(cx, object.clone())? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `Functions.inArray(Object[], Object...)` (Functions.java:1183-1192).
pub fn in_array_objects_objects(cx: &Cx, os: Arr<Obj>, o_array: &[Obj]) -> Result<bool> {
    for o in os.to_vec() {
        if in_array_object_objects(cx, o, o_array)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `Functions.compareItemsIds` (Functions.java:1273-1275): the two ids, either way round.
pub fn compare_items_ids(cx: &Cx, item1: Item, item2: Item, id_a: i32, id_b: i32) -> Result<bool> {
    let first = crate::eng::objects::item(cx, item1)?.item.id();
    if first == id_a && crate::eng::objects::item(cx, item2)?.item.id() == id_b {
        return Ok(true);
    }
    if first != id_b {
        return Ok(false);
    }
    Ok(crate::eng::objects::item(cx, item2)?.item.id() == id_a)
}

/// A stat's place in a player's arrays, as Java indexes them.
fn stat(levels: usize, i: i32) -> Result<usize> {
    usize::try_from(i).ok().filter(|i| *i < levels).ok_or_else(|| {
        Fault::with(Throwable::ArrayIndexOutOfBoundsException, format!("Index {i} out of bounds for length {levels}"))
    })
}

fn level(cx: &Cx, p: PlayerId, i: i32) -> Result<i32> {
    world(cx, |w| stat(w.player(p).level.len(), i).map(|i| w.player(p).level[i]))
}

fn max_level(cx: &Cx, p: PlayerId, i: i32) -> Result<i32> {
    world(cx, |w| stat(w.player(p).max_level.len(), i).map(|i| w.player(p).max_level[i]))
}

/// `Skills.setLevel(skill, level, true, false)` of a player (Skills.java:106-122), the engine's.
fn set_level(cx: &Cx, p: PlayerId, skill: i32, level: i32) -> Result<()> {
    let skill = world(cx, |w| stat(w.player(p).level.len(), skill))?;
    engine(cx, |w| experience::set_level(w, p, skill, level, true))
}

/// `Functions.getCurrentLevel` (Functions.java:1356-1358).
pub fn get_current_level(cx: &Cx, player: Option<Player>, i: i32) -> Result<i32> {
    level(cx, handles::player_id(player.ok_or_else(Fault::null)?)?, i)
}

/// `Functions.getMaxLevel` (Functions.java:1360-1362).
pub fn get_max_level(cx: &Cx, player: Option<Player>, i: i32) -> Result<i32> {
    max_level(cx, handles::player_id(player.ok_or_else(Fault::null)?)?, i)
}

/// `Functions.setCurrentLevel` (Functions.java:1368-1370).
pub fn set_current_level(cx: &Cx, player: Player, skill: i32, level: i32) -> Result<()> {
    set_level(cx, handles::player_id(player)?, skill, level)
}

/// A percent of a level, truncated: `(int) ((level * percent) / 100.0)`.
fn percent_of(level: i32, percent: i32) -> i32 {
    (f64::from(level.wrapping_mul(percent)) / 100.0) as i32
}

/// `Functions.addstat` (Functions.java:396-404): the current level up by the constant and a percent of itself,
/// capped at the same boost of the maximum.
pub fn addstat(cx: &Cx, player: Player, stat_id: i32, constant: i32, percent: i32) -> Result<()> {
    let p = handles::player_id(player)?;
    let max_stat = max_level(cx, p, stat_id)?;
    let current = level(cx, p, stat_id)?;
    let max_boost = max_stat.wrapping_add(constant).wrapping_add(percent_of(max_stat, percent));
    let new_level = current.wrapping_add(constant).wrapping_add(percent_of(current, percent)).min(max_boost);
    set_level(cx, p, stat_id, new_level)
}

/// `Functions.substat` (Functions.java:412-425): hits taken as damage, with its splat; any other stat set down.
pub fn substat(cx: &Cx, player: Player, stat_id: i32, constant: i32, percent: i32) -> Result<()> {
    let p = handles::player_id(player)?;
    let current = level(cx, p, stat_id)?;
    let damage = constant.wrapping_add(percent_of(current, percent));
    if stat_id == crate::eng::api::constants::skill::id_of(cx, "HITS") {
        return engine(cx, |w| fastrsc_server::combat::damage_player(w, p, damage));
    }
    set_level(cx, p, stat_id, current.wrapping_sub(damage))
}

/// `Functions.healstat` (Functions.java:433-442): up by the constant and a percent of the maximum (of the current
/// level with `HEALSTAT_ON_CURRENT_STAT`), never past the maximum.
pub fn healstat(cx: &Cx, player: Player, stat_id: i32, constant: i32, percent: i32) -> Result<()> {
    let p = handles::player_id(player)?;
    let current = level(cx, p, stat_id)?;
    let scale =
        if world(cx, |w| w.config.client.healstat_on_current_stat) { current } else { max_level(cx, p, stat_id)? };
    let new_level = current.wrapping_add(constant).wrapping_add(percent_of(scale, percent));
    set_level(cx, p, stat_id, new_level.min(max_level(cx, p, stat_id)?))
}

/// `Functions.isstatup` (Functions.java:448-450).
pub fn isstatup(cx: &Cx, mob: Mob, stat_id: i32) -> Result<bool> {
    match handles::mob_ref(mob)? {
        MobRef::Player(p) => Ok(level(cx, p, stat_id)? > max_level(cx, p, stat_id)?),
        MobRef::Npc(n) => world(cx, |w| {
            let npc = w.npc(n);
            let i = stat(npc.level.len(), stat_id)?;
            Ok(npc.level[i] > npc.max_level[i])
        }),
    }
}

/// `Functions.incStat` (Functions.java:1277-1279).
pub fn inc_stat(cx: &Cx, player: Player, skill_id: i32, base_xp: i32, var_xp: i32) -> Result<()> {
    inc_stat_player_i32_i32_i32_bool(cx, player, skill_id, base_xp, var_xp, false)
}

/// `Functions.incStat` (Functions.java:1281-1286): the quest's experience scales with the stat's level, awarded as
/// `Player.incQuestExp` awards it.
pub fn inc_stat_player_i32_i32_i32_bool(
    cx: &Cx,
    player: Player,
    skill_id: i32,
    base_xp: i32,
    var_xp: i32,
    use_fatigue: bool,
) -> Result<()> {
    if skill_id != crate::eng::api::constants::skill::id_of(cx, "NONE") && base_xp > 0 && var_xp >= 0 {
        let p = handles::player_id(player)?;
        let amount = max_level(cx, p, skill_id)?.wrapping_mul(var_xp).wrapping_add(base_xp);
        return engine(cx, |w| experience::award_quest(w, p, skill_id as usize, amount, use_fatigue));
    }
    Ok(())
}

/// `Functions.incQP` (Functions.java:1288-1295).
pub fn inc_qp(cx: &Cx, player: Player, quest_points: i32, show_message: bool) -> Result<()> {
    let p = handles::player_id(player)?;
    if show_message {
        let plural = if quest_points > 1 { "s" } else { "" };
        let message = format!("@gre@You haved gained {quest_points} quest point{plural}!");
        engine(cx, |w| server_message(w, p, MessageType::GAME, &message))?;
    }
    if quest_points > 0 {
        world(cx, |w| {
            let player = w.player_mut(p);
            player.quest_points = player.quest_points.wrapping_add(quest_points);
        });
    }
    Ok(())
}

/// `Functions.getQuestStage(Player, int)` (Functions.java:1510-1512): 0 for a quest not begun
/// (Player.java:1412-1417).
pub fn get_quest_stage_player_i32(cx: &Cx, player: Player, quest_id: i32) -> Result<i32> {
    let p = handles::player_id(player)?;
    Ok(world(cx, |w| w.player(p).quests().get(&quest_id).copied().unwrap_or(0)))
}

/// `Functions.getQuestStage(Player, QuestInterface)` (Functions.java:1503-1505).
pub fn get_quest_stage(cx: &Cx, player: Player, quest: Rc<dyn QuestInterface>) -> Result<i32> {
    handles::player_id(player)?;
    let id = quest.get_quest_id(cx)?;
    get_quest_stage_player_i32(cx, player, id)
}

/// `Functions.atQuestStage(Player, int, int)` (Functions.java:1341-1343).
pub fn at_quest_stage_player_i32_i32(cx: &Cx, player: Player, q_id: i32, stage: i32) -> Result<bool> {
    Ok(get_quest_stage_player_i32(cx, player, q_id)? == stage)
}

/// `Functions.atQuestStage(Player, QuestInterface, int)` (Functions.java:1348-1350).
pub fn at_quest_stage(cx: &Cx, player: Player, quest: Rc<dyn QuestInterface>, stage: i32) -> Result<bool> {
    Ok(get_quest_stage(cx, player, quest)? == stage)
}

/// `Functions.atQuestStages(Player, int, int...)` (Functions.java:1323-1331): any of the stages, every one tested.
pub fn at_quest_stages(cx: &Cx, player: Player, q_id: i32, stage: &[i32]) -> Result<bool> {
    let mut flag = false;
    for s in stage {
        if at_quest_stage_player_i32_i32(cx, player, q_id, *s)? {
            flag = true;
        }
    }
    Ok(flag)
}

/// `Functions.atQuestStages(Player, QuestInterface, int...)` (Functions.java:1305-1313).
pub fn at_quest_stages_player_quest_interface_i32s(
    cx: &Cx,
    player: Player,
    quest: Rc<dyn QuestInterface>,
    stage: &[i32],
) -> Result<bool> {
    let mut flag = false;
    for s in stage {
        if at_quest_stage(cx, player, quest.clone(), *s)? {
            flag = true;
        }
    }
    Ok(flag)
}

/// `Functions.setQuestStage` (Functions.java:1521-1523): `Player.updateQuestStage` (Player.java:2859-2865), which
/// a world of OpenPK points leaves alone.
pub fn set_quest_stage(cx: &Cx, player: Player, quest: Rc<dyn QuestInterface>, stage: i32) -> Result<()> {
    let p = handles::player_id(player)?;
    let id = quest.get_quest_id(cx)?;
    engine(cx, |w| {
        if w.config.custom.want_openpk_points {
            return Ok(());
        }
        w.player_mut(p).set_quest_stage(id, stage)?;
        fastrsc_server::login::world_entry::send_quest_info(w, p, id, stage)
    })
}

/// `Functions.displayTeleportBubble` (Functions.java:1372-1377), the engine's.
pub fn display_teleport_bubble(cx: &Cx, player: Player, x: i32, y: i32, tele_grab: bool) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| walking::teleport_bubble(w, p, x, y, tele_grab))
}

/// `Functions.random` (Functions.java:1471-1473).
pub fn random(cx: &Cx, low: i32, high: i32) -> Result<i32> {
    crate::eng::api::util::rsc::data_conversions::random(cx, low, high)
}

/// `Functions.teleport` (Functions.java:537-539): `Player.teleport(x, y, false)`, the engine's.
pub fn teleport(cx: &Cx, player: Player, x: i32, y: i32) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| walking::teleport(w, p, x, y, false))
}

/// `Functions.boundaryTeleport` (Functions.java:1874-1876): a step through, not a teleport.
pub fn boundary_teleport(cx: &Cx, player: Option<Player>, location: Point) -> Result<()> {
    let p = handles::player_id(player.ok_or_else(Fault::null)?)?;
    let (x, y) = crate::eng::api::model::point::xy(location)?;
    engine(cx, |w| walking::set_location(w, p, x, y))
}

/// `Functions.canReceive` (Functions.java:1265-1267): the client knows the item.
pub fn can_receive(cx: &Cx, player: Player, item: Item) -> Result<bool> {
    let p = handles::player_id(player)?;
    let id = crate::eng::objects::item(cx, item)?.item.id();
    Ok(world(cx, |w| w.player(p).profile.max_item_id >= id))
}

/// A registered object's fields, which its view keeps once it is gone (GameObject.java:20-26).
fn loc_of(cx: &Cx, object: GameObject) -> Result<(ObjectId, SceneryLoc)> {
    if object.0 == crate::handle::Handle::UNSET {
        return Err(Fault::null());
    }
    let o = crate::eng::api::model::entity::game_object::engine_object(cx, object)?
        .ok_or_else(|| Fault::not_built("GameObject made by content and not registered"))?;
    Ok((o, world(cx, |w| w.scenery_changes.get(o).loc)))
}

/// `GameObject.getLoc` of a registered object (GameObject.java:205-207): its fields, the id it stands in for and
/// its owner, as content registered it.
fn game_loc_of(cx: &Cx, o: ObjectId) -> (SceneryLoc, i32, Option<String>) {
    world(cx, |w| {
        let o = w.scenery_changes.get(o);
        (o.loc, o.perm_id, o.owner.clone())
    })
}

/// `World.registerGameObject` (World.java:498-582): the engine's `SceneryChanges.register`, the object standing in
/// for `perm_id`, `owner`'s.
pub(crate) fn register_object(
    w: &mut GameWorld,
    loc: SceneryLoc,
    perm_id: i32,
    owner: Option<String>,
) -> std::result::Result<ObjectId, EngineFault> {
    let o = w.register_scenery(loc)?;
    let made = w.scenery_changes.get_mut(o);
    made.perm_id = perm_id;
    made.owner = owner;
    Ok(o)
}

/// `World.delayedSpawnObject` (World.java:189-198): a `SingleEvent` that registers a new object at the location;
/// forcing a full block, the tile's traversal mask then takes `FULL_BLOCK_C` (64) whatever the object's
/// definition. One pending respawn of a scenery to its tile, a deliberate deviation (design §2, U237): a later one
/// of the same scenery replaces it; a boundary's, or another scenery's for the tile, keeps every pending respawn.
pub(crate) fn delayed_spawn_object(
    state: &Rc<WorldState>,
    w: &mut GameWorld,
    loc: SceneryLoc,
    perm_id: i32,
    owner: Option<String>,
    respawn_time: i32,
    force_full_block: bool,
) {
    let tile = if loc.r#type == 0 { (i64::from(loc.x) << 32) | (i64::from(loc.y) & 0xffff_ffff) } else { -1 };
    let me: Rc<Cell<Option<EventId>>> = Rc::new(Cell::new(None));
    let (held, mine) = (state.clone(), me.clone());
    let ticks = delayed_event_ticks(w, respawn_time);
    let event = w.events.make(WorldEvent::of("Delayed Spawn Object", ticks, move |w: &mut GameWorld| {
        if tile != -1 {
            let mut pending = held.pending_scenery_respawns.borrow_mut();
            if pending.get(&tile).is_some_and(|p| Some(p.0) == mine.get()) {
                pending.remove(&tile);
            }
        }
        register_object(w, loc, perm_id, owner.clone())?;
        if force_full_block {
            if !fastrsc_world::map::world_area::within_world(loc.x, loc.y) {
                return Err(fastrsc_server::model::scenery_changes::outside_world(loc.x, loc.y));
            }
            w.collision.set(loc.x, loc.y, 64);
        }
        Ok(())
    }));
    me.set(Some(event));
    if tile != -1 {
        let before = state.pending_scenery_respawns.borrow().get(&tile).copied();
        if let Some((pending, id)) = before
            && id == loc.id
        {
            w.stop_event(pending);
        }
        state.pending_scenery_respawns.borrow_mut().insert(tile, (event, loc.id));
    }
    w.add_made_event(event);
    w.events.release(event);
}

/// `Functions.addloc(World, GameObjectLoc, time)` (Functions.java:533-535): the delayed spawn is itself queued, as
/// an immediate event.
fn add_loc_after(cx: &Cx, loc: SceneryLoc, perm_id: i32, owner: Option<String>, time: i32) -> Result<()> {
    let state = cx.statics::<WorldState>()?;
    world(cx, |w| {
        w.add_event(WorldEvent::of("Delayed Add Game Object", 0, move |w: &mut GameWorld| {
            delayed_spawn_object(&state, w, loc, perm_id, owner.clone(), time, false);
            Ok(())
        }));
    });
    Ok(())
}

pub fn addloc(cx: &Cx, world: World, loc: GameObjectLoc, time: i32) -> Result<()> {
    world_of(world)?;
    let l = crate::eng::api::external::game_object_loc::get(cx, loc)?;
    add_loc_after(cx, l.loc, l.perm_id, l.owner.clone(), time)
}

/// `Functions.delloc` (Functions.java:598-600): the engine's `SceneryChanges.unregister`.
pub fn delloc(cx: &Cx, o: Option<GameObject>) -> Result<()> {
    let (o, _) = loc_of(cx, o.ok_or_else(Fault::null)?)?;
    engine(cx, |w| w.unregister_scenery(o))
}

/// `World.replaceGameObject` (World.java:735-738) of an object by one content makes for it.
fn replace(cx: &Cx, o: ObjectId, new: SceneryLoc, perm_id: i32) -> Result<()> {
    engine(cx, |w| {
        w.unregister_scenery(o)?;
        register_object(w, new, perm_id, None).map(|_| ())
    })
}

/// `Functions.changeloc(obj, delay, replaceID)` (Functions.java:591-596): the replacement put in place, standing
/// in for the object, the original back after the delay.
pub fn changeloc(cx: &Cx, obj: Option<GameObject>, delay: i32, replace_id: i32) -> Result<()> {
    let (o, _) = loc_of(cx, obj.ok_or_else(Fault::null)?)?;
    let (loc, perm_id, owner) = game_loc_of(cx, o);
    engine(cx, |w| register_object(w, SceneryLoc { id: replace_id, ..loc }, loc.id, None))?;
    add_loc_after(cx, loc, perm_id, owner, delay)
}

/// The object swapped for one of another id on its tile (`changeloc(obj, new GameObject(...))`).
fn swap(cx: &Cx, obj: GameObject, id: i32) -> Result<()> {
    let (o, loc) = loc_of(cx, obj)?;
    replace(cx, o, SceneryLoc { id, ..loc }, id)
}

fn message(cx: &Cx, p: PlayerId, text: &str) -> Result<()> {
    engine(cx, |w| server_message(w, p, MessageType::GAME, text))
}

/// `Functions.closeCupboard` (Functions.java:1539-1542).
pub fn close_cupboard(cx: &Cx, obj: GameObject, player: Player, cupboard_id: i32) -> Result<()> {
    swap(cx, obj, cupboard_id)?;
    message(cx, handles::player_id(player)?, "You close the cupboard")
}

/// `Functions.openCupboard` (Functions.java:1544-1547).
pub fn open_cupboard(cx: &Cx, obj: GameObject, player: Player, cupboard_id: i32) -> Result<()> {
    swap(cx, obj, cupboard_id)?;
    message(cx, handles::player_id(player)?, "You open the cupboard")
}

/// `Functions.closeGenericObject` (Functions.java:1549-1554).
pub fn close_generic_object(
    cx: &Cx,
    obj: GameObject,
    player: Player,
    object_id: i32,
    messages: &[impl AsRef<str>],
) -> Result<()> {
    open_generic_object(cx, obj, player, object_id, messages)
}

/// `Functions.openGenericObject` (Functions.java:1556-1561): the object swapped for its open one, then the lines.
pub fn open_generic_object(
    cx: &Cx,
    obj: GameObject,
    player: Player,
    object_id: i32,
    messages: &[impl AsRef<str>],
) -> Result<()> {
    swap(cx, obj, object_id)?;
    for line in messages {
        message(cx, handles::player_id(player)?, line.as_ref())?;
    }
    Ok(())
}

/// `Functions.openChest(obj, delay, chestID)` (Functions.java:1525-1529): the open chest now, the closed one back
/// after the delay in milliseconds.
pub fn open_chest(cx: &Cx, obj: Option<GameObject>, delay: i32, chest_id: i32) -> Result<()> {
    let obj = obj.ok_or_else(Fault::null)?;
    let (o, _) = loc_of(cx, obj)?;
    let (loc, perm_id, owner) = game_loc_of(cx, o);
    swap(cx, obj, chest_id)?;
    add_loc_after(cx, loc, perm_id, owner, delay)
}

/// `Functions.openChest(obj)` (Functions.java:1531-1537): chest 339, back after three ticks.
pub fn open_chest_game_object(cx: &Cx, obj: Option<GameObject>) -> Result<()> {
    loc_of(cx, obj.ok_or_else(Fault::null)?)?;
    let delay = world(cx, |w| w.config.game.game_tick.wrapping_mul(3));
    open_chest(cx, obj, delay, 339)
}

/// `Functions.isObject` (Functions.java:1492-1494).
pub fn is_object(cx: &Cx, obj: GameObject, i: i32) -> Result<bool> {
    Ok(loc_of(cx, obj)?.1.id == i)
}

/// Where a door or a wall puts a player through it, by its direction (Functions.java:1563-1615, :1617-1685,
/// :1695-1764); `corners` is the diagonal tiles each of the three verbs adds to the two diagonal directions.
fn through(loc: &SceneryLoc, at: (i32, i32), corners: &[(i32, (i32, i32))]) -> Vec<(i32, i32)> {
    let (ox, oy, px, py) = (loc.x, loc.y, at.0, at.1);
    let mut to = Vec::new();
    if loc.direction == 0 {
        to.push(if (ox, oy) == (px, py) { (ox, oy - 1) } else { (ox, oy) });
    }
    if loc.direction == 1 {
        to.push(if (ox, oy) == (px, py) { (ox - 1, oy) } else { (ox, oy) });
    }
    let sides: &[(i32, i32)] = match loc.direction {
        2 => &[(0, 1), (-1, 0), (0, -1), (1, 0)],
        3 => &[(0, -1), (1, 0), (0, 1), (-1, 0)],
        _ => &[],
    };
    let diagonal = corners.iter().filter(|(d, _)| *d == loc.direction).map(|(_, c)| c);
    if let Some((dx, dy)) = sides.iter().chain(diagonal).find(|(dx, dy)| ox == px + dx && oy == py + dy) {
        to.push((ox + dx, oy + dy));
    }
    to
}

fn teleport_each(cx: &Cx, p: PlayerId, to: Vec<(i32, i32)>) -> Result<()> {
    for (x, y) in to {
        engine(cx, |w| walking::teleport(w, p, x, y, false))?;
    }
    Ok(())
}

fn position(cx: &Cx, p: PlayerId) -> (i32, i32) {
    world(cx, |w| (w.player(p).mob.x, w.player(p).mob.y))
}

/// `Functions.doTentDoor` (Functions.java:1563-1615): through a tent's door by its direction, from either side; a
/// diagonal door from its front or back tiles.
pub fn do_tent_door(cx: &Cx, object: GameObject, player: Player) -> Result<()> {
    let (_, loc) = loc_of(cx, object)?;
    let p = handles::player_id(player)?;
    let at = position(cx, p);
    teleport_each(cx, p, through(&loc, at, &[(2, (1, 1)), (2, (-1, -1))]))
}

/// `Functions.doDoor(object, player)` (Functions.java:1691-1693).
pub fn do_door(cx: &Cx, object: GameObject, player: Player) -> Result<()> {
    do_door_game_object_player_i32(cx, object, player, 11)
}

/// The door replaced (or removed for -1), its own put back after `delay` ms; false when it is that id already,
/// the player told.
fn open(cx: &Cx, o: ObjectId, loc: SceneryLoc, p: PlayerId, replace_id: i32, delay: i32, sound: bool) -> Result<bool> {
    let (_, perm_id, owner) = game_loc_of(cx, o);
    if loc.id == replace_id {
        message(cx, p, "Nothing interesting happens")?;
        return Ok(false);
    }
    if replace_id == -1 {
        engine(cx, |w| w.unregister_scenery(o))?;
    } else {
        if sound {
            engine(cx, |w| actions::sound(w, p, "opendoor"))?;
        }
        replace(cx, o, SceneryLoc { id: replace_id, ..loc }, replace_id)?;
    }
    add_loc_after(cx, loc, perm_id, owner, delay)?;
    Ok(true)
}

/// `Functions.doDoor(object, player, replaceID)` (Functions.java:1695-1764): the door replaced (or removed for
/// -1), its own put back 3 s later, and the player through it by the door's direction.
pub fn do_door_game_object_player_i32(cx: &Cx, object: GameObject, player: Player, replace_id: i32) -> Result<()> {
    let (o, loc) = loc_of(cx, object)?;
    let p = handles::player_id(player)?;
    if !open(cx, o, loc, p, replace_id, 3000, true)? {
        return Ok(());
    }
    let at = position(cx, p);
    teleport_each(cx, p, through(&loc, at, &[]))
}

/// `Functions.doWallMovePlayer` (Functions.java:1617-1685): the odd-looking walls. With `removeObject`, the wall
/// goes (or becomes `replaceID`) and comes back after `delay`, unless it is that id already; then through it by
/// its direction, a diagonal wall's further two tiles too.
pub fn do_wall_move_player(
    cx: &Cx,
    object: GameObject,
    player: Player,
    replace_id: i32,
    delay: i32,
    remove_object: bool,
) -> Result<()> {
    let (o, loc) = loc_of(cx, object)?;
    let p = handles::player_id(player)?;
    if remove_object && !open(cx, o, loc, p, replace_id, delay, false)? {
        return Ok(());
    }
    let at = position(cx, p);
    teleport_each(cx, p, through(&loc, at, &[(2, (1, 1)), (2, (-1, -1)), (3, (-1, 1)), (3, (1, -1))]))
}

/// `Functions.doGate(player, object)` (Functions.java:1793-1795): the open gate is 181.
pub async fn do_gate_player_game_object(cx: &Cx, player: Player, object: GameObject) -> Result<()> {
    do_gate_player_game_object_i32_point(cx, player, object, 181, None).await
}

/// `Functions.doGate(player, object, replaceID)` (Functions.java:1797-1799).
pub async fn do_gate(cx: &Cx, player: Player, object: GameObject, replace_id: i32) -> Result<()> {
    do_gate_player_game_object_i32_point(cx, player, object, replace_id, None).await
}

/// `Functions.doGate` (Functions.java:1801-1849): the gate swapped for its open one, the player stepped through by
/// the gate's direction (or to a destination within five tiles), the sprite kept, and after two ticks the gate put
/// back as it was.
pub async fn do_gate_player_game_object_i32_point(
    cx: &Cx,
    player: Player,
    object: GameObject,
    replace_id: i32,
    destination: Option<Point>,
) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| actions::sound(w, p, "opendoor"))?;
    let (o, loc) = loc_of(cx, object)?;
    let (_, perm_id, owner) = game_loc_of(cx, o);
    replace(cx, o, SceneryLoc { id: replace_id, ..loc }, replace_id)?;
    let (dir, sprite) = (loc.direction, world(cx, |w| w.player(p).mob.sprite));
    let (px, py) = position(cx, p);
    let destination = destination.map(crate::eng::api::model::point::xy).transpose()?;
    let to = match destination {
        Some((x, y)) if px.wrapping_sub(x).wrapping_abs() <= 5 && py.wrapping_sub(y).wrapping_abs() <= 5 => {
            Some((x, y))
        }
        _ => match dir {
            0 => Some(if px >= loc.x { (loc.x - 1, loc.y) } else { (loc.x, loc.y) }),
            2 => Some(if py <= loc.y { (loc.x, loc.y + 1) } else { (loc.x, loc.y) }),
            4 => Some(if px > loc.x { (loc.x, loc.y) } else { (loc.x + 1, loc.y) }),
            6 => Some(if py >= loc.y { (loc.x, loc.y - 1) } else { (loc.x, loc.y) }),
            _ => None,
        },
    };
    match to {
        Some((x, y)) => {
            let to = crate::eng::api::model::point::location(cx, x, y)?;
            boundary_teleport(cx, Some(player), to)?;
        }
        None => message(cx, p, "Failure - Contact an administrator")?,
    }
    world(cx, |w| w.player_mut(p).mob.set_sprite(sprite));
    crate::pure::delay(cx, 2).await?;
    engine(cx, |w| register_object(w, loc, perm_id, owner).map(|_| ()))
}

/// `Functions.npcYell` (Functions.java:1858-1864): each line set on the NPC by an event of its own, not waited on.
pub fn npc_yell(cx: &Cx, player: Player, npc: Option<Npc>, messages: &[impl AsRef<str>]) -> Result<()> {
    let p = handles::player_id(player)?;
    for message in messages {
        if !is_null_word(message.as_ref()) {
            let n = npc_of(npc)?;
            let line = message.as_ref().to_string();
            world(cx, |w| {
                w.add_event(WorldEvent::of("NPC Yell", 0, move |w: &mut GameWorld| {
                    let n = n.ok_or_else(EngineFault::null_pointer)?;
                    w.npc_mut(n).mob.chat = Some(ChatLine::said(line.clone(), Some(MobRef::Player(p))));
                    Ok(())
                }));
            });
        }
    }
    Ok(())
}

/// `Functions.addobject(id, amount, x, y, player)` (Functions.java:469-471).
pub fn addobject(cx: &Cx, id: i32, amount: i32, x: i32, y: i32, player: Player) -> Result<()> {
    handles::player_id(player)?;
    let world = crate::eng::api::model::world::world::handle();
    let item = crate::api::model::entity::ground_item::GroundItem::new(cx, world, id, x, y, amount, Some(player))?;
    world.register_item(cx, item)
}

/// `Functions.addobject(World, id, amount, x, y)` (Functions.java:481-483).
pub fn addobject_world_i32_i32_i32_i32(cx: &Cx, world: World, id: i32, amount: i32, x: i32, y: i32) -> Result<()> {
    world_of(world)?;
    let item = crate::api::model::entity::ground_item::GroundItem::new(cx, world, id, x, y, amount, None)?;
    world.register_item(cx, item)
}

/// `Functions.addloc(GameObject)` (Functions.java:529-531).
pub fn addloc_game_object(cx: &Cx, o: Option<GameObject>) -> Result<()> {
    crate::eng::api::model::world::world::handle().register_game_object(cx, Some(o.ok_or_else(Fault::null)?))
}

/// `Functions.changeloc(GameObject, GameObject)` (Functions.java:587-589).
pub fn changeloc_game_object_game_object(cx: &Cx, o: Option<GameObject>, new_object: Option<GameObject>) -> Result<()> {
    crate::eng::api::model::world::world::handle().replace_game_object(cx, Some(o.ok_or_else(Fault::null)?), new_object)
}

/// `Functions.addnpc(id, x, y, time, spawnedFor)` (Functions.java:485-496): the NPC's `spawnedFor` names the player.
pub fn addnpc_i32_i32_i32_i32_player(
    cx: &Cx,
    id: i32,
    x: i32,
    y: i32,
    time: i32,
    spawned_for: Player,
) -> Result<Option<Npc>> {
    handles::player_id(spawned_for)?;
    let npc = handles::npc(engine(cx, |w| spawn_npc(w, id, x, y, 5))?);
    npc.set_attribute(cx, "spawnedFor", Obj::Handle(spawned_for.0))?;
    engine(cx, |w| {
        remove_npc_after(w, handles::npc_id(npc).expect("the NPC made above"), time, "Spawn Pet NPC Timed");
        Ok(())
    })?;
    Ok(Some(npc))
}

/// `Functions.ifbankorheld` (Functions.java:731-733).
pub fn ifbankorheld(cx: &Cx, player: Player, id: i32) -> Result<bool> {
    let bank = player.get_bank(cx)?.ok_or_else(Fault::null)?;
    Ok(bank.has_item_id(cx, id)? || ifheld_player_i32(cx, player, id)?)
}

/// `Functions.createGroundItemDelayedRemove` (Functions.java:1475-1483): a drop, never a world spawn, taken off the
/// world after `time` ms.
pub fn create_ground_item_delayed_remove(cx: &Cx, i: GroundItem, time: i32) -> Result<()> {
    let g = handles::ground_item_id(i).ok_or_else(Fault::null)?;
    engine(cx, |w| {
        if w.ground.get(g).loc.is_none() {
            let ticks = delayed_event_ticks(w, time);
            w.add_event(WorldEvent::of("Spawn Ground Item Timed", ticks, move |w: &mut GameWorld| {
                w.unregister_item(g);
                Ok(())
            }));
        }
        Ok(())
    })
}

/// `Functions.completeQuest` (Functions.java:1467-1469): through the quest's reward, which may wait.
pub async fn complete_quest(cx: &Cx, player: Player, quest: Rc<dyn QuestInterface>) -> Result<()> {
    let id = quest.get_quest_id(cx)?;
    player.send_quest_complete(cx, id).await
}

/// `Functions.validatebankpin` (Functions.java:958-985): open with no PIN on the world or none set, or once
/// entered this session; else the PIN entered and checked on the login executor, a tick at a time until it is
/// processed, which sets `bankpin` when it matches.
pub async fn validatebankpin(cx: &Cx, player: Player, n: Option<Npc>) -> Result<bool> {
    let p = handles::player_id(player)?;
    if !world(cx, |w| w.config.bank.want_bank_pins || w.config.bank.tolerate_bank_pins) {
        return Ok(true);
    }
    if !player.get_cache(cx)?.has_key(cx, Some("bank_pin"))? {
        player.set_attribute(cx, "bankpin", Obj::Bool(true))?;
        return Ok(true);
    }
    if player.get_attribute(cx, "bankpin", Some(false))? == Some(true) {
        return Ok(true);
    }
    let Some(pin) = showbankpin(cx, player, n).await? else { return Ok(false) };
    let request = world(cx, |w| w.verify_bank_pin(p, pin));
    while !world(cx, |w| w.bank_pins.processed(request)) {
        crate::pure::delay_one(cx).await?;
    }
    Ok(player.get_attribute(cx, "bankpin", Some(false))? == Some(true))
}

/// `Functions.showbankpin` (Functions.java:739-866): the PIN entered. A custom client gets the keypad and the poll
/// waits a tick at a time for the entry the interface packet leaves in `bank_pin_entered` ("cancel" closes the
/// keypad, none); any other client picks each digit from five-option menus, with the banker's lines when there is a
/// banker. None when cancelled.
async fn showbankpin(cx: &Cx, player: Player, n: Option<Npc>) -> Result<Option<String>> {
    let p = handles::player_id(player)?;
    if player.is_using_custom_client(cx)? {
        engine(cx, |w| actions::send(w, p, outbound::Built { opcode: 135, payload: vec![1] }))?;
        // The literal the poll waits on: an entry the packet leaves is another string, compared by reference.
        let waiting: Rc<String> = Rc::new(String::new());
        let held = waiting.clone();
        world(cx, |w| w.player_mut(p).mob.attributes.put("bank_pin_entered".to_string(), held));
        let entered = loop {
            let now = world(cx, |w| w.player(p).mob.attributes.get(&"bank_pin_entered".to_string()).cloned());
            if let Some(now) = now {
                let now = now.downcast::<String>().map_err(|_| Fault::new(Throwable::ClassCastException))?;
                if !Rc::ptr_eq(&now, &waiting) {
                    break (*now).clone();
                }
            }
            crate::pure::delay_one(cx).await?;
        };
        if entered == "cancel" {
            engine(cx, |w| actions::send(w, p, outbound::Built { opcode: 135, payload: vec![0] }))?;
            return Ok(None);
        }
        return Ok(Some(entered));
    }
    if n.is_some() {
        npcsay(cx, Some(player), n, &["whisper in my ear the bank pin, ok?"]).await?;
    } else {
        player.player_server_message(cx, MessageType::QUEST, Some("Please enter your Bank PIN"))?;
    }
    let mut entered = String::new();
    let mut banker_is_annoyed = false;
    for _ in 0..4 {
        let mut player_satisfied = false;
        let mut pin_num = 0;
        while !player_satisfied {
            if n.is_some() {
                let line = if !banker_is_annoyed {
                    match entered.len() {
                        0 => "first number?",
                        1 => "ok, second number?",
                        2 => "third number?",
                        3 => "aaand final number?",
                        _ => "",
                    }
                } else {
                    match entered.len() {
                        0 => "what's the first number, then?",
                        1 => "what was the second number?",
                        2 => "third number?",
                        3 => "final number.",
                        _ => "",
                    }
                };
                if line.is_empty() {
                    npcsay(cx, Some(player), n, &["all mathematical reason has failed."]).await?;
                    npcsay(cx, Some(player), n, &["goodbye."]).await?;
                    return Ok(None);
                }
                npcsay(cx, Some(player), n, &[line]).await?;
                banker_is_annoyed = false;
            }
            pin_num =
                multi_player_strs(cx, player, &["1 (one)", "2 (two)", "3 (three)", "4 (four)", "-- more --"]).await?;
            if pin_num == -1 {
                return Ok(None);
            }
            if pin_num != 4 {
                pin_num += 1;
                player_satisfied = true;
                continue;
            }
            pin_num =
                multi_player_strs(cx, player, &["5 (five)", "6 (six)", "7 (seven)", "8 (eight)", "-- more --"]).await?;
            if pin_num == -1 {
                return Ok(None);
            }
            if pin_num != 4 {
                pin_num += 5;
                player_satisfied = true;
                continue;
            }
            pin_num = multi_player_strs(
                cx,
                player,
                &["9 (nine)", "0 (zero)", "cycle back to 1", "please cancel", "i love you"],
            )
            .await?;
            match pin_num {
                -1 => return Ok(None),
                0 => {
                    pin_num = 9;
                    player_satisfied = true;
                }
                1 => {
                    pin_num = 0;
                    player_satisfied = true;
                }
                2 => {
                    if n.is_some() {
                        npcsay(cx, Some(player), n, &["ok no big deal, all good"]).await?;
                        banker_is_annoyed = true;
                    }
                }
                3 => {
                    player.reset_menu_handler(cx)?;
                    return Ok(None);
                }
                4 => {
                    if n.is_some() {
                        npcsay(cx, Some(player), n, &["@red@*blushes*"]).await?;
                    } else {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You call out your love to the void, but no one answers."),
                        )?;
                    }
                    return Ok(None);
                }
                _ => {}
            }
        }
        if !(0..=9).contains(&pin_num) {
            return Ok(None);
        }
        entered.push_str(&pin_num.to_string());
    }
    Ok(Some(entered))
}

/// `new BankPinChangeRequest(...)` on the login executor, then a tick at a time until it is processed
/// (Functions.java:884-889).
async fn change_bank_pin(cx: &Cx, player: Player, old_pin: Option<String>, new_pin: Option<String>) -> Result<()> {
    let p = handles::player_id(player)?;
    let request = world(cx, |w| w.change_bank_pin(p, old_pin, new_pin));
    while !world(cx, |w| w.bank_pins.processed(request)) {
        crate::pure::delay_one(cx).await?;
    }
    Ok(())
}

/// `Functions.removebankpin` (Functions.java:868-892).
pub async fn removebankpin(cx: &Cx, player: Player, n: Npc) -> Result<bool> {
    let n = Some(n);
    handles::player_id(player)?;
    if !player.get_cache(cx)?.has_key(cx, Some("bank_pin"))? {
        player.player_server_message(cx, MessageType::QUEST, Some("You do not have a bank pin to remove"))?;
        return Ok(false);
    }
    let Some(old_pin) = showbankpin(cx, player, n).await? else {
        player.player_server_message(cx, MessageType::QUEST, Some("You have cancelled removing your bank pin"))?;
        return Ok(false);
    };
    change_bank_pin(cx, player, Some(old_pin), None).await?;
    Ok(true)
}

/// `Functions.setbankpin` (Functions.java:894-918).
pub async fn setbankpin(cx: &Cx, player: Player, n: Npc) -> Result<bool> {
    let n = Some(n);
    handles::player_id(player)?;
    if player.get_cache(cx)?.has_key(cx, Some("bank_pin"))? {
        player.player_server_message(cx, MessageType::QUEST, Some("You already have a bank pin"))?;
        return Ok(false);
    }
    let Some(new_pin) = showbankpin(cx, player, n).await? else {
        player.player_server_message(cx, MessageType::QUEST, Some("You have cancelled creating your bank pin"))?;
        return Ok(false);
    };
    change_bank_pin(cx, player, None, Some(new_pin)).await?;
    Ok(true)
}

/// `Functions.changebankpin` (Functions.java:920-956).
pub async fn changebankpin(cx: &Cx, player: Player, n: Npc) -> Result<bool> {
    let n = Some(n);
    handles::player_id(player)?;
    if !player.get_cache(cx)?.has_key(cx, Some("bank_pin"))? {
        player.player_server_message(cx, MessageType::QUEST, Some("You do not have a bank pin to change"))?;
        return Ok(false);
    }
    let Some(old_pin) = showbankpin(cx, player, n).await? else {
        player.player_server_message(cx, MessageType::QUEST, Some("You have cancelled changing your bankpin"))?;
        return Ok(false);
    };
    if !player.is_using_custom_client(cx)? {
        npcsay(cx, Some(player), n, &["ok now the new one."]).await?;
    }
    let Some(new_pin) = showbankpin(cx, player, n).await? else {
        player.player_server_message(cx, MessageType::QUEST, Some("You have cancelled changing your bankpin"))?;
        return Ok(false);
    };
    change_bank_pin(cx, player, Some(old_pin), Some(new_pin)).await?;
    Ok(true)
}

/// `Functions.bankpinoptout` (Functions.java:988-1080): a player with no bank PIN asks never to hear of one; a
/// banker not concerned agrees at once (792 stored), one concerned asks why first and stores the answer's index.
/// The opt-out's result is the key's presence.
pub async fn bankpinoptout(cx: &Cx, player: Player, n: Npc, concerned: bool) -> Result<bool> {
    let n = Some(n);
    let p = handles::player_id(player)?;
    let me = Some(player);
    say(cx, me, n, &["Can you please never mention bank pins to me again?"]).await?;
    if player.get_cache(cx)?.has_key(cx, Some("bank_pin"))? {
        npcsay(cx, me, n, &["Err, maybe, but you'll need to remove your existing bank pin first."]).await?;
        return player.get_bank_pin_opt_out(cx);
    }
    // The way out the opt-out's lines end with once it is stored.
    async fn opted_out(cx: &Cx, player: Player, n: Option<Npc>, then: &str) -> Result<()> {
        let me = Some(player);
        npcsay(
            cx,
            me,
            n,
            &[
                then,
                "If some of your items go missing,",
                "please note that we do not insure your items against loss.",
                "If you change your mind about bank pins in the future, use a key on me.",
            ],
        )
        .await?;
        say(cx, me, n, &["Any key in particular?"]).await?;
        npcsay(
            cx,
            me,
            n,
            &["No, just any key will work.", "And I'll set you back up with the latest in inauthentic bank security."],
        )
        .await
    }
    if !concerned {
        npcsay(cx, me, n, &["Gladly."]).await?;
        player.get_cache(cx)?.store_str_i64(cx, Some("bankpin_optout"), 792)?;
        if player.get_bank_pin_opt_out(cx)? {
            opted_out(cx, player, n, "I won't even mention that bank pins are a concept I know about.").await?;
        } else {
            npcsay(cx, me, n, &["yo it failed try again..."]).await?;
        }
        return player.get_bank_pin_opt_out(cx);
    }
    npcsay(cx, me, n, &["Err, are you sure?"]).await?;
    if player.is_using_custom_client(cx)? {
        npcsay(cx, me, n, &["With that inauthentic custom client you're using, they're not even that annoying!"])
            .await?;
        if world(cx, |w| w.player(p).profile.android_client) {
            say(
                cx,
                me,
                n,
                &["yea, but I don't really have a choice to use a more authentic client right now on Android..."],
            )
            .await?;
            npcsay(cx, me, n, &["Fair enough. Maybe in the future that'll change."]).await?;
        } else {
            say(cx, me, n, &["this is just the client I like please don't make fun of me"]).await?;
            npcsay(cx, me, n, &["okay, it's just, have you seen the new launcher?"]).await?;
            npcsay(cx, me, n, &["there are so many better options now!"]).await?;
            npcsay(cx, me, n, &["WinRune, RSC+, web client..."]).await?;
            npcsay(cx, me, n, &["If a more authentic experience is what you're going for,"]).await?;
            npcsay(cx, me, n, &["you should really consider using one of those instead."]).await?;
            crate::pure::delay(cx, 3).await?;
            say(cx, me, n, &["okay maybe. but, the bank pin?"]).await?;
            npcsay(cx, me, n, &["Right"]).await?;
        }
        npcsay(cx, me, n, &["So you're sure you want me to stop even mentioning that enhanced security option?"])
            .await?;
    } else {
        npcsay(cx, me, n, &["You want me to stop even mentioning that enhanced security option?"]).await?;
    }
    let really_opt_out = multi(
        cx,
        player,
        n,
        &[
            "Yes, it's inauthentic.",
            "Yes, I don't think there's really any risk of being hacked.",
            "Yes, I already have a really secure password.",
            "No, actually, I shouldn't disable it...",
        ],
    )
    .await?;
    match really_opt_out {
        0..=2 => {
            npcsay(cx, me, n, &["Understandable."]).await?;
            player.get_cache(cx)?.store_str_i64(cx, Some("bankpin_optout"), i64::from(really_opt_out))?;
            if player.get_bank_pin_opt_out(cx)? {
                if really_opt_out == 1 {
                    npcsay(cx, me, n, &["but, it could happen you know"]).await?;
                    npcsay(cx, me, n, &["Even in a tight-knit small community like this one.", "Regardless,"]).await?;
                } else if really_opt_out == 2 {
                    npcsay(
                        cx,
                        me,
                        n,
                        &[
                            "I mean, maybe you do",
                            "but even with a long password,",
                            "you could still be keylogged or hacked some other way.",
                            "Regardless,",
                        ],
                    )
                    .await?;
                }
                opted_out(cx, player, n, "I won't even mention that bank pins are a concept I know about then.")
                    .await?;
                return player.get_bank_pin_opt_out(cx);
            }
            npcsay(
                cx,
                me,
                n,
                &[
                    "Yep, really and totally completely understandable.",
                    "However, uhm, please try again ok?",
                    "I've err,... dropped my hearing aide or something...",
                ],
            )
            .await?;
            player.get_bank_pin_opt_out(cx)
        }
        3 => {
            npcsay(cx, me, n, &["I knew you had good common sense!"]).await?;
            npcsay(
                cx,
                me,
                n,
                &["We're very glad at the Bank of Runescape to offer this enhanced security feature to you."],
            )
            .await?;
            player.get_bank_pin_opt_out(cx)
        }
        _ => player.get_bank_pin_opt_out(cx),
    }
}

/// `Functions.concat` (Functions.java:1158-1180): two arrays of one component type, end to end, in a new array.
/// The arrays content passes are of the types tried here; another is not built.
pub fn concat<T: Clone + 'static>(_cx: &Cx, array1: T, array2: T) -> Result<T> {
    fn joined<E: Clone + 'static, T: 'static>(a: &T, b: &T) -> Option<T> {
        let a = (a as &dyn std::any::Any).downcast_ref::<Arr<E>>()?;
        let b = (b as &dyn std::any::Any).downcast_ref::<Arr<E>>()?;
        let mut v = a.to_vec();
        v.extend(b.to_vec());
        let r: Box<dyn std::any::Any> = Box::new(Arr::from_vec(v));
        r.downcast::<T>().ok().map(|t| *t)
    }
    joined::<i32, T>(&array1, &array2)
        .or_else(|| joined::<i64, T>(&array1, &array2))
        .or_else(|| joined::<bool, T>(&array1, &array2))
        .or_else(|| joined::<f64, T>(&array1, &array2))
        .or_else(|| joined::<String, T>(&array1, &array2))
        .or_else(|| joined::<Option<String>, T>(&array1, &array2))
        .ok_or_else(|| Fault::not_built("Functions.concat of arrays of another type"))
}
