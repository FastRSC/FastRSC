//! The names a script may use besides its own, as the lab's `lang/api.ts` lists them: the facts of `bot` and of what it
//! sees, the commands, `Math`'s functions and the comparisons the host tests.

macro_rules! names {
    ($(#[$m:meta])* $ty:ident { $($v:ident = $s:literal,)* }) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        #[repr(u8)]
        pub enum $ty { $($v,)* }

        impl $ty {
            pub const ALL: &[$ty] = &[$($ty::$v,)*];

            pub fn as_str(self) -> &'static str {
                match self { $($ty::$v => $s,)* }
            }

            pub fn of(s: &str) -> Option<$ty> {
                match s { $($s => Some($ty::$v),)* _ => None }
            }
        }
    };
}

names! {
    /// A fact: of `bot` (`bot.x`, `bot.count(items)`), or of a thing seen or a slot (`tree.x`), or a list's or text's.
    Name {
        Now = "now",
        Realm = "realm",
        Sleeping = "sleeping",
        X = "x",
        Y = "y",
        CombatLevel = "combatLevel",
        Fatigue = "fatigue",
        InCombat = "inCombat",
        Walking = "walking",
        Batching = "batching",
        Deaths = "deaths",
        MovedAt = "movedAt",
        TickMs = "tickMs",
        IdleTimeOut = "idleTimeOut",
        IdleInFights = "idleInFights",
        Inventory = "inventory",
        FreeSlots = "freeSlots",
        Scenery = "scenery",
        Npcs = "npcs",
        Players = "players",
        GroundItems = "groundItems",
        NearestPlayer = "nearestPlayer",
        Menu = "menu",
        BankOpen = "bankOpen",
        ShopOpen = "shopOpen",
        Level = "level",
        MaxLevel = "maxLevel",
        Item = "item",
        Count = "count",
        Wearing = "wearing",
        Reachable = "reachable",
        NearestScenery = "nearestScenery",
        NearestNpc = "nearestNpc",
        NearestGroundItem = "nearestGroundItem",
        SceneryAt = "sceneryAt",
        WallsAt = "wallsAt",
        Banked = "banked",
        ShopStock = "shopStock",
        ShopPrice = "shopPrice",
        Distance = "distance",
        Def = "def",
        Id = "id",
        Name = "name",
        Commands = "commands",
        HitsPercent = "hitsPercent",
        Amount = "amount",
        Worn = "worn",
        Length = "length",
        At = "at",
        Includes = "includes",
        IndexOf = "indexOf",
        Opponent = "opponent",
        PlayerOpponent = "playerOpponent",
        CombatRounds = "combatRounds",
        CombatStyle = "combatStyle",
        Messages = "messages",
        Walls = "walls",
        Prayer = "prayer",
        Blocked = "blocked",
        NearestWall = "nearestWall",
        HeardAt = "heardAt",
        Stackable = "stackable",
        Members = "members",
        Wearable = "wearable",
        Value = "value",
        Heals = "heals",
        WieldLevel = "wieldLevel",
        WieldSkill = "wieldSkill",
        Gives = "gives",
        Level2 = "level2",
        Gives2 = "gives2",
        MaxHit = "maxHit",
        Attack = "attack",
        Strength = "strength",
        Defense = "defense",
        Hits = "hits",
        Sees = "sees",
        Width = "width",
        Height = "height",
        Kind = "kind",
        Target = "target",
        Command = "command",
        Npc = "npc",
        On = "on",
        Option = "option",
        Route = "route",
        Tiles = "tiles",
        Door = "door",
        Spell = "spell",
        SeenBy = "seenBy",
        IdleLogoutAt = "idleLogoutAt",
        IsAfter = "isAfter",
        IsBefore = "isBefore",
        Is = "is",
        After = "after",
        Before = "before",
        CpuRemaining = "cpu.remaining",
        CpuUsed = "cpu.used",
        Has = "has",
        Get = "get",
        Size = "size",
        Keys = "keys",
        Values = "values",
        Entries = "entries",
        Push = "push",
        Pop = "pop",
        Shift = "shift",
        Unshift = "unshift",
        Splice = "splice",
        Sort = "sort",
        Reverse = "reverse",
        Add = "add",
        Put = "set",
        Delete = "delete",
        Clear = "clear",
        Memory = "memory",
        WorldMemory = "worldMemory",
        UserMemory = "userMemory",
        Done = "done",
        Ok = "ok",
        GetAndSet = "getAndSet",
        CompareAndSet = "compareAndSet",
        GetAndIncrement = "getAndIncrement",
        IncrementAndGet = "incrementAndGet",
        GetAndAdd = "getAndAdd",
        SetIfAbsent = "setIfAbsent",
        Index = "index",
        Player = "player",
        NpcsAt = "npcsAt",
        PlayersAt = "playersAt",
        GroundItemsAt = "groundItemsAt",
        PrivateMessages = "privateMessages",
        TradeRequests = "tradeRequests",
        TradeWindow = "tradeWindow",
        AskedAt = "askedAt",
        Screen = "screen",
        Theirs = "theirs",
        Ours = "ours",
        Accepted = "accepted",
        TheyAccepted = "theyAccepted",
        Text = "text",
        Xp = "xp",
        QuestStage = "questStage",
        QuestPoints = "questPoints",
        EquipmentStat = "equipmentStat",
        Kills = "kills",
        FreeTileBeside = "freeTileBeside",
    }
}

