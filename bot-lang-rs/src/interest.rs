//! What a script cares about of the world beyond its own character: its interests, a bitset the server and the engine
//! skip work by (docs/hosted-engine.md §8). They are derived from the program alone, from the facts and commands its
//! code can reach from `onTick` and its top level, the library's functions it calls among them. A fact or a command
//! that reads a kind of thing, or whose answer the host makes from it, sets that kind's interest; one the derivation
//! cannot follow sets it too. Its own character (its pack, worn items, stats, menus, bank, shop, sleep and the
//! server's messages) is never an interest: it is always kept.
//!
//! `bot.opponent` and `bot.playerOpponent` used only as tests (`if`, `!`, `?:`, `&&`, `||`, `??` in one, or compared
//! with `undefined`) are read from the bot's own fight, which is always kept; any other use reads the NPC or the
//! player in view, `NPCS` or `PLAYERS`.
//!
//! `interest_of_fact` and `interest_of_command` name every fact and command: a new one does not compile until it is
//! mapped.

use crate::api::{Command, CompareOp, Name};
use crate::program::{NONE, Program, Prop, S, X};

/// A set of interests, one bit each.
pub type Interests = u16;

/// Other players in view: their names and looks, a player opponent's.
pub const PLAYERS: Interests = 1;
/// NPCs in view, an NPC opponent, `seenBy`; and the walker's clicks and routes, which read the NPCs in the way.
pub const NPCS: Interests = 1 << 1;
pub const GROUND: Interests = 1 << 2;
/// Global chat and private messages. Players' public chat comes with the players, whom every bot sees.
pub const CHAT: Interests = 1 << 3;
/// Teleport and telegrab bubbles, projectiles.
pub const FX: Interests = 1 << 4;
/// Parties and clans.
pub const SOCIAL: Interests = 1 << 5;
/// Trade and duel requests and windows.
pub const REQUESTS: Interests = 1 << 6;
/// The kill feed and announcements.
pub const FEEDS: Interests = 1 << 7;
pub const ALL: Interests = 0xFF;

/// Each interest's name, by its bit.
pub const NAMES: [&str; 8] = ["players", "npcs", "ground", "chat", "fx", "social", "requests", "feeds"];

/// The names of the interests in `i`, in bit order.
pub fn names(i: Interests) -> Vec<&'static str> {
    NAMES.iter().enumerate().filter(|(k, _)| i >> k & 1 != 0).map(|(_, n)| *n).collect()
}

/// The interest of `bot.<name>`, read or called.
pub fn interest_of_fact(name: Name) -> Interests {
    match name {
        // Its `attackable` filter leaves out the bot's party, as its party window names it.
        Name::Players => PLAYERS | SOCIAL,
        Name::PlayersAt | Name::Player | Name::NearestPlayer | Name::PlayerOpponent => PLAYERS,
        // `bot.route` plans around the NPCs that block the way.
        // `bot.freeTileBeside` steps past the NPCs that block a tile.
        Name::Npcs
        | Name::NpcsAt
        | Name::Npc
        | Name::NearestNpc
        | Name::Opponent
        | Name::SeenBy
        | Name::Route
        | Name::FreeTileBeside => NPCS,
        Name::GroundItems | Name::GroundItemsAt | Name::NearestGroundItem => GROUND,
        Name::PrivateMessages => CHAT,
        // A trade request is a line the bot hears, always kept; the window is the world's to send.
        Name::TradeRequests | Name::TradeWindow => REQUESTS,
        Name::Now
        | Name::Realm
        | Name::Sleeping
        | Name::X
        | Name::Y
        | Name::CombatLevel
        | Name::Fatigue
        | Name::InCombat
        | Name::Walking
        | Name::Batching
        | Name::Deaths
        | Name::MovedAt
        | Name::TickMs
        | Name::IdleTimeOut
        | Name::IdleInFights
        | Name::Inventory
        | Name::FreeSlots
        | Name::Scenery
        | Name::Menu
        | Name::BankOpen
        | Name::ShopOpen
        | Name::Level
        | Name::MaxLevel
        | Name::Xp
        | Name::QuestStage
        | Name::QuestPoints
        | Name::EquipmentStat
        | Name::Kills
        | Name::Item
        | Name::Count
        | Name::Wearing
        | Name::Reachable
        | Name::NearestScenery
        | Name::SceneryAt
        | Name::WallsAt
        | Name::Banked
        | Name::ShopStock
        | Name::ShopPrice
        | Name::CombatRounds
        | Name::CombatStyle
        | Name::Walls
        | Name::Prayer
        | Name::Blocked
        | Name::NearestWall
        | Name::CpuRemaining
        | Name::CpuUsed
        | Name::Memory
        | Name::WorldMemory
        | Name::UserMemory
        // The server's lines to the bot alone.
        | Name::Messages
        | Name::HeardAt
        | Name::IdleLogoutAt => 0,
        // The facts of a value, never of `bot`: what the value came from set the interest.
        Name::Distance
        | Name::Def
        | Name::Id
        | Name::Name
        | Name::Commands
        | Name::HitsPercent
        | Name::Amount
        | Name::Worn
        | Name::Length
        | Name::At
        | Name::Includes
        | Name::IndexOf
        | Name::Stackable
        | Name::Members
        | Name::Wearable
        | Name::Value
        | Name::Heals
        | Name::WieldLevel
        | Name::WieldSkill
        | Name::Gives
        | Name::Level2
        | Name::Gives2
        | Name::MaxHit
        | Name::Attack
        | Name::Strength
        | Name::Defense
        | Name::Hits
        | Name::Sees
        | Name::Width
        | Name::Height
        | Name::Kind
        | Name::Target
        | Name::Command
        | Name::On
        | Name::Option
        | Name::Tiles
        | Name::Door
        | Name::Spell
        | Name::IsAfter
        | Name::IsBefore
        | Name::Is
        | Name::After
        | Name::Before
        | Name::Has
        | Name::Get
        | Name::Size
        | Name::Keys
        | Name::Values
        | Name::Entries
        | Name::Push
        | Name::Pop
        | Name::Shift
        | Name::Unshift
        | Name::Splice
        | Name::Sort
        | Name::Reverse
        | Name::Add
        | Name::Put
        | Name::Delete
        | Name::Clear
        | Name::Done
        | Name::Ok
        | Name::GetAndSet
        | Name::CompareAndSet
        | Name::GetAndIncrement
        | Name::IncrementAndGet
        | Name::GetAndAdd
        | Name::SetIfAbsent
        | Name::Index
        | Name::AskedAt
        | Name::Screen
        | Name::Theirs
        | Name::Ours
        | Name::Accepted
        | Name::TheyAccepted
        | Name::Text => 0,
    }
}

