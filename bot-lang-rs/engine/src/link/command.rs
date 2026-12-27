//! A seat's commands (docs/hosted-engine.md §4): each the fields of one of the custom client's packets, typed. The server
//! reads one (`fastrsc.server.protocol.HostedDecoder`) into the record its custom parser makes of the packet the custom
//! client writes for the same fields, in the player's own turn. The client's own choices (which packet a click sends,
//! an amount it clamps to what it holds) are the caller's, as the lab's `play/encode.ts` makes them for the lab's bots.

use super::frames::Out;

/// An item as the client names it: by its inventory slot, or a worn one by its id (the slot sent as -1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Slot(u16),
    Worn(u16),
}

impl Item {
    fn write(self, o: &mut Out) {
        match self {
            Item::Slot(s) => o.u16(s).u16(0),
            Item::Worn(id) => o.u16(0xffff).u16(id),
        };
    }
}

/// An item in a trade offer or a duel stake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offered {
    pub item: u16,
    pub amount: u32,
    pub noted: bool,
}

/// An item moved in the custom bank's interface: the interface option it sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    BankSwap = 2,
    BankInsert = 3,
    InventorySwap = 4,
    InventoryInsert = 5,
}

/// An auction house action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auction {
    Buy { auction: u32, amount: u32 },
    Create { item: u32, amount: u32, price: u32 },
    Cancel { auction: u32 },
    Refresh,
    Close,
}