names! {
    /// A command, `idle()` or one of bot's (`bot.walk(x, y)`): each makes a packet, sent when the tick returns it.
    Command {
        Walk = "walk",
        Interact = "interact",
        TalkTo = "talkTo",
        Attack = "attack",
        Take = "take",
        ItemCommand = "itemCommand",
        Equip = "equip",
        Unequip = "unequip",
        Drop = "drop",
        DepositWorn = "depositWorn",
        EquipFromBank = "equipFromBank",
        Answer = "answer",
        Withdraw = "withdraw",
        Deposit = "deposit",
        CloseBank = "closeBank",
        Buy = "buy",
        Sell = "sell",
        CloseShop = "closeShop",
        Logout = "logout",
        Idle = "idle",
        Stop = "stop",
        Use = "use",
        Cast = "cast",
        PrayerOn = "prayerOn",
        PrayerOff = "prayerOff",
        SetCombatStyle = "setCombatStyle",
        AnswerSleep = "answerSleep",
        TradeWith = "tradeWith",
        Offer = "offer",
        AcceptTrade = "acceptTrade",
        DeclineTrade = "declineTrade",
        PrivateMessage = "privateMessage",
        EnsureLoadout = "ensureLoadout",
        OpenBank = "openBank",
        OpenShop = "openShop",
        WalkTo = "walkTo",
        // `bot.packet.*`: each one of the link's commands (engine/src/link/command.rs), its fields the script's.
        PWalk = "packet.walk",
        PWalkToEntity = "packet.walkToEntity",
        PLogout = "packet.logout",
        PConfirmLogout = "packet.confirmLogout",
        PTake = "packet.take",
        PAnswer = "packet.answer",
        PCombatStyle = "packet.combatStyle",
        PSleepWord = "packet.sleepWord",
        PNpcTalk = "packet.npcTalk",
        PNpcCommand = "packet.npcCommand",
        PNpcCommand2 = "packet.npcCommand2",
        PNpcAttack = "packet.npcAttack",
        PNpcUseItem = "packet.npcUseItem",
        PNpcCast = "packet.npcCast",
        PObjectCommand = "packet.objectCommand",
        PObjectCommand2 = "packet.objectCommand2",
        PObjectUseItem = "packet.objectUseItem",
        PObjectCast = "packet.objectCast",
        PBoundaryCommand = "packet.boundaryCommand",
        PBoundaryCommand2 = "packet.boundaryCommand2",
        PBoundaryUseItem = "packet.boundaryUseItem",
        PGroundUseItem = "packet.groundUseItem",
        PGroundCast = "packet.groundCast",
        PLandCast = "packet.landCast",
        PSelfCast = "packet.selfCast",
        PItemCast = "packet.itemCast",
        PItemUseItem = "packet.itemUseItem",
        PItemCommand = "packet.itemCommand",
        PItemDrop = "packet.itemDrop",
        PEquip = "packet.equip",
        PUnequip = "packet.unequip",
        PRemoveWorn = "packet.removeWorn",
        PPrayerOn = "packet.prayerOn",
        PPrayerOff = "packet.prayerOff",
        PBankClose = "packet.bankClose",
        PBankWithdraw = "packet.bankWithdraw",
        PBankDeposit = "packet.bankDeposit",
        PBankDepositInventory = "packet.bankDepositInventory",
        PBankDepositWorn = "packet.bankDepositWorn",
        PBankWear = "packet.bankWear",
        PBankDepositWornItem = "packet.bankDepositWornItem",
        PBankSavePreset = "packet.bankSavePreset",
        PBankLoadPreset = "packet.bankLoadPreset",
        PBankCertMode = "packet.bankCertMode",
        PBankNoteMode = "packet.bankNoteMode",
        PItemMove = "packet.itemMove",
        PCancelBatch = "packet.cancelBatch",
        PBankPin = "packet.bankPin",
        PAuctionBuy = "packet.auctionBuy",
        PAuctionCreate = "packet.auctionCreate",
        PAuctionCancel = "packet.auctionCancel",
        PAuctionRefresh = "packet.auctionRefresh",
        PAuctionClose = "packet.auctionClose",
        PShopClose = "packet.shopClose",
        PShopBuy = "packet.shopBuy",
        PShopSell = "packet.shopSell",
        PPlayerAttack = "packet.playerAttack",
        PPlayerFollow = "packet.playerFollow",
        PPlayerUseItem = "packet.playerUseItem",
        PPlayerCast = "packet.playerCast",
        PTradeRequest = "packet.tradeRequest",
        PTradeAccept = "packet.tradeAccept",
        PTradeConfirm = "packet.tradeConfirm",
        PTradeDecline = "packet.tradeDecline",
        PTradeOffer = "packet.tradeOffer",
        PDuelRequest = "packet.duelRequest",
        PDuelRules = "packet.duelRules",
        PDuelOffer = "packet.duelOffer",
        PDuelAccept = "packet.duelAccept",
        PDuelConfirm = "packet.duelConfirm",
        PDuelDecline = "packet.duelDecline",
        PChat = "packet.chat",
        PCommand = "packet.command",
        PPrivateMessage = "packet.privateMessage",
        PFriendAdd = "packet.friendAdd",
        PFriendRemove = "packet.friendRemove",
        PIgnoreAdd = "packet.ignoreAdd",
        PIgnoreRemove = "packet.ignoreRemove",
        PIgnoreAddDelayed = "packet.ignoreAddDelayed",
        PPrivacy = "packet.privacy",
        PGameSetting = "packet.gameSetting",
        PAppearance = "packet.appearance",
        PSkipTutorial = "packet.skipTutorial",
        PLeaveBlackHole = "packet.leaveBlackHole",
    }
}

impl Command {
    /// It takes a script's object as its argument (`bot.ensureLoadout(loadout)`, `bot.openBank(Bank.DRAYNOR)`), which
    /// the host reads by its fields.
    pub fn takes_objects(self) -> bool {
        matches!(self, Command::EnsureLoadout | Command::OpenBank)
    }
}

impl Command {
    /// A `bot.packet.*` call: one client packet, its fields the script's, sent as it is.
    pub fn is_packet(self) -> bool {
        self as u8 >= Command::PWalk as u8
    }

    /// A `bot.packet.*` call whose packet only Kimchi's client sends: its equipment tab's, its own bank's (presets,
    /// modes, moves, the PIN), its batches' and its auction house's.
    pub fn kimchi_only(self) -> bool {
        matches!(
            self,
            Command::PRemoveWorn
                | Command::PBankDepositInventory
                | Command::PBankDepositWorn
                | Command::PBankWear
                | Command::PBankDepositWornItem
                | Command::PBankSavePreset
                | Command::PBankLoadPreset
                | Command::PBankCertMode
                | Command::PBankNoteMode
                | Command::PItemMove
                | Command::PCancelBatch
                | Command::PBankPin
                | Command::PAuctionBuy
                | Command::PAuctionCreate
                | Command::PAuctionCancel
                | Command::PAuctionRefresh
                | Command::PAuctionClose
        )
    }

    /// A `bot.packet.*` call's command's bytes as the link writes it (docs/hosted-engine.md §4: its kind and fields),
    /// its lists and texts empty and a PIN given; 0 for any other command. The engine's tests hold it to the writer.
    pub fn packet_bytes(self) -> u32 {
        use Command::*;
        match self {
            PLogout
            | PConfirmLogout
            | PBankClose
            | PBankDepositInventory
            | PBankDepositWorn
            | PCancelBatch
            | PShopClose
            | PTradeAccept
            | PTradeConfirm
            | PTradeDecline
            | PDuelAccept
            | PDuelConfirm
            | PDuelDecline
            | PSkipTutorial
            | PLeaveBlackHole => 1,
            PAnswer | PCombatStyle | PRemoveWorn | PPrayerOn | PPrayerOff | PBankDepositWornItem | PBankCertMode
            | PBankNoteMode | PTradeOffer | PDuelOffer => 2,
            PNpcTalk | PNpcCommand | PNpcCommand2 | PNpcAttack | PSelfCast | PEquip | PUnequip | PBankWear
            | PBankSavePreset | PBankLoadPreset | PPlayerAttack | PPlayerFollow | PTradeRequest | PDuelRequest
            | PSleepWord | PChat | PCommand | PFriendAdd | PFriendRemove | PIgnoreAdd | PIgnoreRemove
            | PIgnoreAddDelayed | PGameSetting => 3,
            PNpcUseItem | PNpcCast | PObjectCommand | PObjectCommand2 | PItemCast | PItemUseItem | PPlayerUseItem
            | PPlayerCast | PPrivateMessage | PDuelRules | PPrivacy => 5,
            PWalk | PWalkToEntity | PBoundaryCommand | PBoundaryCommand2 => 6,
            PTake | PObjectUseItem | PObjectCast | PLandCast | PBankDeposit | PShopBuy | PShopSell => 7,
            PBankWithdraw | PBankPin => 8,
            PGroundUseItem | PGroundCast | PItemDrop => 9,
            PBoundaryUseItem | PItemCommand | PItemMove => 10,
            PAppearance => 11,
            PAuctionBuy | PAuctionCreate | PAuctionCancel | PAuctionRefresh | PAuctionClose => 14,
            _ => 0,
        }
    }

    /// A `bot.packet.*` call's name after `packet.`; None for any other command.
    pub fn packet_name(self) -> Option<&'static str> {
        self.as_str().strip_prefix(PACKET_PREFIX)
    }
}

/// What a `bot.packet.*` call's command is named, before its own name.
pub const PACKET_PREFIX: &str = "packet.";

