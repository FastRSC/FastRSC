//! A hosted seat: the engine's mirror of its player in a JVM's world, kept from each TICK frame (link::frames), and
//! what its bot sends, as the seat's commands. It is a `Seat`, so a bot runs on it as on any host's. And a hosted
//! world: the mirror of the world kept from the frames' WORLD sections (link::world), and its tables, so it is a
//! `World`.

use crate::account::Account;
use crate::channel::{ChannelWorld, ClientView};
use crate::crowd::Crowd;
use crate::host::Door;
use crate::link::world::{
    IN_COMBAT, KILLED_BY, KILLER, LOGGED_OUT, Lost, Mirror, OWNED, OWNER_ONLY, RESPAWNING, SHARES_LOOT, Section,
    TELEPORTING,
};
use crate::link::{
    CLOSED, Command, Commands, Control, Held, Item as Named, LOGIN_OK, Malformed, OPENED, REFUSED, Record,
    SAVE_DURABLE, STORE_END, SeatTick, ShopItem, records,
};
use crate::packet::{On, Open, Packet};
use crate::realm::Realm;
use crate::seen::{self, Hidden, Seen, Shown, Social, Viewer, name_hash};
use crate::tables::{self, Looker, Mob, Sight, Sights, Tables};
use crate::trading::{self, TradeWindow, Trading};
use bot_lang::api::{MAX_COMMANDS, SENT_WINDOW, WINDOW_TICKS};
use bot_lang::interest::{self, Interests};
use bot_view::{FLAG_BANK, FLAG_DIALOG, FLAG_FIGHTING, FLAG_HIT, FLAG_MENU, Item, NONE, NONE16, View, Worn};
use std::collections::HashMap;
use crate::walker::Map;

/// A mob's sprite from which on it is fighting: the client's combat sprites, 8 and 9 (the lab's `fighting`).
pub const FIGHTING_SPRITE: u8 = 8;

/// Where a seat is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Opened, its login not yet answered.
    Opening,
    Open,
    /// Refused at its login, with the answer.
    Refused(u8),
    /// Closed by the world, with why (link::frames' `CLOSED_*`).
    Closed(u8),
}

/// What a window is asked of: an NPC talked to or commanded, by server index, its id once the world's mirror named it;
/// or a scenery's command, by its tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opener {
    Npc { index: u16, id: Option<u16> },
    Scenery { x: u16, y: u16 },
}

pub struct HostedSeat<'w> {
    world: &'w Map,
    pub id: u32,
    pub phase: Phase,
    pub in_world: bool,
    index: u16,
    x: u16,
    y: u16,
    walking: bool,
    stepped_at: u32,
    moved_at: u32,
    /// What its client holds, kept from its records.
    pub client: Client,
    pub lines: Lines,
    /// The chat its view showed it this tick (`see`): each line's text, its sender's name ("" for an NPC's) and an
    /// NPC's index.
    pub said: Vec<(String, String, Option<u16>)>,
    /// What it last asked a window of (`asking`), and what the open one was opened by (`opened`).
    asked: Option<Opener>,
    opened_by: Option<Opener>,
    /// A shop or the bank opened since the last view, which `opened` has not taken.
    window_new: bool,
    shops_seen: Vec<(u16, u16, u32)>,
    /// The open shop's items: id, stock, and price at that stock; made at each view, as the realm prices them.
    offers: Vec<(u16, u32, u32)>,
    /// The last answer to a logout: accepted or refused; none since the last asked.
    pub logout: Option<bool>,
    /// The words of the world's sleep images, by which it answers its sleep screen (`sleepword`); none for the lab's
    /// stand-in, which a world that checks no word takes.
    pub sleep_words: Option<std::sync::Arc<crate::sleepword::SleepWords>>,
    out: Vec<Command>,
    /// What its bot sent that a hosted seat does not send yet.
    pub unsent: u32,
    /// The NPCs the world hides from its player.
    pub hidden: Hidden,
    /// What its view holds of the world's players and NPCs, and what the server reads of it to show it their chat.
    pub seen: Seen,
    pub social: Social,
    /// Its ground items' looker, this tick's.
    looker: Looker,
    pub conversation: Conversation,
    pub trading: Trading,
    /// The tick its records and lines of the frame last read are of, and whether they opened a menu or a message box.
    heard_at: u32,
    menu_opened: bool,
    box_opened: bool,
    /// Its fight as the client follows it: its own sprite, whether it took damage this tick, the rounds it took it in
    /// since its fight began (the lab's `rounds`), the NPC and the player it fights.
    sprite: u8,
    hit: bool,
    rounds: u32,
    opponent: Option<u16>,
    player_opponent: Option<u16>,
    /// Its combat level as its own look last showed it; 255 for none.
    combat: u8,
    /// By NPC index, the hits and max hits its last damage in the view showed (the lab's `npcMarks`).
    npc_hits: HashMap<u16, (u8, u8)>,
    /// By index, of each player its view holds (by its name's hash) whose hits its client was sent since the view took it
    /// in: the hits and max hits of the last damage or hits update it was sent of it (`see`).
    player_hits: HashMap<u16, (u64, u8, u8)>,
    /// Its party's members as its party window was last sent them (PARTY), by their names' hashes, ascending; none out
    /// of a party.
    party: Vec<u64>,
    /// The players its view holds of its party, by index, ascending.
    mates: Vec<u16>,
    /// The hashes of its user's characters' names, ascending (`Spec::mine`).
    pub mine: Vec<u64>,
    /// The chat its view's updates carried this tick before their caps (`Seen::heard`).
    heard_players: Vec<u16>,
    /// What its client is shown where the mobs crowd: its overheads, lines waiting and appearances waiting.
    crowd: Crowd,
    /// Its view as the server keeps a hosted seat's, with no overheads or buffer to keep within, for its checks.
    shadow: Option<Box<Shadow>>,
    pub checks: ViewChecks,
    /// What its bot's script cares about of the world (bot_lang's interest.rs): its view's lists of the rest are left
    /// empty, and the world sends it none of their records. Every interest until its script is known.
    pub interests: Interests,
    /// Its views' lists made and skipped.
    pub sights: Sights,
    /// Its bot's memory as the world sent it, to start from.
    pub loading: Loading,
    /// The kind of the world's last save of its character in the frame last read (records' `SAVE_*`), a periodic or
    /// final one over a durable one.
    pub saved: Option<u8>,
    /// The tick of the frame last read, and the commands it sent in each of the last `WINDOW_TICKS` ticks: the tick,
    /// all of them, and those but its heartbeats.
    at: u32,
    sent: [(u32, u16, u16); WINDOW_TICKS],
    /// Why it refused a command this tick, past its rates (`Seat::refused`).
    refused: Option<String>,
}

/// A seat's bot's memory as the world sends it once its login is answered (records' `MEMORY`): each store's base and
/// log, by `STORE_*` and `PART_*`, until the END.
#[derive(Default, Debug)]
pub struct Loading {
    pub parts: [[Vec<u8>; 2]; 3],
    pub done: bool,
}

/// A seat's view as the server keeps a hosted seat's (`Seen::update`), and the chat its updates carried, which its
/// checks hold to the server's. The view its script reads, and its facts, are a socket client's (`Crowd`): where the
/// mobs crowd, its overheads, the lines that wait and the appearances that wait leave out what the server's view of a
/// hosted seat holds, which sends nothing and so keeps within no client's slots or buffer. That is the one difference
/// the checks allow, by checking this view in place of that one (HostedShownTest holds that one to a socket's client).
#[derive(Default)]
struct Shadow {
    seen: Seen,
    players: Vec<u16>,
    npcs: Vec<u16>,
}

/// A seat's views checked against the server's (records' `VIEW_CHECK`): whether it asks for them, and has; the
/// server's of the tick; the views checked and those that differed, the first few in words.
#[derive(Default)]
pub struct ViewChecks {
    pub wanted: bool,
    asked: bool,
    theirs: Option<Shown>,
    pub checked: u64,
    pub wrong: u64,
    pub first: Vec<String>,
    view: View,
    /// Each tick's differences, every one.
    #[cfg(test)]
    pub(crate) every: Vec<String>,
}

/// A seat's conversation as the walker reads it, moved
/// by a menu or a message box opening and by an NPC's line to the bot, ended by a "busy" reply to its talk, its menu
/// cancelled by the bot's own sends but an answer and the like, and shut by its answer.
#[derive(Clone, Debug)]
pub struct Conversation {
    /// Ticks a conversation may go quiet and still be running (Dialog.inDialogGap).
    gap: i64,
    ordinal: i32,
    /// The NPC whose menu is open, by server index; -1 for none.
    pub menu_npc: i32,
    /// Whether the bot's own send cancelled or answered the open menu, which the server then takes as gone.
    pub cancelled: bool,
    /// The tick of its last move; `FAR` for none.
    pub at: i64,
    /// The NPC last talking to the bot, by server index, and when; -1 for none.
    pub talking: i32,
    talking_at: i64,
    talk_to: i32,
    talk_at: i64,
}

/// Long before any tick: the lab's `-Infinity`.
const FAR: i64 = i64::MIN / 4;
/// The 640 ms ticks of a plugin's longest pause after a line (Dialog.LONGEST_LINE_DELAY).
const LONGEST_LINE_DELAY: u32 = 4;
/// Ticks for a packet the bot sends to reach the server and the plugin to see it (Dialog.ANSWER_TICKS).
const ANSWER_TICKS: i64 = 3;
/// Ticks after a talk within which a "busy" reply is its answer (PacketDispatcher.BUSY_ATTRIBUTION_WINDOW_TICKS).
const BUSY_WINDOW: i64 = 30;
const BUSY_REPLY: &str = "is busy at the moment";

impl Conversation {
    pub fn new(tick_ms: u32) -> Conversation {
        Conversation {
            gap: (640 * LONGEST_LINE_DELAY).div_ceil(tick_ms.max(1)) as i64 + ANSWER_TICKS,
            ordinal: -1,
            menu_npc: -1,
            cancelled: false,
            at: FAR,
            talking: -1,
            talking_at: FAR,
            talk_to: -1,
            talk_at: FAR,
        }
    }

    pub fn menu_ordinal(&self) -> u8 {
        self.ordinal.clamp(0, 255) as u8
    }

    pub fn in_dialog(&self, tick: u32) -> bool {
        tick as i64 - self.at <= self.gap
    }

    fn menu_opened(&mut self, tick: u32) {
        let tick = tick as i64;
        self.at = tick;
        self.cancelled = false;
        self.ordinal += 1;
        self.menu_npc = if tick - self.talking_at <= self.gap { self.talking } else { -1 };
        if self.menu_npc < 0 {
            self.talking = -1;
        }
    }

