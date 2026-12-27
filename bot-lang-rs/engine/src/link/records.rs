//! A seat's records: what the world told its player in a tick, typed (docs/hosted-engine.md §3). The server writes them
//! with `fastrsc.server.protocol.HostedGenerator` from the events that drive the custom client's packets, each with what
//! the custom client reads of its packet; this reads them, against `hosted-record-vectors.txt`, whose facts the
//! server's `HostedFacts` renders from the custom client's packets as well.

use super::command::Offered;
use super::frames::{In, Malformed};

/// An item in the pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub id: u16,
    /// 1 for an item that neither stacks nor is noted.
    pub amount: u32,
    /// `bot_view::ITEM_WORN`, `ITEM_NOTED`.
    pub bits: u8,
}

/// A party's member, as the party window shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartyMember {
    pub name: String,
    /// rank, online, hits, max hits, combat level, skull, damaged, share loot, members, in combat, share experience.
    pub bytes: [u8; 11],
    pub exp_shared: i64,
}

/// A party the search found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartyFound {
    pub id: u16,
    pub size: u8,
    pub join: u8,
    pub points: i32,
}

/// A clan's member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanMember {
    pub name: String,
    pub rank: u8,
    pub online: u8,
}

/// A clan the search found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanFound {
    pub id: u16,
    pub name: String,
    pub tag: String,
    pub size: u8,
    pub join: u8,
    pub points: i32,
}

/// An auction's listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub id: i32,
    pub item: i32,
    pub amount: i32,
    pub price: i32,
    pub mine: bool,
    /// "" for one's own.
    pub seller: String,
    pub hours: u8,
}

/// A player in the online list: name, crown and place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Online {
    pub name: String,
    pub crown: i32,
    pub place: String,
}

/// An item a shop holds: its id, stock and usual stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShopItem {
    pub id: u16,
    pub stock: u16,
    pub base: u16,
}

/// A record the world sent a seat's player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Record {
    WorldInfo {
        index: u16,
        width: u16,
        height: u16,
        floor: u16,
        floor_distance: u16,
    },
    /// A message: its crown, type, what follows the text (1 a sender, 2 a colour), the text, sender and colour ("" for
    /// none). A trade request is one of `TRADE_REQUEST`'s type, its sender the requester.
    Message {
        icon: i32,
        kind: u8,
        info: u8,
        text: String,
        sender: String,
        colour: String,
    },
    Inventory(Vec<Held>),
    InventoryItem {
        slot: u8,
        item: Held,
    },
    InventoryRemove {
        slot: u8,
    },
    /// Each skill's current and max level and xp; the quest points.
    Stats {
        skills: Vec<(u8, u8, u32)>,
        quest_points: u8,
    },
    Stat {
        skill: u8,
        current: u8,
        max: u8,
        xp: u32,
    },
    Experience {
        skill: u8,
        xp: u32,
    },
    /// In percent, and in 750ths.
    Fatigue {
        percent: u16,
        fatigue: u16,
    },
    Logout,
    CantLogout,
    /// The NPCs the world hides from the player, by index, ascending: all of them, whenever they change.
    HiddenNpcs(Vec<u16>),
    /// Each quest's id, stage (negative when done) and name.
    Quests(Vec<(i32, i32, String)>),
    Quest {
        id: i32,
        stage: i32,
    },
    /// Each worn item's wield position, id and amount.
    Equipment(Vec<(u8, u16, u32)>),
    /// A wield position's item: id 0xFFFF and amount 0 for none.
    EquipmentSlot {
        slot: u8,
        id: u16,
        amount: u32,
    },
    /// Armour, aim, power, magic, prayer.
    EquipmentStats([i32; 5]),
    Prayers(Vec<bool>),
    CombatStyle(u8),
    XpFrozen(bool),
    GameSettings {
        camera: u8,
        mouse: u8,
        sound: u8,
        options: Vec<u8>,
    },
    /// Chat, private, trade, duel.
    Privacy([u8; 4]),
    Menu(Vec<String>),
    MenuClose,
    MessageBox {
        big: bool,
        text: String,
    },
    BankOpen {
        size: u16,
        items: Vec<(u16, u32)>,
    },
    /// An amount of 0 takes the slot out, the rest moving up.
    BankSlot {
        slot: u8,
        id: u16,
        amount: u32,
    },
    BankClose,
    /// A preset: by pack slot an item (id, noted, amount), by wield position one (id, amount).
    BankPreset {
        preset: u16,
        inventory: Vec<Option<(u16, bool, u32)>>,
        worn: Vec<Option<(u16, u32)>>,
    },
    ShopOpen {
        general: bool,
        sell: u8,
        buy: u8,
        sensitivity: u8,
        items: Vec<ShopItem>,
    },
    ShopClose,
    /// The sleep screen, with its word's image; none on a screen sent again.
    Sleep(Vec<u8>),
    SleepFatigue {
        percent: u16,
        fatigue: u16,
    },
    SleepWrong,
    SleepEnd,
    Death,
    /// The custom client's count down: the seconds left × 50 / 32.
    SystemUpdate(u16),
    /// The batch bar: shown (1, with the delay and count), hidden (2), moved to a count (3).
    Progress {
        action: u8,
        delay: u16,
        count: u8,
    },
    Tutorial(bool),
    BlackHole(bool),
    IronMan {
        interface: u8,
        action: u8,
        mode: u8,
        restriction: u8,
    },
    AppearanceScreen,
    UnlockedAppearances(Vec<bool>),
    NpcKills {
        total: i32,
        npc: i32,
        kills: i32,
    },
    /// A trade window with the player of this server index.
    TradeOpen(u16),
    TradeOffers {
        theirs: Vec<Offered>,
        mine: Vec<Offered>,
    },
    TradeAccepted {
        other: bool,
        accepted: bool,
    },
    TradeConfirm {
        with: String,
        theirs: Vec<Offered>,
        mine: Vec<Offered>,
    },
    TradeClose,
    DuelOpen(u16),
    DuelOffer(Vec<Offered>),
    /// No retreat, no magic, no prayer, no weapons.
    DuelRules([bool; 4]),
    DuelAccepted {
        other: bool,
        accepted: bool,
    },
    DuelConfirm {
        with: String,
        theirs: Vec<Offered>,
        mine: Vec<Offered>,
        rules: [bool; 4],
    },
    DuelClose,
    PrivateMessage {
        from: String,
        former: String,
        icon: i32,
        text: String,
    },
    PrivateMessageSent {
        to: String,
        text: String,
    },
    /// A friend: its status (bits 2 and 4 online, 1 renamed from `former`), its world ("" for none).
    Friend {
        name: String,
        former: String,
        status: u8,
        world: String,
    },
    /// Each ignored name and its former name.
    Ignores(Vec<(String, String)>),
    IgnoreRenamed {
        name: String,
        former: String,
        renamed: bool,
    },
    Bubble {
        grab: bool,
        dx: i8,
        dy: i8,
    },
    KillFeed {
        victim: String,
        attacker: String,
        kind: i32,
    },
    Party {
        leader: String,
        leads: bool,
        members: Vec<PartyMember>,
    },
    PartyLeave,
    PartyInvite {
        by: String,
        party: String,
    },
    /// Kick, invite, search join, and two allowances.
    PartySettings([u8; 5]),
    PartyList(Vec<PartyFound>),
    Clan {
        name: String,
        tag: String,
        leader: String,
        leads: bool,
        members: Vec<ClanMember>,
    },
    ClanLeave,
    ClanInvite {
        by: String,
        clan: String,
    },
    ClanSettings([u8; 5]),
    ClanList(Vec<ClanFound>),
    ExpShared(u16),
    PkPoints(i64),
    PkPointsScreen,
    AuctionClear,
    Auction(Vec<Listing>),
    /// The bank PIN keypad opened or closed.
    BankPinScreen(bool),
    /// The Fishing Trawler's interface: action 0 shown, 1 its state, 2 hidden; the state's fields 0 but for 1.
    Trawler {
        interface: u8,
        action: u8,
        water: u16,
        fish: u16,
        minutes: u8,
        net_broken: bool,
    },
    /// The players online: their number, and those listed.
    OnlineList {
        online: u16,
        players: Vec<Online>,
    },
    /// Part of one of the lists of what the player's view holds, for a seat whose views are checked: its entries'
    /// fields, `VIEW_CHECK_WIDTHS[list]` an entry.
    ViewCheck {
        list: u8,
        fields: Vec<u16>,
    },
    /// Part of a store of the seat's bot's memory as the world keeps it, for its bot to start from (`Loading`).
    Memory(MemoryPart),
    /// The world saved the seat's character: periodic (1), durable (2) or final (3), its kept memory with it.
    Save(u8),
}