names! {
    /// `Math`'s functions, and the language's own the compiler writes as one: `list(items)`, `new Set(items)`,
    /// `new Map(pairs)`, `Object`'s and `Array.isArray`.
    MathFn {
        Min = "min",
        Max = "max",
        Abs = "abs",
        Floor = "floor",
        Ceil = "ceil",
        Round = "round",
        Sqrt = "sqrt",
        List = "list",
        Set = "Set",
        Map = "Map",
        ObjectKeys = "Object.keys",
        ObjectValues = "Object.values",
        ObjectEntries = "Object.entries",
        ObjectAssign = "Object.assign",
        IsArray = "Array.isArray",
    }
}

names! {
    /// A comparison of a fact with a number, as the host tests it.
    CompareOp {
        Lt = "<",
        Le = "<=",
        Gt = ">",
        Ge = ">=",
        Eq = "==",
        Ne = "!=",
    }
}

impl CompareOp {
    /// The same test with its sides swapped: `5 < bot.x` is `bot.x > 5`.
    pub fn flip(self) -> CompareOp {
        match self {
            CompareOp::Lt => CompareOp::Gt,
            CompareOp::Le => CompareOp::Ge,
            CompareOp::Gt => CompareOp::Lt,
            CompareOp::Ge => CompareOp::Le,
            op => op,
        }
    }

    pub fn test(self, a: f64, b: f64) -> bool {
        match self {
            CompareOp::Lt => a < b,
            CompareOp::Le => a <= b,
            CompareOp::Gt => a > b,
            CompareOp::Ge => a >= b,
            CompareOp::Eq => a == b,
            CompareOp::Ne => a != b,
        }
    }
}

/// The kinds of def, by the number a def value carries (lang/api.ts's DEF_KINDS).
pub const DEF_KINDS: [&str; 6] = ["item", "npc", "scenery", "wall", "prayer", "spell"];

/// A kind of def's number; None for no kind.
pub fn def_kind(name: &str) -> Option<u8> {
    DEF_KINDS.iter().position(|k| *k == name).map(|k| k as u8)
}

/// The script's entry point, run every tick.
pub const MAIN: &str = "onTick";

/// The most commands one tick may send, idle aside: a whole pack deposited and another withdrawn, with room to spare.
/// The bank's deposits and withdrawals are handled as they come, every packet queued handled each tick
/// (BankHandler.java:53-90, Player.java:2473-2536), within the world's `packet_limit` (250 a tick). The engine holds a
/// seat's commands to this too, the walks and clicks a command's walk sends counted with it, and to `SENT_WINDOW`.
pub const MAX_COMMANDS: usize = 64;

/// The most commands a seat sends in any `WINDOW_TICKS` ticks running, its heartbeat and its walks counted. The world
/// holds no seat to the packet filter's rate (D-hosted-engine); the engine holds each to this instead, under what the
/// filter lets a socket send, `max_packets_per_second` (200 on both realms), which closes a connection past it and bans
/// its host (RSCPacketFilter.java:363-370): any second holds two ticks' commands at 640 ms a tick, and a third's sent
/// late.
pub const SENT_WINDOW: usize = 150;
pub const WINDOW_TICKS: usize = 3;

/// The longest walk a `bot.packet` walk sends: its first step and 25 more, as the client sends at most
/// (mudclient.java:17577).
pub const PACKET_STEPS: usize = 25;
/// The longest line a `bot.packet` call sends (a chat line, a command, a private message), in characters: the client's
/// chat input's.
pub const PACKET_LINE: usize = 80;
/// The longest name a `bot.packet` call sends, in characters: an account's.
pub const PACKET_NAME: usize = 12;
/// The longest sleep word, in characters.
pub const PACKET_WORD: usize = 20;
/// The most items a trade offer holds (the trade window's slots), and a duel stake.
pub const PACKET_TRADE_ITEMS: usize = 12;
pub const PACKET_DUEL_ITEMS: usize = 8;

/// A `bot.packet` call's command, a byte of it as the link writes it: made, checked and written. `command_cost` holds
/// its bytes with its lists and texts empty (`Command::packet_bytes`); the host charges the rest, a walk's steps, a
/// text's UTF-8 bytes and an offer's items.
pub const PACKET_BYTE: u32 = STEP / 4;

/// A walk's step as the link writes it (`i8 dx, i8 dy`), a text's byte, an offered item (`u16 item, u32 amount, u8
/// noted`).
pub const PACKET_STEP_BYTES: u32 = 2;
pub const PACKET_OFFER_BYTES: u32 = 7;

/// The most calls running at once, onTick aside.
pub const MAX_CALLS: u32 = 64;

/// The stack a thread loading programs and running bots' ticks is given: at least twice what the deepest program's
/// load and tick take (tests/stack.rs), 5.4 MiB built for release, 48.6 MiB unoptimised.
pub const TICK_STACK: usize = if cfg!(debug_assertions) { 128 << 20 } else { 16 << 20 };

// The work a tick takes is counted in units, a unit a CPU: a millionth of a full bucket (`BUCKET`), priced against one
// core of the reference machine, the production host as calibrated, where a CPU is about 0.336 ns (docs/bot-lang-work.md
// has what each charge was measured at). The prices stay what they are on any machine: the same count in the lab and on
// a host and on every machine, never a time. A faster host may make some things cheaper, the budget kept. A script reads
// the units as they are (`bot.cpu`), and the lab shows them so, whole. The lab's TypeScript reads these from the engine (`costs_json`, its
// wasm's `costs`), and the script type files' cost lines are written from them (tests/docs.rs).

/// A step: a node evaluated, a statement run or a loop gone round once, about 14 ns. Until each is measured on its
/// own, the other prices are counted in steps: an item made or gone through costs one.
pub const STEP: u32 = 42;

/// What a logged-in bot earns each tick, in units: 125,000 CPU, some 42 µs of the reference machine's core a tick.
pub const EARN: u32 = 125_000;

/// The most a bot's bucket holds, in units: 8 ticks' earnings, 1,000,000 CPU.
pub const BUCKET: u32 = 8 * EARN;

/// The most work one tick may take, in units: a full bucket.
pub const BUDGET: u32 = 8 * EARN;

/// What the first host call a bot's tick makes costs beside its own price, once a tick: the bot's state and the tables
/// its first answers read, found cold in the caches after the other bots' turns, some 4 us of the reference machine's
/// core past what the calls cost warm (a light tick's first answers in the ruler's fleet of 2,000 bots, at the median).
/// A tick that asks the game nothing pays none.
pub const TICK_FEE: u32 = 300 * STEP;

/// The fault of a tick past `BUDGET`, as the lab's page words it: its 8 shares are 8 ticks' earnings.
pub const RUNAWAY: &str = "More than 8 shares of work in one tick: a loop that never ends?";

/// The most work one tick may take of a bot with no bucket, the self-hosted engine's (docs/self-hosted-bots.md §4.2), in
/// a world whose tick is `tick_ms`: one and a half of its ticks of the reference machine's core (an `EARN` is 42 µs),
/// 645 ms on Kimchi's 430 ms tick and 960 ms on Radium's 640, `BUDGET` at least and u32's most (some 1.44 s, a tick of
/// 962 ms). Its user's machine pays for its work, so only a run that never ends is stopped.
pub fn unbudgeted(tick_ms: u32) -> u32 {
    let units = u64::from(tick_ms) * 1500 * u64::from(EARN) / 42;
    units.clamp(u64::from(BUDGET), u64::from(u32::MAX)) as u32
}

/// The fault of a tick past `unbudgeted`'s.
pub const RUNAWAY_UNBUDGETED: &str = "Out of CPU: a loop that never ends?";

/// A new route's flat price, in units: 500,000 CPU, whatever it plans (the walker's `step::PLAN_PRICE` in its own units,
/// `NEAREST_WORK_NUM` over `NEAREST_WORK_DEN` a unit, as the ruler's tests check).
pub const ROUTE_PLAN: u32 = 8_000 * NEAREST_WORK_NUM / NEAREST_WORK_DEN;

