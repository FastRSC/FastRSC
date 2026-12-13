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
        WallAt = "wallAt",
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
    }
}

names! {
    MathFn {
        Min = "min",
        Max = "max",
        Abs = "abs",
        Floor = "floor",
        Ceil = "ceil",
        Round = "round",
        Sqrt = "sqrt",
        List = "list",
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

/// The most packets one tick may send, idle aside.
pub const MAX_COMMANDS: usize = 4;

/// The most work one tick may take, in nodes evaluated.
pub const BUDGET: u32 = 100_000;

/// The most calls running at once, onTick aside.
pub const MAX_CALLS: u32 = 64;
