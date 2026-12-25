//! The packets of a player in the world (`fastrsc.server.player.Packets`): queued as the network reads them, parsed
//! in the player's turn as upstream's parsers read them (parsers/impl/PayloadCustomParser.java and the authentic
//! families') and handled as `PayloadProcessorManager` binds them. Every op upstream binds has its handler here
//! (PayloadProcessorManager.java:22-134).
//!
//! What a handler reaches beyond the world is the server's, handed in as [`Seams`]: the store's security requests,
//! the staff index, the game log, the countdown, the saves. A map control's command (D-map-control) is the map's:
//! no frame here carries its flag.

use super::{
    bank_packets, chat, clans, commands, duels, equip, friends, global_chat, interactions, item_actions, item_use,
    items, new_player, parties, points, prayers, shops, sleep, trades, walking,
};
use crate::action::{actions, following};
use crate::content::{Datum, Trigger, TriggerKind};
use crate::event::WorldEvent;
use crate::fault::{Fault, Kind};
use crate::login::world_entry;
use crate::market;
use crate::model::mob::Attribute;
use crate::model::npc::Interaction;
use crate::model::player::duel::NO_RETREAT;
use crate::model::player::player::Force;
use crate::model::player::player_cache::CacheValue;
use crate::model::{CombatState, GameWorld, MobRef, NpcId, PlayerId};
use crate::net::Frame;
use crate::net::packet_filter::PacketFilter;
use crate::protocol::codecs;
use crate::protocol::inbound::{self, Inbound, Op};
use crate::protocol::jag_words::JagWords;
use crate::protocol::malformed_packet::{MALFORMED_PACKET, malformed};
use crate::protocol::outbound::{self, Outbound};
use crate::protocol::parse_context::ParseContext;
use fastrsc_prelogin::rsa::RsaKeys;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

pub use crate::ops::inbound_log::{DUEL_DECLINABLE, HOSTED, IGNORED, MALFORMED, MAP, WITHHELD};

/// `GameSettingHandler`'s cache settings from index 4 on (GameSettingHandler.java:18-107): whether the value is kept
/// as an Integer (else a Boolean of `value == 1`), and the key; none for an index it ignores.
const SETTINGS: [Option<(bool, &str)>; 47] = [
    None,
    None,
    None,
    None,
    Some((true, "setting_android_longpress")),
    None,
    None,
    Some((false, "setting_android_holdnchoose")),
    Some((false, "block_tab_messages")),
    Some((true, "setting_block_global")),
    Some((false, "p_xp_notifications_enabled")),
    Some((false, "p_block_invites")),
    None,
    None,
    None,
    None,
    Some((true, "setting_volume_function")),
    Some((true, "setting_swipe_rotate_mode")),
    Some((true, "setting_swipe_scroll_mode")),
    Some((true, "setting_press_delay")),
    Some((true, "setting_font_size")),
    Some((false, "setting_hold_choose")),
    Some((true, "setting_swipe_zoom_mode")),
    Some((true, "setting_last_zoom")),
    Some((false, "setting_batch_progressbar")),
    Some((false, "setting_experience_drops")),
    Some((false, "setting_showroof")),
    Some((false, "setting_showfog")),
    Some((true, "setting_ground_items")),
    Some((false, "setting_auto_messageswitch")),
    Some((false, "setting_side_menu")),
    Some((false, "setting_kill_feed")),
    Some((true, "setting_fightmode_selector")),
    Some((true, "setting_experience_counter")),
    Some((false, "setting_inventory_count")),
    Some((false, "setting_floating_nametags")),
    Some((false, "party_block_invites")),
    Some((false, "android_inv_toggle")),
    Some((false, "show_npc_kc")),
    Some((false, "custom_ui")),
    Some((false, "setting_hide_login_box")),
    Some((false, "setting_block_global_friend")),
    Some((false, "setting_showunderground_flicker")),
    Some((true, "setting_status_bar")),
    Some((false, "show_recent_npc_kc")),
    Some((false, "setting_ground_item_names")),
    Some((false, "want_nature_rune_protection")),
];

/// `ItemId.DISK_OF_RETURNING`.
const DISK_OF_RETURNING: i32 = 387;
/// `NpcId.IRONMAN` to `HARDCORE_IRONMAN`.
const IRONMAN: i32 = 799;
const HARDCORE_IRONMAN: i32 = 801;
/// `Player.knownPlayerPids`' length (Player.java:158).
const KNOWN_PLAYERS: usize = 500;

/// What the handlers read of the server's settings and data root.
pub struct Packets {
    /// `security_change_interval_seconds` in game ms.
    pub security_change_millis: i64,
    /// `password_changes`.
    pub password_changes: bool,
    /// `test_capability`: the reference's embedded-only follow target runs.
    pub test_capability: bool,
    /// The login pair, whose RSA decryption the 235 security blocks need.
    pub keys: Arc<RsaKeys>,
    /// The data root's jag words, which a 115 client's chat is decoded with.
    pub jag_words: JagWords,
    /// What the relabel replay found its seats could not send, one line each: the tick, the player, the custom
    /// client's opcode and why. The host reads and clears it (`GameServer.engineRelabelMisses`). D-hosted-engine.
    pub relabel_misses: std::cell::RefCell<Vec<String>>,
}

impl Packets {
    /// A world on its own, in a test: the settings' defaults and no jag words.
    pub fn of(keys: Arc<RsaKeys>) -> Packets {
        Packets {
            security_change_millis: i64::from(crate::settings::SECURITY_CHANGE_SECONDS) * 1000,
            password_changes: true,
            test_capability: false,
            keys,
            jag_words: JagWords::of(None, None),
            relabel_misses: Default::default(),
        }
    }
}

/// A screen `Security` sends once the store's test has passed.
pub type Screen = Box<dyn FnOnce(&mut GameWorld) -> Result<(), Fault> + Send>;

/// What the handlers reach that the server holds beside the world. Each default refuses as not built, naming the
/// Java member; a world on its own in a test answers what its script needs.
pub trait Seams: world_entry::Seams {
    /// This as world entry's seams.
    fn as_entry(&mut self) -> &mut dyn world_entry::Seams;

    /// The periodic save's consumer (`GameServer.autosave`): a save of `p` queued.
    fn save(&mut self, _world: &mut GameWorld, _p: PlayerId) -> Result<(), Fault> {
        Err(Fault::not_built("GameServer.autosave: a save asked for by a packet is not built"))
    }

    /// `Security.loginAttempt`.
    fn login_attempt(&mut self, _world: &mut GameWorld, _ip: &str) -> Result<(), Fault> {
        Err(Fault::not_built("Security.loginAttempt: the security settings are not built"))
    }

    /// `Security.changePassword`: the request, a `RefCell<GenericRequest>`, which says when it has run.
    fn change_password(
        &mut self,
        _world: &mut GameWorld,
        _p: PlayerId,
        _old: &str,
        _new: &str,
    ) -> Result<Attribute, Fault> {
        Err(Fault::not_built("Security.changePassword: the security settings are not built"))
    }

    /// `Security.changeRecovery`: the request, as [`Seams::change_password`]'s.
    fn change_recovery(
        &mut self,
        _world: &mut GameWorld,
        _p: PlayerId,
        _questions: &[String],
        _answers: &[String],
    ) -> Result<Attribute, Fault> {
        Err(Fault::not_built("Security.changeRecovery: the security settings are not built"))
    }

    /// `Security.cancelRecoveryChange`.
    fn cancel_recovery_change(&mut self, _world: &mut GameWorld, _p: PlayerId) -> Result<(), Fault> {
        Err(Fault::not_built("Security.cancelRecoveryChange: the security settings are not built"))
    }

    /// `Security.recoveryScreen`.
    fn recovery_screen(&mut self, _world: &mut GameWorld, _p: PlayerId, _screen: Screen) -> Result<(), Fault> {
        Err(Fault::not_built("Security.recoveryScreen: the security settings are not built"))
    }