/// Text written, compared or measured: a `STEP` per this many UTF-16 units of it (a shift).
pub const TEXT_SHIFT: u32 = 5;

/// Text searched (`includes`, `indexOf`): a `STEP` per this many UTF-16 units of the text, and of what it seeks twice
/// over (a shift).
pub const SEARCH_SHIFT: u32 = 3;

/// A text's method (`length`, `includes`, `indexOf`), beside its node's `STEP` and what its length costs.
pub const TEXT_METHOD: u32 = STEP;

/// A list scanned (`includes`, `indexOf`): a `STEP` per this many items (a shift), and per item a text sought adds a
/// `STEP` per 8 of its UTF-16 units. Any other item made or gone through (copied by a spread, written, kept, flattened,
/// its commands collected, named), nested ones too, costs a `STEP`; the host's, `ARG_ITEM` and `ANSWER_ITEM`.
pub const SCAN_SHIFT: u32 = 2;

/// A list, Set or Map as it becomes kept between ticks, beside its items: its home and its count.
pub const KEEP_LIST: u32 = 7 * STEP;

/// An object moved into a store, beside `KEEP_LIST`: given its id there, saved as a record of its own, and its record
/// taken off once the store lets it go.
pub const STORE_OBJECT: u32 = 22 * STEP;

/// An object a value of an object moved into a store, beside its `STEP`: saved as the other's id there.
pub const STORE_REF: u32 = 3 * STEP;

/// A text made in the tick put in a list by `push` or `unshift`, beside its `STEP`.
pub const TEXT_ITEM: u32 = 3 * STEP / 2;

/// An object of another graph (a store's, another bot's) held by a place of a bot's: the bot counted among its holders.
pub const HOLD: u32 = 6 * STEP;

/// `bot.memory` or `bot.worldMemory` read, beside its node: its store's root, as the object it is.
pub const MEMORY: u32 = 4 * STEP;

/// A key of an object without a shape gone through in JavaScript's order (`Object.keys`), beside its `STEP`: looked
/// at for a whole number.
pub const KEY_ORDER: u32 = 2 * STEP;

/// A Set's or Map's entry made (`new Set`, `new Map`), beside its key's text, at twice `TEXT_SHIFT`'s rate (hashed, then
/// compared): its key hashed, its place in the index found, the key and its value placed.
pub const ENTRY: u32 = 2 * STEP;

/// A key looked up in a Set or a Map (`has`, `get`), beside its node and its text (as `ENTRY`'s): hashed, and found in
/// the index in steps that do not grow with the entries.
pub const FIND: u32 = 3 * STEP;

/// A thing's or a def's `kind` read at run time (`npc.kind`, sets.rs `def_kind`), beside its node: the runtime's own
/// answer, no fact asked. Without it a tick of `kind` compared with a text, of the things in view and the inventory,
/// ran 1.00 of its charge at its worst on the reference machine (bot-lang-rs/ruler/probes p-kinds).
pub const KIND: u32 = STEP;

/// An item of a list sorted by `sort`, a pass of its merge over it, beside the item's `STEP` and its text's cost a
/// pass: read, compared and put down. At `STEP` a tick of sorts of 1,024 numbers in a merge's worst order ran 0.16 of
/// its charge on the reference machine (benches/nodes.rs, bot-lang-rs/ruler/probes p-list-sort).
pub const SORT_ITEM: u32 = STEP / 4;

/// An item of a list reversed by `reverse`, beside its node: moved in place. At `STEP` a tick of reverses of a kept
/// list of 1,024 numbers ran 0.02 of its charge on the reference machine (benches/nodes.rs, bot-lang-rs/ruler/probes
/// p-list-reverse).
pub const REVERSE_ITEM: u32 = STEP / 8;

/// A Map's entry as a list, `[key, value]` (`for…of`, `entries()`, a spread): made.
pub const PAIR: u32 = 3 * STEP;

/// A change to a list, Set or Map made before the tick: what undoing the tick would take back, journalled. At
/// `5 * STEP / 2` a tick of a kept Set of 1,024 entries deleted down and packed ran 0.98 of its charge on the reference
/// machine (benches/nodes.rs).
pub const KEPT_CHANGE: u32 = 3 * STEP;

/// `bot.memory`'s objects at most, a bot's, as `MAX_KEPT` counts a variable's: apart from the variables', and without
/// its root's record (`OBJ_BYTES`), so that an empty store takes nothing.
pub const MAX_MEMORY: u32 = 64 << 10;

/// `bot.worldMemory`'s objects at most, a user's on one world, as `MAX_MEMORY` counts them; `bot.userMemory`, a user's
/// on all, each key's bytes and its value's as saved (mem.rs).
pub const MAX_SHARED: u32 = 64 << 10;

/// One value of `bot.userMemory` at most, as saved.
pub const MAX_SHARED_VALUE: u32 = 16 << 10;

/// The requests of `bot.userMemory` one tick may make.
pub const MAX_REQUESTS: u32 = 64;

/// A value copied into shared memory: a `STEP`, one a value it holds (itself too), `COPY_OBJECT` an object, and one
/// per 2^COPY_SHIFT bytes of it as saved.
pub const COPY_SHIFT: u32 = 4;
pub const COPY_OBJECT: u32 = 16 * STEP;

/// An item of an object copied into a store (`bot.memory.k = bot.worldMemory.k`), beside `COPY_OBJECT`: read, and
/// written to the copy.
pub const COPY_ITEM: u32 = 3 * STEP / 2;

/// A value copied out of shared memory, or out of another bot's, is made anew: a `STEP`, `READ_VALUE` a value it
/// holds, `READ_TEXT` more a text, `READ_OBJECT` an object, and a `STEP` per 2^COPY_SHIFT bytes of it as saved.
pub const READ_VALUE: u32 = 2 * STEP;
pub const READ_TEXT: u32 = 4 * STEP;
pub const READ_OBJECT: u32 = 12 * STEP;

/// A key added to a Set or set in a Map (`add`, `set`), beside its node and its key's text: as `ENTRY`, and the change
/// kept to undo.
pub const PUT: u32 = 5 * STEP;

/// An object's field named in the code, read or set where it has it, beside its node: found by the object's shape
/// (shape.rs), as a list's item by its index.
pub const FIELD: u32 = STEP;

/// An object's field named in the code set where it has it, beside its node: found as `FIELD`, and set as a list's
/// item.
pub const FIELD_SET: u32 = 2 * STEP;

/// An object's field added by its shape (shape.rs), beside its node: the shape found, or made, and the field put last.
/// Made, as the shapes a script makes are found by none other's objects, it costs half as much again. At `8 * STEP` a
/// tick of fields added, a shape made each, ran 0.96 of its charge on the reference machine (benches/nodes.rs).
pub const FIELD_ADD: u32 = 17 * STEP / 2;

/// The most fields an object of a shape has (shape.rs).
pub const MAX_SHAPED: usize = 32;

/// A place of a Set's or Map's index made again, as `add` or `set` finds it full: gone through, its key hashed again.
pub const REHASH: u32 = 4 * STEP;

/// A Set or Map of a store cleared, saved again whole, beside a `STEP` a `ITEM_BYTES` of what it held.
pub const RESAVE: u32 = 12 * STEP;

/// A list of a store changed, saved, at its first change in a tick: its changes gone through and written as one edit
/// of its record, beside `SAVE_ITEM` an item.
pub const SAVE_LIST: u32 = 10 * STEP;

/// An item of a list of a store added, taken off or written, saved: its change replayed, the item written as it is
/// once the tick is over, and the list's saved edits folded into its record once they take as much.
pub const SAVE_ITEM: u32 = 8 * STEP;