/// The interest of a command.
pub fn interest_of_command(c: Command) -> Interests {
    match c {
        // A click on a thing goes through the walker, which reads the NPCs in its way and the crossings' NPCs.
        Command::Interact | Command::TalkTo | Command::Attack | Command::Use | Command::Cast => NPCS,
        // It walks to the bank and talks to its banker.
        Command::EnsureLoadout | Command::OpenBank => NPCS,
        // It walks a route, through its crossings' NPCs; it finds the keeper as `nearestNpc` does.
        Command::WalkTo | Command::OpenShop => NPCS,
        // The walker's take checks the item is still shown.
        Command::Take => NPCS | GROUND,
        // Its player is one in view.
        Command::TradeWith => REQUESTS | PLAYERS,
        Command::Offer | Command::AcceptTrade | Command::DeclineTrade => REQUESTS,
        Command::PrivateMessage => CHAT,
        Command::Walk
        | Command::ItemCommand
        | Command::Equip
        | Command::Unequip
        | Command::Drop
        | Command::DepositWorn
        | Command::EquipFromBank
        | Command::Answer
        | Command::Withdraw
        | Command::Deposit
        | Command::CloseBank
        | Command::Buy
        | Command::Sell
        | Command::CloseShop
        | Command::Logout
        | Command::Idle
        | Command::Stop
        | Command::PrayerOn
        | Command::PrayerOff
        | Command::SetCombatStyle
        | Command::AnswerSleep => 0,
        // A `bot.packet` call is sent as the script made it: the engine reads nothing of the world for it.
        _ => {
            debug_assert!(c.is_packet());
            0
        }
    }
}

impl Program {
    /// The interests of the facts and commands its code can reach (the module's doc).
    pub fn interests(&self) -> Interests {
        let mut w = Reach { p: self, called: vec![false; self.fns.len()], todo: Vec::new(), got: 0 };
        for g in &self.globals {
            w.expr(g.init, false);
        }
        w.call(self.main);
        while let Some(f) = w.todo.pop() {
            let f = &self.fns[f as usize];
            w.stmts(f.body, f.n);
        }
        w.got
    }
}

/// A walk over the code a program can run, each function once.
struct Reach<'p> {
    p: &'p Program,
    called: Vec<bool>,
    todo: Vec<u32>,
    got: Interests,
}