/// Part of one of a bot's stores as the world keeps it (`bot_lang::mem::Streamed`), the same both ways: on a seat's
/// records, its bot's memory to start from; in its commands (`Commands::memory`), its changes as they are made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryPart {
    /// `STORE_BOT`, `STORE_WORLD`, `STORE_USER`, or `STORE_END` (no more come: the bot may start).
    pub store: u8,
    /// `PART_BASE` or `PART_LOG`.
    pub part: u8,
    /// The part's last chunk: a part stands once its last chunk came.
    pub last: bool,
    pub bytes: Vec<u8>,
}

/// `bot.memory`: its base, `Image::to_bytes`' (none for empty), and its log, `Save::put`'s.
pub const STORE_BOT: u8 = 0;
/// `bot.worldMemory`, the user's on the world, as `STORE_BOT`.
pub const STORE_WORLD: u8 = 1;
/// `bot.userMemory`: a base alone, its version (u64) then `Kv::to_bytes`' (none for empty and never changed).
pub const STORE_USER: u8 = 2;
/// The seat's stores have all come.
pub const STORE_END: u8 = 3;
pub const PART_BASE: u8 = 0;
pub const PART_LOG: u8 = 1;
/// The most bytes of a store a chunk carries: a record is at most 65535 bytes, its head and fields with it.
pub const MEMORY_CHUNK: usize = 60_000;

/// A SAVE's kinds.
pub const SAVE_PERIODIC: u8 = 1;
pub const SAVE_DURABLE: u8 = 2;
pub const SAVE_FINAL: u8 = 3;

/// The fields of an entry of each list of VIEW_CHECK: an index; a ground item's x, y and id; a scenery's or a
/// boundary's x, y, id and direction (a u8 on the wire).
pub const VIEW_CHECK_WIDTHS: [usize; 7] = [1, 1, 3, 4, 4, 1, 1];

/// `MessageType.TRADE`: a trade request's message.
pub const TRADE_REQUEST: u8 = 6;