/// A command for a seat's player. NPCs and players are named by their server index, scenery and boundaries by their
/// tile (and a boundary's direction), inventory items by their slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Heartbeat,
    /// A walk to a point: its first step, then each later step as an offset from the first.
    Walk {
        x: u16,
        y: u16,
        steps: Vec<(i8, i8)>,
    },
    Logout,
    /// A take of the ground item `item` on the tile.
    Take {
        x: u16,
        y: u16,
        item: u16,
    },
    /// A walk toward a thing to act on, as `Walk`.
    WalkToEntity {
        x: u16,
        y: u16,
        steps: Vec<(i8, i8)>,
    },
    ConfirmLogout,
    /// A menu's option, from 0.
    Answer {
        option: u8,
    },
    CombatStyle {
        style: u8,
    },
    SleepWord {
        word: String,
    },
    NpcTalk {
        npc: u16,
    },
    NpcCommand {
        npc: u16,
    },
    NpcCommand2 {
        npc: u16,
    },
    NpcAttack {
        npc: u16,
    },
    NpcUseItem {
        npc: u16,
        slot: u16,
    },
    NpcCast {
        spell: u16,
        npc: u16,
    },
    ObjectCommand {
        x: u16,
        y: u16,
    },
    ObjectCommand2 {
        x: u16,
        y: u16,
    },
    ObjectUseItem {
        x: u16,
        y: u16,
        slot: u16,
    },
    ObjectCast {
        spell: u16,
        x: u16,
        y: u16,
    },
    BoundaryCommand {
        x: u16,
        y: u16,
        dir: u8,
    },
    BoundaryCommand2 {
        x: u16,
        y: u16,
        dir: u8,
    },
    BoundaryUseItem {
        x: u16,
        y: u16,
        dir: u8,
        item: Item,
    },
    /// An inventory item used on the ground item `item` on the tile.
    GroundUseItem {
        x: u16,
        y: u16,
        slot: u16,
        item: u16,
    },
    GroundCast {
        spell: u16,
        x: u16,
        y: u16,
        item: u16,
    },
    LandCast {
        spell: u16,
        x: u16,
        y: u16,
    },
    SelfCast {
        spell: u16,
    },
    ItemCast {
        spell: u16,
        slot: u16,
    },
    /// The item in use (`using`) on the one clicked (`on`).
    ItemUseItem {
        on: u16,
        using: u16,
    },
    /// An item's command, by its index among the item's commands.
    ItemCommand {
        item: Item,
        amount: u32,
        command: u8,
    },
    ItemDrop {
        item: Item,
        amount: u32,
    },
    Equip {
        slot: u16,
    },
    Unequip {
        slot: u16,
    },
    /// A worn item off from the equipment tab, by its slot there.
    RemoveWorn {
        slot: u8,
    },
    PrayerOn {
        prayer: u8,
    },
    PrayerOff {
        prayer: u8,
    },
    BankClose,
    BankWithdraw {
        item: u16,
        amount: u32,
        noted: bool,
    },
    BankDeposit {
        item: u16,
        amount: u32,
    },
    BankDepositInventory,
    BankDepositWorn,
    /// The bank's item at `index` worn.
    BankWear {
        index: u16,
    },
    /// A worn item, by its equipment slot, into the bank.
    BankDepositWornItem {
        slot: u8,
    },
    BankSavePreset {
        preset: u16,
    },
    BankLoadPreset {
        preset: u16,
    },
    BankCertMode {
        on: bool,
    },
    BankNoteMode {
        on: bool,
    },
    ItemMove {
        how: Move,
        from: u32,
        to: u32,
    },
    CancelBatch,
    /// The bank PIN screen: a PIN, or none to cancel.
    BankPin {
        pin: Option<String>,
    },
    Auction(Auction),
    ShopClose,
    /// `stock` the shop's stock of the item as the client holds it.
    ShopBuy {
        item: u16,
        stock: u16,
        amount: u16,
    },
    ShopSell {
        item: u16,
        stock: u16,
        amount: u16,
    },
    PlayerAttack {
        player: u16,
    },
    PlayerFollow {
        player: u16,
    },
    PlayerUseItem {
        player: u16,
        slot: u16,
    },
    PlayerCast {
        spell: u16,
        player: u16,
    },
    TradeRequest {
        player: u16,
    },
    TradeAccept,
    TradeConfirm,
    TradeDecline,
    /// The whole offer, as the client holds it.
    TradeOffer(Vec<Offered>),
    DuelRequest {
        player: u16,
    },
    DuelRules {
        no_retreat: bool,
        no_magic: bool,
        no_prayer: bool,
        no_weapons: bool,
    },
    DuelOffer(Vec<Offered>),
    DuelAccept,
    DuelConfirm,
    DuelDecline,
    Chat {
        text: String,
    },
    /// A command line, without its `::`.
    ChatCommand {
        line: String,
    },
    PrivateMessage {
        name: String,
        text: String,
    },
    FriendAdd {
        name: String,
    },
    FriendRemove {
        name: String,
    },
    IgnoreAdd {
        name: String,
    },
    IgnoreRemove {
        name: String,
    },
    IgnoreAddDelayed {
        name: String,
    },
    Privacy {
        chat: u8,
        private: u8,
        trade: u8,
        duel: u8,
    },
    GameSetting {
        index: u8,
        value: u8,
    },
    /// The character design screen's ten bytes, as the client sends them.
    Appearance([u8; 10]),
    SkipTutorial,
    LeaveBlackHole,
}

