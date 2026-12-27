//! A hosted bot's seat's encoding of the engine's messages (docs/hosted-engine.md §3): each [`Outbound`] the custom
//! client would be sent becomes one typed record to the bot's engine, a kind and its fields, framed in the outbox's
//! custom framing (a u16 counting itself and the kind, the kind, the fields). The same events drive it as drive the
//! custom client's [`super::custom::Generator`], and each record carries what the custom client reads of its packet,
//! no more: an amount the client takes as 1 is written 1, a line enciphered for it is written as it deciphers it, a
//! field it is not sent is 0 or empty. A record it does not map is not sent to a hosted bot.
//! A deliberate deviation (design §2, D-hosted-engine).
//!
//! Fields are big-endian; a string is a u16 length and its UTF-8 bytes; an offer is a u8 count, then each item's id
//! (u16), amount (u32) and noted flag (u8).

use super::chat_cipher;
use super::client_profile::Family;
use super::generator::{EACH, Generator};
use super::names::xp_custom_wire;
use super::outbound::{Built, Inventory, Offered, Outbound, Shown};
use super::outbox::Outbox;
use crate::fault::{Fault, Kind};
use std::rc::Rc;

/// Interests, a bit each, as the engine derives them from its bot's script (bot_lang's interest.rs).
pub const PLAYERS: i32 = 1;
pub const NPCS: i32 = 1 << 1;
pub const GROUND: i32 = 1 << 2;
pub const CHAT: i32 = 1 << 3;
pub const FX: i32 = 1 << 4;
pub const SOCIAL: i32 = 1 << 5;
pub const REQUESTS: i32 = 1 << 6;
pub const FEEDS: i32 = 1 << 7;
pub const ALL: i32 = 0xFF;