    /// `Security.detailsScreen`.
    fn details_screen(&mut self, _world: &mut GameWorld, _p: PlayerId, _screen: Screen) -> Result<(), Fault> {
        Err(Fault::not_built("Security.detailsScreen: the security settings are not built"))
    }

    /// `Security.setDetails`.
    fn set_details(&mut self, _world: &mut GameWorld, _p: PlayerId, _details: &[String]) -> Result<(), Fault> {
        Err(Fault::not_built("Security.setDetails: the security settings are not built"))
    }

    /// `world.gameLog(GAME_REPORTS, ...)` of an abuse report (GameReport.java:22-68): the reporter, the reported
    /// player online or none, the name as given, the reason, and whether it suggests or asks for a mute.
    fn report_logged(
        &mut self,
        _world: &mut GameWorld,
        _reporter: PlayerId,
        _reported: Option<PlayerId>,
        _name: &str,
        _reason: i32,
        _suggests_or_mutes: bool,
    ) -> Result<(), Fault> {
        Err(Fault::not_built("GameWorld.gameLog: an abuse report's row is not built"))
    }

    /// `world.gameLog(GENERIC_LOGS, p, null, line, wall seconds)`: a line of the generic log.
    fn generic_logged(&mut self, _world: &mut GameWorld, _p: PlayerId, _line: &str) -> Result<(), Fault> {
        Err(Fault::not_built("GameWorld.gameLog: a generic log's row is not built"))
    }

    /// `world.countdown.timeUntilShutdown()`.
    fn time_until_shutdown(&mut self, _world: &GameWorld) -> i64 {
        0
    }

    /// `world.ownedScripts`: the scripts the content runs for the player; none without content.
    fn owned_scripts(&mut self, _world: &GameWorld, _p: PlayerId) -> i32 {
        0
    }

    /// `world.link.accept(a, b)`: `a` is saved with `b` ([`GameWorld::link`]).
    fn link(&mut self, world: &mut GameWorld, a: PlayerId, b: PlayerId) -> Result<(), Fault> {
        world.link(a, b);
        Ok(())
    }

    /// `world.saveTogether.accept(a, b)`: `Player.save()` of both at a trade's or a duel's end, their saves
    /// committing together.
    fn save_together(&mut self, _world: &mut GameWorld, _a: PlayerId, _b: PlayerId) -> Result<(), Fault> {
        Err(Fault::not_built("GameWorld.saveTogether: the saves of linked players are not built"))
    }

    /// `world.gameLog(TRADE_LOGS, ...)` (TradeLog.java:21-51): each offer as "id:amount," per item.
    fn trade_logged(
        &mut self,
        _world: &mut GameWorld,
        _p: PlayerId,
        _other: PlayerId,
        _mine: &str,
        _theirs: &str,
    ) -> Result<(), Fault> {
        Err(Fault::not_built("GameWorld.gameLog: a trade log's row is not built"))
    }
}

/// No server: every seam at its default.
pub struct NotBuilt;

impl world_entry::Seams for NotBuilt {}

impl Seams for NotBuilt {
    fn as_entry(&mut self) -> &mut dyn world_entry::Seams {
        self
    }
}

/// What a handler works with beside the world and its player.
pub struct Cx<'a> {
    pub packets: &'a Packets,
    pub seams: &'a mut dyn Seams,
}

/// `PlayerPackets.queue` (GameServer's): a packet read on a joined player's connection. Recorded as the decoder
/// hands it on, before the handler's checks (RSCProtocolDecoder.java:344-352). A packet past the packet filter's
/// rate closes its connection, the packet dropped (RSCConnectionHandler.java:110-115): false then. Any other
/// refreshes the client activity time (reference Player.java:2412-2414), and one that finds more than
/// `packet_limit` waiting is dropped (Player.java:2401-2411).
pub fn queue(
    world: &mut GameWorld,
    filter: &mut PacketFilter,
    p: PlayerId,
    ordinal: u32,
    host: &str,
    hosted: bool,
    f: Frame,
) -> bool {
    if let Some(r) = world.player_mut(p).out.recorder.as_mut() {
        r.received(f.opcode, &f.payload);
    }
    // A hosted seat's commands are held to the engine's own rates (docs/hosted-engine.md §4), not counted here, and
    // never ban its host: a deliberate deviation (design §2, D-hosted-engine).
    if !hosted && !filter.should_allow_packet(world, ordinal, host, true) {
        world.log_line(&format!(
            "Packet {} with size {} not allowed for player {} with IP {host}, closing channel",
            f.opcode,
            f.length,
            world.player(p).username
        ));
        return false;
    }
    let now = world.game_time();
    let limit = world.config.game.packet_limit;
    let player = world.player_mut(p);
    player.last_client_activity = now;
    if player.incoming.len() as i64 <= i64::from(limit) {
        player.incoming.push_back(f);
    }
    true
}

/// `processIncomingPackets` (Player.java:2475-2525) as `PlayerTick.processTick` runs it: nothing once the
/// connection is gone; else each packet waiting, in order. A refusal of the port in a handler, contained, fails that
/// packet's action alone, as a plugin's does (PluginHandler.java:254-272), and the packets behind it are handled. A
/// packet the parser throws on ends the player's turn, the packets behind it left for the next.
pub fn process_incoming(world: &mut GameWorld, p: PlayerId, cx: &mut Cx<'_>) -> Result<(), Fault> {
    if world.player(p).connection_closed {
        return Ok(());
    }
    while let Some(f) = world.player_mut(p).incoming.pop_front() {
        let started = crate::recorded::start();
        let handled = handle_frame(world, p, &f, cx);
        if started != 0 {
            crate::recorded::packet(world.config.game.world_number, world.player(p).database_id(), f.opcode, started);
        }
        match handled {
            Err(e) if e.kind == Kind::Unsupported => {
                let who = crate::not_built::who(world, Some(MobRef::Player(p)));
                world.contain(e, &who, &format!("packet {}", f.opcode))?;
            }
            Err(e) if e.exception == MALFORMED_PACKET && hosted_command(world.player(p), &f) => {
                let message = e.message.clone().unwrap_or_else(|| "null".to_string());
                let line = format!(
                    "A malformed command from hosted player {}, its seat closed: {message}",
                    world.player(p).username
                );
                world.log(&line);
                let player = world.player_mut(p);
                if !player.attached.is_empty() {
                    // A seat beside another session closes alone, its commands still queued dropped, and the
                    // character plays on: a deliberate deviation (design §2, D-attach).
                    player.incoming.retain(|f| !f.hosted);
                    player.drop_hosted = crate::net::engine_frames::CLOSED_MALFORMED;
                    continue;
                }
                // A hosted command the server cannot read closes its seat alone, the rest of its queue dropped, and
                // the player leaves as a lost connection does, a deliberate deviation (design §2, D-hosted-engine).
                player.connection_closed = true;
                player.incoming.clear();
                player.drop_hosted = crate::net::engine_frames::CLOSED_MALFORMED;
                player.unregister_with(
                    Force::WaitUntilCombatEnds,
                    Some(crate::persist::login_history::End::Error),
                    Some("malformed command".to_string()),
                );
                break;
            }
            other => other?,
        }
    }
    Ok(())
}