impl Command {
    pub const HEARTBEAT: u8 = 1;
    pub const WALK: u8 = 2;
    pub const LOGOUT: u8 = 3;
    pub const TAKE: u8 = 4;
    pub const WALK_TO_ENTITY: u8 = 5;
    pub const CONFIRM_LOGOUT: u8 = 6;
    pub const ANSWER: u8 = 7;
    pub const COMBAT_STYLE: u8 = 8;
    pub const SLEEP_WORD: u8 = 9;
    pub const NPC_TALK: u8 = 10;
    pub const NPC_COMMAND: u8 = 11;
    pub const NPC_COMMAND2: u8 = 12;
    pub const NPC_ATTACK: u8 = 13;
    pub const NPC_USE_ITEM: u8 = 14;
    pub const NPC_CAST: u8 = 15;
    pub const OBJECT_COMMAND: u8 = 16;
    pub const OBJECT_COMMAND2: u8 = 17;
    pub const OBJECT_USE_ITEM: u8 = 18;
    pub const OBJECT_CAST: u8 = 19;
    pub const BOUNDARY_COMMAND: u8 = 20;
    pub const BOUNDARY_COMMAND2: u8 = 21;
    pub const BOUNDARY_USE_ITEM: u8 = 22;
    pub const GROUND_USE_ITEM: u8 = 23;
    pub const GROUND_CAST: u8 = 24;
    pub const LAND_CAST: u8 = 25;
    pub const SELF_CAST: u8 = 26;
    pub const ITEM_CAST: u8 = 27;
    pub const ITEM_USE_ITEM: u8 = 28;
    pub const ITEM_COMMAND: u8 = 29;
    pub const ITEM_DROP: u8 = 30;
    pub const EQUIP: u8 = 31;
    pub const UNEQUIP: u8 = 32;
    pub const REMOVE_WORN: u8 = 33;
    pub const PRAYER_ON: u8 = 34;
    pub const PRAYER_OFF: u8 = 35;
    pub const BANK_CLOSE: u8 = 36;
    pub const BANK_WITHDRAW: u8 = 37;
    pub const BANK_DEPOSIT: u8 = 38;
    pub const BANK_DEPOSIT_INVENTORY: u8 = 39;
    pub const BANK_DEPOSIT_WORN: u8 = 40;
    pub const BANK_WEAR: u8 = 41;
    pub const BANK_DEPOSIT_WORN_ITEM: u8 = 42;
    pub const BANK_SAVE_PRESET: u8 = 43;
    pub const BANK_LOAD_PRESET: u8 = 44;
    pub const BANK_CERT_MODE: u8 = 45;
    pub const BANK_NOTE_MODE: u8 = 46;
    pub const ITEM_MOVE: u8 = 47;
    pub const CANCEL_BATCH: u8 = 48;
    pub const BANK_PIN: u8 = 49;
    pub const AUCTION: u8 = 50;
    pub const SHOP_CLOSE: u8 = 51;
    pub const SHOP_BUY: u8 = 52;
    pub const SHOP_SELL: u8 = 53;
    pub const PLAYER_ATTACK: u8 = 54;
    pub const PLAYER_FOLLOW: u8 = 55;
    pub const PLAYER_USE_ITEM: u8 = 56;
    pub const PLAYER_CAST: u8 = 57;
    pub const TRADE_REQUEST: u8 = 58;
    pub const TRADE_ACCEPT: u8 = 59;
    pub const TRADE_CONFIRM: u8 = 60;
    pub const TRADE_DECLINE: u8 = 61;
    pub const TRADE_OFFER: u8 = 62;
    pub const DUEL_REQUEST: u8 = 63;
    pub const DUEL_RULES: u8 = 64;
    pub const DUEL_OFFER: u8 = 65;
    pub const DUEL_ACCEPT: u8 = 66;
    pub const DUEL_CONFIRM: u8 = 67;
    pub const DUEL_DECLINE: u8 = 68;
    pub const CHAT: u8 = 69;
    pub const COMMAND: u8 = 70;
    pub const PRIVATE_MESSAGE: u8 = 71;
    pub const FRIEND_ADD: u8 = 72;
    pub const FRIEND_REMOVE: u8 = 73;
    pub const IGNORE_ADD: u8 = 74;
    pub const IGNORE_REMOVE: u8 = 75;
    pub const IGNORE_ADD_DELAYED: u8 = 76;
    pub const PRIVACY: u8 = 77;
    pub const GAME_SETTING: u8 = 78;
    pub const APPEARANCE: u8 = 79;
    pub const SKIP_TUTORIAL: u8 = 80;
    pub const LEAVE_BLACK_HOLE: u8 = 81;

    /// The most items an offer or a stake carries: its count is a byte the server reads signed.
    pub const MOST_OFFERED: usize = 127;