impl Record {
    pub const WORLD_INFO: u8 = 1;
    pub const MESSAGE: u8 = 2;
    pub const INVENTORY: u8 = 3;
    pub const INVENTORY_ITEM: u8 = 4;
    pub const INVENTORY_REMOVE: u8 = 5;
    pub const STATS: u8 = 6;
    pub const STAT: u8 = 7;
    pub const EXPERIENCE: u8 = 8;
    pub const FATIGUE: u8 = 9;
    pub const LOGOUT: u8 = 10;
    pub const CANT_LOGOUT: u8 = 11;
    pub const HIDDEN_NPCS: u8 = 12;
    pub const QUESTS: u8 = 13;
    pub const QUEST: u8 = 14;
    pub const EQUIPMENT: u8 = 15;
    pub const EQUIPMENT_SLOT: u8 = 16;
    pub const EQUIPMENT_STATS: u8 = 17;
    pub const PRAYERS: u8 = 18;
    pub const COMBAT_STYLE: u8 = 19;
    pub const XP_FROZEN: u8 = 20;
    pub const GAME_SETTINGS: u8 = 21;
    pub const PRIVACY: u8 = 22;
    pub const MENU: u8 = 23;
    pub const MENU_CLOSE: u8 = 24;
    pub const BOX: u8 = 25;
    pub const BANK_OPEN: u8 = 26;
    pub const BANK_SLOT: u8 = 27;
    pub const BANK_CLOSE: u8 = 28;
    pub const BANK_PRESET: u8 = 29;
    pub const SHOP_OPEN: u8 = 30;
    pub const SHOP_CLOSE: u8 = 31;
    pub const SLEEP: u8 = 32;
    pub const SLEEP_FATIGUE: u8 = 33;
    pub const SLEEP_WRONG: u8 = 34;
    pub const SLEEP_END: u8 = 35;
    pub const DEATH: u8 = 36;
    pub const SYSTEM_UPDATE: u8 = 37;
    pub const PROGRESS: u8 = 38;
    pub const TUTORIAL: u8 = 39;
    pub const BLACK_HOLE: u8 = 40;
    pub const IRON_MAN: u8 = 41;
    pub const APPEARANCE_SCREEN: u8 = 42;
    pub const UNLOCKED_APPEARANCES: u8 = 43;
    pub const NPC_KILLS: u8 = 44;
    pub const TRADE_OPEN: u8 = 45;
    pub const TRADE_OFFERS: u8 = 46;
    pub const TRADE_ACCEPTED: u8 = 47;
    pub const TRADE_CONFIRM: u8 = 48;
    pub const TRADE_CLOSE: u8 = 49;
    pub const DUEL_OPEN: u8 = 50;
    pub const DUEL_OFFER: u8 = 51;
    pub const DUEL_RULES: u8 = 52;
    pub const DUEL_ACCEPTED: u8 = 53;
    pub const DUEL_CONFIRM: u8 = 54;
    pub const DUEL_CLOSE: u8 = 55;
    pub const PRIVATE_MESSAGE: u8 = 56;
    pub const PRIVATE_MESSAGE_SENT: u8 = 57;
    pub const FRIEND: u8 = 58;
    pub const IGNORES: u8 = 59;
    pub const IGNORE_RENAMED: u8 = 60;
    pub const BUBBLE: u8 = 61;
    pub const KILL_FEED: u8 = 62;
    pub const PARTY: u8 = 63;
    pub const PARTY_LEAVE: u8 = 64;
    pub const PARTY_INVITE: u8 = 65;
    pub const PARTY_SETTINGS: u8 = 66;
    pub const PARTY_LIST: u8 = 67;
    pub const CLAN: u8 = 68;
    pub const CLAN_LEAVE: u8 = 69;
    pub const CLAN_INVITE: u8 = 70;
    pub const CLAN_SETTINGS: u8 = 71;
    pub const CLAN_LIST: u8 = 72;
    pub const EXP_SHARED: u8 = 73;
    pub const PK_POINTS: u8 = 74;
    pub const PK_POINTS_SCREEN: u8 = 75;
    pub const AUCTION_CLEAR: u8 = 76;
    pub const AUCTION: u8 = 77;
    pub const BANK_PIN_SCREEN: u8 = 78;
    pub const TRAWLER: u8 = 79;
    pub const ONLINE_LIST: u8 = 80;
    pub const VIEW_CHECK: u8 = 81;
    pub const MEMORY: u8 = 82;
    pub const SAVE: u8 = 83;

