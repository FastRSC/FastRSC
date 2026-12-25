//! `WindowsDto`: the bank, shop, trade or duel screen a bot has open, as the map draws it; the fields of the closed
//! ones are left out.

use crate::obj::{Include, Obj, RecordBuilder, ToObj};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowsDto {
    pub bank: Option<Bank>,
    pub shop: Option<Shop>,
    pub trade: Option<Trade>,
    pub duel: Option<Duel>,
}

/// The open bank, and the moves the world has in it: `notes` when a withdrawal may come as bank notes,
/// `worn_deposits` when a worn item may be deposited as a carried one, which only one the inventory keeps may;
/// `deposit_all` and `deposit_worn` put the whole pack or everything worn in at once, `unequip` a worn item straight
/// in, and `rearrange` moves the bank's stacks. `presets` holds one entry per preset it loads and saves, in slot
/// order; none for a world without them (Bank.java:533, BankHandler.java:92).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bank {
    pub notes: bool,
    pub worn_deposits: bool,
    pub deposit_all: bool,
    pub deposit_worn: bool,
    pub unequip: bool,
    pub rearrange: bool,
    pub presets: Option<Vec<Preset>>,
}

/// Bank preset `slot`: what loading it leaves in the pack and on the body, both empty for one never saved; not
/// `known`, and both empty, until the server has sent it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preset {
    pub slot: i32,
    pub known: bool,
    pub pack: Vec<Stack>,
    pub worn: Vec<Stack>,
}

/// The open shop: the name of its keeper, none when the bot did not see whom it talked to; whether it is a general
/// store; its prices' modifiers, in percent of an item's base price, which `sensitivity` moves by each stack's
/// distance from its rest; and its stock in the order the server lists it (PayloadCustomGenerator.java:675).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shop {
    pub keeper: Option<String>,
    pub general: bool,
    pub sell_modifier: i32,
    pub buy_modifier: i32,
    pub sensitivity: i32,
    pub items: Vec<ShopStack>,
}

/// One of the shop's stacks: how many it holds now, and how many at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShopStack {
    pub id: i32,
    pub amount: i32,
    pub base: i32,
}

/// A stack on offer; `noted` for bank notes. An item that does not stack is offered one to a stack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stack {
    pub id: i32,
    pub amount: i32,
    pub noted: bool,
}

/// An open trade with `partner`: the two offers, and both players' accepts. On the confirm screen the offers are
/// those about to change hands, accepted on the first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trade {
    pub partner: Option<String>,
    pub mine: Vec<Stack>,
    pub theirs: Vec<Stack>,
    pub accepted: bool,
    pub they_accepted: bool,
    pub confirm: bool,
}

/// An open duel with `opponent`: the two stakes, both players' accepts, and its rules, each forbidding what it names.
/// On the confirm screen the stakes are those at risk.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Duel {
    pub opponent: Option<String>,
    pub mine: Vec<Stack>,
    pub theirs: Vec<Stack>,
    pub accepted: bool,
    pub they_accepted: bool,
    pub confirm: bool,
    pub no_retreat: bool,
    pub no_magic: bool,
    pub no_prayer: bool,
    pub no_weapons: bool,
}

fn list<T: ToObj>(items: &[T]) -> Obj {
    Obj::List(items.iter().map(ToObj::to_obj).collect())
}

fn opt<T: ToObj>(v: &Option<T>) -> Obj {
    v.as_ref().map_or(Obj::Null, ToObj::to_obj)
}

impl ToObj for WindowsDto {
    fn to_obj(&self) -> Obj {
        RecordBuilder::new("WindowsDto", Include::NonNull)
            .field("bank", opt(&self.bank))
            .field("shop", opt(&self.shop))
            .field("trade", opt(&self.trade))
            .field("duel", opt(&self.duel))
            .build()
    }
}

impl ToObj for Bank {
    fn to_obj(&self) -> Obj {
        RecordBuilder::new("Bank", Include::NonNull)
            .field("notes", self.notes)
            .field("wornDeposits", self.worn_deposits)
            .field("depositAll", self.deposit_all)
            .field("depositWorn", self.deposit_worn)
            .field("unequip", self.unequip)
            .field("rearrange", self.rearrange)
            .field("presets", self.presets.as_deref().map_or(Obj::Null, list))
            .build()
    }
}

impl ToObj for Preset {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "Preset",
            vec![
                ("slot", Obj::Int(self.slot)),
                ("known", Obj::Bool(self.known)),
                ("pack", list(&self.pack)),
                ("worn", list(&self.worn)),
            ],
        )
    }
}

impl ToObj for Shop {
    fn to_obj(&self) -> Obj {
        RecordBuilder::new("Shop", Include::NonNull)
            .field("keeper", self.keeper.clone())
            .field("general", self.general)
            .field("sellModifier", self.sell_modifier)
            .field("buyModifier", self.buy_modifier)
            .field("sensitivity", self.sensitivity)
            .field("items", list(&self.items))
            .build()
    }
}

impl ToObj for ShopStack {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "ShopStack",
            vec![("id", Obj::Int(self.id)), ("amount", Obj::Int(self.amount)), ("base", Obj::Int(self.base))],
        )
    }
}

impl ToObj for Stack {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "Stack",
            vec![("id", Obj::Int(self.id)), ("amount", Obj::Int(self.amount)), ("noted", Obj::Bool(self.noted))],
        )
    }
}

impl ToObj for Trade {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "Trade",
            vec![
                ("partner", self.partner.clone().into()),
                ("mine", list(&self.mine)),
                ("theirs", list(&self.theirs)),
                ("accepted", Obj::Bool(self.accepted)),
                ("theyAccepted", Obj::Bool(self.they_accepted)),
                ("confirm", Obj::Bool(self.confirm)),
            ],
        )
    }
}

impl ToObj for Duel {
    fn to_obj(&self) -> Obj {
        Obj::record(
            "Duel",
            vec![
                ("opponent", self.opponent.clone().into()),
                ("mine", list(&self.mine)),
                ("theirs", list(&self.theirs)),
                ("accepted", Obj::Bool(self.accepted)),
                ("theyAccepted", Obj::Bool(self.they_accepted)),
                ("confirm", Obj::Bool(self.confirm)),
                ("noRetreat", Obj::Bool(self.no_retreat)),
                ("noMagic", Obj::Bool(self.no_magic)),
                ("noPrayer", Obj::Bool(self.no_prayer)),
                ("noWeapons", Obj::Bool(self.no_weapons)),
            ],
        )
    }
}