/// A recorded custom client's packet on a hosted seat (the relabel replay, `Frame::relabel`), as the parse state now
/// reads it: the command that reads into the same record (`hosted_encoder`), as the seat's engine would send it. A
/// packet no command reads into (one the custom parser refuses or reads as nothing, an op or a field no command has)
/// is a miss: it is handled as the custom client's packet, so the replay goes on as recorded.
/// A deliberate deviation (design §2, D-hosted-engine).
fn relabel(world: &GameWorld, p: PlayerId, f: &Frame, packets: &Packets) -> Frame {
    let custom = Frame::read(f.opcode, f.payload.clone(), f.length, f.joined);
    let context = Context { world, p, packets };
    let why = match codecs::decoder(crate::protocol::client_profile::Family::Custom).decode(&custom, &context) {
        Ok(Some(parsed)) => match crate::protocol::hosted_encoder::command(&parsed, &context) {
            Ok(Some(command)) => {
                let fields = command[1..].to_vec();
                let length = fields.len() as i32;
                return Frame {
                    opcode: i32::from(command[0]),
                    payload: fields,
                    length,
                    joined: f.joined,
                    hosted: true,
                    relabel: false,
                    map: false,
                };
            }
            Ok(None) => format!("no command reads into {parsed:?}"),
            Err(e) => format!("the custom parser refuses it: {e}"),
        },
        Ok(None) => "reads as nothing".to_string(),
        Err(e) => format!("the custom parser refuses it: {e}"),
    };
    packets.relabel_misses.borrow_mut().push(format!(
        "{} {} {} {why}",
        world.tick(),
        world.player(p).username,
        f.opcode
    ));
    custom
}

/// Whether a malformed `f` is a hosted seat's to answer for: the player's own where it has one session, else the
/// command's.
fn hosted_command(player: &crate::model::Player, f: &Frame) -> bool {
    if player.attached.is_empty() { player.hosted } else { f.hosted }
}

/// What the parsers read beyond the packet, of the player whose packet is parsed.
struct Context<'a> {
    world: &'a GameWorld,
    p: PlayerId,
    packets: &'a Packets,
}

impl ParseContext for Context<'_> {
    fn logged_in(&self) -> bool {
        self.world.player(self.p).logged_in
    }

    fn duel_declinable(&self) -> bool {
        duels::is_decline(self.world, self.p)
    }

    fn want_bank_notes(&self) -> bool {
        self.world.config.bank.want_bank_notes
    }

    fn want_drop_x(&self) -> bool {
        self.world.config.custom.want_drop_x
    }

    fn want_equipment_tab(&self) -> bool {
        self.world.config.custom.want_equipment_tab
    }

    fn decrypt_rsa(&self, block: &[u8]) -> Result<Vec<u8>, Fault> {
        self.packets
            .keys
            .decrypt(block)
            .map_err(|e| Fault::new(Kind::Runtime, "java.lang.NumberFormatException", Some(e)))
    }

    fn security_change_allowed(&self, op: Op) -> bool {
        match op {
            Op::ChangePass => {
                password_change_open(self.world, self.p, self.packets)
                    && security_change_allowed(self.world, self.p, op, self.packets)
            }
            Op::SetRecovery => {
                self.world.player(self.p).changing_recovery
                    && security_change_allowed(self.world, self.p, op, self.packets)
            }
            _ => true,
        }
    }

    fn session_id(&self) -> i32 {
        self.world.player(self.p).session_id
    }

    fn jag_words(&self) -> &JagWords {
        &self.packets.jag_words
    }
}

/// One packet, as `Player.processIncomingPackets` takes it (Player.java:2486-2525): parsed by the player's family,
/// nothing more for a null, else the menu cancelled unless the op keeps it (PayloadProcessorManager.java:174-188),
/// then its handler. A packet the parser throws on throws before anything is handled.
pub fn handle_frame(world: &mut GameWorld, p: PlayerId, f: &Frame, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let relabelled;
    let f = if f.relabel {
        relabelled = relabel(world, p, f, cx.packets);
        &relabelled
    } else {
        f
    };
    let family = world.player(p).profile.family;
    let (duel, parsed) = {
        let context = Context { world, p, packets: cx.packets };
        let duel = if world.inbound.is_some() && context.duel_declinable() { DUEL_DECLINABLE } else { 0 }
            | if f.map { MAP } else { 0 }
            | if f.hosted { HOSTED } else { 0 };
        // A map control's command is the custom client's, whatever the session's family:
        // a deliberate deviation (design §2, D-map-control). A hosted bot's is a typed command, read into the record
        // the custom client's packet makes: a deliberate deviation (design §2, D-hosted-engine).
        let parsed = if f.hosted {
            crate::protocol::decoder::Decoder::decode(&crate::protocol::hosted_decoder::INSTANCE, f, &context)
        } else {
            codecs::decoder(if f.map { crate::protocol::client_profile::Family::Custom } else { family })
                .decode(f, &context)
        };
        (duel, parsed)
    };
    let parsed = match parsed {
        Ok(parsed) => parsed,
        Err(e) if e.exception == MALFORMED_PACKET || e.kind == Kind::Error => {
            world.inbound_packet(p, f, WITHHELD | MALFORMED | duel);
            return Err(e);
        }
        Err(e) => {
            world.inbound_packet(p, f, WITHHELD | MALFORMED | duel);
            return Err(malformed(format!("packet {} ({} B): {e}", f.opcode, f.payload.len())));
        }
    };
    let Some(parsed) = parsed.filter(|parsed| !f.map || codecs::sends(family, parsed.op())) else {
        // A map control's command of an op the session's own client never sends is dropped:
        // a deliberate deviation (design §2, D-map-control).
        world.inbound_packet(p, f, WITHHELD | IGNORED | duel);
        return Ok(());
    };
    // What a player keeps secret is withheld: a password, recovery answers or details, a bank PIN. A packet the
    // parser refused or took as nothing is withheld too, as what it carries is not known.
    let secret = match &parsed {
        Inbound::SecuritySettings(_) => true,
        Inbound::Options(o) => o.pin.is_some(),
        _ => false,
    };
    world.inbound_packet(p, f, if secret { WITHHELD } else { 0 } | duel);
    if !parsed.op().keeps_menu() {
        cancel_menu_handler(world, p, cx);
    }
    world.audit.scope = Some(std::borrow::Cow::Borrowed(parsed.op().name()));
    let handled = crate::restore::restoring(world, |w| handle(w, p, &parsed, cx), |w| w.audit.scope = None);
    match handled {
        Ok(()) => Ok(()),
        Err(e) if e.kind == Kind::Unsupported => Err(e),
        Err(e) => {
            // A fault of the handler's, a Java Error's too, asks the player to leave once any fight ends, "Malformed
            // packet!", and the packets behind it are handled. The line is logged,
            // a deliberate deviation (design §2, U106).
            let name = world.player_name(p);
            world.log(&format!("Unable to process incoming packets for player with username: {name}: {e}"));
            world.player_mut(p).unregister_with(
                Force::WaitUntilCombatEnds,
                Some(crate::persist::login_history::End::Error),
                Some("malformed packet".to_string()),
            );
            Ok(())
        }
    }
}