/// The player's server index and its plane's layout.
pub const WORLD_INFO: i32 = 1;
/// A message: the crown (u32), the type (u8), what follows the text (u8: 1 a sender, 2 a colour), the text, the
/// sender and the colour ("" for none). A trade request is one of type 6 with the requester as its sender.
pub const MESSAGE: i32 = 2;
/// The whole pack: a u8 count, then each item's id (u16), amount (u32: 1 for one that neither stacks nor is noted)
/// and flags (u8: 1 wielded, 2 noted).
pub const INVENTORY: i32 = 3;
/// A pack slot's item: its slot (u8), then the item as [`INVENTORY`] has it; an emptied slot reads id 0.
pub const INVENTORY_ITEM: i32 = 4;
/// A pack slot emptied, the items after it moving up: its slot (u8).
pub const INVENTORY_REMOVE: i32 = 5;
/// Every skill: a u8 count, then each one's current and max level (u8 each) and experience (u32); the quest points
/// (u8).
pub const STATS: i32 = 6;
/// One skill: its index (u8), current and max level (u8 each), experience (u32).
pub const STAT: i32 = 7;
/// One skill's experience alone: its index (u8), experience (u32).
pub const EXPERIENCE: i32 = 8;
/// The fatigue: in percent (u16), then in 750ths (u16).
pub const FATIGUE: i32 = 9;
/// The logout accepted.
pub const LOGOUT: i32 = 10;
/// The logout refused.
pub const CANT_LOGOUT: i32 = 11;
/// The NPCs the world hides from the player, of those the world's feed carries, whenever they change: a u16 count,
/// then each one's index (u16), ascending, with the top bit for one the view does not add but keeps where it holds
/// it (`ViewUpdater.npcHidden`). Written by the seat's world (`EngineWorld`), not mapped from an [`Outbound`].
pub const HIDDEN_NPCS: i32 = 12;
/// Every quest: a u8 count, then each one's id (i32), stage (i32, negative done) and name.
pub const QUESTS: i32 = 13;
/// One quest's stage: its id (i32), its stage (i32).
pub const QUEST: i32 = 14;
/// The worn items: a u8 count, then each one's wield position (u8), id (u16) and amount (u32).
pub const EQUIPMENT: i32 = 15;
/// One wield position: the position (u8), the id (u16, 0xFFFF for none) and the amount (u32, 0 for none).
pub const EQUIPMENT_SLOT: i32 = 16;
/// The equipment's armour, aim, power, magic and prayer bonuses (i32 each).
pub const EQUIPMENT_STATS: i32 = 17;
/// The prayers on: a u8 count, then a u8 each, 1 for on.
pub const PRAYERS: i32 = 18;
/// The combat style (u8).
pub const COMBAT_STYLE: i32 = 19;
/// Experience frozen (u8).
pub const XP_FROZEN: i32 = 20;
/// The camera, mouse and sound settings (u8 each), then a u8 count of the custom client's options and their bytes.
pub const GAME_SETTINGS: i32 = 21;
/// The privacy settings: chat, private, trade, duel (u8 each).
pub const PRIVACY: i32 = 22;
/// An option menu: a u8 count, then each option.
pub const MENU: i32 = 23;
/// The option menu closed.
pub const MENU_CLOSE: i32 = 24;
/// A message box: big (u8), its text.
pub const BOX: i32 = 25;
/// The bank opened: its size (u16), a u16 count, then each item's id (u16) and amount (u32).
pub const BANK_OPEN: i32 = 26;
/// A bank slot (u8): its id (u16) and amount (u32); an amount of 0 takes the slot out, the rest moving up.
pub const BANK_SLOT: i32 = 27;
/// The bank closed.
pub const BANK_CLOSE: i32 = 28;
/// A bank preset: its number (u16); a u8 count of pack slots, each a u8 1 and an item (id u16, noted u8, amount u32)
/// or a u8 0 for none; a u8 count of wield positions, each a u8 1 and an item (id u16, amount u32) or a u8 0.
pub const BANK_PRESET: i32 = 29;
/// A shop opened: general (u8), the sell and buy modifiers and the stock sensitivity (u8 each), a u8 count, then each
/// item's id, stock and usual stock (u16 each).
pub const SHOP_OPEN: i32 = 30;
/// The shop closed.
pub const SHOP_CLOSE: i32 = 31;
/// The sleep screen: the word's image, the rest of the record (none on a screen sent again).
pub const SLEEP: i32 = 32;
/// The sleep screen's fatigue: in percent (u16), then in 750ths (u16).
pub const SLEEP_FATIGUE: i32 = 33;
/// A wrong sleep word.
pub const SLEEP_WRONG: i32 = 34;
/// Awake.
pub const SLEEP_END: i32 = 35;
/// The player died.
pub const DEATH: i32 = 36;
/// A system update: the custom client's count down (u16), the seconds left × 50 / 32.
pub const SYSTEM_UPDATE: i32 = 37;
/// The batch progress bar: its action (u8: 1 shown, 2 hidden, 3 moved), the delay (u16) and the count (u8), 0 where
/// the action has none.
pub const PROGRESS: i32 = 38;
/// On Tutorial Island (u8).
pub const TUTORIAL: i32 = 39;
/// In the black hole (u8).
pub const BLACK_HOLE: i32 = 40;
/// The iron man interface: interface, action, mode and restriction (u8 each), the last two 0 for an action but 0.
pub const IRON_MAN: i32 = 41;
/// The appearance screen opened.
pub const APPEARANCE_SCREEN: i32 = 42;
/// The skin colours unlocked: a u8 count, then a u8 each, 1 for unlocked.
pub const UNLOCKED_APPEARANCES: i32 = 43;
/// The kill counts: all NPCs, the last NPC's id and its kills (i32 each).
pub const NPC_KILLS: i32 = 44;
/// A trade window opened with the player of a server index (u16).
pub const TRADE_OPEN: i32 = 45;
/// The trade's offers: theirs, then this player's.
pub const TRADE_OFFERS: i32 = 46;
/// A side's accept: the other's (u8), accepted (u8).
pub const TRADE_ACCEPTED: i32 = 47;
/// The trade's confirm screen: the other's name, their offer, this player's.
pub const TRADE_CONFIRM: i32 = 48;
/// The trade closed.
pub const TRADE_CLOSE: i32 = 49;
/// A duel window opened with the player of a server index (u16).
pub const DUEL_OPEN: i32 = 50;
/// The other side's stake.
pub const DUEL_OFFER: i32 = 51;
/// The duel's rules: no retreat, no magic, no prayer, no weapons (u8 each).
pub const DUEL_RULES: i32 = 52;
/// A side's accept: the other's (u8), accepted (u8).
pub const DUEL_ACCEPTED: i32 = 53;
/// The duel's confirm screen: the other's name, their stake, this player's, then the four rules (u8 each).
pub const DUEL_CONFIRM: i32 = 54;
/// The duel closed.
pub const DUEL_CLOSE: i32 = 55;
/// A private message: the sender, its former name, its crown (u32) and the line as the client deciphers it.
pub const PRIVATE_MESSAGE: i32 = 56;
/// This player's private message as sent: the recipient and the line as the client deciphers it.
pub const PRIVATE_MESSAGE_SENT: i32 = 57;
/// A friend: the name, the former name, the status (u8) and the world ("" for none).
pub const FRIEND: i32 = 58;
/// The ignore list: a u8 count, then each name and former name.
pub const IGNORES: i32 = 59;
/// An ignored name added or renamed: the name, the former name, renamed (u8).
pub const IGNORE_RENAMED: i32 = 60;
/// A teleport's or a telegrab's bubble: a telegrab's (u8), the offset from the player (i8, i8).
pub const BUBBLE: i32 = 61;
/// The kill feed: the victim, the attacker, the kind (i32).
pub const KILL_FEED: i32 = 62;
/// The party: its leader, whether this player leads (u8), a u8 count, then each member's name, then its rank,
/// online, hits, max hits, combat level, skull, damaged, share loot, members, in combat and share experience (u8
/// each), and experience shared (u64).
pub const PARTY: i32 = 63;
/// The party left.
pub const PARTY_LEAVE: i32 = 64;
/// A party invitation: who invites, the party's name.
pub const PARTY_INVITE: i32 = 65;
/// The party's settings: kick, invite, search join, then two allowances (u8 each).
pub const PARTY_SETTINGS: i32 = 66;
/// The parties found: a u16 count, then each one's id (u16), size, search join (u8 each) and points (i32).
pub const PARTY_LIST: i32 = 67;
/// The clan: its name, tag and leader, whether this player leads (u8), a u8 count, then each member's name, rank and
/// online (u8 each).
pub const CLAN: i32 = 68;
/// The clan left.
pub const CLAN_LEAVE: i32 = 69;
/// A clan invitation: who invites, the clan's name.
pub const CLAN_INVITE: i32 = 70;
/// The clan's settings: kick, invite, search join, then two allowances (u8 each).
pub const CLAN_SETTINGS: i32 = 71;
/// The clans found: a u16 count, then each one's id (u16), name, tag, size, search join (u8 each) and points (i32).
pub const CLAN_LIST: i32 = 72;
/// The party's experience shared (u16).
pub const EXP_SHARED: i32 = 73;
/// The PK points (u64).
pub const PK_POINTS: i32 = 74;
/// The points-for-coins screen opened.
pub const PK_POINTS_SCREEN: i32 = 75;
/// The auction list cleared.
pub const AUCTION_CLEAR: i32 = 76;
/// Auction listings: a u16 count, then each one's id, item, amount left and price (i32 each), mine (u8), the seller
/// ("" for one's own) and the hours left (u8).
pub const AUCTION: i32 = 77;
/// The bank PIN keypad opened (1) or closed (0) (u8).
pub const BANK_PIN_SCREEN: i32 = 78;
/// The Fishing Trawler's interface: the interface (u8), the action (u8: 0 shown, 1 its state, 2 hidden), then the
/// water and the fish (u16 each), the minutes left and the net broken (u8 each), all 0 but for the state.
pub const TRAWLER: i32 = 79;
/// The players online: their number (u16), then a u16 count of each one's name, crown (i32) and place (str).
pub const ONLINE_LIST: i32 = 80;
/// What the player's view holds as the tick ends, for a seat whose views its engine checks (`EngineFrames.CHECK_VIEWS`):
/// records of `u8 list` and a u16 count of its entries, a list over as many records as it takes, every list each
/// tick, in order: 0 the players' indices (u16) and 1 the NPCs', in the view's order; 2 the ground items' x, y and id
/// (u16 each); 3 the scenery's and 4 the boundaries' x, y, id (u16) and direction (u8); 5 the players and 6 the NPCs
/// whose chat the view's updates carried since the last. Written by the seat's world, not mapped from an
/// [`Outbound`].
pub const VIEW_CHECK: i32 = 81;
/// Part of a store of the seat's bot's memory as the world keeps it (docs/hosted-engine.md §10), for its bot to start
/// from once its login is answered or its seat reattached: `u8 store` (`EngineFrames.STORE_BOT` and on), `u8 part`
/// (base or log), `u8 last` (the part's last chunk), its bytes; the END store last. Written by the seat's world, not
/// mapped from an [`Outbound`].
pub const MEMORY: i32 = 82;
/// The world saved the seat's character, its kept memory with it: `u8` kind, 1 periodic, 2 durable, 3 final. Written
/// by the seat's world, not mapped from an [`Outbound`].
pub const SAVE: i32 = 83;