/// An entry of a Set, Map or object of a store set or deleted, saved: beside its key's and value's texts.
pub const SAVE_ENTRY: u32 = 14 * STEP;

/// A value written into a memory (a field, an entry, a list's item; one moved or copied in): a `STEP` per this many
/// bytes of what its store's next save writes of it (a shift), the bytes `mem::slot_bytes` counts, charged before the
/// write, whether the value was in the store already or not. A text is written whole in each save that writes it; an
/// object of the store, as its id. A record saved again whole is charged by `RESAVE`'s bytes. The price is the work
/// those bytes cost after the run, uncharged there: encoded into the save, applied to the store's image and streamed to
/// the world (bot-lang-rs/ruler/probes p-memory-bytes, 210 KB saved a tick, ran 0.68 to 0.91 ns a byte on a shared box,
/// 2.0 to 2.7 units at the reference's 0.336 ns, against 2.6 charged).
pub const SAVE_SHIFT: u32 = 4;

/// A request of `bot.userMemory`, sent at the tick's end and done at the user's, beside copying its values in.
pub const REQUEST: u32 = 22 * STEP;

/// What a Set's or Map's index counts as made or kept, a slot of it: there are two slots or more an entry.
pub const SLOT_BYTES: u32 = 8;

/// An item of a list handed to the host, nested ones too: checked as the realm's (`Host::lacks`), then read. At
/// `2 * STEP` a tick of `bot.count` of a list of 200 defs asked again ran 0.98 of its charge at its worst on the
/// reference machine (bot-lang-rs/ruler/probes p-ask-again-list), each item written into the question and compared.
pub const ARG_ITEM: u32 = 9 * STEP / 4;

/// A list made by a list's brackets (`[a, b]`), beside its items: the heap's room for it, and its record.
pub const LIST: u32 = 6 * STEP;

/// An item of a list the host answers: found, made and dropped. Its costliest is a list answered again in the run
/// (`ASK_AGAIN`), made anew item by item: `playersAt` of a tile 64 players stand on, asked again all tick (bot-lang-rs/
/// ruler/probes p-players-again), ran 0.99 of its charge on the mean at 2 × `STEP` and 1.13 at its worst.
pub const ANSWER_ITEM: u32 = 3 * STEP;

/// A number written that is not a whole number below 2^53: its digits are the float formatter's.
pub const FRACTION: u32 = 40 * STEP;

/// A whole number below 2^53 written: its digits.
pub const DIGITS: u32 = 2 * STEP;

/// `bot.setStatus` or `bot.log` called, beside its node and its values' nodes: its status or entry begun in the
/// bot's pending notes, and its end compared with the bot's at the tick's end (run.rs `Notes`).
pub const NOTE: u32 = 2 * STEP;

/// A value of a status or a log entry written into the pending notes: a number, a flag or a def as it is, a text cut
/// to `NOTE_TEXT` UTF-16 units, a list or an object as a template shows it (charged as a template is besides).
pub const NOTE_HOLE: u32 = 3 * STEP / 2;

/// A log entry put in the bot's ring of `LOG_ENTRIES` at the tick's end, beside `NOTE`.
pub const LOG_ENTRY: u32 = 2 * STEP;

/// A status's lines, at most.
pub const NOTE_LINES: usize = 8;

/// The values of a status (all its lines) or a log entry, at most: the compiler refuses more.
pub const NOTE_HOLES: usize = 32;

/// A text value of a status or a log entry, at most, in UTF-16 units: a longer one is cut, ending in "…".
pub const NOTE_TEXT: usize = 80;

/// A status's bytes as written (run.rs `Notes`), at most: its texts cut shorter where it would be past it.
pub const NOTE_BYTES: usize = 1_536;

/// A log entry's bytes as written, at most.
pub const LOG_BYTES: usize = 384;

/// The log entries a bot keeps, its last.
pub const LOG_ENTRIES: usize = 50;

/// The longest text, in UTF-16 units.
pub const MAX_TEXT: usize = 65_536;

/// The longest list.
pub const MAX_LIST: usize = 16_384;

/// The deepest lists nest.
pub const MAX_DEPTH: u8 = 64;

/// The values a page reads of one at most: lists that hold each other, or one list many times, are
/// written out whole, and past this undefined.
pub const MAX_PUT: u32 = 1 << 16;

/// The most a tick may make, in bytes as `made` counts them: a list's item 16, a text's UTF-16 unit 3, a command 128
/// and its text.
pub const MAX_MADE: u32 = 4 << 20;

/// The most a bot may keep between ticks, in its top-level variables and the objects they reach, in bytes as `made`
/// counts them.
pub const MAX_KEPT: u32 = 64 << 10;

/// The longest fault message, and the longest value the trace writes in words, in UTF-16 units.
pub const MAX_MESSAGE: usize = 1_000;

/// The longest text handed to the host, alone or as a list's item, in UTF-16 units.
pub const MAX_HOST_TEXT: usize = 256;

/// `%` of two numbers beside its node: the division's remainder takes a step of its own for each bit of the
/// exponents between them, some 8 ns at none and 30 at 53 on the reference machine's library.
pub const REM: u32 = 4 * STEP;

/// `%` of two numbers whose exponents lie more than `REM_NEAR_BITS` apart, in place of `REM`: the largest number by 3
/// some 70 ns on the reference machine, by the smallest normal or a subnormal one half as much again, the most
/// (bot-lang-rs/ruler/probes p-rem-far).
pub const REM_FAR: u32 = 9 * STEP;
pub const REM_NEAR_BITS: i32 = 53;

/// What `a % b` costs beside its node: `REM`, or `REM_FAR` where the exponents of `a` and `b` lie more than
/// `REM_NEAR_BITS` apart, a subnormal's its own; a zero, an infinity or NaN among them `REM`.
pub fn rem_cost(a: f64, b: f64) -> u32 {
    fn exponent(x: f64) -> i32 {
        let bits = x.abs().to_bits();
        let e = (bits >> 52) as i32;
        // A subnormal's is that of its leading bit: 2^(-1023 - k) for k leading zeros of its 52-bit mantissa.
        if e == 0 { -((bits << 12 | 1 << 11).leading_zeros() as i32) } else { e }
    }
    if !a.is_finite() || !b.is_finite() || a == 0.0 || b == 0.0 {
        return REM;
    }
    if exponent(a) - exponent(b) > REM_NEAR_BITS { REM_FAR } else { REM }
}

/// What a list's item counts as made.
pub const ITEM_BYTES: u32 = 16;

/// What a text's UTF-16 unit counts as made.
pub const UNIT_BYTES: u32 = 3;

/// What a command counts as made, its text aside.
pub const COMMAND_BYTES: u32 = 128;

/// What a list, Set or Map kept counts beside its items, for its own record: so that what `MAX_KEPT` and a store's
/// bound count is within four times what the bot holds, however small its objects (an empty one's record is some
/// 256 bytes).
pub const OBJ_BYTES: u32 = 64;

/// An answer of the host's beyond its node and what this names: asking it and the host's looking up of the bot's own
/// state, a thing's or a def's. Every fact, of the bot, a thing or a def, alone or compared with a number, and a def
/// looked up, costs it. A tick of the bot's facts, flags and numbers, ran 1.05 of its charge at its worst at
/// `4 * STEP` on the reference machine (bot-lang-rs/ruler/probes p-facts).
pub const FACT: u32 = 5 * STEP;

/// A test of facts (`Host::testing`, `Host::tested`): what the host is told of its facts and what it came to.
pub const TEST: u32 = 2 * STEP;