impl Reach<'_> {
    fn call(&mut self, f: u32) {
        if let Some(c) = self.called.get_mut(f as usize)
            && !*c
        {
            *c = true;
            self.todo.push(f);
        }
    }

    fn stmts(&mut self, at: u32, n: u32) {
        for s in at..at + n {
            self.stmt(s);
        }
    }

    fn exprs(&mut self, at: u32, n: u32) {
        for e in at..at + n {
            self.expr(e, false);
        }
    }

    fn opt(&mut self, e: u32) {
        if e != NONE {
            self.expr(e, false);
        }
    }

    fn stmt(&mut self, s: u32) {
        match self.p.s[s as usize] {
            S::Let { e, .. } | S::SetLocal { e, .. } | S::SetGlobal { e, .. } => self.expr(e, false),
            S::SetItem { on, i, e, .. } => {
                self.expr(on, false);
                self.expr(i, false);
                self.expr(e, false);
            }
            S::SetField { on, e, .. } => {
                self.expr(on, false);
                self.expr(e, false);
            }
            // Its value is dropped.
            S::Expr(e) => self.expr(e, true),
            S::If { c, then, nthen, els, nels } => {
                self.expr(c, true);
                self.stmts(then, nthen);
                if els != NONE {
                    self.stmts(els, nels);
                }
            }
            S::While { c, body, n } => {
                self.expr(c, true);
                self.stmts(body, n);
            }
            S::For { of, body, n, .. } => {
                self.expr(of, false);
                self.stmts(body, n);
            }
            S::Switch { e, cases, n } => {
                self.expr(e, false);
                for k in cases..cases + n {
                    let c = self.p.cases[k as usize];
                    self.opt(c.test);
                    self.stmts(c.body, c.n);
                }
            }
            S::Break | S::Continue => {}
            S::Return(e) => self.opt(e),
        }
    }

    /// Node `e`, `test` where its value is taken only as true or false, or as `undefined` or not.
    fn expr(&mut self, e: u32, test: bool) {
        if e == NONE {
            return;
        }
        match self.p.x[e as usize] {
            X::Undef
            | X::Memory(_)
            | X::Num(_)
            | X::Str(_)
            | X::Sym(..)
            | X::Bool(_)
            | X::Local { .. }
            | X::Global(_) => {}
            X::Def { .. } | X::Known { .. } => {}
            X::ConstList { items, len, .. } => self.exprs(items, len),
            X::List { start, len } => self.exprs(start, len),
            X::Spread(a) | X::Neg(a) | X::Pos(a) | X::TypeOf(a) | X::Chain(a) => self.expr(a, false),
            X::Tmpl { parts, len, .. } => {
                for k in parts..parts + len {
                    self.expr(self.p.parts[k as usize].0, false);
                }
            }
            X::Hole(a) => self.expr(a, false),
            X::Note { arg, n: 0, .. } => self.expr(arg, false),
            X::Note { arg, n, .. } => self.exprs(arg, n),
            X::Not(a) => self.expr(a, true),
            X::And(a, b) | X::Or(a, b) | X::Nullish(a, b) => {
                self.expr(a, test);
                self.expr(b, test);
            }
            X::Cmp { op, l, r, .. } => {
                let undef = |x: u32| matches!(self.p.x[x as usize], X::Undef);
                let against_undef = matches!(op, CompareOp::Eq | CompareOp::Ne) && (undef(l) || undef(r));
                self.expr(l, against_undef);
                self.expr(r, against_undef);
            }
            X::Arith { l, r, .. } => {
                self.expr(l, false);
                self.expr(r, false);
            }
            X::DefOf { e, .. } => self.expr(e, false),
            X::Math { args, n, .. } => self.exprs(args, n),
            X::Index { e, i, .. } => {
                self.expr(e, false);
                self.expr(i, false);
            }
            X::Object { start, len } => {
                for k in start..start + len {
                    match self.p.props[k as usize] {
                        Prop::Named { v, .. } | Prop::Spread(v) => self.expr(v, false),
                        Prop::Computed { k, v } => {
                            self.expr(k, false);
                            self.expr(v, false);
                        }
                    }
                }
            }
            X::Field { e, .. } => self.expr(e, false),
            X::Delete { e, i, .. } => {
                self.expr(e, false);
                self.opt(i);
            }
            X::In { key, e } => {
                self.expr(key, false);
                self.expr(e, false);
            }
            X::Cond { c, t, f } => {
                self.expr(c, true);
                self.expr(t, test);
                self.expr(f, test);
            }
            X::Call { f, args, n } => {
                self.call(f);
                self.exprs(args, n);
            }
            X::Cmd { cmd, args, n } => {
                self.got |= interest_of_command(cmd);
                self.exprs(args, n);
            }
            X::Done { msg, .. } => self.opt(msg),
            X::Bot { name, args, n, .. } => {
                if !(test && matches!(name, Name::Opponent | Name::PlayerOpponent)) {
                    self.got |= interest_of_fact(name);
                }
                self.exprs(args, n);
            }
            X::Member { e, args, n, .. } => {
                self.expr(e, false);
                self.exprs(args, n);
            }
        }
    }
}