/// The [`Built`] packets' opcodes: a plugin's teleport bubble, its fields those of [`BUBBLE`]; the Fishing Trawler's
/// interface, the bank PIN keypad and the online list, the custom client's alone; the sleep screen with its image;
/// and those with no payload.
const BUILT_BUBBLE: i32 = 36;
const BUILT_APPEARANCE: i32 = 59;
const BUILT_TRAWLER: i32 = 133;
const BUILT_BANK_PIN: i32 = 135;
const BUILT_ONLINE_LIST: i32 = 136;
const BUILT_DEATH: i32 = 83;
const BUILT_SLEEP: i32 = 117;
const BUILT_SHOP_CLOSE: i32 = 137;
const BUILT_SLEEP_WRONG: i32 = 194;
const BUILT_BANK_CLOSE: i32 = 203;
const BUILT_RECOVERY_SCREEN: i32 = 224;
const BUILT_DETAILS_SCREEN: i32 = 232;
const BUILT_MENU_CLOSE: i32 = 252;

/// A trade request's message type, `MessageType.TRADE`.
const TRADE_MESSAGE: i32 = 6;

/// The seat's generator of a bot that cares about `interests`: the records of the rest are not written
/// ([`interest_of`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostedGenerator {
    interests: i32,
}

impl HostedGenerator {
    /// The seat's of a bot that cares about everything.
    pub const INSTANCE: HostedGenerator = HostedGenerator { interests: ALL };

    /// The seat's of a bot that cares about `interests`.
    pub fn of(interests: i32) -> Rc<HostedGenerator> {
        Rc::new(HostedGenerator { interests: interests & ALL })
    }

    /// The interests it writes the records of.
    pub fn interests(&self) -> i32 {
        self.interests
    }
}