/// The work a fact of the host's takes beyond its node, in units, at the most a view can make it take: what the
/// host must answer within. `FACT` and, for a fact named, more. A list it answers costs its items besides
/// (`ANSWER_ITEM` each), and the host may charge what a planner spent or what it read (`Cx::charge`): of the view's
/// tables, `VIEW_CELL` a cell and `VIEW_ITEM` a thing.
pub fn host_cost(name: Name) -> u32 {
    FACT + match name {
        Name::Route => 20 * STEP,
        Name::NearestScenery | Name::NearestWall | Name::NearestNpc | Name::NearestGroundItem | Name::NearestPlayer => {
            NEAREST_AGAIN
        }
        Name::SeenBy => 20 * STEP,
        Name::Reachable => 20 * STEP,
        Name::FreeTileBeside => FREE_TILE,
        Name::Scenery | Name::Walls | Name::Npcs | Name::Players | Name::GroundItems => VIEW_LIST,
        Name::SceneryAt | Name::WallsAt | Name::NpcsAt | Name::PlayersAt | Name::GroundItemsAt => VIEW_AT,
        Name::HeardAt => HEARD_AT,
        Name::Messages | Name::PrivateMessages => 20 * STEP,
        // The quest's name found among the client's, sorted: some 70 ns at most of 64 quests, whatever is sought.
        Name::QuestStage => 8 * STEP,
        Name::Count
        | Name::Item
        | Name::Wearing
        | Name::Worn
        | Name::Inventory
        | Name::Banked
        | Name::ShopStock
        | Name::ShopPrice
        | Name::Menu
        | Name::TradeRequests
        | Name::Theirs
        | Name::Ours => 4 * STEP,
        _ => 0,
    }
}

// What the bot sees is read from its world's tables, built once a tick and shared by every bot in it: scenery and
// walls by each tile of their footprint and by 8-tile cell, ground items by tile and cell, NPCs by server index and
// cell, players by name and cell. A bot sees what the server keeps it updated of: scenery, walls and ground items in
// the 5 by 5 cells round its own; NPCs and players within 15 tiles, `dx² + dy² < 256`. Of those, what the server's
// own tests of the player show it (ViewUpdater): another's drop or loot only once 100 ticks have passed, never an
// item only its owner sees; no NPC hidden from the player (Ned's boat before he is hired, an invisible NPC), none past
// the 255 a view holds; no player hidden from it or teleporting this tick. A list of them reads the cells by y then x,
// both rising, and each cell in its own order: things by their tile, the same way (a wall's direction next, a ground
// item's id), NPCs by index, players by name.

/// A list of what the bot sees (`bot.scenery()`, `bot.npcs()`, …), beside the cells and things it reads.
pub const VIEW_LIST: u32 = 2 * STEP;

/// A tile, an NPC's index or a player's name looked up in the view's tables (`bot.sceneryAt`, `bot.npc`, …), beside
/// the things it reads there. `bot.npc` and `bot.player` share their names with members of other things (a route
/// step's `npc`), whose cost is their node: the host charges theirs (`Cx::charge`).
pub const VIEW_AT: u32 = 8 * STEP;

/// `bot.freeTileBeside`, beside `FACT` and the NPCs it reads (`VIEW_ITEM` each): the bot's tile's steps on the static
/// map, and each of the 8 tested against the bodies round it. A tick of them among the most NPCs of a realm whose NPCs
/// block ran 0.73 of its charge at its worst at `4 * STEP` on the reference machine (bot-lang-rs/ruler/probes
/// p-free-tile, its first ask each tick fresh and the rest asked again).
pub const FREE_TILE: u32 = 2 * STEP;

/// A cell of the view's tables read.
pub const VIEW_CELL: u32 = STEP;

/// A thing read from the view's tables and tested: whether the bot sees it, and against the call's filters.
pub const VIEW_ITEM: u32 = STEP;

/// A player of `bot.players` tested against one of its filters given, beside `VIEW_ITEM`: its combat level, distance,
/// skull, fight, Wilderness level, health bar, user, whether it may be attacked, its component of the map, or a line
/// of fire from or to a tile of the Wilderness, read from the realm's tables (bot-lang-rs/ruler/probes
/// p-players-*).
pub const PLAYER_TEST: u32 = STEP;

/// A player of `bot.players` tested against the friends list (`notFriends`), in place of `PLAYER_TEST`: a tick of
/// `bot.players` of every filter, line walks among them, ran 0.38 of its charge at `2 * STEP` (p-players-filters).
pub const PLAYER_FRIEND: u32 = STEP;

/// A player of `bot.players` tested against a list of names (`nameIn`, `nameNotIn`) of more than
/// `PLAYER_NAMES_SMALL` names, in place of `PLAYER_TEST`.
pub const PLAYER_NAMES_LARGE: u32 = 3 * STEP;
pub const PLAYER_NAMES_SMALL: usize = 256;

/// A name of a `bot.players` list of names, hashed as the server hashes it and sorted: two sets of 300 names a tick,
/// in the Wilderness, ran 1.16 of its charge at `3 * STEP` (p-players-cold).
pub const PLAYER_NAME: u32 = 5 * STEP;

/// A line of fire of `bot.players` (`canRange`, `canMage`, `canRangeMe`, `canMageMe`) walked from a tile outside the
/// Wilderness, in place of `PLAYER_TEST`: a step a tile, 5 at most (p-players-filters and p-players-ring, 0.38 of
/// their charge at `5 * STEP`).
pub const PLAYER_LINE_WALK: u32 = 3 * STEP;

/// A player of `bot.players` sorted by distance (p-players-filters, 0.38 of its charge at `2 * STEP`).
pub const PLAYER_SORTED: u32 = STEP;

/// A `nearest*` asked again in the tick, beside `FACT`: the question made of its arguments and hashed, found among
/// the tick's answers (the host's `ASKS_KEPT`, the last of them the most to pass) and its answer handed back. A tick
/// of such calls of a def alone with a command of `MAX_HOST_TEXT` characters, the most one takes, ran 0.93 of its
/// charge at its worst on the reference machine; a def of a list given beside it is `ARG_ITEM`'s, which covers it.
pub const NEAREST_AGAIN: u32 = 11 * STEP;

/// A fact asked again in the run, beside `FACT`, where it is less than the fact's `host_cost`: the question written
/// of its arguments and hashed, looked for in the slots its hash leads to among the run's (asks.rs) and compared, its
/// answer made anew (its list's items `ANSWER_ITEM` each besides, its arguments' `ARG_ITEM`), no call made. The
/// costliest the probes found is `nearestNpc` asked again of a def and a command of `MAX_HOST_TEXT` characters
/// (bot-lang-rs/ruler/probes p-near-again): `NEAREST_AGAIN` together with `FACT`.
pub const ASK_AGAIN: u32 = NEAREST_AGAIN - FACT;

/// Whether a fact's question is kept by the run's asks (asks.rs), and so answered again for `again_cost` when asked
/// again in the run, and asked again by the skip gate when what its answer was read from changed: every fact of the
/// host's but `bot.route`, whose steps buy plans and which keeps its own (`ROUTES_KEPT`), and `bot.now`, the
/// runtime's to mark.
pub fn asked_again(name: Name) -> bool {
    !matches!(name, Name::Route | Name::Now)
}

/// A text of a fact asked again, an argument written into its question and compared or an answer made anew, beside
/// its `host_cost`: `bot.level(s)` asked again of a name made in the tick runs some 30 ns past a charge without it
/// (bot-lang-rs/ruler/probes p-facts-text), and 1.01 of its charge at `3 * STEP`, `FACT` 4 steps. A fixed set's name
/// (sets.rs: `bot.level("Hits")`, `bot.realm`) is its id there, priced as a number: `AGAIN_ARG` an argument, nothing
/// an answer (p-facts-textcmp, p-facts-num).
pub const AGAIN_TEXT: u32 = 5 * STEP;