    fn menu_closed(&mut self) {
        self.menu_npc = -1;
    }

    fn box_opened(&mut self, tick: u32) {
        self.at = tick as i64;
    }

    fn npc_said(&mut self, index: u16, tick: u32) {
        self.at = tick as i64;
        self.talking = index as i32;
        self.talking_at = tick as i64;
    }

    fn server_said(&mut self, text: &str, tick: u32) {
        if text.contains(BUSY_REPLY) && self.talk_to >= 0 && tick as i64 - self.talk_at <= BUSY_WINDOW {
            self.at = FAR;
        }
    }

    /// The bot sent `c` in tick `tick`: any but the sends that leave a menu open (Opcode.MENU_SAFE: an answer, chat, a
    /// private message, the combat style, a setting, privacy) cancels it. An answer shuts it, as the client shuts its
    /// menu once it sends one (mudclient.java:3702, :12489), the conversation going on.
    fn sent(&mut self, c: &Command, tick: u32) {
        if let Command::Answer { .. } = c {
            self.cancelled = true;
        }
        let safe = matches!(
            c,
            Command::Answer { .. }
                | Command::Chat { .. }
                | Command::ChatCommand { .. }
                | Command::PrivateMessage { .. }
                | Command::CombatStyle { .. }
                | Command::GameSetting { .. }
                | Command::Privacy { .. }
                | Command::Heartbeat
        );
        if !safe {
            self.ordinal = -1;
            self.menu_npc = -1;
            self.cancelled = true;
        }
        if let Command::NpcTalk { npc } = c {
            self.talk_to = *npc as i32;
            self.talk_at = tick as i64;
        }
    }
}

/// A seat's client, as its records leave it: what the lab's client keeps of the same packets (world/own/client.ts)
/// that a seat's reads take.
#[derive(Debug)]
pub struct Client {
    pub inv: Vec<Item>,
    /// By the equipment tab's slot (`tab_slot`), ascending.
    pub worn: Vec<Worn>,
    pub cur: [u8; 20],
    pub base: [u8; 20],
    /// Each skill's experience, in the world's quarters.
    pub xp: [u32; 20],
    /// Armour, aim, power, magic, prayer.
    pub bonuses: [i32; 5],
    pub kills: u32,
    pub quest_points: u32,
    /// Each quest's id and stage, -1 done; and its name as the world sent it, by name.
    pub quests: Vec<(u16, i32)>,
    pub quest_names: Vec<(u16, String)>,
    /// Fatigue in 750ths, and in percent.
    pub fatigue: u16,
    pub fatigue_percent: u16,
    pub sleep: Option<Sleep>,
    pub deaths: u32,
    pub menu: Option<Vec<String>>,
    pub bank_open: bool,
    /// The bank as last seen open; `bank_seen` false when it never was.
    pub bank: Vec<(u16, u32)>,
    pub bank_seen: bool,
    pub shop: Option<Shop>,
    /// Each prayer on or off; the combat style by number; none before the server sent them.
    pub prayers: Option<Vec<bool>>,
    pub combat_style: Option<u8>,
}

/// The sleep screen.
#[derive(Debug, Default)]
pub struct Sleep {
    /// Its fatigue, in 750ths: the client's as it opened, then the screen's.
    pub fatigue: u16,
    pub wrong_word: bool,
    /// The word's image; empty for a screen sent with none.
    pub image: Vec<u8>,
}

/// An open shop.
#[derive(Debug)]
pub struct Shop {
    pub general: bool,
    pub sell: u8,
    pub buy: u8,
    pub sensitivity: u8,
    pub items: Vec<ShopItem>,
    /// Each item's id and stock, as a command's are made of.
    pub stock: Vec<(u16, u32)>,
}

impl Default for Client {
    fn default() -> Client {
        Client {
            inv: Vec::new(),
            worn: Vec::new(),
            cur: [1; 20],
            base: [1; 20],
            xp: [0; 20],
            bonuses: [0; 5],
            kills: 0,
            quest_points: 0,
            quests: Vec::new(),
            quest_names: Vec::new(),
            fatigue: 0,
            fatigue_percent: 0,
            sleep: None,
            deaths: 0,
            menu: None,
            bank_open: false,
            bank: Vec::new(),
            bank_seen: false,
            shop: None,
            prayers: None,
            combat_style: None,
        }
    }
}

/// The equipment tab's slot of a server's wield position, as the custom client keeps it (PacketHandler.java:1678-1685,
/// 1716-1723): the two-piece helmet, body and legs positions share the first three slots, and those past them sit three
/// nearer. A command names a worn item by this slot.
pub fn tab_slot(position: u8) -> u8 {
    match position {
        5..=7 => position - 5,
        8.. => position - 3,
        _ => position,
    }
}

impl Client {
    /// The equipment tab's `slot` now holds `id` (0xFFFF for none), as the client keeps it: a later item over an
    /// earlier one of the slot.
    fn wear(&mut self, slot: u8, id: u16, amount: u32) {
        match (self.worn.binary_search_by_key(&slot, |w| w.slot), id) {
            (Ok(k), 0xFFFF) => {
                self.worn.remove(k);
            }
            (Err(_), 0xFFFF) => {}
            (Ok(k), id) => self.worn[k] = Worn { slot, id, amount },
            (Err(k), id) => self.worn.insert(k, Worn { slot, id, amount }),
        }
    }

    /// A shop or the bank is open.
    fn window(&self) -> bool {
        self.bank_open || self.shop.is_some()
    }

    /// Takes in a record that changes what the client holds; false for one that changes none of it.
    pub fn apply(&mut self, r: &Record) -> bool {
        let item = |h: &Held| Item { id: h.id, amount: h.amount, bits: h.bits };
        match r {
            Record::Inventory(items) => self.inv = items.iter().map(item).collect(),
            Record::InventoryItem { slot, item: h } => {
                let slot = *slot as usize;
                if slot < self.inv.len() {
                    self.inv[slot] = item(h);
                } else {
                    self.inv.push(item(h));
                }
            }
            Record::InventoryRemove { slot } => {
                if (*slot as usize) < self.inv.len() {
                    self.inv.remove(*slot as usize);
                }
            }
            Record::Stats { skills, quest_points } => {
                for (i, &(c, m, x)) in skills.iter().enumerate().take(20) {
                    self.cur[i] = c;
                    self.base[i] = m;
                    self.xp[i] = x;
                }
                self.quest_points = *quest_points as u32;
            }
            Record::Stat { skill, current, max, xp } => {
                if (*skill as usize) < 20 {
                    self.cur[*skill as usize] = *current;
                    self.base[*skill as usize] = *max;
                    self.xp[*skill as usize] = *xp;
                }
            }
            Record::Experience { skill, xp } => {
                if (*skill as usize) < 20 {
                    self.xp[*skill as usize] = *xp;
                }
            }
            Record::EquipmentStats(b) => self.bonuses = *b,
            Record::NpcKills { total, .. } => self.kills = (*total).max(0) as u32,
            Record::Quests(q) => {
                self.quests = q.iter().map(|&(id, stage, _)| (id as u16, if stage < 0 { -1 } else { stage })).collect();
                self.quest_names = q.iter().map(|(id, _, name)| (*id as u16, name.clone())).collect();
                self.quest_names.sort_unstable_by(|a, b| a.1.cmp(&b.1));
            }
            Record::Quest { id, stage } => {
                if let Some(q) = self.quests.iter_mut().find(|q| q.0 as i32 == *id) {
                    q.1 = if *stage < 0 { -1 } else { *stage };
                }
            }
            Record::Equipment(w) => {
                self.worn.clear();
                for &(position, id, amount) in w {
                    self.wear(tab_slot(position), id, amount);
                }
            }
            Record::EquipmentSlot { slot, id, amount } => self.wear(tab_slot(*slot), *id, *amount),
            Record::Fatigue { percent, fatigue } => {
                self.fatigue_percent = *percent;
                self.fatigue = *fatigue;
            }
            Record::Sleep(image) => {
                let fatigue = self.fatigue;
                let s = self.sleep.get_or_insert_with(|| Sleep { fatigue, ..Sleep::default() });
                s.wrong_word = false;
                // A screen sent again comes with no image: the client shows the one it has.
                if !image.is_empty() {
                    s.image.clone_from(image);
                }
            }
            Record::SleepFatigue { fatigue, .. } => {
                if let Some(s) = &mut self.sleep {
                    s.fatigue = *fatigue;
                }
            }
            Record::SleepWrong => {
                if let Some(s) = &mut self.sleep {
                    s.wrong_word = true;
                }
            }
            Record::SleepEnd => self.sleep = None,
            Record::Death => self.deaths += 1,
            Record::Menu(options) => self.menu = Some(options.clone()),
            Record::MenuClose => self.menu = None,
            Record::BankOpen { items, .. } => {
                self.bank_open = true;
                self.bank.clone_from(items);
            }
            Record::BankSlot { slot, id, amount } => {
                let slot = *slot as usize;
                if *amount == 0 {
                    if slot < self.bank.len() {
                        self.bank.remove(slot);
                    }
                } else if slot >= self.bank.len() {
                    self.bank.push((*id, *amount));
                } else {
                    self.bank[slot] = (*id, *amount);
                }
            }
            Record::BankClose => self.bank_open = false,
            Record::ShopOpen { general, sell, buy, sensitivity, items } => {
                self.shop = Some(Shop {
                    general: *general,
                    sell: *sell,
                    buy: *buy,
                    sensitivity: *sensitivity,
                    items: items.clone(),
                    stock: items.iter().map(|i| (i.id, i.stock as u32)).collect(),
                })
            }
            Record::ShopClose => self.shop = None,
            Record::Prayers(p) => self.prayers = Some(p.clone()),
            Record::CombatStyle(c) => self.combat_style = Some(*c),
            _ => return false,
        }
        if self.bank_open {
            self.bank_seen = true;
        }
        true
    }
}

/// The lines a seat's client showed, each without its
/// colour codes, a player's (one with a sender, or a global chat line) apart from the server's.
pub struct Lines {
    /// The server's lines it heard last, with their ticks, the oldest first.
    pub heard: crate::heard::Heard,
    /// The tick of the last of them with the idle warning.
    pub idle_warned: Option<u32>,
    /// This tick's lines, each with whether a player said it.
    pub now: Vec<(bool, String)>,
    /// The tick of the last line, and of the last server line.
    pub last_line: u32,
    pub last_server_line: u32,
}

impl Default for Lines {
    fn default() -> Lines {
        Lines {
            heard: crate::heard::Heard::default(),
            idle_warned: None,
            now: Vec::new(),
            last_line: NONE,
            last_server_line: NONE,
        }
    }
}