    pub fn kind(&self) -> u8 {
        match self {
            Command::Heartbeat => Self::HEARTBEAT,
            Command::Walk { .. } => Self::WALK,
            Command::Logout => Self::LOGOUT,
            Command::Take { .. } => Self::TAKE,
            Command::WalkToEntity { .. } => Self::WALK_TO_ENTITY,
            Command::ConfirmLogout => Self::CONFIRM_LOGOUT,
            Command::Answer { .. } => Self::ANSWER,
            Command::CombatStyle { .. } => Self::COMBAT_STYLE,
            Command::SleepWord { .. } => Self::SLEEP_WORD,
            Command::NpcTalk { .. } => Self::NPC_TALK,
            Command::NpcCommand { .. } => Self::NPC_COMMAND,
            Command::NpcCommand2 { .. } => Self::NPC_COMMAND2,
            Command::NpcAttack { .. } => Self::NPC_ATTACK,
            Command::NpcUseItem { .. } => Self::NPC_USE_ITEM,
            Command::NpcCast { .. } => Self::NPC_CAST,
            Command::ObjectCommand { .. } => Self::OBJECT_COMMAND,
            Command::ObjectCommand2 { .. } => Self::OBJECT_COMMAND2,
            Command::ObjectUseItem { .. } => Self::OBJECT_USE_ITEM,
            Command::ObjectCast { .. } => Self::OBJECT_CAST,
            Command::BoundaryCommand { .. } => Self::BOUNDARY_COMMAND,
            Command::BoundaryCommand2 { .. } => Self::BOUNDARY_COMMAND2,
            Command::BoundaryUseItem { .. } => Self::BOUNDARY_USE_ITEM,
            Command::GroundUseItem { .. } => Self::GROUND_USE_ITEM,
            Command::GroundCast { .. } => Self::GROUND_CAST,
            Command::LandCast { .. } => Self::LAND_CAST,
            Command::SelfCast { .. } => Self::SELF_CAST,
            Command::ItemCast { .. } => Self::ITEM_CAST,
            Command::ItemUseItem { .. } => Self::ITEM_USE_ITEM,
            Command::ItemCommand { .. } => Self::ITEM_COMMAND,
            Command::ItemDrop { .. } => Self::ITEM_DROP,
            Command::Equip { .. } => Self::EQUIP,
            Command::Unequip { .. } => Self::UNEQUIP,
            Command::RemoveWorn { .. } => Self::REMOVE_WORN,
            Command::PrayerOn { .. } => Self::PRAYER_ON,
            Command::PrayerOff { .. } => Self::PRAYER_OFF,
            Command::BankClose => Self::BANK_CLOSE,
            Command::BankWithdraw { .. } => Self::BANK_WITHDRAW,
            Command::BankDeposit { .. } => Self::BANK_DEPOSIT,
            Command::BankDepositInventory => Self::BANK_DEPOSIT_INVENTORY,
            Command::BankDepositWorn => Self::BANK_DEPOSIT_WORN,
            Command::BankWear { .. } => Self::BANK_WEAR,
            Command::BankDepositWornItem { .. } => Self::BANK_DEPOSIT_WORN_ITEM,
            Command::BankSavePreset { .. } => Self::BANK_SAVE_PRESET,
            Command::BankLoadPreset { .. } => Self::BANK_LOAD_PRESET,
            Command::BankCertMode { .. } => Self::BANK_CERT_MODE,
            Command::BankNoteMode { .. } => Self::BANK_NOTE_MODE,
            Command::ItemMove { .. } => Self::ITEM_MOVE,
            Command::CancelBatch => Self::CANCEL_BATCH,
            Command::BankPin { .. } => Self::BANK_PIN,
            Command::Auction(_) => Self::AUCTION,
            Command::ShopClose => Self::SHOP_CLOSE,
            Command::ShopBuy { .. } => Self::SHOP_BUY,
            Command::ShopSell { .. } => Self::SHOP_SELL,
            Command::PlayerAttack { .. } => Self::PLAYER_ATTACK,
            Command::PlayerFollow { .. } => Self::PLAYER_FOLLOW,
            Command::PlayerUseItem { .. } => Self::PLAYER_USE_ITEM,
            Command::PlayerCast { .. } => Self::PLAYER_CAST,
            Command::TradeRequest { .. } => Self::TRADE_REQUEST,
            Command::TradeAccept => Self::TRADE_ACCEPT,
            Command::TradeConfirm => Self::TRADE_CONFIRM,
            Command::TradeDecline => Self::TRADE_DECLINE,
            Command::TradeOffer(_) => Self::TRADE_OFFER,
            Command::DuelRequest { .. } => Self::DUEL_REQUEST,
            Command::DuelRules { .. } => Self::DUEL_RULES,
            Command::DuelOffer(_) => Self::DUEL_OFFER,
            Command::DuelAccept => Self::DUEL_ACCEPT,
            Command::DuelConfirm => Self::DUEL_CONFIRM,
            Command::DuelDecline => Self::DUEL_DECLINE,
            Command::Chat { .. } => Self::CHAT,
            Command::ChatCommand { .. } => Self::COMMAND,
            Command::PrivateMessage { .. } => Self::PRIVATE_MESSAGE,
            Command::FriendAdd { .. } => Self::FRIEND_ADD,
            Command::FriendRemove { .. } => Self::FRIEND_REMOVE,
            Command::IgnoreAdd { .. } => Self::IGNORE_ADD,
            Command::IgnoreRemove { .. } => Self::IGNORE_REMOVE,
            Command::IgnoreAddDelayed { .. } => Self::IGNORE_ADD_DELAYED,
            Command::Privacy { .. } => Self::PRIVACY,
            Command::GameSetting { .. } => Self::GAME_SETTING,
            Command::Appearance(_) => Self::APPEARANCE,
            Command::SkipTutorial => Self::SKIP_TUTORIAL,
            Command::LeaveBlackHole => Self::LEAVE_BLACK_HOLE,
        }
    }