/// An argument of a fact asked again that is no text, written into its question and compared, beside its
/// `host_cost`: `npc.sees(x, y)` asked again runs 1.05 of a charge without it (bot-lang-rs/ruler/probes
/// p-sees-cached), and 1.03 at `STEP` an argument where each of 18 NPCs in view is asked again of its own tile
/// (p-sees-own on radium), 1.00 at `2 * STEP`.
pub const AGAIN_ARG: u32 = 3 * STEP;

/// A fact asked again in the run, beside its `host_cost` and its arguments' and answer's `extra`: its question found
/// among the run's asks and the host told of it (`Host::again`). Without it a tick of `bot.realm` and
/// `bot.combatStyle` compared with a text, asked again, ran 0.95 of its charge at its worst on the reference machine
/// (bot-lang-rs/ruler/probes p-facts-textcmp), and of the players' names in view asked again 0.91 (p-again-names).
pub const AGAIN: u32 = STEP;

/// What a fact asked again in the run costs beside its node, in place of its `host_cost`: its `host_cost`, `AGAIN`
/// and `extra` (`AGAIN_TEXT` a text of its arguments and answer, `AGAIN_ARG` another argument), those two no more
/// than what the fact asked of the host costs beside its `host_cost` (`ask_cost`, of a thing's fact where `member`),
/// and in all `ASK_AGAIN` beside `FACT` at most. So a fact asked again never costs more than asked of the host: it
/// does the same work up to its answer, which it makes anew where the host would have looked it up.
pub fn again_cost(name: Name, extra: u32, member: bool) -> u32 {
    (host_cost(name) + (AGAIN + extra).min(ask_cost(name, member) - host_cost(name))).min(FACT + ASK_AGAIN)
}

/// A thing's fact (a handle's member, or one the host compares) asked of the host, beside its `host_cost`: the
/// question looked for among the run's asks, the thing found in the view's tables and what its answer was read from
/// noted. Asked of the host, a member of the things in view ran some 110 to 150 ns (bot-lang-rs/ruler/probes
/// p-members-x, p-members-npc and p-members-player against p-members-kept, whose each is asked again); asked again,
/// some 60 ns, which its fact's cost covers.
pub const MEMBER_ASK: u32 = 7 * STEP;

/// A bot's fact asked of the host, one the run's asks keep (`asked_again`), beside its `host_cost`: its question
/// written and looked for among the run's asks, the host's answer, what it was read from noted. Asked of the host
/// all tick, its question unkept as the run's asks were full, `bot.blocked(x, y)` ran 1.09 of a charge without it
/// (bot-lang-rs/ruler/probes p-fresh-num), and `bot.level("Hits")` 1.43 (p-fresh-text, its skill's name a text then,
/// not the id it is now).
pub const BOT_ASK: u32 = 4 * STEP;

/// What a fact asked of the host costs beside its node: its `host_cost`, and `MEMBER_ASK` more where it is a thing's
/// (`member`), `BOT_ASK` where it is the bot's and its question is kept (`asked_again`).
pub fn ask_cost(name: Name, member: bool) -> u32 {
    host_cost(name)
        + if member {
            MEMBER_ASK
        } else if asked_again(name) {
            BOT_ASK
        } else {
            0
        }
}

/// A `nearest*` not asked again in the tick, beside its `host_cost`, which the host charges (`Cx::charge`, value.ts's
/// `Meter`): its own work beside the cells and things it reads and the walker's search, and the tables it reads found
/// cold, as a bot's first search of a kind in its tick finds them: up to 6 us past the search's work on the reference
/// machine (the ruler's first answers of each kind, `probes/first.py`), the work charged its cold time.
pub const NEAREST_FRESH: u32 = 260 * STEP;

/// `bot.heardAt`, its ask beside what the host charges (`Cx::charge`): `HEARD_FRESH` for a text not among the last
/// `HEARD_TEXTS` asked of the seat's lines, lowercased and its search made then; and `HEARD_LINE` for each of the
/// lines it looks through, those heard since the text was last asked, all of them for a new one, `HEARD_SCAN` for each
/// `1 << TEXT_SHIFT` bytes of them (the engine's heard.rs).
pub const HEARD_AT: u32 = 6 * STEP;
pub const HEARD_FRESH: u32 = 14 * STEP;
pub const HEARD_LINE: u32 = STEP / 8;
pub const HEARD_SCAN: u32 = STEP / 2;
pub const HEARD_TEXTS: usize = 16;

/// `bot.seenBy`'s groups (`[{npcIds, npcs, range}, …]`), the most a call takes: each group's options are three of
/// its arguments.
pub const SEEN_BY_GROUPS: u32 = 8;

/// `bot.ensureLoadout`'s work beyond its cost, which the host charges (`Cx::charge`): each band read and checked,
/// each item it names (a name looked up as `byName`), each bank listed, each item of the pack, the worn and the
/// bank's open read, and each command it makes; and a route's, as `bot.route` charges it, on the way to the bank.
/// `bot.openBank` charges `LOADOUT_BANK` for each bank listed and the route's, and both `VIEW_ITEM` for each NPC in view
/// when they look for a banker.
pub const LOADOUT_BAND: u32 = 6 * STEP;
pub const LOADOUT_REF: u32 = 5 * STEP;
pub const LOADOUT_BANK: u32 = 4 * STEP;
pub const LOADOUT_ITEM: u32 = 2 * STEP;
pub const LOADOUT_PACKET: u32 = 76 * STEP;

/// The work a command takes beyond its node, in units: finding its target, making its packet and the words of why,
/// at the most its arguments can make it take. A `bot.packet` call's is `bot.logout()`'s and `PACKET_BYTE` a byte of
/// its command, its lists and texts empty; the host charges the rest of its bytes.
pub fn command_cost(cmd: Command) -> u32 {
    STEP * match cmd {
        Command::Idle
        | Command::Stop
        | Command::CloseBank
        | Command::CloseShop
        | Command::Logout
        | Command::PrayerOn
        | Command::PrayerOff
        | Command::SetCombatStyle
        | Command::AnswerSleep
        | Command::AcceptTrade
        | Command::DeclineTrade => 20,
        Command::Use | Command::Attack | Command::Equip | Command::Unequip | Command::Cast | Command::TradeWith => 32,
        Command::Drop | Command::DepositWorn | Command::EquipFromBank | Command::PrivateMessage => 44,
        Command::Withdraw | Command::ItemCommand | Command::Interact => 64,
        Command::Deposit | Command::Buy | Command::Sell | Command::Offer => 76,
        Command::TalkTo => 80,
        Command::Take => 104,
        Command::Walk => 106,
        Command::Answer => 360,
        // Beside what the host charges for the loadout's bands, the pack, the bank and the route (`LOADOUT_*`).
        Command::EnsureLoadout => 120,
        // Beside what the host charges for the banks listed, the NPCs looked through and the route.
        Command::OpenBank => 60,
        // As `bot.talkTo`, beside the keeper's `nearestNpc`, which the host charges as that call.
        Command::OpenShop => 80,
        // Beside the route's step, which the host charges as `bot.route`'s, and each packet it sends.
        Command::WalkTo => 20,
        c if c.is_packet() => return 20 * STEP + PACKET_BYTE * c.packet_bytes(),
        _ => 20,
    }
}