impl Lines {
    /// A message shown in tick `tick`, with its sender ("" for none).
    pub fn message(&mut self, tick: u32, text: &str, sender: &str) {
        let text = plain(text);
        let (text, from_player) = match global(&text) {
            Some((_, line)) => (line.to_owned(), true),
            None => (text, !sender.is_empty()),
        };
        self.last_line = tick;
        if !from_player {
            self.last_server_line = tick;
            if text.to_lowercase().contains(IDLE_WARNING) {
                self.idle_warned = Some(tick);
            }
            self.heard.push(tick, text.clone());
        }
        self.now.push((from_player, text));
    }
}

fn insert(l: &mut Vec<u64>, v: u64) {
    if let Err(k) = l.binary_search(&v) {
        l.insert(k, v);
    }
}

fn remove(l: &mut Vec<u64>, v: u64) {
    if let Ok(k) = l.binary_search(&v) {
        l.remove(k);
    }
}

/// The game's warning of an idle logout (the lab's `IDLE_WARNING`).
const IDLE_WARNING: &str = "please move to a new area";

/// GenUtil.computeItemCost (orsc/util/GenUtil.java:153) of one item bought: its price from a shop of `stock` against
/// the `base` it holds at rest, integers wrapping as Java's do.
pub fn shop_price(value: i32, base: i32, modifier: i32, stock: i32, sensitivity: i32) -> i32 {
    let offset = sensitivity.wrapping_mul(base.wrapping_sub(stock)).clamp(-100, 100);
    value.wrapping_mul((modifier + offset).max(10)) / 100
}

/// A line's text without the codes the client draws as colours and cursor moves (rscMarkup.ts `stripRscMarkup`).
pub fn plain(s: &str) -> String {
    if !s.contains(['@', '~']) {
        return s.to_owned();
    }
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < c.len() {
        let skip = match c[i] {
            '@' if c.get(i + 4) == Some(&'@') => 5,
            '~' if c.get(i + 4) == Some(&'~') => 5,
            '~' if c.get(i + 5) == Some(&'~') => 6,
            '\u{a0}' => {
                out.push(' ');
                1
            }
            ch => {
                out.push(ch);
                1
            }
        };
        i += skip;
    }
    out
}

/// A global chat line's text and its sender: `Global$`, a crown's tag, the sender in brackets.
fn global(text: &str) -> Option<(&str, &str)> {
    let mut rest = text.strip_prefix("Global$")?;
    for tag in ["[Admin]", "[Mod]", "[Event]", "[Pmod]"] {
        if let Some(r) = rest.strip_prefix(tag) {
            rest = r;
            break;
        }
    }
    let rest = rest.strip_prefix('[')?;
    let end = rest.find(']')?;
    let (name, line) = (&rest[..end], rest[end + 1..].strip_prefix(": ")?);
    Some((name, line))
}