/// A parsed packet to its handler, as `PayloadProcessorManager` binds them (PayloadProcessorManager.java:22-134).
pub fn handle(world: &mut GameWorld, p: PlayerId, packet: &Inbound, cx: &mut Cx<'_>) -> Result<(), Fault> {
    match packet {
        Inbound::NoPayload(n) => match n.op {
            // HEARTBEAT: the packet only refreshes the client activity time, as any packet queued does.
            Op::Heartbeat => Ok(()),
            Op::Logout => logout_request(world, p, cx),
            Op::ConfirmLogout => confirm_logout(world, p, cx),
            Op::SkipTutorial => new_player::skip_tutorial(world, p, cx),
            Op::OnBlackHole => black_hole(world, p),
            op => Err(Fault::illegal_state(format!("no parser makes a NoPayload of {}", op.name()))),
        },
        Inbound::MenuOption(m) => menu_reply(world, p, m.option),
        Inbound::Bank(b) => bank_packets::handle(world, p, b, cx),
        Inbound::Shop(s) => shops::handle(world, p, s, cx),
        Inbound::Options(o) => interface_option(world, p, o, cx),
        Inbound::Walk(w) => walk(world, p, w, cx),
        Inbound::PrivacySettings(s) => privacy(world, p, s, cx),
        Inbound::Command(c) => commands::handle(world, p, &c.command, cx),
        Inbound::Prayer(pr) => prayers::handle(world, p, pr.op == Op::PrayerActivated, pr.prayer_id, cx),
        Inbound::GameSetting(g) => game_setting(world, p, g),
        Inbound::PlayerAppearance(a) => new_player::appearance(world, p, a, cx),
        Inbound::CombatStyle(c) => {
            // CombatStyleHandler: 0 controlled to 3 defensive; Player.setCombatStyle sends it back.
            if c.style >= 0 && c.style <= 3 {
                world.player_mut(p).combat_style = c.style;
                send(world, p, outbound::CombatStyle { style: c.style })?;
            }
            Ok(())
        }
        Inbound::Chat(c) => chat::handle(world, p, &chat::client_line(&c.message), cx),
        Inbound::ItemCommand(c) => {
            if c.op == Op::ItemCommand {
                item_actions::command(world, p, c, cx)
            } else {
                item_actions::drop(world, p, c, cx)
            }
        }
        Inbound::Sleep(s) => sleep::sleep_word(world, p, &s.sleep_word, cx),
        Inbound::Friend(fr) => {
            if fr.op == Op::SocialSendPrivateMessage {
                // The parser gives a private message its line.
                let line = fr.message.as_deref().ok_or_else(Fault::null_pointer)?;
                global_chat::private_message(world, p, &fr.player, &chat::client_line(line), cx)
            } else {
                friends::handle(world, p, fr.op, &fr.player, cx)
            }
        }
        Inbound::Equip(e) => match e.op {
            Op::ItemEquipFromInventory | Op::ItemEquipFromBank => equip::equip(world, p, e, cx),
            _ => equip::unequip(world, p, e, cx),
        },
        Inbound::PlayerTrade(t) => trades::handle(world, p, t, cx),
        Inbound::PlayerDuel(d) => duels::handle(world, p, d, cx),
        Inbound::SecuritySettings(s) => security(world, p, s, cx),
        Inbound::TargetPosition(t) => {
            if t.op == Op::GroundItemTake {
                interactions::take(world, p, t.coordinate.x, t.coordinate.y, t.item_id, cx)
            } else if t.op == Op::Blink {
                blink(world, p, t.coordinate.x, t.coordinate.y)
            } else {
                Err(Fault::illegal_state(format!("no parser makes a TargetPosition of {}", t.op.name())))
            }
        }
        Inbound::TargetMob(t) => interactions::handle_target_mob(world, p, t, cx),
        Inbound::TargetObject(t) => interactions::handle_target_object(world, p, t, cx),
        Inbound::Spell(s) => interactions::handle_spell(world, p, s, cx),
        Inbound::ItemOnMob(u) => interactions::handle_item_on_mob(world, p, u, cx),
        Inbound::ItemOnObject(u) => interactions::handle_item_on_object(world, p, u, cx),
        Inbound::ItemOnGroundItem(u) => interactions::handle_item_on_ground_item(world, p, u, cx),
        Inbound::ItemOnItem(u) => item_use::on_item(world, p, u.slot_index1, u.slot_index2, cx),
        Inbound::Report(r) => report(world, p, r, cx),
        // ClientDebugHandler logs the line at debug and answers nothing (ClientDebugHandler.java:17-20).
        Inbound::DebugInfo(_) => Ok(()),
        Inbound::KnownPlayers(k) => known_players(world, p, k),
    }
}

/// `Player.send`.
fn send(world: &mut GameWorld, p: PlayerId, packet: impl Into<Outbound>) -> Result<(), Fault> {
    world.player_mut(p).send(&packet.into())
}