    /// Its kind and its fields. Panics on what the server would refuse as no client's: a walk of more than 255 steps,
    /// an offer of more than 127 items, a name or a line holding a newline (or a zero, in a removed friend's or
    /// ignore's name and a sleep word).
    pub fn write(&self, o: &mut Out) {
        o.u8(self.kind());
        let walk = |o: &mut Out, x: u16, y: u16, steps: &[(i8, i8)]| {
            assert!(steps.len() <= u8::MAX as usize, "a walk of {} steps", steps.len());
            o.u16(x).u16(y).u8(steps.len() as u8);
            for &(dx, dy) in steps {
                o.u8(dx as u8).u8(dy as u8);
            }
        };
        let offer = |o: &mut Out, items: &[Offered]| {
            assert!(items.len() <= Self::MOST_OFFERED, "an offer of {} items", items.len());
            o.u8(items.len() as u8);
            for i in items {
                o.u16(i.item).u32(i.amount).u8(i.noted as u8);
            }
        };
        match self {
            Command::Heartbeat
            | Command::Logout
            | Command::ConfirmLogout
            | Command::BankClose
            | Command::BankDepositInventory
            | Command::BankDepositWorn
            | Command::CancelBatch
            | Command::ShopClose
            | Command::TradeAccept
            | Command::TradeConfirm
            | Command::TradeDecline
            | Command::DuelAccept
            | Command::DuelConfirm
            | Command::DuelDecline
            | Command::SkipTutorial
            | Command::LeaveBlackHole => {}
            Command::Walk { x, y, steps } | Command::WalkToEntity { x, y, steps } => walk(o, *x, *y, steps),
            Command::Take { x, y, item } => {
                o.u16(*x).u16(*y).u16(*item);
            }
            Command::Answer { option: v }
            | Command::CombatStyle { style: v }
            | Command::RemoveWorn { slot: v }
            | Command::PrayerOn { prayer: v }
            | Command::PrayerOff { prayer: v }
            | Command::BankDepositWornItem { slot: v } => {
                o.u8(*v);
            }
            Command::SleepWord { word: s } | Command::FriendRemove { name: s } | Command::IgnoreRemove { name: s } => {
                assert!(!s.contains(['\n', '\0']), "a name or word {s:?}");
                o.str(s);
            }
            Command::NpcTalk { npc: v }
            | Command::NpcCommand { npc: v }
            | Command::NpcCommand2 { npc: v }
            | Command::NpcAttack { npc: v }
            | Command::SelfCast { spell: v }
            | Command::Equip { slot: v }
            | Command::Unequip { slot: v }
            | Command::BankWear { index: v }
            | Command::BankSavePreset { preset: v }
            | Command::BankLoadPreset { preset: v }
            | Command::PlayerAttack { player: v }
            | Command::PlayerFollow { player: v }
            | Command::TradeRequest { player: v }
            | Command::DuelRequest { player: v } => {
                o.u16(*v);
            }
            Command::NpcUseItem { npc: a, slot: b }
            | Command::NpcCast { spell: a, npc: b }
            | Command::ObjectCommand { x: a, y: b }
            | Command::ObjectCommand2 { x: a, y: b }
            | Command::ItemCast { spell: a, slot: b }
            | Command::ItemUseItem { on: a, using: b }
            | Command::PlayerUseItem { player: a, slot: b }
            | Command::PlayerCast { spell: a, player: b } => {
                o.u16(*a).u16(*b);
            }
            Command::ObjectUseItem { x: a, y: b, slot: c }
            | Command::ObjectCast { spell: a, x: b, y: c }
            | Command::LandCast { spell: a, x: b, y: c } => {
                o.u16(*a).u16(*b).u16(*c);
            }
            Command::BoundaryCommand { x, y, dir } | Command::BoundaryCommand2 { x, y, dir } => {
                o.u16(*x).u16(*y).u8(*dir);
            }
            Command::BoundaryUseItem { x, y, dir, item } => {
                o.u16(*x).u16(*y).u8(*dir);
                item.write(o);
            }
            Command::GroundUseItem { x: a, y: b, slot: c, item: d }
            | Command::GroundCast { spell: a, x: b, y: c, item: d } => {
                o.u16(*a).u16(*b).u16(*c).u16(*d);
            }
            Command::ItemCommand { item, amount, command } => {
                let (slot, worn) = item.fields();
                o.u16(slot).u32(*amount).u16(worn).u8(*command);
            }
            Command::ItemDrop { item, amount } => {
                let (slot, worn) = item.fields();
                o.u16(slot).u32(*amount).u16(worn);
            }
            Command::BankWithdraw { item, amount, noted } => {
                o.u16(*item).u32(*amount).u8(*noted as u8);
            }
            Command::BankDeposit { item, amount } => {
                o.u16(*item).u32(*amount);
            }
            Command::BankCertMode { on } | Command::BankNoteMode { on } => {
                o.u8(*on as u8);
            }
            Command::ItemMove { how, from, to } => {
                o.u8(*how as u8).u32(*from).u32(*to);
            }
            Command::BankPin { pin } => {
                // A cancel is the value 1, with the client's own text after it.
                let p = pin.as_deref().unwrap_or("cancel");
                assert!(!p.contains('\n'), "a PIN {p:?}");
                o.u8(pin.is_none() as u8).str(p);
            }
            Command::Auction(a) => {
                let (action, f) = match *a {
                    Auction::Buy { auction, amount } => (0, [auction, amount, 0]),
                    Auction::Create { item, amount, price } => (1, [item, amount, price]),
                    Auction::Cancel { auction } => (2, [auction, 0, 0]),
                    Auction::Refresh => (3, [0; 3]),
                    Auction::Close => (4, [0; 3]),
                };
                o.u8(action).u32(f[0]).u32(f[1]).u32(f[2]);
            }
            Command::ShopBuy { item, stock, amount } | Command::ShopSell { item, stock, amount } => {
                o.u16(*item).u16(*stock).u16(*amount);
            }
            Command::TradeOffer(items) | Command::DuelOffer(items) => offer(o, items),
            Command::DuelRules { no_retreat, no_magic, no_prayer, no_weapons } => {
                o.u8(*no_retreat as u8).u8(*no_magic as u8).u8(*no_prayer as u8).u8(*no_weapons as u8);
            }
            Command::Chat { text: s }
            | Command::ChatCommand { line: s }
            | Command::FriendAdd { name: s }
            | Command::IgnoreAdd { name: s }
            | Command::IgnoreAddDelayed { name: s } => {
                assert!(!s.contains('\n') || matches!(self, Command::Chat { .. }), "a name or line {s:?}");
                o.str(s);
            }
            Command::PrivateMessage { name, text } => {
                assert!(!name.contains('\n'), "a name {name:?}");
                o.str(name).str(text);
            }
            Command::Privacy { chat, private, trade, duel } => {
                o.u8(*chat).u8(*private).u8(*trade).u8(*duel);
            }
            Command::GameSetting { index, value } => {
                o.u8(*index).u8(*value);
            }
            Command::Appearance(b) => {
                o.bytes(b);
            }
        }
    }