impl<'w> HostedSeat<'w> {
    /// A seat on `world`'s map, of a world whose tick is `tick_ms`.
    pub fn new(world: &'w Map, id: u32, tick_ms: u32) -> HostedSeat<'w> {
        HostedSeat {
            world,
            id,
            phase: Phase::Opening,
            in_world: false,
            index: 0,
            x: 0,
            y: 0,
            walking: false,
            stepped_at: u32::MAX,
            moved_at: 0,
            client: Client::default(),
            lines: Lines::default(),
            said: Vec::new(),
            asked: None,
            opened_by: None,
            window_new: false,
            shops_seen: Vec::new(),
            offers: Vec::new(),
            logout: None,
            sleep_words: None,
            out: Vec::new(),
            unsent: 0,
            hidden: Hidden::default(),
            seen: Seen::default(),
            // A hosted seat logs in as the custom client 10009 or the world's own custom client, 10009 or 10010 on
            // every world, which echo their own public chat (ClientProfile's `echoesOwnChat`; GameServer's
            // `HOSTED_CLIENT_VERSION`).
            social: Social { echoes: true, ..Social::default() },
            looker: Looker::plain(0),
            conversation: Conversation::new(tick_ms),
            trading: Trading::default(),
            heard_at: 0,
            menu_opened: false,
            box_opened: false,
            sprite: 0,
            hit: false,
            rounds: 0,
            opponent: None,
            player_opponent: None,
            combat: 255,
            npc_hits: HashMap::new(),
            player_hits: HashMap::new(),
            party: Vec::new(),
            mates: Vec::new(),
            mine: Vec::new(),
            heard_players: Vec::new(),
            crowd: Crowd::default(),
            shadow: None,
            checks: ViewChecks::default(),
            interests: interest::ALL,
            sights: Sights::default(),
            loading: Loading::default(),
            saved: None,
            at: 0,
            sent: [(u32::MAX, 0, 0); WINDOW_TICKS],
            refused: None,
        }
    }

    /// Its player as tick `tick` ended, and the records the world sent it in that tick.
    pub fn tick(&mut self, t: &SeatTick, tick: u32) -> Result<(), Malformed> {
        self.at = tick;
        self.in_world = t.in_world();
        if self.in_world {
            if (t.x, t.y) != (self.x, self.y) {
                // A step is a tile; anything farther (the login's placing, a teleport) a move alone.
                let far = (t.x as i32 - self.x as i32).abs().max((t.y as i32 - self.y as i32).abs());
                if far == 1 {
                    self.stepped_at = tick;
                }
                self.moved_at = tick;
            }
            self.index = t.index;
            self.x = t.x;
            self.y = t.y;
            self.walking = t.walking();
        } else {
            // Its own look is sent again at its next login, to a new view.
            self.combat = 255;
            self.crowd = Crowd::default();
        }
        self.lines.now.clear();
        self.saved = None;
        self.trading.frame();
        (self.heard_at, self.menu_opened, self.box_opened) = (tick, false, false);
        let menu_was = self.client.menu.is_some();
        for r in records(&t.records)? {
            self.record(r, tick);
        }
        self.trading.framed(tick.wrapping_add(1));
        // A menu closed and none opened since: the lab's client sees its menu go.
        if menu_was && self.client.menu.is_none() && !self.menu_opened {
            self.conversation.menu_closed();
        }
        Ok(())
    }

    fn record(&mut self, r: Record, tick: u32) {
        let was = self.client.window();
        match &r {
            Record::Menu(_) => self.menu_opened = true,
            Record::MenuClose => self.menu_opened = false,
            Record::MessageBox { .. } => self.box_opened = true,
            _ => {}
        }
        if self.client.apply(&r) {
            self.window_new |= self.client.window() && !was;
            return;
        }
        // Its bot reads them in the next tick, the world's tick under way (`HostedWorld::ended`).
        self.trading.record(&r, tick.wrapping_add(1));
        let s = &mut self.social;
        match r {
            Record::Message { text, sender, .. } => self.lines.message(tick, &text, &sender),
            Record::Logout => self.logout = Some(true),
            Record::CantLogout => self.logout = Some(false),
            Record::HiddenNpcs(hidden) => self.hidden = Hidden::of(&hidden),
            Record::ViewCheck { list, fields } => self.checks.theirs.get_or_insert_default().add(list, &fields),
            Record::Memory(m) if m.store == STORE_END => self.loading.done = true,
            Record::Memory(m) => {
                if let Some(p) = self.loading.parts.get_mut(m.store as usize).and_then(|s| s.get_mut(m.part as usize)) {
                    p.extend_from_slice(&m.bytes);
                }
            }
            Record::Save(kind) => {
                if self.saved.is_none_or(|k| k == SAVE_DURABLE) {
                    self.saved = Some(kind);
                }
            }
            Record::Privacy(p) => s.privacy = p[0],
            Record::Friend { name, former, .. } => {
                remove(&mut s.friends, name_hash(&former));
                insert(&mut s.friends, name_hash(&name));
            }
            Record::Ignores(l) => {
                s.ignores = l.iter().map(|(n, _)| name_hash(n)).collect();
                s.ignores.sort_unstable();
                s.ignores.dedup();
            }
            Record::IgnoreRenamed { name, former, .. } => {
                remove(&mut s.ignores, name_hash(&former));
                insert(&mut s.ignores, name_hash(&name));
            }
            Record::Party { members, .. } => {
                self.party = members.iter().map(|m| name_hash(&m.name)).collect();
                self.party.sort_unstable();
                self.party.dedup();
            }
            Record::PartyLeave => self.party.clear(),
            _ => {}
        }
    }

    /// What its view holds of `world` as the tick the mirror holds ended, and the lines it showed: its players and NPCs
    /// kept from its last view (`Seen`), their chat and its NPCs' to it, its fight; then its conversation moved by the
    /// tick's lines, menus and message boxes, in the lab's client's order (client.ts `receive`: its messages, then the
    /// NPCs' lines, the menu and the message box). Every tick, whether its bot runs or not.
    pub fn see(&mut self, world: &HostedWorld) {
        let tick = self.heard_at;
        let mut said = Vec::new();
        self.hit = false;
        if self.in_world
            && world.synced()
            && let Some(v) = Viewer::of(&world.mirror, self.index)
        {
            let m = &world.mirror;
            let crowd = &mut self.crowd;
            self.seen.update_players(m, &world.tables, &v, &mut |i, p| crowd.admit_player(m, &v, i, p));
            self.seen.heard_players(m, &v, &self.social, &mut self.heard_players);
            crowd.players(m, &mut self.seen, &v, &self.heard_players, self.at);
            self.seen.update_npcs(m, &world.tables, &v, &self.hidden, &mut |i, n| crowd.admit_npc(m, &v, i, n));
            crowd.npcs(m, &self.seen, &v, self.at);
            let me = &m.players[&self.index];
            let seen = &self.seen;
            let name = |i: u16| match seen.player(i).and_then(|h| h.look.as_ref()) {
                Some(l) => l.name.as_str(),
                None if i == v.index => me.name.as_str(),
                None => "",
            };
            seen::lines_of(
                &v,
                crowd.chats.iter().map(|(i, l)| (*i, l, name(*i))),
                crowd.npc_chats.iter().map(|(i, l)| (*i, l)),
                |text, from, npc| said.push((text.to_owned(), from.to_owned(), npc)),
            );
            if self.checks.wanted {
                let sh = self.shadow.get_or_insert_default();
                sh.seen.update(m, &world.tables, &v, &self.hidden);
                sh.seen.heard(m, &v, &self.social, &mut sh.players, &mut sh.npcs);
            }
            self.looker = Looker {
                hash: me.hash,
                iron_man: me.iron_man != 0,
                party: if me.flags & SHARES_LOOT != 0 { me.party } else { 0 },
                // A seat logs in with the world's own limits (EngineWorld's `open`, LoginRequest's `worldLimits`): every
                // item the world holds is within its client's ids.
                max_item: i32::MAX,
            };
            self.sprite = me.sprite;
            // Its own appearance, as the view takes in another's: at its first view, and each time it is sent again.
            if self.combat == 255 || me.look_sent {
                self.combat = me.combat;
            }
            self.hit = me.damage.is_some();
            // The lab's rounds (lab.ts `heard`): none out of a fight, one more for each tick it took damage in.
            if self.sprite < FIGHTING_SPRITE {
                self.rounds = 0;
            } else if self.hit {
                self.rounds += 1;
            }
            for &i in &self.crowd.npc_bars {
                if let Some(n) = m.npcs.get(&i) {
                    self.npc_hits.insert(i, (n.hits, n.max_hits));
                }
            }
            // A player's damage update, its hits and max hits (GameStateUpdater.java:804-812), and a party member's hits
            // restored (GameStateUpdater.java:1025-1034), go to each player whose view holds it (GameStateUpdater.java:629,
            // 655-658); its client keeps them while its view does. The restores go only in a tick that sends the viewer
            // another player update (GameStateUpdater.java:678-703). Its party is the party window's, by name.
            let seen = &self.seen;
            self.player_hits.retain(|&i, &mut (hash, _, _)| seen.player(i).is_some_and(|h| h.hash == hash));
            let (updated, crowd) = (self.crowd.sent, &self.crowd);
            self.mates.clear();
            for h in &self.seen.players {
                let Some(p) = m.players.get(&h.index) else { continue };
                if crowd.bar_shown(h.index) || (p.hits_shown && updated) {
                    self.player_hits.insert(h.index, (h.hash, p.hits, p.max_hits));
                }
                // The party window names its members, whom the client knows by their looks' names.
                if h.look.is_some() && self.party.binary_search(&h.hash).is_ok() {
                    self.mates.push(h.index);
                }
            }
            self.mates.sort_unstable();
            let fighting = self.sprite >= FIGHTING_SPRITE;
            let here = |x: u16, y: u16, sprite: u8| fighting && (x, y) == (me.x, me.y) && sprite >= FIGHTING_SPRITE;
            self.opponent =
                self.seen.npcs.iter().copied().find(|i| m.npcs.get(i).is_some_and(|n| here(n.x, n.y, n.sprite)));
            self.player_opponent = self
                .seen
                .players
                .iter()
                .map(|h| h.index)
                .find(|i| m.players.get(i).is_some_and(|p| here(p.x, p.y, p.sprite)));
            if let Some(theirs) = self.checks.theirs.take() {
                let mut view = std::mem::take(&mut self.checks.view);
                let mut made = Sights::default();
                world.tables.sight(world.realm, v.x, v.y, &self.sight(), interest::ALL, &mut view, &mut made);
                let sh = self.shadow.as_deref().expect("a checked seat's view as the server keeps it");
                let ours = Shown::of(&sh.seen, &view, &sh.players, &sh.npcs);
                self.checks.view = view;
                self.checks.checked += 1;
                if let Some(d) = ours.differ(&theirs) {
                    #[cfg(test)]
                    self.checks.every.push(d.clone());
                    self.checks.wrong += 1;
                    if self.checks.first.len() < 10 {
                        self.checks.first.push(format!("tick {tick}: player {} at ({}, {}): {d}", v.index, v.x, v.y));
                    }
                }
            }
        }
        self.checks.theirs = None;
        self.shown_lines(tick, said);
    }

    /// The lines its view showed it this tick, `said`, kept with the server's; then its conversation moved by them, its
    /// menus and its message boxes, in the lab's client's order.
    fn shown_lines(&mut self, tick: u32, said: Vec<(String, String, Option<u16>)>) {
        for (text, from, _) in &said {
            self.lines.message(tick, text, from);
        }
        let c = &mut self.conversation;
        for (player, text) in &self.lines.now {
            if !player {
                c.server_said(text, tick);
            }
        }
        for &(_, _, npc) in &said {
            if let Some(i) = npc {
                c.npc_said(i, tick);
            }
        }
        if self.menu_opened && self.client.menu.is_some() {
            c.menu_opened(tick);
        }
        if self.box_opened {
            c.box_opened(tick);
        }
        self.said = said;
    }

    /// What its client's view, `view`, holds as the tick ended (`channel::ClientView`), on a world whose tables are its
    /// seats' views': its players and NPCs, their looks and the hits shown it, its fight, its party in view and the lines
    /// shown it, each as its client has them; then its conversation, as `see` moves it. None for a seat with no view.
    pub fn see_view(&mut self, view: Option<&ClientView>) {
        let tick = self.heard_at;
        let mut said = Vec::new();
        self.hit = false;
        if self.in_world
            && let Some(cv) = view
        {
            let me = self.index;
            let own = cv.own_look(me);
            let group = own.map_or(0, |a| a.group);
            let held = |i: u16| {
                let look = cv.looks.get(&i);
                seen::Held {
                    index: i,
                    hash: look.map_or(0, |a| name_hash(&a.name)),
                    look: look.map(|a| seen::Look {
                        name: seen::Name::of(&a.name),
                        combat: a.combat_level,
                        skulled: a.skulled,
                    }),
                    due: false,
                    unsent: look.is_none(),
                }
            };
            self.seen.shown(cv.players.iter().map(|p| held(p.index)), cv.npcs.iter().map(|n| n.index));
            let v = Viewer { index: me, x: cv.x, y: cv.y, group, logged_in: true, max_players: seen::PLAYERS_IN_VIEW };
            let name = |i: u16| cv.looks.get(&i).map_or("", |a| a.name.as_str());
            seen::lines_of(
                &v,
                cv.chats.iter().map(|(i, l)| (*i, l, name(*i))),
                cv.npc_chats.iter().map(|(i, l)| (*i, l)),
                |text, from, npc| said.push((text.to_owned(), from.to_owned(), npc)),
            );
            self.looker = Looker::plain(crate::channel::looker(self.id));
            self.sprite = cv.sprite;
            if let Some(a) = own
                && (self.combat == 255 || cv.looked.contains(&me))
            {
                self.combat = a.combat_level;
            }
            self.hit = cv.player_hits.iter().any(|&(i, _)| i == me);
            if self.sprite < FIGHTING_SPRITE {
                self.rounds = 0;
            } else if self.hit {
                self.rounds += 1;
            }
            for &(i, d) in &cv.npc_hits {
                self.npc_hits.insert(i, (d.hits, d.max));
            }
            let seen = &self.seen;
            self.player_hits.retain(|&i, &mut (hash, _, _)| seen.player(i).is_some_and(|h| h.hash == hash));
            let hits = cv.player_hits.iter().map(|&(i, d)| (i, d.hits, d.max)).chain(cv.party_hits.iter().copied());
            for (i, hits, max) in hits {
                if let Some(h) = self.seen.player(i) {
                    self.player_hits.insert(i, (h.hash, hits, max));
                }
            }
            self.mates.clear();
            for h in &self.seen.players {
                if h.look.is_some() && self.party.binary_search(&h.hash).is_ok() {
                    self.mates.push(h.index);
                }
            }
            self.mates.sort_unstable();
            let fighting = self.sprite >= FIGHTING_SPRITE;
            let (x, y) = (self.x, self.y);
            let here = |m: &crate::channel::Held| fighting && (m.x, m.y) == (x, y) && m.sprite >= FIGHTING_SPRITE;
            self.opponent = cv.npcs.iter().find(|n| here(n)).map(|n| n.index);
            self.player_opponent = cv.players.iter().find(|p| here(p)).map(|p| p.index);
        }
        self.shown_lines(tick, said);
    }

    /// Its view as the server keeps a hosted seat's, kept while its views are checked.
    #[cfg(test)]
    pub(crate) fn checked_view(&self) -> Option<&Seen> {
        self.shadow.as_deref().map(|s| &s.seen)
    }

    /// What `s` sees of the tables this tick.
    pub fn sight(&self) -> Sight<'_> {
        Sight {
            me: self.index,
            looker: self.looker,
            npcs: Some(&self.seen.npc_set),
            players: Some(&self.seen.player_set),
            skulls: &self.seen.skulled_set,
        }
    }

    /// A control the world sent of this seat.
    pub fn control(&mut self, c: &Control) {
        self.phase = match c.kind {
            OPENED if c.code & LOGIN_OK != 0 => Phase::Open,
            REFUSED | OPENED => Phase::Refused(c.code),
            CLOSED => Phase::Closed(c.code),
            _ => self.phase,
        };
    }

    /// This tick's count of the commands it sent: all of them, and those but its heartbeats.
    fn sent_now(&mut self) -> &mut (u32, u16, u16) {
        let at = self.at;
        let slot = &mut self.sent[at as usize % WINDOW_TICKS];
        if slot.0 != at {
            *slot = (at, 0, 0);
        }
        slot
    }

    /// Why a command more would be past its rates: `MAX_COMMANDS` this tick, its heartbeats aside, or `SENT_WINDOW` in
    /// the last `WINDOW_TICKS` ticks, all counted. The world's packet filter does not hold a seat to its rate
    /// (docs/hosted-engine.md §4): the engine does, well under it.
    fn past_rates(&mut self) -> Option<String> {
        let at = self.at;
        let now = self.sent_now().2 as usize;
        if now >= MAX_COMMANDS {
            return Some(format!("More than {MAX_COMMANDS} commands in one tick."));
        }
        let window: usize =
            self.sent.iter().filter(|s| at.wrapping_sub(s.0) < WINDOW_TICKS as u32).map(|s| s.1 as usize).sum();
        (window >= SENT_WINDOW).then(|| format!("More than {SENT_WINDOW} commands in {WINDOW_TICKS} ticks."))
    }

    pub fn command(&mut self, c: Command) {
        let heartbeat = c == Command::Heartbeat;
        let n = self.sent_now();
        n.1 = n.1.saturating_add(1);
        n.2 = n.2.saturating_add(!heartbeat as u16);
        if c == Command::Logout {
            self.logout = None;
        }
        // The lab's client stamps a send with the tick of the frame it last read, as the lines of it are.
        self.conversation.sent(&c, self.heard_at);
        let s = &mut self.social;
        match &c {
            Command::Privacy { chat, .. } => s.privacy = *chat,
            Command::FriendAdd { name } => insert(&mut s.friends, name_hash(name)),
            Command::FriendRemove { name } => remove(&mut s.friends, name_hash(name)),
            Command::IgnoreAdd { name } | Command::IgnoreAddDelayed { name } => insert(&mut s.ignores, name_hash(name)),
            Command::IgnoreRemove { name } => remove(&mut s.ignores, name_hash(name)),
            Command::TradeAccept | Command::TradeConfirm => self.trading.sent_accept(),
            Command::TradeOffer(offer) => self.trading.sent_offer(offer),
            _ => {}
        }
        self.out.push(c);
    }