    fn read(kind: u8, i: &mut In) -> Result<Record, Malformed> {
        Ok(match kind {
            Self::WORLD_INFO => Record::WorldInfo {
                index: i.u16()?,
                width: i.u16()?,
                height: i.u16()?,
                floor: i.u16()?,
                floor_distance: i.u16()?,
            },
            Self::MESSAGE => Record::Message {
                icon: i32(i)?,
                kind: i.u8()?,
                info: i.u8()?,
                text: i.str()?,
                sender: i.str()?,
                colour: i.str()?,
            },
            Self::INVENTORY => Record::Inventory(list8(i, held)?),
            Self::INVENTORY_ITEM => Record::InventoryItem { slot: i.u8()?, item: held(i)? },
            Self::INVENTORY_REMOVE => Record::InventoryRemove { slot: i.u8()? },
            Self::STATS => {
                Record::Stats { skills: list8(i, |i| Ok((i.u8()?, i.u8()?, i.u32()?)))?, quest_points: i.u8()? }
            }
            Self::STAT => Record::Stat { skill: i.u8()?, current: i.u8()?, max: i.u8()?, xp: i.u32()? },
            Self::EXPERIENCE => Record::Experience { skill: i.u8()?, xp: i.u32()? },
            Self::FATIGUE => Record::Fatigue { percent: i.u16()?, fatigue: i.u16()? },
            Self::LOGOUT => Record::Logout,
            Self::CANT_LOGOUT => Record::CantLogout,
            Self::HIDDEN_NPCS => Record::HiddenNpcs(list16(i, |i| i.u16())?),
            Self::QUESTS => Record::Quests(list8(i, |i| Ok((i32(i)?, i32(i)?, i.str()?)))?),
            Self::QUEST => Record::Quest { id: i32(i)?, stage: i32(i)? },
            Self::EQUIPMENT => Record::Equipment(list8(i, |i| Ok((i.u8()?, i.u16()?, i.u32()?)))?),
            Self::EQUIPMENT_SLOT => Record::EquipmentSlot { slot: i.u8()?, id: i.u16()?, amount: i.u32()? },
            Self::EQUIPMENT_STATS => Record::EquipmentStats([i32(i)?, i32(i)?, i32(i)?, i32(i)?, i32(i)?]),
            Self::PRAYERS => Record::Prayers(list8(i, flag)?),
            Self::COMBAT_STYLE => Record::CombatStyle(i.u8()?),
            Self::XP_FROZEN => Record::XpFrozen(flag(i)?),
            Self::GAME_SETTINGS => {
                Record::GameSettings { camera: i.u8()?, mouse: i.u8()?, sound: i.u8()?, options: list8(i, |i| i.u8())? }
            }
            Self::PRIVACY => Record::Privacy([i.u8()?, i.u8()?, i.u8()?, i.u8()?]),
            Self::MENU => Record::Menu(list8(i, |i| i.str())?),
            Self::MENU_CLOSE => Record::MenuClose,
            Self::BOX => Record::MessageBox { big: flag(i)?, text: i.str()? },
            Self::BANK_OPEN => {
                let size = i.u16()?;
                Record::BankOpen { size, items: list16(i, |i| Ok((i.u16()?, i.u32()?)))? }
            }
            Self::BANK_SLOT => Record::BankSlot { slot: i.u8()?, id: i.u16()?, amount: i.u32()? },
            Self::BANK_CLOSE => Record::BankClose,
            Self::BANK_PRESET => Record::BankPreset {
                preset: i.u16()?,
                inventory: list8(i, |i| maybe(i, |i| Ok((i.u16()?, flag(i)?, i.u32()?))))?,
                worn: list8(i, |i| maybe(i, |i| Ok((i.u16()?, i.u32()?))))?,
            },
            Self::SHOP_OPEN => Record::ShopOpen {
                general: flag(i)?,
                sell: i.u8()?,
                buy: i.u8()?,
                sensitivity: i.u8()?,
                items: list8(i, |i| Ok(ShopItem { id: i.u16()?, stock: i.u16()?, base: i.u16()? }))?,
            },
            Self::SHOP_CLOSE => Record::ShopClose,
            Self::SLEEP => Record::Sleep(i.bytes(i.left())?.to_vec()),
            Self::SLEEP_FATIGUE => Record::SleepFatigue { percent: i.u16()?, fatigue: i.u16()? },
            Self::SLEEP_WRONG => Record::SleepWrong,
            Self::SLEEP_END => Record::SleepEnd,
            Self::DEATH => Record::Death,
            Self::SYSTEM_UPDATE => Record::SystemUpdate(i.u16()?),
            Self::PROGRESS => Record::Progress { action: i.u8()?, delay: i.u16()?, count: i.u8()? },
            Self::TUTORIAL => Record::Tutorial(flag(i)?),
            Self::BLACK_HOLE => Record::BlackHole(flag(i)?),
            Self::IRON_MAN => {
                Record::IronMan { interface: i.u8()?, action: i.u8()?, mode: i.u8()?, restriction: i.u8()? }
            }
            Self::APPEARANCE_SCREEN => Record::AppearanceScreen,
            Self::UNLOCKED_APPEARANCES => Record::UnlockedAppearances(list8(i, flag)?),
            Self::NPC_KILLS => Record::NpcKills { total: i32(i)?, npc: i32(i)?, kills: i32(i)? },
            Self::TRADE_OPEN => Record::TradeOpen(i.u16()?),
            Self::TRADE_OFFERS => Record::TradeOffers { theirs: offer(i)?, mine: offer(i)? },
            Self::TRADE_ACCEPTED => Record::TradeAccepted { other: flag(i)?, accepted: flag(i)? },
            Self::TRADE_CONFIRM => Record::TradeConfirm { with: i.str()?, theirs: offer(i)?, mine: offer(i)? },
            Self::TRADE_CLOSE => Record::TradeClose,
            Self::DUEL_OPEN => Record::DuelOpen(i.u16()?),
            Self::DUEL_OFFER => Record::DuelOffer(offer(i)?),
            Self::DUEL_RULES => Record::DuelRules(rules(i)?),
            Self::DUEL_ACCEPTED => Record::DuelAccepted { other: flag(i)?, accepted: flag(i)? },
            Self::DUEL_CONFIRM => {
                Record::DuelConfirm { with: i.str()?, theirs: offer(i)?, mine: offer(i)?, rules: rules(i)? }
            }
            Self::DUEL_CLOSE => Record::DuelClose,
            Self::PRIVATE_MESSAGE => {
                Record::PrivateMessage { from: i.str()?, former: i.str()?, icon: i32(i)?, text: i.str()? }
            }
            Self::PRIVATE_MESSAGE_SENT => Record::PrivateMessageSent { to: i.str()?, text: i.str()? },
            Self::FRIEND => Record::Friend { name: i.str()?, former: i.str()?, status: i.u8()?, world: i.str()? },
            Self::IGNORES => Record::Ignores(list8(i, |i| Ok((i.str()?, i.str()?)))?),
            Self::IGNORE_RENAMED => Record::IgnoreRenamed { name: i.str()?, former: i.str()?, renamed: flag(i)? },
            Self::BUBBLE => Record::Bubble { grab: flag(i)?, dx: i.i8()?, dy: i.i8()? },
            Self::KILL_FEED => Record::KillFeed { victim: i.str()?, attacker: i.str()?, kind: i32(i)? },
            Self::PARTY => Record::Party {
                leader: i.str()?,
                leads: flag(i)?,
                members: list8(i, |i| {
                    let name = i.str()?;
                    let mut bytes = [0; 11];
                    for b in &mut bytes {
                        *b = i.u8()?;
                    }
                    Ok(PartyMember { name, bytes, exp_shared: i.u64()? as i64 })
                })?,
            },
            Self::PARTY_LEAVE => Record::PartyLeave,
            Self::PARTY_INVITE => Record::PartyInvite { by: i.str()?, party: i.str()? },
            Self::PARTY_SETTINGS => Record::PartySettings(five(i)?),
            Self::PARTY_LIST => Record::PartyList(list16(i, |i| {
                Ok(PartyFound { id: i.u16()?, size: i.u8()?, join: i.u8()?, points: i32(i)? })
            })?),
            Self::CLAN => Record::Clan {
                name: i.str()?,
                tag: i.str()?,
                leader: i.str()?,
                leads: flag(i)?,
                members: list8(i, |i| Ok(ClanMember { name: i.str()?, rank: i.u8()?, online: i.u8()? }))?,
            },
            Self::CLAN_LEAVE => Record::ClanLeave,
            Self::CLAN_INVITE => Record::ClanInvite { by: i.str()?, clan: i.str()? },
            Self::CLAN_SETTINGS => Record::ClanSettings(five(i)?),
            Self::CLAN_LIST => Record::ClanList(list16(i, |i| {
                Ok(ClanFound {
                    id: i.u16()?,
                    name: i.str()?,
                    tag: i.str()?,
                    size: i.u8()?,
                    join: i.u8()?,
                    points: i32(i)?,
                })
            })?),
            Self::EXP_SHARED => Record::ExpShared(i.u16()?),
            Self::PK_POINTS => Record::PkPoints(i.u64()? as i64),
            Self::PK_POINTS_SCREEN => Record::PkPointsScreen,
            Self::AUCTION_CLEAR => Record::AuctionClear,
            Self::AUCTION => Record::Auction(list16(i, |i| {
                Ok(Listing {
                    id: i32(i)?,
                    item: i32(i)?,
                    amount: i32(i)?,
                    price: i32(i)?,
                    mine: flag(i)?,
                    seller: i.str()?,
                    hours: i.u8()?,
                })
            })?),
            Self::BANK_PIN_SCREEN => Record::BankPinScreen(flag(i)?),
            Self::TRAWLER => Record::Trawler {
                interface: i.u8()?,
                action: i.u8()?,
                water: i.u16()?,
                fish: i.u16()?,
                minutes: i.u8()?,
                net_broken: flag(i)?,
            },
            Self::ONLINE_LIST => Record::OnlineList {
                online: i.u16()?,
                players: list16(i, |i| Ok(Online { name: i.str()?, crown: i32(i)?, place: i.str()? }))?,
            },
            Self::VIEW_CHECK => {
                let list = i.u8()?;
                let Some(&w) = VIEW_CHECK_WIDTHS.get(list as usize) else {
                    return Err(Malformed(format!("a view's list {list}")));
                };
                let n = i.u16()? as usize;
                let mut fields = Vec::with_capacity(n * w);
                for _ in 0..n {
                    for f in 0..w {
                        fields.push(if f == 3 { i.u8()? as u16 } else { i.u16()? });
                    }
                }
                Record::ViewCheck { list, fields }
            }
            Self::MEMORY => {
                let (store, part, last) = (i.u8()?, i.u8()?, flag(i)?);
                Record::Memory(MemoryPart { store, part, last, bytes: i.bytes(i.left())?.to_vec() })
            }
            Self::SAVE => Record::Save(i.u8()?),
            k => return Err(Malformed(format!("a record of kind {k}"))),
        })
    }
}