/// The interest of the records of `p`; 0 for one every seat is written. Each is a record the engine keeps nothing of
/// but for a script that reads it: a private or global chat line, another player's trade or duel window, a bubble,
/// the kill feed, a party's or a clan's state. A trade request is a line the bot hears, its walker's as any other's,
/// and the friends and ignores decide which players' chat it is shown: every seat is written them.
pub fn interest_of(p: &Outbound) -> i32 {
    match p {
        Outbound::PrivateMessage(_) | Outbound::GlobalPrivateMessage(_) | Outbound::PrivateMessageSent(_) => CHAT,
        Outbound::TradeWindow(_)
        | Outbound::TradeItems(_)
        | Outbound::TradeAccept(_)
        | Outbound::TradeConfirm(_)
        | Outbound::TradeClose(_)
        | Outbound::DuelWindow(_)
        | Outbound::DuelOpponentItems(_)
        | Outbound::DuelSettings(_)
        | Outbound::DuelAccept(_)
        | Outbound::DuelConfirm(_)
        | Outbound::DuelClose(_) => REQUESTS,
        Outbound::TeleBubble(_) => FX,
        Outbound::Built(b) if b.opcode == BUILT_BUBBLE => FX,
        Outbound::KillAnnouncement(_) => FEEDS,
        Outbound::PartyInfo(_)
        | Outbound::PartyLeave(_)
        | Outbound::PartyInvitation(_)
        | Outbound::PartySettings(_)
        | Outbound::PartyList(_)
        | Outbound::ClanInfo(_)
        | Outbound::ClanLeave(_)
        | Outbound::ClanInvitation(_)
        | Outbound::ClanSettings(_)
        | Outbound::ClanList(_) => SOCIAL,
        _ => 0,
    }
}

/// Its kind for `p`, or -1 for a record a hosted bot is not sent. Every [`Outbound`] record is named here, so a new
/// one does not compile until it is mapped or listed as not sent; a [`Built`] of an opcode not named is a
/// programming bug.
fn kind(p: &Outbound) -> i32 {
    match p {
        Outbound::WorldInfo(_) => WORLD_INFO,
        Outbound::ServerMessage(_)
        | Outbound::ServerMessageFrom(_)
        | Outbound::ServerMessageColoured(_)
        | Outbound::TradeRequest(_) => MESSAGE,
        Outbound::Inventory(_) | Outbound::InventoryAfterWithdraw(_) => INVENTORY,
        Outbound::InventoryUpdateItem(_) => INVENTORY_ITEM,
        Outbound::InventoryRemoveItem(_) => INVENTORY_REMOVE,
        Outbound::Stats(_) => STATS,
        Outbound::Stat(_) | Outbound::ExperienceChange(_) => STAT,
        Outbound::Experience(_) => EXPERIENCE,
        Outbound::Fatigue(_) => FATIGUE,
        Outbound::LogoutConfirm(_) => LOGOUT,
        Outbound::CantLogout(_) => CANT_LOGOUT,
        Outbound::Quests(_) => QUESTS,
        Outbound::QuestUpdate(_) => QUEST,
        Outbound::Equipment(_) => EQUIPMENT,
        Outbound::EquipmentUpdate(_) => EQUIPMENT_SLOT,
        Outbound::EquipmentStats(_) => EQUIPMENT_STATS,
        Outbound::PrayersActive(_) => PRAYERS,
        Outbound::CombatStyle(_) => COMBAT_STYLE,
        Outbound::ExperienceToggle(_) => XP_FROZEN,
        Outbound::GameSettings(_) => GAME_SETTINGS,
        Outbound::PrivacySettings(_) => PRIVACY,
        Outbound::Menu(_) => MENU,
        Outbound::Box(_) => BOX,
        Outbound::BankOpen(_) => BANK_OPEN,
        Outbound::BankUpdate(_) => BANK_SLOT,
        Outbound::BankPreset(_) => BANK_PRESET,
        Outbound::ShopOpen(_) => SHOP_OPEN,
        Outbound::SleepFatigue(_) => SLEEP_FATIGUE,
        Outbound::StopSleep(_) => SLEEP_END,
        Outbound::SystemUpdate(_) => SYSTEM_UPDATE,
        Outbound::ProgressBar(_) => PROGRESS,
        Outbound::OnTutorial(_) => TUTORIAL,
        Outbound::OnBlackHole(_) => BLACK_HOLE,
        Outbound::IronMan(_) => IRON_MAN,
        Outbound::UnlockedAppearances(_) => UNLOCKED_APPEARANCES,
        Outbound::NpcKills(_) => NPC_KILLS,
        Outbound::TradeWindow(_) => TRADE_OPEN,
        Outbound::TradeItems(_) => TRADE_OFFERS,
        Outbound::TradeAccept(_) => TRADE_ACCEPTED,
        Outbound::TradeConfirm(_) => TRADE_CONFIRM,
        Outbound::TradeClose(_) => TRADE_CLOSE,
        Outbound::DuelWindow(_) => DUEL_OPEN,
        Outbound::DuelOpponentItems(_) => DUEL_OFFER,
        Outbound::DuelSettings(_) => DUEL_RULES,
        Outbound::DuelAccept(_) => DUEL_ACCEPTED,
        Outbound::DuelConfirm(_) => DUEL_CONFIRM,
        Outbound::DuelClose(_) => DUEL_CLOSE,
        Outbound::PrivateMessage(_) | Outbound::GlobalPrivateMessage(_) => PRIVATE_MESSAGE,
        Outbound::PrivateMessageSent(_) => PRIVATE_MESSAGE_SENT,
        Outbound::FriendUpdate(_) => FRIEND,
        // One FRIEND a friend, as the custom client is sent the list.
        Outbound::FriendList(_) => EACH,
        Outbound::IgnoreList(_) => IGNORES,
        Outbound::IgnoreRenamed(_) => IGNORE_RENAMED,
        Outbound::TeleBubble(_) => BUBBLE,
        Outbound::KillAnnouncement(_) => KILL_FEED,
        Outbound::PartyInfo(_) => PARTY,
        Outbound::PartyLeave(_) => PARTY_LEAVE,
        Outbound::PartyInvitation(_) => PARTY_INVITE,
        Outbound::PartySettings(_) => PARTY_SETTINGS,
        Outbound::PartyList(_) => PARTY_LIST,
        Outbound::ClanInfo(_) => CLAN,
        Outbound::ClanLeave(_) => CLAN_LEAVE,
        Outbound::ClanInvitation(_) => CLAN_INVITE,
        Outbound::ClanSettings(_) => CLAN_SETTINGS,
        Outbound::ClanList(_) => CLAN_LIST,
        Outbound::ExpShared(_) => EXP_SHARED,
        Outbound::OpenPkPoints(_) => PK_POINTS,
        Outbound::OpenPkPointsToGpRatio(_) => PK_POINTS_SCREEN,
        Outbound::AuctionClear(_) => AUCTION_CLEAR,
        Outbound::AuctionChunk(_) => AUCTION,
        Outbound::Built(b) => match b.opcode {
            BUILT_BUBBLE => BUBBLE,
            BUILT_APPEARANCE => APPEARANCE_SCREEN,
            BUILT_TRAWLER => TRAWLER,
            BUILT_BANK_PIN => BANK_PIN_SCREEN,
            BUILT_ONLINE_LIST => ONLINE_LIST,
            BUILT_DEATH => DEATH,
            BUILT_SLEEP => SLEEP,
            BUILT_SHOP_CLOSE => SHOP_CLOSE,
            BUILT_SLEEP_WRONG => SLEEP_WRONG,
            BUILT_BANK_CLOSE => BANK_CLOSE,
            BUILT_MENU_CLOSE => MENU_CLOSE,
            // The account's recovery and details screens: a bot sends none of their answers.
            BUILT_RECOVERY_SCREEN | BUILT_DETAILS_SCREEN => -1,
            other => panic!("a built packet {other} no hosted record maps"),
        },
        // Not sent to a hosted bot: the custom client is sent no Yoptin; the welcome screen shows the account's last
        // address and days, nothing of the game; a sound is heard, not shown; the lockstep bundle's end is the TICK
        // frame's own.
        Outbound::Yoptin(_) | Outbound::WelcomeInfo(_) | Outbound::PlaySound(_) | Outbound::TickEnd(_) => -1,
    }
}