    /// Its view of tick `tick` under way: its own (its tile, its levels, its pack, its bank, its menu and its lines)
    /// and what it sees of `world`. The NPC it last asked a window of, and the open window's, are named here, from the
    /// world's mirror, and a window opened since the last view takes what it asked (`opened`).
    pub fn fill(&mut self, world: &HostedWorld, tick: u32, v: &mut View) {
        let npc = |i: u16| world.mirror.npcs.get(&i).map(|n| n.id);
        let tables = world.synced().then_some(&world.tables);
        self.fill_from(world.realm, tables, &npc, tick, v);
    }

    /// `fill` on `realm`, its sight of `tables` (none for a world not held), an NPC's id by its index from `npc`.
    pub fn fill_from(
        &mut self,
        realm: &Realm,
        tables: Option<&Tables>,
        npc: &dyn Fn(u16) -> Option<u16>,
        tick: u32,
        v: &mut View,
    ) {
        // The NPC's id as its client holds it: one its view holds.
        let npc_set = &self.seen.npc_set;
        for by in [&mut self.asked, &mut self.opened_by] {
            if let Some(Opener::Npc { index, id: id @ None }) = by
                && npc_set.binary_search(index).is_ok()
                && let Some(n) = npc(*index)
            {
                *id = Some(n);
            }
        }
        self.opened(realm);
        self.offers.clear();
        if let Some(shop) = &self.client.shop {
            for i in &shop.items {
                let value = realm.defs.items.get(i.id as usize).map_or(0, |d| d.value as i32);
                let (stock, base, buy, sensitivity) =
                    (i.stock as i32, i.base as i32, shop.buy as i32, shop.sensitivity as i32);
                self.offers.push((i.id, stock as u32, shop_price(value, base, buy, stock, sensitivity) as u32));
            }
        }
        let c = &self.client;
        v.tick = tick;
        (v.x, v.y) = (self.x, self.y);
        let talk = &self.conversation;
        let fighting = self.sprite >= FIGHTING_SPRITE;
        let menu = c.menu.is_some() && !talk.cancelled;
        let flag = |on: bool, f: u8| if on { f } else { 0 };
        v.flags = flag(fighting, FLAG_FIGHTING)
            | flag(menu, FLAG_MENU)
            | flag(talk.in_dialog(tick), FLAG_DIALOG)
            | flag(c.bank_open, FLAG_BANK)
            | flag(self.hit, FLAG_HIT);
        v.hits_this_fight = if fighting { self.rounds.min(255) as u8 } else { 0 };
        v.opponent = self.opponent.unwrap_or(NONE16);
        let none16 = |i: i32| if i < 0 { NONE16 } else { i as u16 };
        v.menu_npc = none16(talk.menu_npc);
        v.menu_ordinal = talk.menu_ordinal();
        v.talking = none16(talk.talking);
        v.dialog_at = if talk.at == FAR { NONE } else { talk.at as u32 };
        let skills = if realm.defs.kimchi { 20 } else { 18 };
        v.skills.clear();
        v.skills.extend((0..skills).map(|i| (c.cur[i], c.base[i])));
        v.inventory.clear();
        v.inventory.extend_from_slice(&c.inv);
        v.worn.clear();
        v.worn.extend_from_slice(&c.worn);
        v.bank.clear();
        v.bank_seen = c.bank_seen;
        v.bank.extend_from_slice(&c.bank);
        if self.in_world
            && let Some(tables) = tables
        {
            let mut made = self.sights;
            tables.sight(realm, self.x, self.y, &self.sight(), self.interests, v, &mut made);
            self.sights = made;
        } else {
            for l in [&mut v.npcs, &mut v.players] {
                l.clear();
            }
            v.boundaries.clear();
            v.scenery.clear();
            v.ground.clear();
        }
        let menu = c.menu.iter().flatten().filter(|_| !talk.cancelled).map(String::as_str);
        v.set_texts(menu, self.lines.now.iter().map(|(p, l)| (*p, l.as_str())));
        v.last_line = self.lines.last_line;
        v.last_server_line = self.lines.last_server_line;
        match (&mut v.shop, self.client.shop.is_some()) {
            (Some(items), true) => items.clear(),
            (shop, open) => *shop = open.then(Vec::new),
        }
        if let Some(items) = &mut v.shop {
            items.extend(self.offers.iter().map(|&(id, stock, price)| bot_view::ShopItem { id, stock, price }));
        }
    }

    /// What asks a shop or the bank open, whatever asks it (a talk, a keeper's Trade, a banker's Bank, a chest's
    /// command): the one step that keeps what the bot asked a window of, which a window opened after takes as its opener.
    fn asking(&mut self, by: Opener) {
        self.asked = Some(by);
    }

    /// A shop or the bank opened since the last view: opened by what the bot last asked (`asking`), and a shop's prices,
    /// at its usual stock, noted as that NPC's.
    fn opened(&mut self, realm: &Realm) {
        if !std::mem::take(&mut self.window_new) {
            return;
        }
        self.opened_by = self.asked;
        let (Some(Opener::Npc { id: Some(npc), .. }), Some(shop)) = (self.opened_by, &self.client.shop) else { return };
        self.shops_seen.retain(|s| s.0 != npc);
        for i in &shop.items {
            let value = realm.defs.items.get(i.id as usize).map_or(0, |d| d.value as i32);
            let (base, sensitivity) = (i.base as i32, shop.sensitivity as i32);
            let price = shop_price(value, base, shop.buy as i32, base, sensitivity);
            self.shops_seen.push((npc, i.id, price as u32));
        }
    }

    /// Its commands since the last, into `to`.
    pub fn flush(&mut self, to: &mut Commands) {
        if self.checks.wanted && !std::mem::replace(&mut self.checks.asked, true) {
            to.check_views(self.id);
        }
        for c in self.out.drain(..) {
            to.command(self.id, &c);
        }
    }
}

impl crate::Seat for HostedSeat<'_> {
    fn index(&self) -> u16 {
        self.index
    }

    fn at(&self) -> (u16, u16) {
        (self.x, self.y)
    }

    fn stepped_at(&self) -> u32 {
        self.stepped_at
    }

    fn moved_at(&self) -> u32 {
        self.moved_at
    }

    fn walking(&self) -> bool {
        self.walking
    }

    /// The sleep screen's while it is open, as the lab's fact reads it.
    fn fatigue(&self) -> u32 {
        self.client.sleep.as_ref().map_or(self.client.fatigue, |s| s.fatigue) as u32
    }

    fn sleeping(&self) -> bool {
        self.client.sleep.is_some()
    }

    fn deaths(&self) -> u32 {
        self.client.deaths
    }

    fn combat_rounds(&self) -> Option<u32> {
        (self.sprite >= FIGHTING_SPRITE).then_some(self.rounds)
    }

    fn sight(&self) -> Sight<'_> {
        HostedSeat::sight(self)
    }

    fn combat_level(&self) -> Option<u8> {
        (self.combat != 255).then_some(self.combat)
    }

    fn player_opponent(&self) -> Option<u16> {
        self.player_opponent
    }

    fn prayer(&self, i: usize) -> bool {
        self.client.prayers.as_ref().is_some_and(|p| p.get(i) == Some(&true))
    }

    fn combat_style(&self) -> u8 {
        self.client.combat_style.unwrap_or(0)
    }

    fn npc_hits(&self, index: u16) -> Option<(u8, u8)> {
        self.npc_hits.get(&index).copied()
    }

    fn player_look(&self, index: u16) -> Option<(&str, u8)> {
        let l = self.seen.player(index)?.look.as_ref()?;
        Some((l.name.as_str(), l.combat))
    }

    fn player_known(&self, index: u16) -> Option<(u64, u8)> {
        let h = self.seen.player(index)?;
        Some((h.hash, h.look.as_ref()?.combat))
    }

    fn players_hashed(&self, hash: u64, out: &mut dyn FnMut(u16)) {
        self.seen.players_hashed(hash).for_each(out);
    }

    fn player_hits(&self, index: u16) -> Option<(u8, u8)> {
        self.player_hits.get(&index).map(|&(_, hits, max)| (hits, max))
    }

    fn party_mate(&self, index: u16) -> bool {
        self.mates.binary_search(&index).is_ok()
    }

    fn friends(&self) -> &[u64] {
        &self.social.friends
    }

    fn mine(&self, hash: u64) -> bool {
        self.mine.binary_search(&hash).is_ok()
    }

    fn heard(&self) -> impl DoubleEndedIterator<Item = (u32, &str)> {
        self.lines.heard.iter()
    }

    fn heard_at(&mut self, text: &str) -> (Option<u32>, crate::heard::Scan) {
        self.lines.heard.at(text)
    }

    fn idle_warned(&self) -> Option<u32> {
        self.lines.idle_warned
    }

    /// The bank or a shop (the id of the NPC it was opened by, `NONE16` where none); a menu is the view's options alone.
    fn open(&self) -> Open {
        if self.client.bank_open {
            Open::Bank
        } else if self.client.shop.is_some() {
            match self.opened_by {
                Some(Opener::Npc { id: Some(id), .. }) => Open::Shop(id),
                _ => Open::Shop(NONE16),
            }
        } else {
            Open::Nothing
        }
    }

    fn shops_seen(&self) -> &[(u16, u16, u32)] {
        &self.shops_seen
    }

    /// Its stock and its price at that stock, as the lab's `shopPrice` fact prices it.
    fn shop_offer(&self, item: u16) -> Option<(u32, u32)> {
        self.offers.iter().find(|o| o.0 == item).map(|o| (o.1, o.2))
    }

    fn shop_offers(&self) -> &[(u16, u32, u32)] {
        &self.offers
    }

    fn account(&self) -> Account<'_> {
        let c = &self.client;
        Account {
            inv: &c.inv,
            worn: &c.worn,
            cur: &c.cur,
            base: &c.base,
            bank: if c.bank_seen { &c.bank } else { &[] },
            quests: &c.quests,
            quest_points: c.quest_points,
        }
    }

    fn sheet(&self) -> crate::Sheet<'_> {
        let c = &self.client;
        crate::Sheet { xp: &c.xp, bonuses: c.bonuses, kills: c.kills, quest_names: &c.quest_names }
    }

    fn quest_name(&self, id: u16) -> Option<&str> {
        self.client.quest_names.iter().find(|q| q.0 == id).map(|q| q.1.as_str()).filter(|n| !n.is_empty())
    }

    /// The world runs the crossing's own script on the act its client sends, as on any client's: the act is on an NPC
    /// its view holds, or on a thing the world answers a click on as it does any client's (the lab's route.ts
    /// `crossStep`).
    fn ride(&mut self, on: Door, _transport: u32, _landing: u32) -> bool {
        on.kind != crate::K_NPC || self.seen.npcs.contains(&on.x)
    }

    fn trading(&self) -> &Trading {
        &self.trading
    }

    /// A walk goes over its route where the route ends on its tile, to that tile alone where not; anything else is
    /// its command as the client holds things (`command_of`), and counted unsent where the client would send none.
    fn send(&mut self, packet: &Packet, route: &[u32]) {
        if !matches!(packet, Packet::Idle | Packet::Stop) && self.refused.is_none() {
            self.refused = self.past_rates();
        }
        if self.refused.is_some() {
            return;
        }
        match *packet {
            Packet::Walk { x, y } => {
                let to = self.world.tile(x as u32, y as u32);
                let tiles: Vec<(u16, u16)> = if route.last() == Some(&to) {
                    route
                        .iter()
                        .map(|&t| {
                            let (x, y) = self.world.xy(t);
                            (x as u16, y as u16)
                        })
                        .filter(|&t| t != (self.x, self.y))
                        .collect()
                } else {
                    vec![(x, y)]
                };
                match Command::walk(&tiles) {
                    Some(c) => self.command(c),
                    None => self.unsent += 1,
                }
            }
            Packet::Idle | Packet::Stop => {}
            Packet::SleepWord => {
                let word = match (&self.sleep_words, &self.client.sleep) {
                    (Some(w), Some(s)) => w.answer(&s.image),
                    _ => SLEEP_WORD,
                };
                self.command(Command::SleepWord { word: word.to_owned() });
            }
            _ => {
                let c = &self.client;
                let holds = Holds {
                    inv: &c.inv,
                    worn: &c.worn,
                    bank: c.bank_open.then_some(&c.bank[..]),
                    shop: c.shop.as_ref().map(|s| &s.stock[..]),
                    trade: self.trading.window.as_ref(),
                };
                match command_of(packet, &holds) {
                    Some(c) => {
                        match c {
                            Command::NpcTalk { npc } | Command::NpcCommand { npc } | Command::NpcCommand2 { npc } => {
                                self.asking(Opener::Npc { index: npc, id: None })
                            }
                            Command::ObjectCommand { x, y } | Command::ObjectCommand2 { x, y } => {
                                self.asking(Opener::Scenery { x, y })
                            }
                            _ => {}
                        }
                        self.command(c)
                    }
                    None => self.unsent += 1,
                }
            }
        }
    }

    fn refused(&mut self) -> Option<String> {
        self.refused.take()
    }
}