fn attribute<'a, T: 'static>(world: &'a GameWorld, p: PlayerId, key: &str) -> Option<&'a T> {
    world.player(p).mob.attributes.get(&key.to_string()).and_then(|v| v.downcast_ref::<T>())
}

fn put_attribute(world: &mut GameWorld, p: PlayerId, key: &str, value: Attribute) {
    world.player_mut(p).mob.attributes.put(key.to_string(), value);
}

/// The known players packet (`Packets.knownPlayers`): each entry's server index, which the known-player
/// bit tests (Player.java:4096-4103), into an array of 500 (Player.java:158), and no more than it holds. Two
/// deliberate deviations (design §2, U55, U86): the entry's server index is the one tested, and a list of more than
/// 500 is read no further than the array holds.
pub fn known_players(world: &mut GameWorld, p: PlayerId, k: &inbound::KnownPlayers) -> Result<(), Fault> {
    let player = world.player_mut(p);
    let pids = player.known_player_pids.get_or_insert_with(|| vec![0; KNOWN_PLAYERS]);
    let count = k.player_count.min(pids.len() as i32);
    player.known_players_count = count;
    for (i, pid) in pids.iter_mut().enumerate().take(count.max(0) as usize) {
        *pid = *k.player_server_index.get(i).ok_or_else(|| {
            Fault::index_out_of_bounds(format!("Index {i} out of bounds for length {}", k.player_server_index.len()))
        })?;
    }
    Ok(())
}

/// `BlinkHandler.process` (BlinkHandler.java:11-21): a moderator teleports to the tile, with no bubble, and ends a
/// possession; anyone else is only marked suspicious.
fn blink(world: &mut GameWorld, p: PlayerId, x: i32, y: i32) -> Result<(), Fault> {
    if world.player(p).is_mod() {
        walking::teleport(world, p, x, y, false)?;
        if world.player(p).mob.possessing.is_some() {
            following::reset(world, MobRef::Player(p))?;
        }
    } else {
        let name = world.player_name(p);
        world.log(&format!("player {name} suspicious for non mod player tried to blink"));
    }
    Ok(())
}

/// `BlackHoleHandler` (BlackHoleHandler.java:15-34): on the black hole, a player not busy goes back to the dwarven
/// mines, a disk of returning carried is used up, and the client told it is off the hole; a busy one in a fight is
/// told it cannot.
fn black_hole(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    // Point.onBlackHole (Point.java:252-254).
    if !world.player(p).in_bounds(303, 3298, 307, 3302) {
        return Ok(());
    }
    if world.player(p).mob.busy {
        if world.player(p).mob.in_combat() {
            items::message(world, p, "You cannot do that whilst fighting!")?;
        }
        return Ok(());
    }
    walking::teleport(world, p, 311, 3348, false)?;
    items::message(world, p, "you return to the dwarven mines")?;
    if has_unnoted(world, p, DISK_OF_RETURNING) {
        let _ = items::carried_remove(world, p, DISK_OF_RETURNING, 1, false, true)?;
        items::message(world, p, "consuming your disk of returning")?;
    }
    let on = world.player(p).in_bounds(303, 3298, 307, 3302);
    world_entry::send_on_black_hole(world, p, on)
}

/// `CarriedItems.hasCatalogID(id, Optional.of(false))`: an unnoted one in the inventory, or worn on a tab world.
fn has_unnoted(world: &GameWorld, p: PlayerId, id: i32) -> bool {
    let player = world.player(p);
    if player.inventory.iter().any(|i| i.id() == id && !i.noted()) {
        return true;
    }
    world.config.custom.want_equipment_tab && items::equipment_slot_of(player, id) != -1
}

/// The report reasons that need no recent line of the reported player: botting, bug abuse, impersonation and the
/// rest.
fn needs_no_recent_line(reason: i32) -> bool {
    matches!(reason, 4 | 6 | 72 | 70 | 36 | 37 | 38 | 39 | 44)
}

/// `ReportHandler` (ReportHandler.java:19-86; its minute between reports on the game clock, its lines' times on the
/// wall clock): not oneself, a name given, a recent line of the name for most reasons, a minute since the last
/// report (a player mod may report at once), the name an account here; then the thanks, the report's row for staff
/// (`game_reports`), and a moderator's mute when the report asks for one. The Discord post is not made.
fn report(world: &mut GameWorld, p: PlayerId, r: &inbound::Report, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let name = r.target_player_name.as_str();
    if fastrsc_java::string::equals_ignore_case(name, &world.player(p).username) {
        return items::message(world, p, "You can't report yourself!!");
    }
    if name.is_empty() {
        return items::message(world, p, "You must enter a name to report.");
    }
    if !needs_no_recent_line(r.reason) && !world.snapshots.spoke_within_a_minute(name, world.wall_time()) {
        return items::message(
            world,
            p,
            "For that rule you can only report players who have spoken or traded recently.",
        );
    }
    // Player.canReport (Player.java:837-839).
    if !world.player(p).is_player_mod() && world.game_time() - world.player(p).last_report <= 60000 {
        return items::message(
            world,
            p,
            "You already sent an abuse report under 60 secs ago! Do not abuse this system!",
        );
    }
    // GameDatabase.playerExists: MySqlQueries' userToId, a LIKE on the name (MySqlGameDatabase.java:117-127).
    if world.staff_index.like(name).is_none() {
        return items::message(world, p, "Invalid player name.");
    }
    items::message(world, p, "Thank-you, your abuse report has been received.")?;
    world.log(&format!("{} reported {name} for reason {}", world.player(p).username, r.reason));
    // GameReport.java:22-50, :53-68: the reported player's tile, -1 while offline, and its lines of the last minute.
    let reported = world.online_player(crate::protocol::names::username_to_hash(name));
    cx.seams.report_logged(world, p, reported, name, r.reason, r.suggests_or_mutes != 0)?;
    world.player_mut(p).last_report = world.game_time();
    if r.suggests_or_mutes != 0 && world.player(p).is_mod() {
        // ReportHandler.muteCommand (ReportHandler.java:88-101): the command's own parse, then its plugins.
        commands::handle(world, p, &format!("mute {name} -1"), cx)?;
    }
    Ok(())
}

/// Whether the player may ask for a security change of the kind, a password's (`CHANGE_PASS`) or recovery
/// questions' (`SET_RECOVERY`): none of that kind of its own still waiting, and `security_change_interval_seconds`
/// since its last of the kind asked for, whatever came of it. A deliberate deviation (design §2, D-change-password-rate).
fn security_change_allowed(world: &GameWorld, p: PlayerId, kind: Op, packets: &Packets) -> bool {
    if let Some(r) = attribute::<RefCell<crate::login::generic_request::GenericRequest>>(world, p, kind.name())
        && !r.borrow().processed()
    {
        return false;
    }
    match attribute::<i64>(world, p, &format!("{}_at", kind.name())) {
        Some(at) => world.game_time() - at >= packets.security_change_millis,
        None => true,
    }
}

/// Whether the player may change its game password in game: never on a fastrsc link, whose login a token opened and
/// no game password, and on no connection under `password_changes` off. A change refused is answered as a change
/// that is not queued is: the request logged and the IP's login attempt counted, then nothing queued and nothing
/// sent. A deliberate deviation (design §2, D-password-changes).
fn password_change_open(world: &GameWorld, p: PlayerId, packets: &Packets) -> bool {
    packets.password_changes && !world.player(p).linked
}

/// A security change of the kind asked for, refused when [`security_change_allowed`] says so; whether it was not.
fn security_change_asked(world: &mut GameWorld, p: PlayerId, kind: Op, cx: &mut Cx<'_>) -> Result<bool, Fault> {
    if !security_change_allowed(world, p, kind, cx.packets) {
        items::message(world, p, "No changes made, you have made too many attempts. Please try again later.")?;
        return Ok(false);
    }
    let now = world.game_time();
    put_attribute(world, p, &format!("{}_at", kind.name()), Rc::new(now));
    Ok(true)
}

/// Whether a screen's test of the kind (CHANGE_RECOVERY_REQUEST, CANCEL_RECOVERY_REQUEST, CHANGE_DETAILS_REQUEST)
/// runs: none of the kind within `security_change_interval_seconds`; refused, nothing is sent, as nothing is for a
/// screen asked for too soon after the login. A deliberate deviation (design §2, D-security-screen-rate).
fn screen_asked(world: &mut GameWorld, p: PlayerId, kind: Op, cx: &Cx<'_>) -> bool {
    let key = format!("{}_at", kind.name());
    let now = world.game_time();
    if let Some(at) = attribute::<i64>(world, p, &key)
        && now - at < cx.packets.security_change_millis
    {
        return false;
    }
    put_attribute(world, p, &key, Rc::new(now));
    true
}

/// The login's IP as the security settings' lines name it: "null" before the join.
fn login_ip(world: &GameWorld, p: PlayerId) -> String {
    world.player(p).login_ip.clone().unwrap_or_else(|| "null".to_string())
}

/// `SecuritySettingsHandler.process` (SecuritySettingsHandler.java:26-118).
fn security(world: &mut GameWorld, p: PlayerId, s: &inbound::SecuritySettings, cx: &mut Cx<'_>) -> Result<(), Fault> {
    match s.op {
        Op::ChangePass => {
            // SecuritySettingsHandler.java:28-42: the IP's login attempt counted though its answer is not read,
            // then the request, which an authentic client's blocks may have failed (a custom client's never do).
            let ip = login_ip(world, p);
            world.log(&format!("Change password request from: {ip}"));
            cx.seams.login_attempt(world, &ip)?;
            if !password_change_open(world, p, cx.packets) {
                let why = if world.player(p).linked {
                    "a fastrsc link changes no game password"
                } else {
                    "password_changes is off"
                };
                world.log(&format!("{ip} - Pass change refused: {why}"));
                return Ok(());
            }
            if !security_change_asked(world, p, Op::ChangePass, cx)? {
                return Ok(());
            }
            if let Some(passwords) = &s.passwords {
                // The parser gives the old and the new password, or neither.
                let (old, new) = match (passwords.first(), passwords.get(1)) {
                    (Some(old), Some(new)) => (old, new),
                    _ => {
                        return Err(Fault::index_out_of_bounds(format!(
                            "Index {} out of bounds for length {}",
                            passwords.len().min(1),
                            passwords.len()
                        )));
                    }
                };
                let request = cx.seams.change_password(world, p, old, new)?;
                put_attribute(world, p, Op::ChangePass.name(), request);
            }
            Ok(())
        }
        Op::CancelRecoveryRequest => {
            if screen_asked(world, p, s.op, cx) {
                cx.seams.cancel_recovery_change(world, p)?;
            }
            Ok(())
        }
        Op::ChangeRecoveryRequest => change_recovery_request(world, p, cx),
        Op::ChangeDetailsRequest => change_details_request(world, p, cx),
        Op::SetRecovery => set_recovery(world, p, s, cx),
        Op::SetDetails => set_details(world, p, s, cx),
        op => Err(Fault::illegal_argument(format!("not a security settings op: {}", op.name()))),
    }
}

/// `InterfaceOptionHandler` (handlers/InterfaceOptionHandler.java:36-98) for the bank's certificate and note
/// toggles, the bank and inventory swaps, the batch cancel, the iron man and PIN screens, the auction house, clans,
/// parties and OpenPK's points, as `PayloadCustomParser` reads them (PayloadCustomParser.java:875-1022).
fn interface_option(world: &mut GameWorld, p: PlayerId, o: &inbound::Options, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let (option, value, value2, slot, to) = (o.index, o.value, o.value2, o.slot, o.to);
    if world.player(p).mob.in_combat() {
        return items::message(world, p, "You can't do that whilst you are fighting");
    }
    let config = world.config.clone();
    match option {
        0 => {
            if config.bank.want_cert_deposit {
                put_attribute(world, p, "swap_cert", Rc::new(value == 1));
            }
        }
        1 => {
            if config.bank.want_bank_notes {
                put_attribute(world, p, "swap_note", Rc::new(value == 1));
            }
        }
        2..=5 => {
            if config.bank.want_custom_banks {
                match option {
                    2 => items::bank_swap(world, p, slot, to)?,
                    3 => items::bank_insert(world, p, slot, to)?,
                    4 => items::inventory_swap(world, p, slot, to)?,
                    _ => items::inventory_insert(world, p, slot, to)?,
                }
            }
        }
        7 => {
            if config.custom.spawn_iron_man_npcs {
                iron_man_mode(world, p, value, value2)?;
            }
        }
        8 => {
            // handleBankPinEntry (InterfaceOptionHandler.java:247-257): the PIN, or a cancel, for the bank PIN
            // plugin to read.
            if config.bank.want_bank_pins || config.bank.tolerate_bank_pins {
                if value == 0 {
                    // The parser gives option 8 its PIN.
                    let pin = o.pin.as_deref().ok_or_else(Fault::null_pointer)?;
                    if fastrsc_java::string::length(pin) == 4 {
                        put_attribute(world, p, "bank_pin_entered", Rc::new(pin.to_string()));
                    }
                } else if value == 1 {
                    put_attribute(world, p, "bank_pin_entered", Rc::new("cancel".to_string()));
                }
            }
        }
        6 => {
            if config.custom.batch_progression {
                world.interrupt_plugins(p);
            }
        }
        10 => {
            if config.custom.spawn_auction_npcs {
                auction(world, p, value, o.id, o.amount, o.price, cx)?;
            }
        }
        11 => {
            if config.custom.want_clans {
                clans::handle(world, p, o, cx)?;
            }
        }
        12 => {
            if config.party.want_parties {
                parties::handle(world, p, o, cx)?;
            }
        }
        13 if config.custom.want_openpk_points => {
            points::handle(world, p, value, o.amount, cx)?;
        }
        _ => {}
    }
    Ok(())
}

fn iron_man(interface_id: i32, action: i32, r#type: i32, restriction: i32) -> outbound::IronMan {
    outbound::IronMan { interface_id, action, r#type, restriction }
}

/// `handleIronmanMode` (InterfaceOptionHandler.java:135-245): on tutorial island a mode is set outright; off it a
/// player may only drop the mode, or turn a dropped one back to a regular iron man, by talking to a free Iron Man in
/// view; the deactivation setting changes only on the island, the bank PIN choice through an Iron Man as well.
fn iron_man_mode(world: &mut GameWorld, p: PlayerId, value: i32, value2: i32) -> Result<(), Fault> {
    let tutorial = world.player(p).in_bounds(190, 720, 240, 770);
    if value == 0 {
        let mode = value2;
        if !(0..=3).contains(&mode) {
            let name = world.player_name(p);
            world.log(&format!("player {name} suspicious for trying to set invalid ironman mode: {mode}"));
            return Ok(());
        }
        let current = world.player(p).iron_man;
        if mode == current {
            return Ok(());
        }
        if tutorial {
            let player = world.player_mut(p);
            player.iron_man = mode;
            let restriction = player.iron_man_restriction;
            return send(world, p, iron_man(2, 0, mode, restriction));
        }
        match mode {
            0 | 1 => {
                if mode == 1 && current <= 0 || current > 4 {
                    return items::message(world, p, "You cannot become an Ironman after leaving Tutorial Island.");
                }
                if world.player(p).iron_man_restriction != 0 {
                    return items::message(world, p, "Your Ironman status is permanent and cannot be changed.");
                }
                let free = free_iron_man(world, p);
                send(world, p, iron_man(2, 2, 0, 0))?;
                let Some(free) = free else {
                    return items::message(world, p, "The Iron Men are currently busy. Please try again.");
                };
                put_attribute(world, p, "ironman_delete", Rc::new(true));
                put_attribute(world, p, "ironman_mode_new", Rc::new(mode));
                initialize_talk_script(world, free, p);
            }
            2 => items::message(world, p, "You cannot become an Ultimate Ironman after leaving Tutorial Island.")?,
            _ => items::message(world, p, "You cannot become a Hardcore Ironman after leaving Tutorial Island.")?,
        }
    } else if value == 1 {
        let setting = value2;
        if !(0..=1).contains(&setting) {
            let name = world.player_name(p);
            world.log(&format!(
                "player {name} suspicious for trying to set invalid ironman deactivation setting: {setting}"
            ));
            return Ok(());
        }
        if !tutorial {
            return items::message(world, p, "You cannot change this setting after leaving Tutorial Island.");
        }
        if world.player(p).iron_man == 0 {
            return items::message(world, p, "Select an Ironman mode before changing this setting.");
        }
        if setting == 0 {
            if world.player(p).cache.contains_key("bank_pin") {
                let player = world.player_mut(p);
                player.iron_man_restriction = 0;
                let mode = player.iron_man;
                return send(world, p, iron_man(2, 0, mode, 0));
            }
            let free = free_iron_man(world, p);
            send(world, p, iron_man(2, 2, 0, 0))?;
            let Some(free) = free else {
                return items::message(world, p, "The Iron Men are currently busy. Please try again.");
            };
            put_attribute(world, p, "ironman_pin", Rc::new(true));
            initialize_talk_script(world, free, p);
        } else {
            let player = world.player_mut(p);
            player.iron_man_restriction = 1;
            let mode = player.iron_man;
            return send(world, p, iron_man(2, 0, mode, 1));
        }
    }
    Ok(())
}

/// The first Iron Man in the player's view that is not busy (`getNpcsInView`, RegionManager.java:68-78).
fn free_iron_man(world: &GameWorld, p: PlayerId) -> Option<NpcId> {
    crate::view::npcs_in_view(world, p).into_iter().find(|&n| {
        let npc = world.npc(n);
        npc.id >= IRONMAN && npc.id <= HARDCORE_IRONMAN && !npc.mob.busy
    })
}

/// `Npc.initializeTalkScript` (Npc.java:791-803): an "Init Talk Script" event with no owner that sets the talk's
/// interaction and hands `TalkNpc` to the plugins. The event holds the player until it has run.
pub fn initialize_talk_script(world: &mut GameWorld, n: NpcId, p: PlayerId) {
    world.hold_player(p);
    world.add_event(WorldEvent::of("Init Talk Script", 0, move |w: &mut GameWorld| {
        actions::set_interactions(w, n, p, Interaction::NpcTalkTo);
        let npc = w.npc_mut(n);
        npc.multi_timeout = -1;
        npc.player_wants_npc = false;
        let result = w.dispatch(&Trigger { kind: TriggerKind::TalkNpc, player: p, data: &[Datum::Npc(n)] });
        w.release_player(p);
        result.map(|_| ())
    }));
}

/// `IronmanMode`: an ironman, ultimate, hardcore or transfer account (IronmanMode.java, Player.java:544-555).
fn any_iron_man(world: &GameWorld, p: PlayerId) -> bool {
    (1..=4).contains(&world.player(p).iron_man)
}

const TOO_QUICK_BUY: &str = "@ora@[Auction House - Warning] % @whi@ You are acting too quickly, please wait 3 seconds.";
const TOO_QUICK: &str = "@ora@[Auction House - Warning]@whi@ You are acting too quickly, please wait 3 seconds.";
const TOO_QUICK_REFRESH: &str =
    "@ora@[Auction House - Warning]@whi@ You are acting too quickly, please wait 5 seconds.";

fn small_box(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    send(world, p, outbound::Box { big: false, message: text.to_string() })
}

/// `handleAuction` (InterfaceOptionHandler.java:259-354, reference on game time): the iron men refused, nothing
/// unless an auctioneer opened the screen, the 100 total levels, then the action; the exchange time is stamped
/// after any action, refused or not. The three-second waits are unscaled game ms.
fn auction(
    world: &mut GameWorld,
    p: PlayerId,
    action: i32,
    id: i32,
    amount: i32,
    price: i32,
    cx: &mut Cx<'_>,
) -> Result<(), Fault> {
    if any_iron_man(world, p) {
        return items::message(world, p, "As an Ironman, you cannot use the Auction.");
    }
    // While a countdown has time left; once it has run out the house opens again
    // (InterfaceOptionHandler.java:266-269).
    if cx.seams.time_until_shutdown(world) > 0 {
        return items::message(world, p, "Auction house is disabled until server restart!");
    }
    if attribute::<bool>(world, p, "auctionhouse") != Some(&true) {
        return Ok(());
    }
    if world.player(p).total_level() < 100 {
        return small_box(world, p, "You must have 100 total skill before using the auction house.");
    }
    // A buy, a sale or a cancel in a trade or a duel is refused, a deliberate deviation (design §2, U170).
    if (0..=2).contains(&action) && market::trading(world, p) {
        return Ok(());
    }
    let now = world.game_time();
    let last = world.player(p).last_exchange_time;
    match action {
        0 => {
            if now - last < 3000 {
                small_box(world, p, TOO_QUICK_BUY)?;
            } else {
                market::add_buy_auction_item_task(world, p, id, amount)?;
            }
        }
        1 => {
            if now - last < 3000 {
                small_box(world, p, TOO_QUICK)?;
            } else {
                market::add_new_auction_item_task(world, p, id, amount, price)?;
            }
        }
        2 => {
            if now - last < 3000 {
                small_box(world, p, TOO_QUICK)?;
            } else {
                market::add_cancel_auction_item_task(world, p, id)?;
            }
        }
        3 => {
            let last = attribute::<i64>(world, p, "ah_refresh").copied().unwrap_or(now - 5000);
            if now - last < 5000 {
                small_box(world, p, TOO_QUICK_REFRESH)?;
            } else {
                put_attribute(world, p, "ah_refresh", Rc::new(now));
                items::message(world, p, "@gre@[Auction House]@whi@ List has been refreshed!")?;
                market::add_request_open_auction_house_task(world, p)?;
            }
        }
        4 => put_attribute(world, p, "auctionhouse", Rc::new(false)),
        _ => market::add_moderator_delete_item_task(world, p, id)?,
    }
    world.player_mut(p).last_exchange_time = now;
    Ok(())
}

/// `Player.cancelMenuHandler` (Player.java:2671-2677), before the packet's handler: the menu is dropped with no
/// close sent, and the player is no longer busy unless it owns a script besides the menu's (`GameWorld.free`,
/// D-menu-cancel-keeps-busy).
fn cancel_menu_handler(world: &mut GameWorld, p: PlayerId, cx: &mut Cx<'_>) {
    if world.player(p).menu_handler.is_some() {
        let owned = cx.seams.owned_scripts(world, p);
        let player = world.player_mut(p);
        player.canceled_menu_handler = true;
        player.option = -1;
        player.menu_handler = None;
        if owned <= 1 {
            player.mob.busy = false;
        }
    }
}

/// `MenuReplyHandler` (handlers/MenuReplyHandler.java:11-30): the menu closed (a 252) and the reply recorded, which
/// the plugin's poll reads in its event pass. Option 30 answers with no text.
fn menu_reply(world: &mut GameWorld, p: PlayerId, option: i32) -> Result<(), Fault> {
    let Some(mut menu) = world.player_mut(p).menu_handler.take() else { return Ok(()) };
    if option == -1 {
        // The menu stays the player's unless its reply set another.
        let result = menu.handle_reply(world, option, None);
        let player = world.player_mut(p);
        if player.menu_handler.is_none() && menu.stays_after_cancel() {
            player.menu_handler = Some(menu);
        }
        return result;
    }
    let reply = if option == 30 { Some(String::new()) } else { menu.option(option) };
    // Player.resetMenuHandler (Player.java:2659-2669).
    world.player_mut(p).option = -1;
    send(world, p, outbound::Built { opcode: 252, payload: Vec::new() })?;
    match reply {
        None => {
            let name = world.player_name(p);
            world.log(&format!("menu reply with null reply from {name}"));
            Ok(())
        }
        Some(reply) => menu.handle_reply(world, option, Some(&reply)),
    }
}

/// `LogoutRequest` (handlers/LogoutRequest.java:12-23): an unregister request, decided at the logout phase; refused
/// while the player cannot log out, a staff member denying logouts told how to stop. Also a logout its own user
/// asked for elsewhere, before its connection is closed (`GameServer#logOutThenClose`).
pub fn logout_request(world: &mut GameWorld, p: PlayerId, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let owned = cx.seams.owned_scripts(world, p);
    if !world.can_logout(p, owned) {
        send(world, p, outbound::CantLogout {})?;
        if world.player(p).deny_all_logout_requests {
            items::quest_message(world, p, "Type @or2@::stayin@whi@ if you would actually like to log out.")?;
        }
        return Ok(());
    }
    world.player_mut(p).unregister_with(Force::FailInCombat, Some(crate::persist::login_history::End::Logout), None);
    Ok(())
}

/// `Logout` (handlers/Logout.java:12-21), which 38 and 69 send for a logout, their maps having no request: an
/// unregister request when the player can log out, else a staff member denying logouts told how to stop. The logout
/// plugins it runs first do nothing (PlayerLogout.java:8-10, Default.java:304-306).
fn confirm_logout(world: &mut GameWorld, p: PlayerId, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let owned = cx.seams.owned_scripts(world, p);
    if world.can_logout(p, owned) {
        world.player_mut(p).unregister_with(
            Force::FailInCombat,
            Some(crate::persist::login_history::End::Logout),
            None,
        );
    } else if world.player(p).deny_all_logout_requests {
        items::quest_message(world, p, "Type @or2@::stayin@whi@ if you would actually like to log out.")?;
    }
    Ok(())
}

/// `GameSettingHandler` (handlers/GameSettingHandler.java): from index 4 a cache setting and nothing sent; below it
/// one of the three game settings, then all the settings sent. A custom client past 235 sets the index itself, and
/// 3, past the three, is refused as one past 99 is; a deliberate deviation (design §2, U104).
fn game_setting(world: &mut GameWorld, p: PlayerId, g: &inbound::GameSetting) -> Result<(), Fault> {
    let (idx, value) = (g.index, g.value);
    if !(0..=99).contains(&idx) {
        return Ok(());
    }
    if idx >= 4 {
        if let Some(Some((int, key))) = SETTINGS.get(idx as usize) {
            let v = if *int { CacheValue::Int(value) } else { CacheValue::Bool(value == 1) };
            world.player_mut(p).cache.put(*key, v);
        }
        return Ok(());
    }
    if world.player(p).profile.authentic_game_settings {
        authentic_game_setting(world, p, g)?;
        let settings = world_entry::game_settings(world, world.player(p));
        return send(world, p, settings);
    }
    if idx as usize >= world.player(p).game_settings.len() {
        return Ok(());
    }
    world.player_mut(p).game_settings[idx as usize] = value == 1;
    let settings = world_entry::game_settings(world, world.player(p));
    send(world, p, settings)
}

/// An authentic client's index (GameSettingHandler.java:101-114): 0 the camera, 2 the mouse buttons, 3 the sound,
/// each the value the parser put in its field; 1 a PK mode change, which spends one of the changes left. The 115, 69
/// and 38 parsers leave the sound field 0 (Payload115Parser.java:512-522, Payload69Parser.java:469-481), so from
/// those clients setting 3 stores the sound off.
fn authentic_game_setting(world: &mut GameWorld, p: PlayerId, g: &inbound::GameSetting) -> Result<(), Fault> {
    match g.index {
        0 => world.player_mut(p).game_settings[0] = g.camera_mode_auto == 1,
        2 => world.player_mut(p).game_settings[1] = g.mouse_button_one == 1,
        3 => world.player_mut(p).game_settings[2] = g.sound_disabled == 1,
        // getPkChanges (Player.java:566-579): none left without PK mode and no count kept, so nothing changes.
        1 if world.config.retro.uses_pk_mode || world.player(p).cache.contains_key("pk_changes_left") => {
            return Err(Fault::not_built("PK mode is not modelled"));
        }
        _ => {}
    }
    Ok(())
}

/// `WalkRequest` (handlers/WalkRequest.java). Busy with no menu open (the packet has cancelled any), the walk is
/// refused, and with batch progression the player's plugins are marked interrupted (WalkRequest.java:24-29). In a
/// fight only a walk to a point may retreat; a walk to an entity, which the client sends before each click on an
/// NPC, a player, an object or a ground item, is dropped untold (:31-32, :90-92).
fn walk(world: &mut GameWorld, p: PlayerId, w: &inbound::Walk, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    if world.player(p).mob.busy && world.player(p).menu_handler.is_none() {
        if world.config.custom.batch_progression {
            world.interrupt_plugins(p);
        }
        return Ok(());
    }
    let to_point = w.op == Op::WalkToPoint;
    if world.player(p).mob.in_combat() && (!to_point || !retreat(world, p)?) {
        return Ok(());
    }
    actions::reset_all(world, p)?;
    actions::reset_path(world, p)?;
    let dx: Vec<i32> = w.steps.iter().map(|s| s.x).collect();
    let dy: Vec<i32> = w.steps.iter().map(|s| s.y).collect();
    walking::walk_to(world, p, w.first_step.x, w.first_step.y, &dx, &dy, to_point)
}

/// `WalkRequest`'s retreat (WalkRequest.java:31-93): allowed once the opponent has swung three times, the fight
/// then ended for both sides; refused before that.
fn retreat(world: &mut GameWorld, p: PlayerId) -> Result<bool, Fault> {
    let me = MobRef::Player(p);
    let Some(opponent) = world.player(p).mob.opponent else { return Ok(false) };
    if world.mob(opponent).hits_made < 3 {
        items::message(world, p, "You can't retreat during the first 3 rounds of combat")?;
        return Ok(false);
    }
    // The duel's "projectile" attribute it would cancel is never set (Player.java:2215-2217).
    if world.player(p).duel.active && world.player(p).duel.options[NO_RETREAT] {
        items::message(world, p, "You cannot retreat from this duel!")?;
        return Ok(false);
    }
    let theirs = world.mob(opponent).opponent;
    world.set_last_opponent(opponent, theirs);
    world.set_last_opponent(me, Some(opponent));
    let (now, tick) = (world.game_time(), world.tick());
    world.player_mut(p).mob.combat_timer = now;
    if let MobRef::Player(victim) = opponent {
        items::message(world, victim, "Your opponent is retreating!")?;
        sound(world, victim, "retreat")?;
        // The one left behind is immune to players' attacks for a while too.
        world.player_mut(victim).mob.ran_away_timer = tick;
    }
    world.player_mut(p).mob.combat_state = CombatState::Running;
    if let MobRef::Player(op) = opponent {
        // Both sides of a PvP fight are kept from NPCs' attacks when one retreats.
        world.player_mut(op).mob.combat_state = CombatState::Running;
        if world.player(op).mob.in_combat() {
            world.reset_combat(opponent)?;
        }
        world.player_mut(op).mob.ran_away_timer = tick;
    } else {
        world.mob_mut(opponent).combat_state = CombatState::Waiting;
    }
    if world.player(p).mob.in_combat() {
        world.reset_combat(me)?;
    }
    world.player_mut(p).mob.ran_away_timer = tick;
    sound(world, p, "retreat")?;
    // WalkRequest.java:72-81.
    parties::update(world, p)?;
    if let MobRef::Player(op) = opponent {
        parties::update(world, op)?;
    }
    if let MobRef::Npc(n) = opponent {
        world.dispatch(&Trigger { kind: TriggerKind::EscapeNpc, player: p, data: &[Datum::Npc(n)] })?;
    }
    Ok(true)
}

/// `ActionSender.sendSound`: members worlds only (ActionSender.java:1343-1352).
fn sound(world: &mut GameWorld, p: PlayerId, name: &str) -> Result<(), Fault> {
    if world.config.game.member_world {
        send(world, p, outbound::PlaySound { name: name.to_string() })?;
    }
    Ok(())
}

/// `PrivacySettingHandler`: each setting through `PlayerSettings.setPrivacySetting` (`WorldEntry`).
fn privacy(world: &mut GameWorld, p: PlayerId, s: &inbound::PrivacySettings, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let next = [s.block_chat, s.block_private, s.block_trade, s.block_duel, s.hide_status];
    for (i, value) in next.into_iter().enumerate() {
        world_entry::set_privacy_setting(world, p, i, value, cx.seams.as_entry())?;
    }
    Ok(())
}

/// `SecuritySettingsHandler`'s CHANGE_RECOVERY_REQUEST (SecuritySettingsHandler.java:61-74): nothing within two
/// seconds of the login, else the recovery screen (224) unless a change of recovery questions younger than fourteen
/// days is pending. A fastrsc link is sent no screen, so its player sets no recovery questions:
/// a deliberate deviation (design §2, D-password-changes).
fn change_recovery_request(world: &mut GameWorld, p: PlayerId, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let player = world.player(p);
    if player.linked
        || world.game_time() - player.current_login <= 2000
        || !screen_asked(world, p, Op::ChangeRecoveryRequest, cx)
    {
        return Ok(());
    }
    cx.seams.recovery_screen(
        world,
        p,
        Box::new(move |w: &mut GameWorld| {
            // ActionSender.sendRecoveryScreen (ActionSender.java:191-195).
            w.player_mut(p).changing_recovery = true;
            send(w, p, outbound::Built { opcode: 224, payload: Vec::new() })
        }),
    )
}

/// SET_RECOVERY (SecuritySettingsHandler.java:85-104): only after the recovery screen was sent; the questions and
/// answers as the parser gave them, which an authentic client's blocks may have failed (a custom client's never do).
fn set_recovery(
    world: &mut GameWorld,
    p: PlayerId,
    s: &inbound::SecuritySettings,
    cx: &mut Cx<'_>,
) -> Result<(), Fault> {
    if !world.player(p).changing_recovery {
        let name = world.player_name(p);
        world.log(&format!("player {name} suspicious for player recovery questions packet without changing recovery"));
        return Ok(());
    }
    world.player_mut(p).changing_recovery = false;
    let ip = login_ip(world, p);
    world.log(&format!("Change recovery questions request from: {ip}"));
    cx.seams.login_attempt(world, &ip)?;
    if !security_change_asked(world, p, Op::SetRecovery, cx)? {
        return Ok(());
    }
    if let (Some(questions), Some(answers)) = (&s.questions, &s.answers) {
        let request = cx.seams.change_recovery(world, p, questions, answers)?;
        put_attribute(world, p, Op::SetRecovery.name(), request);
    }
    Ok(())
}

/// SET_DETAILS (SecuritySettingsHandler.java:105-118): only after the details screen was sent; none when one was
/// cut.
fn set_details(
    world: &mut GameWorld,
    p: PlayerId,
    s: &inbound::SecuritySettings,
    cx: &mut Cx<'_>,
) -> Result<(), Fault> {
    if !world.player(p).changing_details {
        let name = world.player_name(p);
        world.log(&format!("player {name} suspicious for player contact details packet without change details"));
        return Ok(());
    }
    world.player_mut(p).changing_details = false;
    let ip = login_ip(world, p);
    world.log(&format!("Change contact details request from: {ip}"));
    let Some(details) = &s.details else {
        world.log(&format!("{ip} - Set contact details failed: error receiving correctly contact details"));
        return Ok(());
    };
    cx.seams.set_details(world, p, details)
}

/// `SecuritySettingsHandler`'s CHANGE_DETAILS_REQUEST (SecuritySettingsHandler.java:75-84): the contact details
/// screen (232), unless details were set within a day. A fastrsc link is sent no screen, so its player sets no
/// contact details: a deliberate deviation (design §2, D-password-changes).
fn change_details_request(world: &mut GameWorld, p: PlayerId, cx: &mut Cx<'_>) -> Result<(), Fault> {
    if world.player(p).linked || !screen_asked(world, p, Op::ChangeDetailsRequest, cx) {
        return Ok(());
    }
    cx.seams.details_screen(
        world,
        p,
        Box::new(move |w: &mut GameWorld| {
            // ActionSender.sendDetailsScreen (ActionSender.java:197-201).
            w.player_mut(p).changing_details = true;
            send(w, p, outbound::Built { opcode: 232, payload: Vec::new() })
        }),
    )
}
