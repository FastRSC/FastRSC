//! The commands a crossing of a transport sends, and why its tries ended.

/// An item as a command names it: an inventory slot, or an equipment slot (worlds with an equipment tab).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Slot(u8),
    Worn(u8),
}

/// A command a crossing sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// A boundary's command 1, or 2 with `second`.
    Wall {
        x: u16,
        y: u16,
        dir: u8,
        second: bool,
    },
    /// A scenery's command 1, or 2.
    Scenery {
        x: u16,
        y: u16,
        second: bool,
    },
    UseOnWall {
        item: Item,
        x: u16,
        y: u16,
        dir: u8,
    },
    UseOnScenery {
        item: Item,
        x: u16,
        y: u16,
    },
    UseOnNpc {
        item: Item,
        npc: u16,
    },
    /// An NPC's command 1, or 2.
    NpcCommand {
        npc: u16,
        second: bool,
    },
    Talk {
        npc: u16,
    },
    CastOnSelf {
        spell: u16,
    },
    CastOnScenery {
        spell: u16,
        x: u16,
        y: u16,
    },
    /// An item's own first command.
    ItemCommand {
        item: Item,
    },
    /// The open menu's option, from 0.
    Answer {
        option: u8,
    },
    /// Put on the inventory slot's item.
    Wear {
        slot: u8,
    },
    /// Take off the item.
    Unwear {
        item: Item,
    },
    /// Buy `count` of item `id` from the open shop (`bespoke`).
    Buy {
        id: u16,
        count: u16,
    },
    /// An item used on another (`bespoke`).
    UseOnItem {
        item: Item,
        on: Item,
    },
}

/// Why a try at a crossing ended without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Nothing carried to use on its target, or to command.
    NoItem,
    /// Its target is not reached from where the crossing stands the bot.
    Unreachable,
    /// The item it uses is worn and its gate wants it worn, or there is no room in the pack to take it off.
    Worn,
    /// The server answered the try and the bot is not across.
    Refused,
    /// The server said nothing to the try.
    Unanswered,
    /// Its fare was spent and the bot is not across: `PAID_FARE_TICKS` quiet ticks, or `PAID_FARE_MAX_TICKS` in all,
    /// went by after it (RouteWalker.paidFareEnd).
    Unfinished,
}

/// Why a crossing taken by a routine of the walker's (`bespoke`) gave up, as hbj's script for it throws or says what
/// it waits on: said with `Out::Stuck`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Note {
    #[default]
    None,
    /// The pack is full where the crossing buys something to carry (a pass, a ticket).
    PackFull,
    /// Fewer coins carried than the crossing's purchase costs.
    Coins,
    /// The shop shows none of what the crossing buys: it waits on a restock.
    OutOfStock,
    /// What the crossing acts on is not in view from where it stands.
    NotInView,
    /// The server refused the crossing's shot: no bow, or the arrow burned out.
    ShotRefused,
    /// The crossing's fare was spent and the bot stood still and unanswered for `bespoke::WHOLE_STALL` ticks.
    Stalled,
    /// The crossing has nothing left to do short of its landing.
    NoMove,
    /// No way through the Ernest basement maze from the room the bot is in.
    NoWay,
    /// A stand wants a rune of a kind the pack holds none of.
    NoRune,
    /// The server stopped the climb down: the rope snapped, or fear held the bot.
    ClimbRefused,
}

impl Note {
    pub fn text(self) -> &'static str {
        match self {
            Note::None => "",
            Note::PackFull => "the pack is full where the crossing buys what it carries",
            Note::Coins => "fewer coins carried than the crossing's purchase costs",
            Note::OutOfStock => "the shop is out of what the crossing buys",
            Note::NotInView => "what the crossing acts on is not in view",
            Note::ShotRefused => "the server refused the shot",
            Note::Stalled => "the fare was spent and the crossing stalled short of its landing",
            Note::NoMove => "the crossing has no move left short of its landing",
            Note::NoWay => "no way through the maze from this room",
            Note::NoRune => "a stand wants a rune of a kind none of which is carried",
            Note::ClimbRefused => "the server stopped the climb down the rope",
        }
    }
}
