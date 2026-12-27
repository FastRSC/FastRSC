//! What a bot's client sends, typed, and what it has open.

/// What a bot's client sends, as the world reads it.
#[derive(Clone, Debug, PartialEq)]
pub enum Packet {
    Walk {
        x: u16,
        y: u16,
    },
    /// A scenery's, a boundary's or an NPC's command: its first (1) or its second (2).
    Scenery {
        x: u16,
        y: u16,
        op: u8,
    },
    Wall {
        x: u16,
        y: u16,
        dir: u8,
        op: u8,
    },
    NpcCommand {
        npc: u16,
        op: u8,
    },
    Talk {
        npc: u16,
    },
    Attack {
        npc: u16,
    },
    Take {
        x: u16,
        y: u16,
        id: u16,
    },
    /// The command of the pack's slot's item, or of the worn one's in the equipment tab (`worn`).
    ItemCommand {
        slot: u8,
        worn: bool,
        command: u8,
    },
    Equip {
        slot: u8,
    },
    /// The pack's slot's item taken off, or the equipment tab's slot's (`worn`).
    Unequip {
        slot: u8,
        worn: bool,
    },
    Drop {
        slot: u8,
        worn: bool,
    },
    Answer {
        option: u8,
    },
    /// The pack's slot's item, or the worn one's, used on a thing.
    Use {
        slot: u8,
        worn: bool,
        on: On,
    },
    /// A spell cast on the bot itself, or on the scenery at (x, y).
    Cast {
        spell: u16,
        on: Option<(u16, u16)>,
    },
    SleepWord,
    Withdraw {
        item: u16,
        amount: u32,
    },
    Deposit {
        item: u16,
        amount: u32,
    },
    Buy {
        item: u16,
        amount: u32,
    },
    Sell {
        item: u16,
        amount: u32,
    },
    /// The equipment tab's slot's item into the open bank, or with none every worn item.
    DepositWorn {
        slot: Option<u8>,
    },
    /// The open bank's item worn, into the equipment tab.
    EquipFromBank {
        item: u16,
    },
    CloseBank,
    CloseShop,
    /// A trade asked of the player, by server index, or the answer to theirs.
    TradeRequest {
        player: u16,
    },
    /// The open trade's offer of the item set to `amount`; `stackable` its def's.
    Offer {
        item: u16,
        amount: u32,
        stackable: bool,
    },
    /// The open trade's screen accepted: its offer, or its confirm.
    AcceptTrade,
    DeclineTrade,
    PrivateMessage {
        name: String,
        text: String,
    },
    Logout,
    /// A `bot.packet` call's command: sent as it is, with no walk before it.
    Raw(crate::link::Command),
    Idle,
    Stop,
}

impl Packet {
    /// Its kind's name, as the lab's trace shows what a run sent.
    pub fn kind(&self) -> &'static str {
        match self {
            Packet::Walk { .. } => "walk",
            Packet::Scenery { .. } => "scenery",
            Packet::Wall { .. } => "wall",
            Packet::NpcCommand { .. } => "npcCommand",
            Packet::Talk { .. } => "talkTo",
            Packet::Attack { .. } => "attack",
            Packet::Take { .. } => "take",
            Packet::ItemCommand { worn: false, .. } => "itemCommand",
            Packet::ItemCommand { worn: true, .. } => "wornCommand",
            Packet::Equip { .. } => "equip",
            Packet::Unequip { worn: false, .. } => "unequip",
            Packet::Unequip { worn: true, .. } => "remove",
            Packet::Drop { worn: false, .. } => "drop",
            Packet::Drop { worn: true, .. } => "dropWorn",
            Packet::Answer { .. } => "answer",
            Packet::Use { worn: false, .. } => "use",
            Packet::Use { worn: true, .. } => "useWorn",
            Packet::Cast { .. } => "cast",
            Packet::SleepWord => "sleepWord",
            Packet::Withdraw { .. } => "withdraw",
            Packet::Deposit { .. } => "deposit",
            Packet::Buy { .. } => "buy",
            Packet::Sell { .. } => "sell",
            Packet::DepositWorn { .. } => "depositWorn",
            Packet::EquipFromBank { .. } => "equipFromBank",
            Packet::CloseBank => "closeBank",
            Packet::CloseShop => "closeShop",
            Packet::TradeRequest { .. } => "trade",
            Packet::Offer { .. } => "offer",
            Packet::AcceptTrade => "acceptTrade",
            Packet::DeclineTrade => "declineTrade",
            Packet::PrivateMessage { .. } => "privateMessage",
            Packet::Logout => "logout",
            Packet::Raw(_) => "packet",
            Packet::Idle => "idle",
            Packet::Stop => "stop",
        }
    }
}

/// What an item is used on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Wall {
        x: u16,
        y: u16,
        dir: u8,
    },
    Scenery {
        x: u16,
        y: u16,
    },
    Npc(u16),
    /// The pack's slot's item.
    Slot(u8),
    /// The ground item of this id on the tile.
    Ground {
        x: u16,
        y: u16,
        id: u16,
    },
    /// A player, by server index.
    Player(u16),
}

/// What a bot's client has open: a banker's or a shopkeeper's menu (the shopkeeper's NPC id), the bank, a shop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Open {
    Nothing,
    BankMenu,
    ShopMenu(u16),
    Bank,
    Shop(u16),
}
