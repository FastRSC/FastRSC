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
        Arrives = "arrives",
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
        Add = "add",
        Put = "set",
        Delete = "delete",
        Clear = "clear",
        Memory = "memory",
        WorldMemory = "worldMemory",
        UserMemory = "userMemory",
        BotMemory = "botMemory",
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
    }
}

names! {
    /// `Math`'s functions, and the language's own the compiler writes as one: `list(items)`, `new Set(items)`,
    /// `new Map(pairs)`.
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

/// The most packets one tick may send, idle aside (api.ts's, as tests/api.rs checks).
pub const MAX_COMMANDS: usize = 4;

/// The most calls running at once, onTick aside.
pub const MAX_CALLS: u32 = 64;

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

/// The fault of a tick past `BUDGET`, as the lab's page words it: its 8 shares are 8 ticks' earnings.
pub const RUNAWAY: &str = "More than 8 shares of work in one tick: a loop that never ends?";

/// A new route's flat price, in units: 500,000 CPU, whatever it plans (the walker's `step::PLAN_PRICE` in its own units,
/// `NEAREST_WORK_NUM` over `NEAREST_WORK_DEN` a unit, as the ruler's tests check).
pub const ROUTE_PLAN: u32 = 12_000 * NEAREST_WORK_NUM / NEAREST_WORK_DEN;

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

/// A Map's entry as a list, `[key, value]` (`for…of`, `entries()`, a spread): made.
pub const PAIR: u32 = 3 * STEP;

/// A change to a list, Set or Map made before the tick: what undoing the tick would take back, journalled.
pub const KEPT_CHANGE: u32 = 5 * STEP / 2;

/// `bot.memory`'s objects at most, a bot's, as `MAX_KEPT` counts a variable's: apart from the variables'.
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
/// Made, as the shapes a script makes are found by none other's objects, it costs half as much again.
pub const FIELD_ADD: u32 = 8 * STEP;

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

/// A request of `bot.userMemory`, sent at the tick's end and done at the user's, beside copying its values in.
pub const REQUEST: u32 = 22 * STEP;

/// What a Set's or Map's index counts as made or kept, a slot of it: there are two slots or more an entry.
pub const SLOT_BYTES: u32 = 8;

/// An item of a list handed to the host, nested ones too: checked as the realm's (`Host::lacks`), then read.
pub const ARG_ITEM: u32 = 2 * STEP;

/// A list made by a list's brackets (`[a, b]`), beside its items: the heap's room for it, and its record.
pub const LIST: u32 = 6 * STEP;

/// An item of a list the host answers: found, made and dropped.
pub const ANSWER_ITEM: u32 = 2 * STEP;

/// A number written that is not a whole number below 2^53: its digits are the float formatter's.
pub const FRACTION: u32 = 40 * STEP;

/// A whole number below 2^53 written: its digits.
pub const DIGITS: u32 = 2 * STEP;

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

/// What a list's item counts as made.
pub const ITEM_BYTES: u32 = 16;

/// What a text's UTF-16 unit counts as made.
pub const UNIT_BYTES: u32 = 3;

/// What a command counts as made, its text aside.
pub const COMMAND_BYTES: u32 = 128;

/// An answer of the host's beyond its node and what this names: asking it and the host's looking up of the bot's own
/// state, a thing's or a def's. Every fact, of the bot, a thing or a def, alone or compared with a number, and a def
/// looked up, costs it.
pub const FACT: u32 = 4 * STEP;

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
        Name::Arrives | Name::Reachable => 20 * STEP,
        Name::Scenery | Name::Walls | Name::Npcs | Name::Players | Name::GroundItems => VIEW_LIST,
        Name::SceneryAt | Name::WallsAt | Name::NpcsAt | Name::PlayersAt | Name::GroundItemsAt => VIEW_AT,
        Name::HeardAt | Name::Messages | Name::PrivateMessages => 20 * STEP,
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

/// A cell of the view's tables read.
pub const VIEW_CELL: u32 = STEP;

/// A thing read from the view's tables and tested: whether the bot sees it, and against the call's filters.
pub const VIEW_ITEM: u32 = STEP;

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

/// What a fact asked again in the run costs beside its node, in place of its `host_cost`: `ASK_AGAIN` beside `FACT`,
/// or its `host_cost` where that is less.
pub fn again_cost(name: Name) -> u32 {
    host_cost(name).min(FACT + ASK_AGAIN)
}

/// A `nearest*` not asked again in the tick, beside its `host_cost`, which the host charges (`Cx::charge`, value.ts's
/// `Meter`): its own work beside the cells and things it reads and the walker's search.
pub const NEAREST_FRESH: u32 = 9 * STEP;

/// `bot.seenBy`'s groups (`[{npcIds, npcs, range}, …]`), the most a call takes: each group's options are three of
/// its arguments.
pub const SEEN_BY_GROUPS: u32 = 8;

/// The work a command takes beyond its node, in units: finding its target, making its packet and the words of why,
/// at the most its arguments can make it take.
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
    }
}

/// `bot.seenBy`'s work beyond its cost, which the host charges (`Cx::charge`): the view's cells and NPCs it reads
/// (`VIEW_CELL`, `VIEW_ITEM`); `SIGHT_TEST` for each NPC in view and group of options tested, and for each tile and
/// NPC that passed them, tested for range; and this more for each sight walk from an NPC within range
/// (`sight::seen_by`).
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
/// `near::NEAR_REACH`, as the ruler's tests check).
pub const NEAR_WALK: u32 = 40;

/// The most steps away a `nearest*` answer lies, and a tile `reachable` reaches: the walker's search window
/// (`local::NEAREST_RADIUS`, as the ruler's tests check). Past it, nothing is nearest or reached.
pub const NEAREST_STEPS: u32 = 40;

/// A walker search's work as the walker counts it (`Local::work`), in units: times `NEAREST_WORK_NUM` over
/// `NEAREST_WORK_DEN`, rounded up, which the host charges (`Cx::charge`, value.ts's `Meter`) beside the fact's `host_cost`: a
/// `nearest*`'s, `reachable`'s and `bot.route`'s near walk. A `nearest*` that shows nothing to search for searches
/// nothing. The walker's allowance and a new plan's price (`step::PLAN_PRICE`) are in its units too: a host allows it
/// `walker_allowance` of what the tick has left.
pub const NEAREST_WORK_NUM: u32 = 125;
pub const NEAREST_WORK_DEN: u32 = 3;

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
        "hostCosts": facts,
    })
    .to_string()
}