fn i32(i: &mut In) -> Result<i32, Malformed> {
    Ok(i.u32()? as i32)
}

/// A u8 flag: anything but 0 is set.
fn flag(i: &mut In) -> Result<bool, Malformed> {
    Ok(i.u8()? != 0)
}

fn held(i: &mut In) -> Result<Held, Malformed> {
    Ok(Held { id: i.u16()?, amount: i.u32()?, bits: i.u8()? })
}

fn offer(i: &mut In) -> Result<Vec<Offered>, Malformed> {
    list8(i, |i| Ok(Offered { item: i.u16()?, amount: i.u32()?, noted: flag(i)? }))
}

fn rules(i: &mut In) -> Result<[bool; 4], Malformed> {
    Ok([flag(i)?, flag(i)?, flag(i)?, flag(i)?])
}

fn five(i: &mut In) -> Result<[u8; 5], Malformed> {
    Ok([i.u8()?, i.u8()?, i.u8()?, i.u8()?, i.u8()?])
}

fn list8<T>(i: &mut In, mut one: impl FnMut(&mut In) -> Result<T, Malformed>) -> Result<Vec<T>, Malformed> {
    let n = i.u8()?;
    (0..n).map(|_| one(i)).collect()
}

fn list16<T>(i: &mut In, mut one: impl FnMut(&mut In) -> Result<T, Malformed>) -> Result<Vec<T>, Malformed> {
    let n = i.u16()?;
    (0..n).map(|_| one(i)).collect()
}

/// A u8 1 and the item, or a u8 0 for none.
fn maybe<T>(i: &mut In, one: impl FnOnce(&mut In) -> Result<T, Malformed>) -> Result<Option<T>, Malformed> {
    if flag(i)? { one(i).map(Some) } else { Ok(None) }
}