/// `bot.seenBy`'s work beyond its cost, which the host charges (`Cx::charge`): the view's cells and NPCs it reads
/// (`VIEW_CELL`, `VIEW_ITEM`); `SIGHT_TEST` for each NPC in view and group of options tested, and for each tile and
/// NPC that passed them, tested for range; and this more for each sight walk from an NPC within range
/// (`sight::seen_by`). `npc.sees` charges this and `SIGHT_TEST` for its walk, beside its fact's cost.
pub const SIGHT_WALK: u32 = 3 * STEP;

/// `bot.seenBy`'s test of an NPC in view against a group of options, and of a tile against an NPC's range.
pub const SIGHT_TEST: u32 = STEP;

/// `bot.route`'s work beyond its cost when the host steps a navigator toward the tile, which it charges
/// (`Cx::charge`, `route_step_units`): the step's own part, with the near walk's work on top. The tile asked again in
/// the tick, a stretch followed and a kept "no route" cost `host_cost` alone; a new plan comes off the bot's budget at
/// its flat price (the lab's game/cpu.ts), the call's cost with it, and nothing else.
pub const ROUTE_STEP: u32 = 480 * STEP;

/// About the most walker work a `bot.route` step that plans nothing does (`walk_local_work`'s delta: its near walk's
/// window search and the tiles' ends it reads), some 1,100 window tiles' worth at 8 of the walker's units a tile on a
/// host's world of either realm, over the walker's adversarial drives, in units: what the docs tell. A step's charge
/// is held so the call comes to `ROUTE_PLAN` at most, whatever it takes.
pub const ROUTE_STEP_WORK: u32 = 8_800 * NEAREST_WORK_NUM / NEAREST_WORK_DEN;

/// The node a host call is, as the runtime counts each step (run.rs): with the fact's `host_cost`, a call's own cost.
pub const CALL_NODE: u32 = STEP;

/// What the host charges a `bot.route` call that stepped its navigator and planned nothing, beside its cost:
/// `ROUTE_STEP` and the walker's work in the step (`nearest_units`: the near walk, and any path it straightened), so
/// that the call, its cost with it, comes to `ROUTE_PLAN` at most, a new plan's price.
pub fn route_step_units(work: u64) -> u32 {
    let most = ROUTE_PLAN - CALL_NODE - host_cost(Name::Route);
    ROUTE_STEP.saturating_add(nearest_units(work)).min(most)
}

/// The goals a bot's host keeps a navigator for, each with its plan, for `bot.route`: past it the least recently
/// asked is dropped. Asking a kept goal again, nothing it depends on changed, plans nothing new. A tick plans one goal
/// at most: another goal asked that tick that needs a plan is answered a wait (the ruler's `Routes`).
pub const ROUTES_KEPT: u32 = 4;

/// The most steps of a walk to a tile that `bot.route` takes with no new route, planning nothing (the walker's
/// `near::ROUTE_REACH`, as the ruler's tests check): a tile within that many tiles that no such walk reaches is planned
/// the call after, the call that found no walk charged its step alone.
pub const NEAR_WALK: u32 = 63;

/// The most steps away a `nearest*` answer lies, and a tile `reachable` reaches: the walker's search window
/// (`local::NEAREST_RADIUS`, as the ruler's tests check). Past it, nothing is nearest or reached.
pub const NEAREST_STEPS: u32 = 40;

/// A walker search's work as the walker counts it (`Local::work`), in units: times `NEAREST_WORK_NUM` over
/// `NEAREST_WORK_DEN`, rounded up, which the host charges (`Cx::charge`, value.ts's `Meter`) beside the fact's `host_cost`: a
/// `nearest*`'s, `reachable`'s and `bot.route`'s near walk. A `nearest*` that shows nothing to search for searches
/// nothing. The walker's allowance and a new plan's price (`step::PLAN_PRICE`) are in its units too: a host allows it
/// `walker_allowance` of what the tick has left. A unit is its work's time cold, its memory not in the caches: about
/// 21 ns of the reference machine's core, half again its time warm (the ruler's first answers, `probes/first.py`).
pub const NEAREST_WORK_NUM: u32 = 125;
pub const NEAREST_WORK_DEN: u32 = 2;

/// `nearestScenery`'s and `nearestWall`'s search, read off their sites' baked distances, in the walker's units
/// (`NEAREST_WORK_NUM`), as the engine's tests check: each scenery or wall in view of the defs asked of (the walker's
/// `step::TARGET_UNITS` and `SITE_TARGET_UNITS`), each one near enough that its distances are read
/// (`SITE_LOOKUP_UNITS`), and each tile of the walk to the nearest (`near::WALK_TILE_UNITS`).
pub const NEAREST_SITE_TARGET: u32 = 4;
pub const NEAREST_SITE_LOOKUP: u32 = 5;
pub const NEAREST_WALK_TILE: u32 = 6;

/// About the most work the near search's flood does (`near::units`), a `nearest*` other than `nearestScenery`'s and
/// `nearestWall`'s: all 40 layers stepped, every row of its square read, goals on each of its edge tiles, from the most
/// open squares of either realm's map (`examples/nearest_cost.rs`, "full flood"), in units: what the docs tell. Its
/// time was 39 µs at the most, 0.93 of its charge.
pub const NEAREST_FLOOD_WORK: u32 = 3_036 * NEAREST_WORK_NUM / NEAREST_WORK_DEN;

/// What a walker search's `work` (the walker's units) is charged, in units, rounded up.
pub fn nearest_units(work: u64) -> u32 {
    u32::try_from(work.saturating_mul(NEAREST_WORK_NUM as u64).div_ceil(NEAREST_WORK_DEN as u64)).unwrap_or(u32::MAX)
}

/// What the tick has left, `left` units, as the walker's allowance in its own units (`NEAREST_WORK_NUM`): a new
/// plan's price is within it exactly when `ROUTE_PLAN` is within `left`.
pub fn walker_allowance(left: u64) -> u64 {
    left.saturating_mul(NEAREST_WORK_DEN as u64) / NEAREST_WORK_NUM as u64
}

/// The table the lab's TypeScript reads (lang/costs.ts, by the page's wasm's `costs`), as JSON: the budget, the costs
/// the lab's host charges or shows, each fact's `host_cost` by its name, and each command's `command_cost`.
pub fn costs_json() -> String {
    let facts: serde_json::Map<String, serde_json::Value> =
        Name::ALL.iter().map(|&n| (n.as_str().to_owned(), host_cost(n).into())).collect();
    let commands: serde_json::Map<String, serde_json::Value> =
        Command::ALL.iter().map(|&c| (c.as_str().to_owned(), command_cost(c).into())).collect();
    serde_json::json!({
        "step": STEP,
        "earn": EARN,
        "bucket": BUCKET,
        "budget": BUDGET,
        "routePlan": ROUTE_PLAN,
        "routeStep": ROUTE_STEP,
        "tickFee": TICK_FEE,
        "callNode": CALL_NODE,
        "routesKept": ROUTES_KEPT,
        "commandCosts": commands,
        "sightWalk": SIGHT_WALK,
        "sightTest": SIGHT_TEST,
        "nearestSteps": NEAREST_STEPS,
        "nearestWorkNum": NEAREST_WORK_NUM,
        "nearestWorkDen": NEAREST_WORK_DEN,
        "fact": FACT,
        "test": TEST,
        "list": LIST,
        "argItem": ARG_ITEM,
        "answerItem": ANSWER_ITEM,
        "viewAt": VIEW_AT,
        "viewCell": VIEW_CELL,
        "viewItem": VIEW_ITEM,
        "note": NOTE,
        "noteHole": NOTE_HOLE,
        "logEntry": LOG_ENTRY,
        "hostCosts": facts,
    })
    .to_string()
}