/// A world as its hosted seats' bots read it: the mirror the WORLD sections keep, and its tables, made once a tick.
pub struct HostedWorld<'r, 'w> {
    pub realm: &'r Realm<'w>,
    pub mirror: Mirror,
    tables: Tables,
    /// The tick under way: the one after the mirror's.
    tick: u32,
    /// The parties of the players in the world, by their names' hashes: this tick's.
    parties: HashMap<u64, u32>,
    /// Places the world put an object on that it did not boot with, which the tables do not hold.
    pub added: usize,
}

impl<'r, 'w> HostedWorld<'r, 'w> {
    /// A mob of the mirror as the checker prints it.
    pub fn describe(&self, what: &str, index: u16) -> String {
        match what {
            "NPCs" => format!("{index}={:?}", self.mirror.npcs.get(&index)),
            _ => format!("{index}={:?}", self.mirror.players.get(&index)),
        }
    }

    pub fn new(realm: &'r Realm<'w>) -> HostedWorld<'r, 'w> {
        HostedWorld {
            realm,
            mirror: Mirror::default(),
            tables: Tables::default(),
            tick: 0,
            parties: HashMap::new(),
            added: 0,
        }
    }

    /// Whether the mirror holds the world: a snapshot came, and no section since went missing.
    pub fn synced(&self) -> bool {
        self.mirror.tick.is_some()
    }

    /// Tick `tick` ended with section `feed` (none for a tick not sampled): the mirror and the tables are of it. An
    /// error loses the mirror, and the engine asks for a snapshot (`Commands::snapshot`).
    pub fn ended(&mut self, tick: u32, feed: Option<&Section>) -> Result<(), Lost> {
        if let Some(s) = feed {
            self.mirror.apply(tick, s)?;
        }
        self.tick = tick.wrapping_add(1);
        self.build();
        Ok(())
    }

    /// Its tables of the mirror, by the server's rules that are every viewer's: an NPC respawning is not shown, nor a
    /// player out of the world or teleporting out of a fight (ViewUpdater's `updateNpcs`, `updatePlayers`); a ground
    /// item is shown by `Item::seen_by`, with its owner's party while the owner is in the world (GroundItem's
    /// `belongsTo`), to all from the game time the feed gives.
    fn build(&mut self) {
        let (realm, m, t) = (self.realm, &self.mirror, &mut self.tables);
        t.begin(&realm.place, self.tick);
        self.added = 0;
        for (k, p) in &m.places {
            if p.baked >= 0 {
                let i = if k.kind == 0 { realm.scenery_on(k.x, k.y) } else { realm.wall_on(k.x, k.y, k.side) };
                match (k.kind, i) {
                    (0, Some(i)) => t.scenery_gone(i),
                    (_, Some(i)) => t.wall_gone(i),
                    _ => {}
                }
            }
            if p.now >= 0 {
                let (id, dir) = ((p.now >> 3) as u16, (p.now & 7) as u8);
                if k.kind == 0 {
                    let (w, h) = realm.defs.scenery.get(id as usize).map_or((1, 1), |d| (d.width, d.height));
                    t.scenery_added(id, k.x, k.y, dir, w, h);
                } else {
                    t.wall_added(id, k.x, k.y, k.side);
                }
                self.added += 1;
            }
        }
        let fighting = |sprite: u8| sprite >= FIGHTING_SPRITE;
        let mut spawns = realm.place.spawns.len();
        for (i, n) in m.npcs.iter() {
            if n.flags & RESPAWNING == 0 {
                spawns = spawns.max(i as usize + 1);
                t.add_npc(Mob { index: i, id: n.id, x: n.x, y: n.y, fighting: fighting(n.sprite) });
            }
        }
        self.parties.clear();
        for (i, p) in m.players.iter() {
            if p.flags & LOGGED_OUT != 0 {
                continue;
            }
            self.parties.insert(p.hash, p.party);
            if p.flags & TELEPORTING == 0 || p.flags & IN_COMBAT != 0 {
                t.add_player(Mob { index: i, id: 0, x: p.x, y: p.y, fighting: fighting(p.sprite) });
            }
        }
        for g in m.ground.values() {
            let has = |f: u8, v: u64| if g.flags & f != 0 { v } else { 0 };
            let owner = has(OWNED, g.owner);
            t.add_ground(tables::Item {
                x: g.x,
                y: g.y,
                id: g.id,
                owner,
                killer: has(KILLER, g.killer),
                killed_by: has(KILLED_BY, g.killed_by),
                party: if owner == 0 { 0 } else { self.parties.get(&owner).copied().unwrap_or(0) },
                owner_only: g.flags & OWNER_ONLY != 0,
                public_at: if g.public_at(m.game_time) { 0 } else { tables::NEVER_PUBLIC },
            });
        }
        t.finish(spawns);
    }
}

/// What a fleet's seats see their world through: a trusted link's mirror (`HostedWorld`), or the seats' own views
/// (`channel::ChannelWorld`).
pub trait Sees: crate::World {
    /// Whether it holds the world: a bot runs only then.
    fn synced(&self) -> bool;
    /// `seat`'s view of the tick that ended (`HostedSeat::see`).
    fn see(&self, seat: &mut HostedSeat);
    /// `seat`'s bot's view of tick `tick` under way (`HostedSeat::fill`).
    fn fill(&self, seat: &mut HostedSeat, tick: u32, v: &mut View);
}

impl Sees for HostedWorld<'_, '_> {
    fn synced(&self) -> bool {
        HostedWorld::synced(self)
    }

    fn see(&self, seat: &mut HostedSeat) {
        seat.see(self);
    }

    fn fill(&self, seat: &mut HostedSeat, tick: u32, v: &mut View) {
        seat.fill(self, tick, v);
    }
}

impl Sees for ChannelWorld<'_, '_> {
    fn synced(&self) -> bool {
        true
    }

    fn see(&self, seat: &mut HostedSeat) {
        seat.see_view(self.view(seat.id));
    }

    fn fill(&self, seat: &mut HostedSeat, tick: u32, v: &mut View) {
        let view = self.view(seat.id);
        let npc = |i: u16| view.and_then(|cv| cv.npcs.iter().find(|n| n.index == i)).map(|n| n.id);
        seat.fill_from(self.realm, Some(crate::World::tables(self)), &npc, tick, v);
    }
}

impl crate::World for HostedWorld<'_, '_> {
    fn tick(&self) -> u32 {
        self.tick
    }

    fn realm(&self) -> &Realm<'_> {
        self.realm
    }

    fn tables(&self) -> &Tables {
        &self.tables
    }
}

/// What the client holds that a command is made from: the inventory and the worn items, and the bank's items, the
/// shop's stock (item, amount) and the trade window while one is open.
pub struct Holds<'a> {
    pub inv: &'a [Item],
    pub worn: &'a [Worn],
    pub bank: Option<&'a [(u16, u32)]>,
    pub shop: Option<&'a [(u16, u32)]>,
    pub trade: Option<&'a TradeWindow>,
}

/// The sleep screen's word the lab's client answers with (the lab's `sleepWord` fact).
pub const SLEEP_WORD: &str = "sleep";