/// A seat's records of one tick, in the order the world sent them: each `u16` its whole size, `u8` its kind, its
/// fields.
pub fn records(b: &[u8]) -> Result<Vec<Record>, Malformed> {
    let mut i = In::new(b);
    let mut out = Vec::new();
    while i.left() > 0 {
        let size = i.u16()? as usize;
        if size < 3 {
            return Err(Malformed(format!("a record of {size} bytes")));
        }
        let kind = i.u8()?;
        let mut r = In::new(i.bytes(size - 3)?);
        out.push(Record::read(kind, &mut r)?);
        r.end("a record")?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write;

    /// The vectors the server's HostedGeneratorTest writes: name, the record, its fact.
    const VECTORS: &str =
        include_str!("../../../../server/src/test/resources/fastrsc/server/protocol/hosted-record-vectors.txt");
    const LINK: &str = include_str!("../../../../server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt");

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|k| u8::from_str_radix(&s[k..k + 2], 16).expect("hex")).collect()
    }

    /// A fact's line as the server's HostedFacts writes it.
    #[derive(Default)]
    struct Line(String);

    impl Line {
        fn n(&mut self, v: impl std::fmt::Display) -> &mut Line {
            write!(self.0, " {v}").unwrap();
            self
        }

        fn b(&mut self, v: bool) -> &mut Line {
            self.n(v as u8)
        }

        fn s(&mut self, s: &str) -> &mut Line {
            self.0.push_str(" \"");
            for c in s.chars() {
                match c {
                    '"' | '\\' => {
                        self.0.push('\\');
                        self.0.push(c);
                    }
                    c if (c as u32) < 0x20 || c as u32 == 0x7f => write!(self.0, "\\u{:04x}", c as u32).unwrap(),
                    c => self.0.push(c),
                }
            }
            self.0.push('"');
            self
        }

        fn none(&mut self) -> &mut Line {
            self.0.push_str(" -");
            self
        }

        fn offer(&mut self, o: &[Offered]) -> &mut Line {
            self.n(o.len());
            for x in o {
                self.n(x.item).n(x.amount as i32).b(x.noted);
            }
            self
        }

        fn flags(&mut self, f: &[bool]) -> &mut Line {
            self.n(f.len());
            for &x in f {
                self.b(x);
            }
            self
        }
    }

    /// The record's fact, as HostedFacts renders it.
    fn fact(r: &Record) -> String {
        let mut l = Line::default();
        let name = match r {
            Record::WorldInfo { index, width, height, floor, floor_distance } => {
                l.n(index).n(width).n(height).n(floor).n(floor_distance);
                "WORLD_INFO"
            }
            Record::Message { icon, kind, info, text, sender, colour } => {
                l.n(icon).n(kind).n(info).s(text).s(sender).s(colour);
                "MESSAGE"
            }
            Record::Inventory(items) => {
                l.n(items.len());
                for h in items {
                    l.n(h.id).n(h.amount as i32).n(h.bits);
                }
                "INVENTORY"
            }
            Record::InventoryItem { slot, item } => {
                l.n(slot).n(item.id).n(item.amount as i32).n(item.bits);
                "INVENTORY_ITEM"
            }
            Record::InventoryRemove { slot } => {
                l.n(slot);
                "INVENTORY_REMOVE"
            }
            Record::Stats { skills, quest_points } => {
                l.n(skills.len());
                for (c, m, x) in skills {
                    l.n(c).n(m).n(x);
                }
                l.n(quest_points);
                "STATS"
            }
            Record::Stat { skill, current, max, xp } => {
                l.n(skill).n(current).n(max).n(xp);
                "STAT"
            }
            Record::Experience { skill, xp } => {
                l.n(skill).n(xp);
                "EXPERIENCE"
            }
            Record::Fatigue { percent, fatigue } => {
                l.n(percent).n(fatigue);
                "FATIGUE"
            }
            Record::Logout => "LOGOUT",
            Record::CantLogout => "CANT_LOGOUT",
            Record::HiddenNpcs(n) => {
                l.n(n.len());
                for i in n {
                    l.n(i);
                }
                "HIDDEN_NPCS"
            }
            Record::Quests(q) => {
                l.n(q.len());
                for (id, stage, name) in q {
                    l.n(id).n(stage).s(name);
                }
                "QUESTS"
            }
            Record::Quest { id, stage } => {
                l.n(id).n(stage);
                "QUEST"
            }
            Record::Equipment(w) => {
                l.n(w.len());
                for (slot, id, amount) in w {
                    l.n(slot).n(id).n(*amount as i32);
                }
                "EQUIPMENT"
            }
            Record::EquipmentSlot { slot, id, amount } => {
                l.n(slot).n(id).n(*amount as i32);
                "EQUIPMENT_SLOT"
            }
            Record::EquipmentStats(s) => {
                for v in s {
                    l.n(v);
                }
                "EQUIPMENT_STATS"
            }
            Record::Prayers(p) => {
                l.flags(p);
                "PRAYERS"
            }
            Record::CombatStyle(s) => {
                l.n(s);
                "COMBAT_STYLE"
            }
            Record::XpFrozen(f) => {
                l.b(*f);
                "XP_FROZEN"
            }
            Record::GameSettings { camera, mouse, sound, options } => {
                l.n(camera).n(mouse).n(sound).n(options.len());
                for o in options {
                    l.n(o);
                }
                "GAME_SETTINGS"
            }
            Record::Privacy(p) => {
                for v in p {
                    l.n(v);
                }
                "PRIVACY"
            }
            Record::Menu(m) => {
                l.n(m.len());
                for o in m {
                    l.s(o);
                }
                "MENU"
            }
            Record::MenuClose => "MENU_CLOSE",
            Record::MessageBox { big, text } => {
                l.b(*big).s(text);
                "BOX"
            }
            Record::BankOpen { size, items } => {
                l.n(size).n(items.len());
                for (id, amount) in items {
                    l.n(id).n(*amount as i32);
                }
                "BANK_OPEN"
            }
            Record::BankSlot { slot, id, amount } => {
                l.n(slot).n(id).n(*amount as i32);
                "BANK_SLOT"
            }
            Record::BankClose => "BANK_CLOSE",
            Record::BankPreset { preset, inventory, worn } => {
                l.n(preset).n(inventory.len());
                for i in inventory {
                    match i {
                        Some((id, noted, amount)) => l.n(id).b(*noted).n(*amount as i32),
                        None => l.none(),
                    };
                }
                l.n(worn.len());
                for i in worn {
                    match i {
                        Some((id, amount)) => l.n(id).n(*amount as i32),
                        None => l.none(),
                    };
                }
                "BANK_PRESET"
            }
            Record::ShopOpen { general, sell, buy, sensitivity, items } => {
                l.b(*general).n(sell).n(buy).n(sensitivity).n(items.len());
                for i in items {
                    l.n(i.id).n(i.stock).n(i.base);
                }
                "SHOP_OPEN"
            }
            Record::ShopClose => "SHOP_CLOSE",
            Record::Sleep(image) => {
                l.0.push_str(" x");
                for b in image {
                    write!(l.0, "{b:02x}").unwrap();
                }
                "SLEEP"
            }
            Record::SleepFatigue { percent, fatigue } => {
                l.n(percent).n(fatigue);
                "SLEEP_FATIGUE"
            }
            Record::SleepWrong => "SLEEP_WRONG",
            Record::SleepEnd => "SLEEP_END",
            Record::Death => "DEATH",
            Record::SystemUpdate(v) => {
                l.n(v);
                "SYSTEM_UPDATE"
            }
            Record::Progress { action, delay, count } => {
                l.n(action).n(delay).n(count);
                "PROGRESS"
            }
            Record::Tutorial(b) => {
                l.b(*b);
                "TUTORIAL"
            }
            Record::BlackHole(b) => {
                l.b(*b);
                "BLACK_HOLE"
            }
            Record::IronMan { interface, action, mode, restriction } => {
                l.n(interface).n(action).n(mode).n(restriction);
                "IRON_MAN"
            }
            Record::AppearanceScreen => "APPEARANCE_SCREEN",
            Record::UnlockedAppearances(u) => {
                l.flags(u);
                "UNLOCKED_APPEARANCES"
            }
            Record::NpcKills { total, npc, kills } => {
                l.n(total).n(npc).n(kills);
                "NPC_KILLS"
            }
            Record::TradeOpen(i) => {
                l.n(i);
                "TRADE_OPEN"
            }
            Record::TradeOffers { theirs, mine } => {
                l.offer(theirs).offer(mine);
                "TRADE_OFFERS"
            }
            Record::TradeAccepted { other, accepted } => {
                l.b(*other).b(*accepted);
                "TRADE_ACCEPTED"
            }
            Record::TradeConfirm { with, theirs, mine } => {
                l.s(with).offer(theirs).offer(mine);
                "TRADE_CONFIRM"
            }
            Record::TradeClose => "TRADE_CLOSE",
            Record::DuelOpen(i) => {
                l.n(i);
                "DUEL_OPEN"
            }
            Record::DuelOffer(o) => {
                l.offer(o);
                "DUEL_OFFER"
            }
            Record::DuelRules(r) => {
                for &x in r {
                    l.b(x);
                }
                "DUEL_RULES"
            }
            Record::DuelAccepted { other, accepted } => {
                l.b(*other).b(*accepted);
                "DUEL_ACCEPTED"
            }
            Record::DuelConfirm { with, theirs, mine, rules } => {
                l.s(with).offer(theirs).offer(mine);
                for &x in rules {
                    l.b(x);
                }
                "DUEL_CONFIRM"
            }
            Record::DuelClose => "DUEL_CLOSE",
            Record::PrivateMessage { from, former, icon, text } => {
                l.s(from).s(former).n(icon).s(text);
                "PRIVATE_MESSAGE"
            }
            Record::PrivateMessageSent { to, text } => {
                l.s(to).s(text);
                "PRIVATE_MESSAGE_SENT"
            }
            Record::Friend { name, former, status, world } => {
                l.s(name).s(former).n(status).s(world);
                "FRIEND"
            }
            Record::Ignores(i) => {
                l.n(i.len());
                for (n, f) in i {
                    l.s(n).s(f);
                }
                "IGNORES"
            }
            Record::IgnoreRenamed { name, former, renamed } => {
                l.s(name).s(former).b(*renamed);
                "IGNORE_RENAMED"
            }
            Record::Bubble { grab, dx, dy } => {
                l.b(*grab).n(dx).n(dy);
                "BUBBLE"
            }
            Record::KillFeed { victim, attacker, kind } => {
                l.s(victim).s(attacker).n(kind);
                "KILL_FEED"
            }
            Record::Party { leader, leads, members } => {
                l.s(leader).b(*leads).n(members.len());
                for m in members {
                    l.s(&m.name);
                    for b in m.bytes {
                        l.n(b);
                    }
                    l.n(m.exp_shared);
                }
                "PARTY"
            }
            Record::PartyLeave => "PARTY_LEAVE",
            Record::PartyInvite { by, party } => {
                l.s(by).s(party);
                "PARTY_INVITE"
            }
            Record::PartySettings(s) => {
                for v in s {
                    l.n(v);
                }
                "PARTY_SETTINGS"
            }
            Record::PartyList(p) => {
                l.n(p.len());
                for f in p {
                    l.n(f.id).n(f.size).n(f.join).n(f.points);
                }
                "PARTY_LIST"
            }
            Record::Clan { name, tag, leader, leads, members } => {
                l.s(name).s(tag).s(leader).b(*leads).n(members.len());
                for m in members {
                    l.s(&m.name).n(m.rank).n(m.online);
                }
                "CLAN"
            }
            Record::ClanLeave => "CLAN_LEAVE",
            Record::ClanInvite { by, clan } => {
                l.s(by).s(clan);
                "CLAN_INVITE"
            }
            Record::ClanSettings(s) => {
                for v in s {
                    l.n(v);
                }
                "CLAN_SETTINGS"
            }
            Record::ClanList(c) => {
                l.n(c.len());
                for f in c {
                    l.n(f.id).s(&f.name).s(&f.tag).n(f.size).n(f.join).n(f.points);
                }
                "CLAN_LIST"
            }
            Record::ExpShared(v) => {
                l.n(v);
                "EXP_SHARED"
            }
            Record::PkPoints(v) => {
                l.n(v);
                "PK_POINTS"
            }
            Record::PkPointsScreen => "PK_POINTS_SCREEN",
            Record::AuctionClear => "AUCTION_CLEAR",
            Record::Auction(a) => {
                l.n(a.len());
                for x in a {
                    l.n(x.id).n(x.item).n(x.amount).n(x.price).b(x.mine).s(&x.seller).n(x.hours);
                }
                "AUCTION"
            }
            Record::BankPinScreen(open) => {
                l.b(*open);
                "BANK_PIN_SCREEN"
            }
            Record::Trawler { interface, action, water, fish, minutes, net_broken } => {
                l.n(interface).n(action).n(water).n(fish).n(minutes).b(*net_broken);
                "TRAWLER"
            }
            Record::OnlineList { online, players } => {
                l.n(online).n(players.len());
                for p in players {
                    l.s(&p.name).n(p.crown).s(&p.place);
                }
                "ONLINE_LIST"
            }
            Record::ViewCheck { list, fields } => {
                l.n(list).n(fields.len());
                for f in fields {
                    l.n(f);
                }
                "VIEW_CHECK"
            }
            Record::Memory(m) => {
                l.n(m.store).n(m.part).n(m.last as u8).n(m.bytes.len());
                "MEMORY"
            }
            Record::Save(kind) => {
                l.n(kind);
                "SAVE"
            }
        };
        format!("{name}{}", l.0)
    }

    #[test]
    fn each_vector_reads_as_its_fact() {
        let mut kinds = std::collections::BTreeSet::new();
        let mut n = 0;
        for line in VECTORS.lines().filter(|l| !l.starts_with('#')) {
            let mut f = line.split('\t');
            let (name, bytes, want) = (f.next().unwrap(), hex(f.next().unwrap()), f.next().unwrap());
            let got = records(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(got.len(), 1, "{name}");
            assert_eq!(fact(&got[0]), want, "{name}");
            kinds.insert(bytes[2]);
            n += 1;
        }
        assert!(n > 200, "{n} vectors");
        // Every kind but HIDDEN_NPCS, VIEW_CHECK, MEMORY and SAVE, which the seat's world writes, not the generator.
        assert_eq!(kinds.len(), Record::ONLINE_LIST as usize - 1, "{kinds:?}");
    }

    #[test]
    fn the_links_records_vector_reads() {
        let line = LINK.lines().find_map(|l| l.strip_prefix("records\t")).expect("the records vector");
        let item = |id, amount, bits| Held { id, amount, bits };
        assert_eq!(
            records(&hex(line)),
            Ok(vec![
                Record::WorldInfo { index: 12, width: 2304, height: 1776, floor: 0, floor_distance: 944 },
                Record::Message {
                    icon: 0,
                    kind: 0,
                    info: 0,
                    text: "Welcome to RuneScape é".into(),
                    sender: String::new(),
                    colour: String::new()
                },
                Record::Inventory(vec![item(10, 25, 0), item(1277, 1, bot_view::ITEM_WORN)]),
                Record::InventoryItem { slot: 2, item: item(546, 3, bot_view::ITEM_NOTED) },
                Record::InventoryRemove { slot: 4 },
                Record::Stats { skills: vec![(3, 5, 1000), (10, 10, 1154)], quest_points: 7 },
                Record::Stat { skill: 3, current: 4, max: 5, xp: 1000 },
                Record::Experience { skill: 8, xp: 4470 },
                Record::Fatigue { percent: 1, fatigue: 7 },
                Record::Logout,
                Record::CantLogout,
            ])
        );
    }

    #[test]
    fn the_links_memory_records_vector_reads() {
        let line = LINK.lines().find_map(|l| l.strip_prefix("memory-records\t")).expect("the memory records vector");
        assert_eq!(
            records(&hex(line)),
            Ok(vec![
                Record::Memory(MemoryPart { store: STORE_BOT, part: PART_BASE, last: true, bytes: vec![9, 8] }),
                Record::Save(SAVE_DURABLE),
                Record::Memory(MemoryPart { store: STORE_END, part: PART_BASE, last: true, bytes: vec![] }),
            ])
        );
    }

    #[test]
    fn a_record_with_bytes_past_its_fields_or_of_no_kind_is_malformed() {
        assert!(records(&[0, 4, Record::LOGOUT, 0]).is_err());
        assert!(records(&[0, 3, 200]).is_err());
        assert!(records(&[0, 2]).is_err());
        assert!(records(&[0, 9, Record::FATIGUE, 0, 1]).is_err());
    }
}