impl Generator for HostedGenerator {
    /// Its kind for `p`, or -1 for a record a hosted bot is not sent, or one of an interest its bot has not.
    fn opcode(&self, p: &Outbound) -> i32 {
        let interest = interest_of(p);
        if interest == 0 || (self.interests & interest) != 0 { kind(p) } else { -1 }
    }

    /// The outbox reads [`Generator::hosted`] before this: no client family's messages are kept for a seat.
    fn message_writer(&self) -> Family {
        Family::Custom
    }

    fn hosted(&self) -> bool {
        true
    }

    fn hosted_interests(&self) -> i32 {
        self.interests
    }

    fn write(&self, p: &Outbound, o: &mut Outbox) -> Result<bool, Fault> {
        match p {
            Outbound::WorldInfo(w) => {
                o.write_short(w.server_index)
                    .write_short(w.plane_width)
                    .write_short(w.plane_height)
                    .write_short(w.plane_floor)
                    .write_short(w.distance_between_floors);
            }
            Outbound::ServerMessage(m) => message(o, m.icon, m.r#type, &m.message, None, None),
            Outbound::ServerMessageFrom(m) => message(o, m.icon, m.r#type, &m.message, Some(&m.sender), None),
            Outbound::ServerMessageColoured(m) => {
                message(o, m.icon, m.r#type, &m.message, m.sender.as_deref(), m.colour.as_deref());
            }
            Outbound::TradeRequest(t) => message(o, t.icon, TRADE_MESSAGE, "", Some(&t.sender), None),
            Outbound::Inventory(inv) => inventory(o, inv),
            Outbound::InventoryAfterWithdraw(w) => inventory(o, &w.inventory),
            Outbound::InventoryUpdateItem(u) => {
                o.write_byte(u.slot);
                let s = &u.item;
                // An emptied slot is sent as zeros, which the custom client reads as an unworn item 0.
                if s.id == 0 && s.amount == 0 {
                    item(o, &Shown { id: 0, amount: 0, noted: false, wielded: false });
                } else {
                    item(o, s);
                }
            }
            Outbound::InventoryRemoveItem(r) => {
                o.write_byte(r.slot);
            }
            Outbound::Stats(s) => {
                o.write_byte(s.current.len() as i32);
                for i in 0..s.current.len() {
                    o.write_byte(s.shown_current(i)).write_byte(s.shown_max(i)).write_int(xp_custom_wire(s.xp[i]));
                }
                o.write_byte(s.quest_points);
            }
            Outbound::Stat(s) => {
                o.write_byte(s.skill).write_byte(s.current).write_byte(s.max).write_int(xp_custom_wire(s.xp));
            }
            Outbound::ExperienceChange(s) => {
                o.write_byte(s.skill).write_byte(s.current).write_byte(s.max).write_int(xp_custom_wire(s.xp));
            }
            Outbound::Experience(e) => {
                o.write_byte(e.skill).write_int(xp_custom_wire(e.xp));
            }
            Outbound::Fatigue(f) => {
                o.write_short(f.server_fatigue / 1500).write_short(f.server_fatigue / 200);
            }
            Outbound::LogoutConfirm(_)
            | Outbound::CantLogout(_)
            | Outbound::StopSleep(_)
            | Outbound::TradeClose(_)
            | Outbound::DuelClose(_)
            | Outbound::PartyLeave(_)
            | Outbound::ClanLeave(_)
            | Outbound::OpenPkPointsToGpRatio(_)
            | Outbound::AuctionClear(_) => {}
            Outbound::Quests(q) => {
                o.write_byte(q.ids.len() as i32);
                for i in 0..q.ids.len() {
                    o.write_int(q.ids[i]).write_int(q.stages[i]);
                    string(o, &q.names[i]);
                }
            }
            Outbound::QuestUpdate(q) => {
                o.write_int(q.id).write_int(q.stage);
            }
            Outbound::Equipment(e) => {
                o.write_byte(e.worn.len() as i32);
                for w in &e.worn {
                    o.write_byte(w[0]).write_short(w[1]).write_int(w[2].max(1));
                }
            }
            Outbound::EquipmentUpdate(u) => {
                o.write_byte(u.slot).write_short(u.id).write_int(if u.id == 0xFFFF { 0 } else { u.amount.max(1) });
            }
            Outbound::EquipmentStats(s) => {
                o.write_int(s.armour).write_int(s.aim).write_int(s.power).write_int(s.magic).write_int(s.prayer);
            }
            Outbound::PrayersActive(a) => flags(o, &a.active),
            Outbound::CombatStyle(c) => {
                o.write_byte(c.style);
            }
            Outbound::ExperienceToggle(t) => {
                o.write_byte(i32::from(t.frozen));
            }
            Outbound::GameSettings(g) => {
                o.write_byte(g.camera)
                    .write_byte(g.mouse)
                    .write_byte(g.sound)
                    .write_byte(g.custom.len() as i32)
                    .write(&g.custom);
            }
            Outbound::PrivacySettings(s) => {
                o.write_byte(s.block_chat)
                    .write_byte(s.block_private)
                    .write_byte(s.block_trade)
                    .write_byte(s.block_duel);
            }
            Outbound::Menu(m) => {
                o.write_byte(m.options.len() as i32);
                for s in &m.options {
                    string(o, s);
                }
            }
            Outbound::Box(b) => {
                o.write_byte(i32::from(b.big));
                string(o, &b.message);
            }
            Outbound::BankOpen(b) => {
                o.write_short(b.max_bank_size).write_short(b.items.len() as i32);
                for i in &b.items {
                    o.write_short(i[0]).write_int(i[1]);
                }
            }
            // The custom client is sent the slot as a byte, and an emptied one's id as 0 (ActionSender.java:1999).
            Outbound::BankUpdate(u) => {
                o.write_byte(u.slot).write_short(if u.amount == 0 { 0 } else { u.id }).write_int(u.amount);
            }
            Outbound::BankPreset(b) => {
                o.write_short(b.slot);
                o.write_byte(b.inventory.len() as i32);
                for s in &b.inventory {
                    match s {
                        None => {
                            o.write_byte(0);
                        }
                        Some(s) => {
                            o.write_byte(1).write_short(s.id).write_byte(i32::from(s.noted)).write_int(s.amount.max(1));
                        }
                    }
                }
                o.write_byte(b.equipment.len() as i32);
                for s in &b.equipment {
                    match s {
                        None => {
                            o.write_byte(0);
                        }
                        Some(s) => {
                            o.write_byte(1).write_short(s.id).write_int(s.amount.max(1));
                        }
                    }
                }
            }
            Outbound::ShopOpen(s) => {
                o.write_byte(i32::from(s.general))
                    .write_byte(s.sell_modifier)
                    .write_byte(s.buy_modifier)
                    .write_byte(s.stock_sensitivity)
                    .write_byte(s.ids.len() as i32);
                for i in 0..s.ids.len() {
                    o.write_short(s.ids[i]).write_short(s.amounts[i]).write_short(s.base_amounts[i]);
                }
            }
            Outbound::SleepFatigue(f) => {
                o.write(&f.custom);
            }
            Outbound::SystemUpdate(u) => {
                o.write_short(((f64::from(u.seconds) / 32.0) * 50.0) as i32);
            }
            Outbound::ProgressBar(b) => {
                let action = b.interface_id;
                o.write_byte(action)
                    .write_short(if action == 1 { b.delay } else { 0 })
                    .write_byte(if action > 0 && action != 2 { b.times_repeat } else { 0 });
            }
            Outbound::OnTutorial(t) => {
                o.write_byte(i32::from(t.on_tutorial));
            }
            Outbound::OnBlackHole(b) => {
                o.write_byte(i32::from(b.on_black_hole));
            }
            Outbound::IronMan(i) => {
                o.write_byte(i.interface_id)
                    .write_byte(i.action)
                    .write_byte(if i.action == 0 { i.r#type } else { 0 })
                    .write_byte(if i.action == 0 { i.restriction } else { 0 });
            }
            Outbound::UnlockedAppearances(a) => flags(o, &a.skin_colours),
            Outbound::NpcKills(k) => {
                o.write_int(k.total).write_int(k.recent_npc_id).write_int(k.recent_kills);
            }
            Outbound::TradeWindow(w) => {
                o.write_short(w.server_index);
            }
            Outbound::TradeItems(t) => {
                offer(o, &t.theirs, t.notes);
                offer(o, &t.mine, t.notes);
            }
            Outbound::TradeAccept(a) => {
                o.write_byte(i32::from(a.other)).write_byte(i32::from(a.accepted));
            }
            Outbound::TradeConfirm(c) => {
                string(o, &c.with);
                offer(o, &c.theirs, c.their_notes);
                offer(o, &c.mine, c.my_notes);
            }
            Outbound::DuelWindow(w) => {
                o.write_short(w.server_index);
            }
            Outbound::DuelOpponentItems(d) => offer(o, &d.items, d.notes),
            Outbound::DuelSettings(s) => {
                for b in &s.options {
                    o.write_byte(i32::from(*b));
                }
            }
            Outbound::DuelAccept(a) => {
                o.write_byte(i32::from(a.other)).write_byte(i32::from(a.accepted));
            }
            Outbound::DuelConfirm(c) => {
                string(o, &c.with);
                offer(o, &c.theirs, c.notes);
                offer(o, &c.mine, c.notes);
                for b in &c.options {
                    o.write_byte(i32::from(*b));
                }
            }
            Outbound::PrivateMessage(m) => {
                string(o, &m.name);
                string(o, &m.former_name);
                o.write_int(m.icon);
                string(o, &line(&m.message)?);
            }
            Outbound::GlobalPrivateMessage(m) => {
                let from = format!("Global${}", m.sender);
                string(o, &from);
                string(o, &from);
                o.write_int(m.icon);
                string(o, &line(&m.message)?);
            }
            Outbound::PrivateMessageSent(m) => {
                string(o, &m.name);
                string(o, &line(&m.message)?);
            }
            Outbound::FriendUpdate(f) => {
                string(o, &f.name);
                string(o, &f.former_name);
                o.write_byte(f.online_status);
                string(o, &f.world_name);
            }
            Outbound::IgnoreList(l) => {
                o.write_byte(l.names.len() as i32);
                for i in 0..l.names.len() {
                    string(o, &l.names[i]);
                    string(o, &l.former_names[i]);
                }
            }
            Outbound::IgnoreRenamed(r) => {
                string(o, &r.name);
                string(o, &r.former_name);
                o.write_byte(i32::from(r.update_existing));
            }
            Outbound::TeleBubble(b) => {
                o.write_byte(i32::from(b.grab)).write_byte(b.dx).write_byte(b.dy);
            }
            Outbound::KillAnnouncement(k) => {
                string(o, &k.victim);
                string(o, &k.attacker);
                o.write_int(k.kill_type);
            }
            Outbound::PartyInfo(i) => {
                string(o, &i.leader);
                o.write_byte(i32::from(i.is_leader)).write_byte(i.rows.len() as i32);
                for r in &i.rows {
                    string(o, &r.username);
                    o.write_byte(r.rank)
                        .write_byte(i32::from(r.online))
                        .write_byte(r.hits)
                        .write_byte(r.max_hits)
                        .write_byte(r.combat_level)
                        .write_byte(r.skull)
                        .write_byte(r.dead)
                        .write_byte(r.share_loot)
                        .write_byte(r.members)
                        .write_byte(r.in_combat)
                        .write_byte(r.share_exp)
                        .write_long(r.exp_shared);
                }
            }
            Outbound::PartyInvitation(i) => {
                string(o, &i.inviter);
                string(o, &i.party_name);
            }
            Outbound::PartySettings(s) => {
                o.write_byte(s.kick)
                    .write_byte(s.invite)
                    .write_byte(s.search_join)
                    .write_byte(i32::from(s.allowed0))
                    .write_byte(i32::from(s.allowed1));
            }
            Outbound::PartyList(l) => {
                o.write_short(l.parties.len() as i32);
                for p2 in &l.parties {
                    o.write_short(p2.id).write_byte(p2.size).write_byte(p2.allow_search_join).write_int(p2.points);
                }
            }
            Outbound::ClanInfo(i) => {
                string(o, &i.name);
                string(o, &i.tag);
                string(o, &i.leader);
                o.write_byte(i32::from(i.is_leader)).write_byte(i.rows.len() as i32);
                for r in &i.rows {
                    string(o, &r.username);
                    o.write_byte(r.rank).write_byte(i32::from(r.online));
                }
            }
            Outbound::ClanInvitation(i) => {
                string(o, &i.inviter);
                string(o, &i.clan_name);
            }
            Outbound::ClanSettings(s) => {
                o.write_byte(s.kick)
                    .write_byte(s.invite)
                    .write_byte(s.search_join)
                    .write_byte(i32::from(s.allowed0))
                    .write_byte(i32::from(s.allowed1));
            }
            Outbound::ClanList(l) => {
                o.write_short(l.clans.len() as i32);
                for c in &l.clans {
                    o.write_short(c.id);
                    string(o, &c.name);
                    string(o, &c.tag);
                    o.write_byte(c.size).write_byte(c.allow_search_join).write_int(c.points);
                }
            }
            Outbound::ExpShared(e) => {
                o.write_short(e.value);
            }
            Outbound::OpenPkPoints(k) => {
                o.write_long(k.amount);
            }
            Outbound::AuctionChunk(c) => {
                o.write_short(c.listings.len() as i32);
                for l in &c.listings {
                    o.write_int(l.auction_id)
                        .write_int(l.catalog_id)
                        .write_int(l.amount_left)
                        .write_int(l.price)
                        .write_byte(i32::from(l.mine));
                    if l.mine {
                        string(o, "");
                    } else {
                        let Some(seller) = &l.seller else {
                            return Err(Fault::null_pointer());
                        };
                        string(o, seller);
                    }
                    o.write_byte(l.hours_left);
                }
            }
            Outbound::Built(b) => built(b, o)?,
            Outbound::FriendList(_)
            | Outbound::Yoptin(_)
            | Outbound::WelcomeInfo(_)
            | Outbound::PlaySound(_)
            | Outbound::TickEnd(_) => {
                return Err(Fault::illegal_argument(format!("{} is not written as one hosted record", p.name())));
            }
        }
        Ok(true)
    }
}

fn message(o: &mut Outbox, icon: i32, r#type: i32, text: &str, sender: Option<&str>, colour: Option<&str>) {
    let colour = colour.filter(|c| !c.is_empty());
    o.write_int(icon).write_byte(r#type).write_byte(i32::from(sender.is_some()) | if colour.is_some() { 2 } else { 0 });
    string(o, text);
    string(o, sender.unwrap_or(""));
    string(o, colour.unwrap_or(""));
}

fn inventory(o: &mut Outbox, inv: &Inventory) {
    o.write_byte(inv.items.len() as i32);
    for s in &inv.items {
        item(o, s);
    }
}

/// An item as the custom client takes it: its amount 1 where the amount is not sent.
fn item(o: &mut Outbox, s: &Shown) {
    o.write_short(s.id).write_int(s.amount.max(1)).write_byte(i32::from(s.wielded) | if s.noted { 2 } else { 0 });
}

/// An offer; noted only where the custom client is sent the noted byte.
fn offer(o: &mut Outbox, items: &[Offered], notes: bool) {
    o.write_byte(items.len() as i32);
    for i in items {
        o.write_short(i.id).write_int(i.amount).write_byte(i32::from(notes && i.noted));
    }
}

fn flags(o: &mut Outbox, on: &[bool]) {
    o.write_byte(on.len() as i32);
    for b in on {
        o.write_byte(i32::from(*b));
    }
}

/// A private line as the custom client reads it: enciphered, and deciphered again.
fn line(message: &str) -> Result<String, Fault> {
    Ok(chat_cipher::decode(&chat_cipher::encode(message)?))
}

/// What a `ByteBuffer` read past its limit throws.
fn underflow() -> Fault {
    Fault::new(Kind::Runtime, "java.nio.BufferUnderflowException", None)
}

fn out_of_bounds(index: usize, length: usize) -> Fault {
    Fault::index_out_of_bounds(format!("Index {index} out of bounds for length {length}"))
}

/// A built packet's record: the trawler's state at its full width, the online list's lines as strings
/// (ActionSender's `sendTrawler*`, `sendOnlinePlayers`); any other's payload as built.
fn built(b: &Built, o: &mut Outbox) -> Result<(), Fault> {
    let p = &b.payload;
    match b.opcode {
        BUILT_TRAWLER => {
            let first = *p.first().ok_or_else(|| out_of_bounds(0, p.len()))?;
            let action = *p.get(1).ok_or_else(|| out_of_bounds(1, p.len()))?;
            o.write_byte(i32::from(first)).write_byte(i32::from(action));
            let mut state = [0u8; 6];
            if action == 1 {
                for (i, v) in p.iter().skip(2).take(6).enumerate() {
                    state[i] = *v;
                }
            }
            o.write(&state);
        }
        BUILT_ONLINE_LIST => {
            let mut at = 0;
            let online = get(p, &mut at, 2)?;
            o.write_short(i32::from(u16::from_be_bytes([online[0], online[1]])));
            let mut players: Vec<(String, i32, String)> = Vec::new();
            while at < p.len() {
                let name = buffer_line(p, &mut at)?;
                let crown = get(p, &mut at, 4)?;
                let crown = i32::from_be_bytes([crown[0], crown[1], crown[2], crown[3]]);
                let place = buffer_line(p, &mut at)?;
                players.push((name, crown, place));
            }
            o.write_short(players.len() as i32);
            for (name, crown, place) in &players {
                string(o, name);
                o.write_int(*crown);
                string(o, place);
            }
        }
        _ => {
            o.write(p);
        }
    }
    Ok(())
}

/// `n` bytes from `at`, as a `ByteBuffer`'s relative get reads them.
fn get<'a>(p: &'a [u8], at: &mut usize, n: usize) -> Result<&'a [u8], Fault> {
    if p.len() - *at < n {
        return Err(underflow());
    }
    let v = &p[*at..*at + n];
    *at += n;
    Ok(v)
}

fn buffer_line(p: &[u8], at: &mut usize) -> Result<String, Fault> {
    let start = *at;
    while get(p, at, 1)?[0] != 10 {}
    Ok(String::from_utf8_lossy(&p[start..*at - 1]).into_owned())
}

fn string(o: &mut Outbox, s: &str) {
    let b = s.as_bytes();
    o.write_short(b.len() as i32).write(b);
}