/// The command a bot's packet (not a walk, an idle or a stop) is, as the lab's client makes it of the same packet
/// (lab/bots/game/lab.ts, world/play/encode.ts): its packet's own fields, an amount clamped to what the client holds.
/// None where the client sends nothing: an item it does not hold or wear, a worn item used on anything but a boundary,
/// the bank, a shop or a trade not open, an item worn from the bank that it does not hold, an offer that changes
/// nothing.
pub fn command_of(packet: &Packet, h: &Holds) -> Option<Command> {
    let held = |slot: u8| h.inv.get(slot as usize);
    let worn = |slot: u8| h.worn.iter().find(|w| w.slot == slot);
    // getInventoryCount: a stack's amount, or one for each unstacked item.
    let count = |id: u16| h.inv.iter().filter(|i| i.id == id).map(|i| i.amount).sum::<u32>();
    Some(match *packet {
        Packet::TradeRequest { player } => Command::TradeRequest { player },
        Packet::Offer { item, amount, stackable } => {
            let w = h.trade.filter(|w| w.confirm.is_none())?;
            Command::TradeOffer(trading::offer_of(h.inv, &w.offer, item, amount, stackable)?)
        }
        Packet::AcceptTrade if h.trade?.confirm.is_none() => Command::TradeAccept,
        Packet::AcceptTrade => Command::TradeConfirm,
        Packet::DeclineTrade => {
            h.trade?;
            Command::TradeDecline
        }
        Packet::PrivateMessage { ref name, ref text } => {
            Command::PrivateMessage { name: name.clone(), text: text.clone() }
        }
        Packet::Scenery { x, y, op: 1 } => Command::ObjectCommand { x, y },
        Packet::Scenery { x, y, .. } => Command::ObjectCommand2 { x, y },
        Packet::Wall { x, y, dir, op: 1 } => Command::BoundaryCommand { x, y, dir },
        Packet::Wall { x, y, dir, .. } => Command::BoundaryCommand2 { x, y, dir },
        Packet::NpcCommand { npc, op: 1 } => Command::NpcCommand { npc },
        Packet::NpcCommand { npc, .. } => Command::NpcCommand2 { npc },
        Packet::Talk { npc } => Command::NpcTalk { npc },
        Packet::Attack { npc } => Command::NpcAttack { npc },
        Packet::Take { x, y, id } => Command::Take { x, y, item: id },
        Packet::ItemCommand { slot, worn: false, command } => {
            held(slot)?;
            Command::ItemCommand { item: Named::Slot(slot as u16), amount: 1, command }
        }
        Packet::ItemCommand { slot, worn: true, command } => {
            Command::ItemCommand { item: Named::Worn(worn(slot)?.id), amount: 1, command }
        }
        Packet::Equip { slot } => Command::Equip { slot: slot as u16 },
        Packet::Unequip { slot, worn: false } => Command::Unequip { slot: slot as u16 },
        Packet::Unequip { slot, worn: true } => Command::RemoveWorn { slot },
        Packet::Drop { slot, worn: false } => {
            Command::ItemDrop { item: Named::Slot(slot as u16), amount: held(slot)?.amount }
        }
        Packet::Drop { slot, worn: true } => {
            let w = worn(slot)?;
            Command::ItemDrop { item: Named::Worn(w.id), amount: w.amount }
        }
        Packet::Answer { option } => Command::Answer { option },
        Packet::Use { slot, worn: false, on } => {
            let slot = slot as u16;
            match on {
                On::Npc(npc) => Command::NpcUseItem { npc, slot },
                On::Scenery { x, y } => Command::ObjectUseItem { x, y, slot },
                On::Wall { x, y, dir } => Command::BoundaryUseItem { x, y, dir, item: Named::Slot(slot) },
                On::Slot(on) => {
                    held(on)?;
                    held(slot as u8)?;
                    Command::ItemUseItem { on: on as u16, using: slot }
                }
                On::Ground { x, y, id } => Command::GroundUseItem { x, y, slot, item: id },
                On::Player(player) => Command::PlayerUseItem { player, slot },
            }
        }
        Packet::Use { slot, worn: true, on: On::Wall { x, y, dir } } => {
            let id = h.worn.iter().find(|w| w.slot == slot)?.id;
            Command::BoundaryUseItem { x, y, dir, item: Named::Worn(id) }
        }
        Packet::Use { worn: true, .. } => return None,
        Packet::Cast { spell, on: None } => Command::SelfCast { spell },
        Packet::Cast { spell, on: Some((x, y)) } => Command::ObjectCast { spell, x, y },
        Packet::SleepWord => Command::SleepWord { word: SLEEP_WORD.into() },
        Packet::Withdraw { item, amount } => {
            let held = h.bank?.iter().find(|i| i.0 == item)?.1;
            Command::BankWithdraw { item, amount: amount.min(held), noted: false }
        }
        Packet::Deposit { item, amount } => {
            h.bank?;
            Command::BankDeposit { item, amount: amount.min(count(item)) }
        }
        // The client's u16s of its stock and the amount.
        Packet::Buy { item, amount } => {
            let stock = h.shop?.iter().find(|s| s.0 == item).map_or(0, |s| s.1);
            Command::ShopBuy { item, stock: stock as u16, amount: amount.min(u16::MAX as u32) as u16 }
        }
        Packet::Sell { item, amount } => {
            let stock = h.shop?.iter().find(|s| s.0 == item).map_or(0, |s| s.1);
            let amount = amount.min(count(item)).min(u16::MAX as u32);
            if amount == 0 {
                return None;
            }
            Command::ShopSell { item, stock: stock as u16, amount: amount as u16 }
        }
        Packet::DepositWorn { slot: None } => Command::BankDepositWorn,
        Packet::DepositWorn { slot: Some(slot) } => Command::BankDepositWornItem { slot },
        Packet::EquipFromBank { item } => Command::BankWear { index: h.bank?.iter().position(|i| i.0 == item)? as u16 },
        Packet::CloseBank => Command::BankClose,
        Packet::CloseShop => Command::ShopClose,
        Packet::Logout => Command::Logout,
        Packet::Raw(ref c) => c.clone(),
        Packet::Walk { .. } | Packet::Idle | Packet::Stop => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::Offered;
    use bot_view::ITEM_WORN;

    fn client(records: &[Record]) -> Client {
        let mut c = Client::default();
        for r in records {
            c.apply(r);
        }
        c
    }

    #[test]
    fn the_client_keeps_its_bank_shop_sleep_and_quests_as_the_labs_does() {
        let c = client(&[
            Record::BankOpen { size: 192, items: vec![(10, 500), (546, 3), (1277, 1)] },
            Record::BankSlot { slot: 1, id: 0, amount: 0 },
            Record::BankSlot { slot: 5, id: 373, amount: 2 },
            Record::BankSlot { slot: 0, id: 10, amount: 450 },
            Record::BankClose,
        ]);
        assert!(!c.bank_open);
        assert!(c.bank_seen, "the bank as last seen open");
        assert_eq!(c.bank, vec![(10, 450), (1277, 1), (373, 2)], "an emptied slot taken out, one past the end added");

        let mut c = client(&[Record::Fatigue { percent: 60, fatigue: 450 }, Record::Sleep(vec![1, 2])]);
        assert_eq!(c.sleep.as_ref().map(|s| s.fatigue), Some(450), "the client's fatigue as the screen opened");
        c.apply(&Record::SleepFatigue { percent: 20, fatigue: 150 });
        c.apply(&Record::SleepWrong);
        c.apply(&Record::Sleep(Vec::new()));
        let s = c.sleep.as_ref().expect("asleep");
        assert_eq!((s.fatigue, s.wrong_word), (150, false), "a screen sent again keeps its fatigue");
        c.apply(&Record::SleepEnd);
        assert!(c.sleep.is_none());

        let c = client(&[
            Record::Quests(vec![(0, 3, "Black knights' fortress".into()), (1, -1, "Cook's assistant".into())]),
            Record::Quest { id: 0, stage: -5 },
            Record::Quest { id: 9, stage: 2 },
        ]);
        assert_eq!(c.quests, vec![(0, -1), (1, -1)], "done is -1; an update of a quest not listed is dropped");

        let c = client(&[
            Record::Equipment(vec![(4, 1277, 1), (0, 1137, 1), (13, 1314, 1)]),
            Record::EquipmentSlot { slot: 0, id: 0xFFFF, amount: 0 },
            Record::EquipmentSlot { slot: 7, id: 10, amount: 7 },
        ]);
        let worn: Vec<_> = c.worn.iter().map(|w| (w.slot, w.id, w.amount)).collect();
        assert_eq!(worn, vec![(2, 10, 7), (4, 1277, 1), (10, 1314, 1)], "by the equipment tab's slots");
        assert!(!client(&[]).apply(&Record::PkPointsScreen), "a record the seat keeps nothing of");
    }

    #[test]
    fn the_client_keeps_its_experience_bonuses_kills_and_quests_by_name() {
        let c = client(&[
            Record::Stats { skills: vec![(3, 5, 1000), (10, 10, 4616)], quest_points: 7 },
            Record::Stat { skill: 0, current: 4, max: 5, xp: 1100 },
            Record::Experience { skill: 1, xp: 4700 },
            Record::EquipmentStats([12, 5, 6, -3, 1]),
            Record::NpcKills { total: 41, npc: 3, kills: 2 },
            Record::Quests(vec![(1, 0, "Cook's assistant".into()), (0, 3, "Black knights' fortress".into())]),
        ]);
        assert_eq!(&c.xp[..3], &[1100, 4700, 0], "the world's quarters, as each record last sent them");
        assert_eq!((c.bonuses, c.kills, c.quest_points), ([12, 5, 6, -3, 1], 41, 7));
        let names: Vec<_> = c.quest_names.iter().map(|q| q.0).collect();
        assert_eq!(names, [0, 1], "by name");
    }

    #[test]
    fn lines_are_the_servers_or_a_players_without_their_codes() {
        let mut l = Lines::default();
        l.message(5, "@red@Please move ~123~to a new area", "");
        l.message(6, "hello", "alice");
        l.message(6, "Global$[Mod][bob]: gl", "");
        assert_eq!(l.heard.iter().collect::<Vec<_>>(), vec![(5, "Please move to a new area")]);
        assert_eq!(l.idle_warned, Some(5));
        assert_eq!((l.last_line, l.last_server_line), (6, 5));
        assert_eq!(&l.now[1..], &[(true, "hello".to_owned()), (true, "gl".to_owned())]);
        assert_eq!(plain("a@bc@d@"), "a@bc@d@", "an @ with none four on is text");
        assert_eq!(plain("x~1234~y\u{a0}z"), "xy z");
    }

    #[test]
    fn a_shop_prices_by_its_stock_against_its_usual() {
        // GenUtil.computeItemCost: 100 at a modifier of 130 and the usual stock; each missing item +sensitivity%.
        assert_eq!(shop_price(100, 10, 130, 10, 2), 130);
        assert_eq!(shop_price(100, 10, 130, 7, 2), 136);
        assert_eq!(shop_price(100, 10, 30, 200, 3), 10, "the scaling is at least 10");
        assert_eq!(shop_price(1, 0, 100, 0, 1), 1);
    }

    #[test]
    fn a_packet_is_the_labs_command_of_it() {
        let inv = [Item { id: 10, amount: 5000, bits: 0 }, Item { id: 1277, amount: 1, bits: ITEM_WORN }];
        let worn = [Worn { slot: 4, id: 1277, amount: 1 }];
        let bank = [(546u16, 20u32)];
        let shop = [(135u16, 7u32)];
        let closed = Holds { inv: &inv, worn: &worn, bank: None, shop: None, trade: None };
        let open = Holds { inv: &inv, worn: &worn, bank: Some(&bank), shop: Some(&shop), trade: None };
        let of = |p: Packet, h: &Holds| command_of(&p, h);
        assert_eq!(of(Packet::Scenery { x: 1, y: 2, op: 1 }, &closed), Some(Command::ObjectCommand { x: 1, y: 2 }));
        assert_eq!(of(Packet::Scenery { x: 1, y: 2, op: 2 }, &closed), Some(Command::ObjectCommand2 { x: 1, y: 2 }));
        assert_eq!(
            of(Packet::Wall { x: 1, y: 2, dir: 1, op: 1 }, &closed),
            Some(Command::BoundaryCommand { x: 1, y: 2, dir: 1 })
        );
        assert_eq!(
            of(Packet::Wall { x: 1, y: 2, dir: 1, op: 2 }, &closed),
            Some(Command::BoundaryCommand2 { x: 1, y: 2, dir: 1 })
        );
        assert_eq!(of(Packet::Talk { npc: 5 }, &closed), Some(Command::NpcTalk { npc: 5 }));
        assert_eq!(of(Packet::NpcCommand { npc: 5, op: 1 }, &closed), Some(Command::NpcCommand { npc: 5 }));
        assert_eq!(of(Packet::NpcCommand { npc: 5, op: 2 }, &closed), Some(Command::NpcCommand2 { npc: 5 }));
        assert_eq!(of(Packet::Attack { npc: 5 }, &closed), Some(Command::NpcAttack { npc: 5 }));
        assert_eq!(of(Packet::Take { x: 1, y: 2, id: 10 }, &closed), Some(Command::Take { x: 1, y: 2, item: 10 }));
        assert_eq!(
            of(Packet::ItemCommand { slot: 0, worn: false, command: 1 }, &closed),
            Some(Command::ItemCommand { item: Named::Slot(0), amount: 1, command: 1 })
        );
        assert_eq!(of(Packet::ItemCommand { slot: 9, worn: false, command: 0 }, &closed), None, "no item in the slot");
        assert_eq!(
            of(Packet::ItemCommand { slot: 4, worn: true, command: 0 }, &closed),
            Some(Command::ItemCommand { item: Named::Worn(1277), amount: 1, command: 0 })
        );
        assert_eq!(of(Packet::ItemCommand { slot: 5, worn: true, command: 0 }, &closed), None, "none worn there");
        assert_eq!(
            of(Packet::Drop { slot: 0, worn: false }, &closed),
            Some(Command::ItemDrop { item: Named::Slot(0), amount: 5000 })
        );
        assert_eq!(
            of(Packet::Drop { slot: 4, worn: true }, &closed),
            Some(Command::ItemDrop { item: Named::Worn(1277), amount: 1 })
        );
        assert_eq!(of(Packet::Equip { slot: 1 }, &closed), Some(Command::Equip { slot: 1 }));
        assert_eq!(of(Packet::Unequip { slot: 1, worn: false }, &closed), Some(Command::Unequip { slot: 1 }));
        assert_eq!(of(Packet::Unequip { slot: 4, worn: true }, &closed), Some(Command::RemoveWorn { slot: 4 }));
        assert_eq!(of(Packet::Logout, &closed), Some(Command::Logout));
        assert_eq!(of(Packet::Answer { option: 2 }, &closed), Some(Command::Answer { option: 2 }));
        let wall = On::Wall { x: 3, y: 4, dir: 0 };
        assert_eq!(
            of(Packet::Use { slot: 0, worn: false, on: On::Npc(9) }, &closed),
            Some(Command::NpcUseItem { npc: 9, slot: 0 })
        );
        assert_eq!(
            of(Packet::Use { slot: 0, worn: false, on: On::Scenery { x: 3, y: 4 } }, &closed),
            Some(Command::ObjectUseItem { x: 3, y: 4, slot: 0 })
        );
        assert_eq!(
            of(Packet::Use { slot: 4, worn: true, on: wall }, &closed),
            Some(Command::BoundaryUseItem { x: 3, y: 4, dir: 0, item: Named::Worn(1277) })
        );
        assert_eq!(of(Packet::Use { slot: 4, worn: true, on: On::Npc(9) }, &closed), None, "a worn item on an NPC");
        assert_eq!(
            of(Packet::Use { slot: 0, worn: false, on: On::Slot(1) }, &closed),
            Some(Command::ItemUseItem { on: 1, using: 0 })
        );
        assert_eq!(of(Packet::Use { slot: 0, worn: false, on: On::Slot(9) }, &closed), None, "nothing in the slot");
        assert_eq!(
            of(Packet::Use { slot: 0, worn: false, on: On::Ground { x: 3, y: 4, id: 14 } }, &closed),
            Some(Command::GroundUseItem { x: 3, y: 4, slot: 0, item: 14 })
        );
        assert_eq!(
            of(Packet::Use { slot: 0, worn: false, on: On::Player(7) }, &closed),
            Some(Command::PlayerUseItem { player: 7, slot: 0 })
        );
        assert_eq!(of(Packet::Cast { spell: 12, on: None }, &closed), Some(Command::SelfCast { spell: 12 }));
        assert_eq!(
            of(Packet::Cast { spell: 16, on: Some((3, 4)) }, &closed),
            Some(Command::ObjectCast { spell: 16, x: 3, y: 4 })
        );
        assert_eq!(of(Packet::SleepWord, &closed), Some(Command::SleepWord { word: "sleep".into() }));
        assert_eq!(of(Packet::Withdraw { item: 546, amount: 50 }, &closed), None, "no bank open");
        assert_eq!(
            of(Packet::Withdraw { item: 546, amount: 50 }, &open),
            Some(Command::BankWithdraw { item: 546, amount: 20, noted: false })
        );
        assert_eq!(of(Packet::Withdraw { item: 10, amount: 1 }, &open), None, "not in the bank");
        assert_eq!(of(Packet::DepositWorn { slot: None }, &open), Some(Command::BankDepositWorn));
        assert_eq!(of(Packet::DepositWorn { slot: Some(4) }, &open), Some(Command::BankDepositWornItem { slot: 4 }));
        assert_eq!(of(Packet::EquipFromBank { item: 546 }, &open), Some(Command::BankWear { index: 0 }));
        assert_eq!(of(Packet::EquipFromBank { item: 546 }, &closed), None, "no bank open");
        assert_eq!(of(Packet::EquipFromBank { item: 10 }, &open), None, "not in the bank");
        assert_eq!(
            of(Packet::Deposit { item: 10, amount: 9000 }, &open),
            Some(Command::BankDeposit { item: 10, amount: 5000 })
        );
        assert_eq!(of(Packet::Buy { item: 135, amount: 1 }, &closed), None, "no shop open");
        assert_eq!(
            of(Packet::Buy { item: 135, amount: 1 }, &open),
            Some(Command::ShopBuy { item: 135, stock: 7, amount: 1 })
        );
        assert_eq!(
            of(Packet::Buy { item: 135, amount: 5 }, &open),
            Some(Command::ShopBuy { item: 135, stock: 7, amount: 5 }),
            "five in one packet"
        );
        assert_eq!(
            of(Packet::Buy { item: 1, amount: 1 }, &open),
            Some(Command::ShopBuy { item: 1, stock: 0, amount: 1 })
        );
        assert_eq!(of(Packet::Sell { item: 10, amount: 3 }, &closed), None, "no shop open");
        assert_eq!(
            of(Packet::Sell { item: 10, amount: 9000 }, &open),
            Some(Command::ShopSell { item: 10, stock: 0, amount: 5000 }),
            "as many as are carried"
        );
        assert_eq!(of(Packet::Sell { item: 135, amount: 1 }, &open), None, "none carried");
        assert_eq!(of(Packet::CloseBank, &closed), Some(Command::BankClose));
        assert_eq!(of(Packet::CloseShop, &closed), Some(Command::ShopClose));
        assert_eq!(of(Packet::Idle, &closed), None);
    }

    #[test]
    fn a_trade_packet_is_the_labs_command_of_it_on_the_screen_open() {
        let inv = [Item { id: 10, amount: 5000, bits: 0 }, Item { id: 1277, amount: 1, bits: 0 }];
        let one = |item, amount| Offered { item, amount, noted: false };
        let offer = TradeWindow { with: 3, offer: vec![one(10, 100)], ..TradeWindow::default() };
        let confirm = TradeWindow { confirm: Some("Ann".into()), ..offer.clone() };
        let of = |p: Packet, trade: Option<&TradeWindow>| {
            command_of(&p, &Holds { inv: &inv, worn: &[], bank: None, shop: None, trade })
        };
        let set = |item, amount, stackable| Packet::Offer { item, amount, stackable };
        assert_eq!(of(Packet::TradeRequest { player: 3 }, None), Some(Command::TradeRequest { player: 3 }));
        assert_eq!(of(set(10, 250, true), Some(&offer)), Some(Command::TradeOffer(vec![one(10, 250)])));
        assert_eq!(of(set(10, 0, true), Some(&offer)), Some(Command::TradeOffer(vec![])));
        assert_eq!(
            of(set(1277, 1, false), Some(&offer)),
            Some(Command::TradeOffer(vec![one(10, 100), one(1277, 1)])),
            "the whole offer"
        );
        assert_eq!(of(set(10, 100, true), Some(&offer)), None, "the offer holds that already");
        assert_eq!(of(set(546, 1, true), Some(&offer)), None, "none held");
        assert_eq!(of(set(10, 250, true), Some(&confirm)), None, "the confirm screen");
        assert_eq!(of(set(10, 250, true), None), None, "no trade");
        assert_eq!(of(Packet::AcceptTrade, Some(&offer)), Some(Command::TradeAccept));
        assert_eq!(of(Packet::AcceptTrade, Some(&confirm)), Some(Command::TradeConfirm));
        assert_eq!(of(Packet::AcceptTrade, None), None);
        assert_eq!(of(Packet::DeclineTrade, Some(&confirm)), Some(Command::TradeDecline));
        assert_eq!(of(Packet::DeclineTrade, None), None);
        assert_eq!(
            of(Packet::PrivateMessage { name: "Ann".into(), text: "hi".into() }, None),
            Some(Command::PrivateMessage { name: "Ann".into(), text: "hi".into() })
        );
    }
}