    /// The walk over `tiles`, the bot standing next to the first: a step at the first, at each tile the walk turns on
    /// and at its last, each straight or diagonal from the one before, as the server walks toward each in turn. `None` for no
    /// tiles, or a walk that strays more than 127 tiles from its first step.
    pub fn walk(tiles: &[(u16, u16)]) -> Option<Command> {
        let corner = |i: usize| {
            i + 1 == tiles.len() || {
                let d = |a: (u16, u16), b: (u16, u16)| {
                    ((b.0 as i32 - a.0 as i32).signum(), (b.1 as i32 - a.1 as i32).signum())
                };
                i == 0 || d(tiles[i - 1], tiles[i]) != d(tiles[i], tiles[i + 1])
            }
        };
        let mut corners = (0..tiles.len()).filter(|&i| corner(i)).map(|i| tiles[i]);
        let (x, y) = corners.next()?;
        let mut steps = Vec::new();
        for (cx, cy) in corners {
            let dx = i8::try_from(cx as i32 - x as i32).ok()?;
            let dy = i8::try_from(cy as i32 - y as i32).ok()?;
            steps.push((dx, dy));
        }
        Some(Command::Walk { x, y, steps })
    }
}

impl Item {
    /// The slot and the worn item's id the command carries.
    fn fields(self) -> (u16, u16) {
        match self {
            Item::Slot(s) => (s, 0),
            Item::Worn(id) => (0xffff, id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::frames::Commands;

    /// One of each command, in kind order: the vector `every-command`, which the server's HostedDecoderTest reads into
    /// the records it expects of each.
    pub fn every() -> Vec<Command> {
        let offered =
            vec![Offered { item: 10, amount: 1000, noted: false }, Offered { item: 546, amount: 3, noted: true }];
        vec![
            Command::Heartbeat,
            Command::Walk { x: 122, y: 647, steps: vec![(3, 0), (5, -2)] },
            Command::Logout,
            Command::Take { x: 130, y: 650, item: 10 },
            Command::WalkToEntity { x: 125, y: 650, steps: vec![(-1, 1)] },
            Command::ConfirmLogout,
            Command::Answer { option: 2 },
            Command::CombatStyle { style: 3 },
            Command::SleepWord { word: "wool".into() },
            Command::NpcTalk { npc: 17 },
            Command::NpcCommand { npc: 18 },
            Command::NpcCommand2 { npc: 19 },
            Command::NpcAttack { npc: 300 },
            Command::NpcUseItem { npc: 21, slot: 4 },
            Command::NpcCast { spell: 1, npc: 22 },
            Command::ObjectCommand { x: 131, y: 651 },
            Command::ObjectCommand2 { x: 132, y: 652 },
            Command::ObjectUseItem { x: 133, y: 653, slot: 5 },
            Command::ObjectCast { spell: 16, x: 134, y: 654 },
            Command::BoundaryCommand { x: 135, y: 655, dir: 1 },
            Command::BoundaryCommand2 { x: 136, y: 656, dir: 0 },
            Command::BoundaryUseItem { x: 137, y: 657, dir: 1, item: Item::Worn(1277) },
            Command::GroundUseItem { x: 138, y: 658, slot: 6, item: 14 },
            Command::GroundCast { spell: 16, x: 139, y: 659, item: 15 },
            Command::LandCast { spell: 47, x: 140, y: 660 },
            Command::SelfCast { spell: 12 },
            Command::ItemCast { spell: 21, slot: 7 },
            Command::ItemUseItem { on: 8, using: 9 },
            Command::ItemCommand { item: Item::Slot(2), amount: 1, command: 1 },
            Command::ItemDrop { item: Item::Worn(1277), amount: 1 },
            Command::Equip { slot: 3 },
            Command::Unequip { slot: 4 },
            Command::RemoveWorn { slot: 5 },
            Command::PrayerOn { prayer: 6 },
            Command::PrayerOff { prayer: 7 },
            Command::BankClose,
            Command::BankWithdraw { item: 10, amount: 70000, noted: true },
            Command::BankDeposit { item: 546, amount: 28 },
            Command::BankDepositInventory,
            Command::BankDepositWorn,
            Command::BankWear { index: 9 },
            Command::BankDepositWornItem { slot: 4 },
            Command::BankSavePreset { preset: 0 },
            Command::BankLoadPreset { preset: 1 },
            Command::BankCertMode { on: true },
            Command::BankNoteMode { on: false },
            Command::ItemMove { how: Move::InventorySwap, from: 3, to: 11 },
            Command::CancelBatch,
            Command::BankPin { pin: Some("1234".into()) },
            Command::Auction(Auction::Create { item: 10, amount: 500, price: 9000 }),
            Command::ShopClose,
            Command::ShopBuy { item: 135, stock: 4, amount: 1 },
            Command::ShopSell { item: 136, stock: 0, amount: 2 },
            Command::PlayerAttack { player: 40 },
            Command::PlayerFollow { player: 41 },
            Command::PlayerUseItem { player: 42, slot: 1 },
            Command::PlayerCast { spell: 1, player: 43 },
            Command::TradeRequest { player: 44 },
            Command::TradeAccept,
            Command::TradeConfirm,
            Command::TradeDecline,
            Command::TradeOffer(offered.clone()),
            Command::DuelRequest { player: 45 },
            Command::DuelRules { no_retreat: true, no_magic: false, no_prayer: true, no_weapons: false },
            Command::DuelOffer(offered),
            Command::DuelAccept,
            Command::DuelConfirm,
            Command::DuelDecline,
            Command::Chat { text: "Hello \u{e9}".into() },
            Command::ChatCommand { line: "onlinelist".into() },
            Command::PrivateMessage { name: "Zo\u{eb}".into(), text: "hi".into() },
            Command::FriendAdd { name: "Ann".into() },
            Command::FriendRemove { name: "Ann".into() },
            Command::IgnoreAdd { name: "Bob".into() },
            Command::IgnoreRemove { name: "Bob".into() },
            Command::IgnoreAddDelayed { name: "Cy".into() },
            Command::Privacy { chat: 1, private: 0, trade: 1, duel: 0 },
            Command::GameSetting { index: 2, value: 1 },
            Command::Appearance([2, 5, 1, 2, 8, 14, 0, 2, 0, 1]),
            Command::SkipTutorial,
            Command::LeaveBlackHole,
        ]
    }

    #[test]
    fn every_command_is_the_vector_in_kind_order() {
        let every = every();
        let kinds: Vec<u8> = every.iter().map(Command::kind).collect();
        assert_eq!(kinds, (1..=Command::LEAVE_BLACK_HOLE).collect::<Vec<_>>(), "one of each kind, in order");
        let mut c = Commands::new(3, 1);
        for cmd in &every {
            c.command(7, cmd);
        }
        let got = c.take().expect("a frame").encode();
        let hex: String = got.iter().map(|b| format!("{b:02x}")).collect();
        let want = include_str!("../../../../server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt")
            .lines()
            .find_map(|l| l.strip_prefix("every-command\t"))
            .unwrap_or_else(|| panic!("no vector every-command; this side writes {hex}"));
        assert_eq!(hex, want);
    }

    #[test]
    fn a_worn_item_is_slot_minus_one_and_its_id() {
        let mut o = Out::default();
        Command::ItemDrop { item: Item::Worn(1277), amount: 1000 }.write(&mut o);
        assert_eq!(o.0, [Command::ITEM_DROP, 0xff, 0xff, 0, 0, 0x03, 0xe8, 0x04, 0xfd]);
        let mut o = Out::default();
        Command::ItemCommand { item: Item::Slot(2), amount: 1, command: 0 }.write(&mut o);
        assert_eq!(o.0, [Command::ITEM_COMMAND, 0, 2, 0, 0, 0, 1, 0, 0, 0]);
    }

    #[test]
    #[should_panic(expected = "a name or line")]
    fn a_name_with_a_newline_is_no_clients() {
        Command::FriendAdd { name: "a\nb".into() }.write(&mut Out::default());
    }
}
