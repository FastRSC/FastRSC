//! `bot.packet`'s calls (docs/hosted-engine.md §4): each one of the link's commands, its fields the script's, made as
//! the custom client writes its packet and sent as it is, with no walk before it and nothing clamped or chosen. A call
//! whose fields the client could not write, or whose packet the realm's client does not send, is the script's fault,
//! never a command the world would read as malformed.

use crate::data::{ITEM, PRAYER, SPELL};
use crate::host::{K_NPC, PLAYER, SLOT, WORN};
use crate::link::{Auction, Command as C, Item, Move, Offered, Out};
use bot_lang::api::{
    Command, PACKET_BYTE, PACKET_DUEL_ITEMS, PACKET_LINE, PACKET_NAME, PACKET_STEPS, PACKET_TRADE_ITEMS, PACKET_WORD,
};
use bot_lang::{Cx, Value};
use bot_view::Worn;

type V = Value<crate::packet::Packet>;
type Cxp<'h> = Cx<'h, crate::packet::Packet>;

/// What a realm's client sends beside the stock packets: Kimchi's equipment tab, bank and the rest.
pub struct Client<'a> {
    pub kimchi: bool,
    pub equipment_tab: bool,
    pub worn: &'a [Worn],
}

/// The call's arguments, read as its fields.
struct Args<'a, 'h> {
    cx: &'a Cxp<'h>,
    a: &'a [V],
    name: &'static str,
    client: &'a Client<'a>,
}

type R<T> = Result<T, String>;

impl Args<'_, '_> {
    fn err<T>(&self, what: &str) -> R<T> {
        Err(format!("bot.packet.{}: {what}.", self.name))
    }

    fn arg(&self, i: usize) -> &V {
        self.a.get(i).unwrap_or(&Value::Undef)
    }

    fn whole_of(&self, v: &V, what: &str, lo: f64, hi: f64) -> R<f64> {
        match *v {
            Value::Num(n) if n.fract() == 0.0 && (lo..=hi).contains(&n) => Ok(n),
            _ => self.err(&format!("{what} is not a whole number from {lo} to {hi}")),
        }
    }

    fn whole(&self, i: usize, what: &str, hi: u32) -> R<u32> {
        self.whole_of(self.arg(i), what, 0.0, hi as f64).map(|n| n as u32)
    }

    fn u8(&self, i: usize, what: &str) -> R<u8> {
        self.whole(i, what, u8::MAX as u32).map(|n| n as u8)
    }

    fn u16(&self, i: usize, what: &str) -> R<u16> {
        self.whole(i, what, u16::MAX as u32).map(|n| n as u16)
    }

    /// An amount as the client's int holds one: never negative.
    fn amount(&self, i: usize, what: &str) -> R<u32> {
        self.whole(i, what, i32::MAX as u32)
    }

    fn flag_of(&self, v: &V, what: &str) -> R<bool> {
        match *v {
            Value::Bool(b) => Ok(b),
            _ => self.err(&format!("{what} is not true or false")),
        }
    }

    fn flag(&self, i: usize, what: &str) -> R<bool> {
        self.flag_of(self.arg(i), what)
    }

    /// A flag that may be left out, false then.
    fn flag_or_not(&self, i: usize, what: &str) -> R<bool> {
        match self.arg(i) {
            Value::Undef => Ok(false),
            v => self.flag_of(v, what),
        }
    }

    fn handle(&self, i: usize, kind: u8, what: &str, is: &str) -> R<u64> {
        match *self.arg(i) {
            Value::Handle { kind: k, id, .. } if k == kind => Ok(id),
            _ => self.err(&format!("{what} is not {is}")),
        }
    }

    fn npc(&self, i: usize) -> R<u16> {
        self.handle(i, K_NPC, "npc", "an NPC").map(|id| id as u16)
    }

    fn player(&self, i: usize) -> R<u16> {
        self.handle(i, PLAYER, "player", "a player").map(|id| id as u16)
    }

    /// An inventory item, by its slot.
    fn slot(&self, i: usize, what: &str) -> R<u16> {
        self.handle(i, SLOT, what, "an item of the inventory").map(|id| id as u16)
    }

    /// An item of the equipment tab, by its slot there.
    fn worn(&self, i: usize, what: &str) -> R<u8> {
        self.handle(i, WORN, what, "an item of the equipment tab").map(|id| id as u8)
    }

    /// An inventory item by its slot, or one of the equipment tab by its id, where the world has one.
    fn item(&self, i: usize, what: &str) -> R<Item> {
        match *self.arg(i) {
            Value::Handle { kind: SLOT, id, .. } => Ok(Item::Slot(id as u16)),
            Value::Handle { kind: WORN, id, .. } if self.client.equipment_tab => {
                match self.client.worn.iter().find(|w| w.slot as u64 == id) {
                    Some(w) => Ok(Item::Worn(w.id)),
                    None => self.err(&format!("{what} is worn no more")),
                }
            }
            _ => self.err(&format!(
                "{what} is not an item of the inventory{}",
                if self.client.equipment_tab { " or the equipment tab" } else { "" }
            )),
        }
    }

    fn def_of(&self, v: &V, kind: u8, what: &str, is: &str) -> R<u16> {
        match *v {
            Value::Def { kind: k, id } if k == kind && (0..=u16::MAX as i32).contains(&id) => Ok(id as u16),
            _ => self.err(&format!("{what} is not {is}")),
        }
    }

    fn item_def(&self, i: usize, what: &str) -> R<u16> {
        self.def_of(self.arg(i), ITEM, what, "an item's def")
    }

    fn spell(&self, i: usize) -> R<u16> {
        self.def_of(self.arg(i), SPELL, "spell", "a spell")
    }

    fn prayer(&self, i: usize) -> R<u8> {
        match *self.arg(i) {
            Value::Def { kind: PRAYER, id } if (0..=u8::MAX as i32).contains(&id) => Ok(id as u8),
            _ => self.err("prayer is not a prayer"),
        }
    }

    /// A text of at most `most` characters, not empty, with no line break, and with no zero where `zero` refuses one.
    fn text(&self, i: usize, what: &str, most: usize, zero: bool) -> R<String> {
        let mut s = String::new();
        if !self.cx.line_onto(self.a, i, &mut s) {
            return self.err(&format!("{what} is not a text"));
        }
        if s.is_empty() {
            return self.err(&format!("{what} is empty"));
        }
        if s.chars().count() > most {
            return self.err(&format!("{what} is longer than {most} characters"));
        }
        if s.contains('\n') {
            return self.err(&format!("{what} holds a line break"));
        }
        if zero && s.contains('\0') {
            return self.err(&format!("{what} holds a zero character"));
        }
        Ok(s)
    }

    /// A list's items, at most `most`, of `what`.
    fn list(&self, i: usize, what: &str, most: usize, of: &str) -> R<Vec<V>> {
        let v = self.arg(i);
        let Some(n) = self.cx.len(v) else { return self.err(&format!("{what} is not a list")) };
        if n > most {
            return self.err(&format!("{what} holds more than {most} {of}"));
        }
        Ok((0..n).map(|k| self.cx.item(v, k)).collect())
    }

    /// A walk's later steps, each `[dx, dy]` from its first, `PACKET_STEPS` at most; none when left out.
    fn steps(&self, i: usize) -> R<Vec<(i8, i8)>> {
        if matches!(self.arg(i), Value::Undef) {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for s in self.list(i, "steps", PACKET_STEPS, "steps")? {
            let ok = self.cx.len(&s) == Some(2);
            let d = |k: usize| self.whole_of(&self.cx.item(&s, k), "a step's offset", -128.0, 127.0);
            match (ok, d(0), d(1)) {
                (true, Ok(dx), Ok(dy)) => out.push((dx as i8, dy as i8)),
                _ => return self.err("a step is not [dx, dy], each a whole number from -128 to 127"),
            }
        }
        Ok(out)
    }

    /// An offer's items, each `[item, amount]` or `[item, amount, noted]`.
    fn offer(&self, most: usize) -> R<Vec<Offered>> {
        let mut out = Vec::new();
        for e in self.list(0, "items", most, "items")? {
            let n = self.cx.len(&e).unwrap_or(0);
            let item = self.def_of(&self.cx.item(&e, 0), ITEM, "an offered item", "an item's def");
            let amount = self.whole_of(&self.cx.item(&e, 1), "an offered amount", 0.0, i32::MAX as f64);
            let noted = match self.cx.item(&e, 2) {
                Value::Undef => Ok(false),
                v => self.flag_of(&v, "an offered item's noted"),
            };
            match (n, item, amount, noted) {
                (2 | 3, Ok(item), Ok(amount), Ok(noted)) => out.push(Offered { item, amount: amount as u32, noted }),
                _ => return self.err("an offered item is not [item, amount] or [item, amount, noted]"),
            }
        }
        Ok(out)
    }
}

/// The command `cmd`'s call with `a` makes, as the client writes it, on a realm whose client is `client`; the
/// script's fault where the client could not write it.
pub fn command(cx: &Cxp, cmd: Command, a: &[V], client: &Client) -> R<C> {
    let name = cmd.packet_name().expect("a packet call");
    let g = Args { cx, a, name, client };
    if cmd.kimchi_only() && !client.kimchi {
        return g.err("Radium's client does not send it");
    }
    Ok(match cmd {
        Command::PWalk => C::Walk { x: g.u16(0, "x")?, y: g.u16(1, "y")?, steps: g.steps(2)? },
        Command::PWalkToEntity => C::WalkToEntity { x: g.u16(0, "x")?, y: g.u16(1, "y")?, steps: g.steps(2)? },
        Command::PLogout => C::Logout,
        Command::PConfirmLogout => C::ConfirmLogout,
        Command::PTake => C::Take { x: g.u16(0, "x")?, y: g.u16(1, "y")?, item: g.item_def(2, "item")? },
        Command::PAnswer => C::Answer { option: g.u8(0, "option")? },
        Command::PCombatStyle => C::CombatStyle { style: g.u8(0, "style")? },
        Command::PSleepWord => C::SleepWord { word: g.text(0, "word", PACKET_WORD, true)? },
        Command::PNpcTalk => C::NpcTalk { npc: g.npc(0)? },
        Command::PNpcCommand => C::NpcCommand { npc: g.npc(0)? },
        Command::PNpcCommand2 => C::NpcCommand2 { npc: g.npc(0)? },
        Command::PNpcAttack => C::NpcAttack { npc: g.npc(0)? },
        Command::PNpcUseItem => C::NpcUseItem { npc: g.npc(0)?, slot: g.slot(1, "item")? },
        Command::PNpcCast => C::NpcCast { spell: g.spell(0)?, npc: g.npc(1)? },
        Command::PObjectCommand => C::ObjectCommand { x: g.u16(0, "x")?, y: g.u16(1, "y")? },
        Command::PObjectCommand2 => C::ObjectCommand2 { x: g.u16(0, "x")?, y: g.u16(1, "y")? },
        Command::PObjectUseItem => C::ObjectUseItem { x: g.u16(0, "x")?, y: g.u16(1, "y")?, slot: g.slot(2, "item")? },
        Command::PObjectCast => C::ObjectCast { spell: g.spell(0)?, x: g.u16(1, "x")?, y: g.u16(2, "y")? },
        Command::PBoundaryCommand => C::BoundaryCommand { x: g.u16(0, "x")?, y: g.u16(1, "y")?, dir: g.u8(2, "dir")? },
        Command::PBoundaryCommand2 => {
            C::BoundaryCommand2 { x: g.u16(0, "x")?, y: g.u16(1, "y")?, dir: g.u8(2, "dir")? }
        }
        Command::PBoundaryUseItem => {
            C::BoundaryUseItem { x: g.u16(0, "x")?, y: g.u16(1, "y")?, dir: g.u8(2, "dir")?, item: g.item(3, "item")? }
        }
        Command::PGroundUseItem => C::GroundUseItem {
            x: g.u16(0, "x")?,
            y: g.u16(1, "y")?,
            slot: g.slot(2, "item")?,
            item: g.item_def(3, "groundItem")?,
        },
        Command::PGroundCast => {
            C::GroundCast { spell: g.spell(0)?, x: g.u16(1, "x")?, y: g.u16(2, "y")?, item: g.item_def(3, "item")? }
        }
        Command::PLandCast => C::LandCast { spell: g.spell(0)?, x: g.u16(1, "x")?, y: g.u16(2, "y")? },
        Command::PSelfCast => C::SelfCast { spell: g.spell(0)? },
        Command::PItemCast => C::ItemCast { spell: g.spell(0)?, slot: g.slot(1, "item")? },
        Command::PItemUseItem => C::ItemUseItem { on: g.slot(1, "on")?, using: g.slot(0, "item")? },
        Command::PItemCommand => {
            C::ItemCommand { item: g.item(0, "item")?, amount: g.amount(1, "amount")?, command: g.u8(2, "command")? }
        }
        Command::PItemDrop => C::ItemDrop { item: g.item(0, "item")?, amount: g.amount(1, "amount")? },
        Command::PEquip => C::Equip { slot: g.slot(0, "item")? },
        Command::PUnequip => C::Unequip { slot: g.slot(0, "item")? },
        Command::PRemoveWorn => C::RemoveWorn { slot: g.worn(0, "item")? },
        Command::PPrayerOn => C::PrayerOn { prayer: g.prayer(0)? },
        Command::PPrayerOff => C::PrayerOff { prayer: g.prayer(0)? },
        Command::PBankClose => C::BankClose,
        Command::PBankWithdraw => {
            let noted = g.flag_or_not(2, "noted")?;
            if noted && !client.kimchi {
                return g.err("Radium's client withdraws no notes");
            }
            C::BankWithdraw { item: g.item_def(0, "item")?, amount: g.amount(1, "amount")?, noted }
        }
        Command::PBankDeposit => C::BankDeposit { item: g.item_def(0, "item")?, amount: g.amount(1, "amount")? },
        Command::PBankDepositInventory => C::BankDepositInventory,
        Command::PBankDepositWorn => C::BankDepositWorn,
        Command::PBankWear => C::BankWear { index: g.u16(0, "index")? },
        Command::PBankDepositWornItem => C::BankDepositWornItem { slot: g.worn(0, "item")? },
        Command::PBankSavePreset => C::BankSavePreset { preset: g.u16(0, "preset")? },
        Command::PBankLoadPreset => C::BankLoadPreset { preset: g.u16(0, "preset")? },
        Command::PBankCertMode => C::BankCertMode { on: g.flag(0, "on")? },
        Command::PBankNoteMode => C::BankNoteMode { on: g.flag(0, "on")? },
        Command::PItemMove => {
            let how = match g.cx.str(g.arg(0)) {
                Some("bankSwap") => Move::BankSwap,
                Some("bankInsert") => Move::BankInsert,
                Some("inventorySwap") => Move::InventorySwap,
                Some("inventoryInsert") => Move::InventoryInsert,
                _ => return g.err("how is not \"bankSwap\", \"bankInsert\", \"inventorySwap\" or \"inventoryInsert\""),
            };
            C::ItemMove { how, from: g.amount(1, "from")?, to: g.amount(2, "to")? }
        }
        Command::PCancelBatch => C::CancelBatch,
        Command::PBankPin => match g.arg(0) {
            Value::Undef => C::BankPin { pin: None },
            v => match g.cx.str(v) {
                Some(p) if p.len() == 4 && p.bytes().all(|b| b.is_ascii_digit()) => {
                    C::BankPin { pin: Some(p.to_owned()) }
                }
                _ => return g.err("pin is not 4 digits"),
            },
        },
        Command::PAuctionBuy => {
            C::Auction(Auction::Buy { auction: g.amount(0, "auction")?, amount: g.amount(1, "amount")? })
        }
        Command::PAuctionCreate => C::Auction(Auction::Create {
            item: g.item_def(0, "item")? as u32,
            amount: g.amount(1, "amount")?,
            price: g.amount(2, "price")?,
        }),
        Command::PAuctionCancel => C::Auction(Auction::Cancel { auction: g.amount(0, "auction")? }),
        Command::PAuctionRefresh => C::Auction(Auction::Refresh),
        Command::PAuctionClose => C::Auction(Auction::Close),
        Command::PShopClose => C::ShopClose,
        Command::PShopBuy => {
            C::ShopBuy { item: g.item_def(0, "item")?, stock: g.u16(1, "stock")?, amount: g.u16(2, "amount")? }
        }
        Command::PShopSell => {
            C::ShopSell { item: g.item_def(0, "item")?, stock: g.u16(1, "stock")?, amount: g.u16(2, "amount")? }
        }
        Command::PPlayerAttack => C::PlayerAttack { player: g.player(0)? },
        Command::PPlayerFollow => C::PlayerFollow { player: g.player(0)? },
        Command::PPlayerUseItem => C::PlayerUseItem { player: g.player(0)?, slot: g.slot(1, "item")? },
        Command::PPlayerCast => C::PlayerCast { spell: g.spell(0)?, player: g.player(1)? },
        Command::PTradeRequest => C::TradeRequest { player: g.player(0)? },
        Command::PTradeAccept => C::TradeAccept,
        Command::PTradeConfirm => C::TradeConfirm,
        Command::PTradeDecline => C::TradeDecline,
        Command::PTradeOffer => C::TradeOffer(g.offer(PACKET_TRADE_ITEMS)?),
        Command::PDuelRequest => C::DuelRequest { player: g.player(0)? },
        Command::PDuelRules => C::DuelRules {
            no_retreat: g.flag(0, "noRetreat")?,
            no_magic: g.flag(1, "noMagic")?,
            no_prayer: g.flag(2, "noPrayer")?,
            no_weapons: g.flag(3, "noWeapons")?,
        },
        Command::PDuelOffer => C::DuelOffer(g.offer(PACKET_DUEL_ITEMS)?),
        Command::PDuelAccept => C::DuelAccept,
        Command::PDuelConfirm => C::DuelConfirm,
        Command::PDuelDecline => C::DuelDecline,
        Command::PChat => C::Chat { text: g.text(0, "line", PACKET_LINE, false)? },
        Command::PCommand => C::ChatCommand { line: g.text(0, "line", PACKET_LINE, false)? },
        Command::PPrivateMessage => C::PrivateMessage {
            name: g.text(0, "name", PACKET_NAME, false)?,
            text: g.text(1, "line", PACKET_LINE, false)?,
        },
        Command::PFriendAdd => C::FriendAdd { name: g.text(0, "name", PACKET_NAME, false)? },
        Command::PFriendRemove => C::FriendRemove { name: g.text(0, "name", PACKET_NAME, true)? },
        Command::PIgnoreAdd => C::IgnoreAdd { name: g.text(0, "name", PACKET_NAME, false)? },
        Command::PIgnoreRemove => C::IgnoreRemove { name: g.text(0, "name", PACKET_NAME, true)? },
        Command::PIgnoreAddDelayed => C::IgnoreAddDelayed { name: g.text(0, "name", PACKET_NAME, false)? },
        Command::PPrivacy => C::Privacy {
            chat: g.u8(0, "chat")?,
            private: g.u8(1, "private")?,
            trade: g.u8(2, "trade")?,
            duel: g.u8(3, "duel")?,
        },
        Command::PGameSetting => C::GameSetting { index: g.u8(0, "index")?, value: g.u8(1, "value")? },
        Command::PAppearance => {
            let b = g.list(0, "parts", 10, "numbers")?;
            let mut out = [0u8; 10];
            if b.len() != 10 {
                return g.err("parts is not 10 numbers from 0 to 255");
            }
            for (o, v) in out.iter_mut().zip(&b) {
                *o = g.whole_of(v, "a part", 0.0, 255.0)? as u8;
            }
            C::Appearance(out)
        }
        Command::PSkipTutorial => C::SkipTutorial,
        Command::PLeaveBlackHole => C::LeaveBlackHole,
        _ => unreachable!("bot.{} is no packet call", cmd.as_str()),
    })
}

/// What `cmd`'s command `c` costs beside its call's `command_cost`, which holds its bytes with its lists and texts empty:
/// `PACKET_BYTE` a byte of the rest, as the link writes it, which it is written for here.
pub fn charge(cmd: Command, c: &C, out: &mut Out) -> u32 {
    out.0.clear();
    c.write(out);
    PACKET_BYTE * (out.0.len() as u32).saturating_sub(cmd.packet_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each `bot.packet` call's command as `command` makes it, its lists and texts empty and a PIN given.
    fn smallest(cmd: Command) -> C {
        let s = || Item::Slot(1);
        match cmd {
            Command::PWalk => C::Walk { x: 1, y: 2, steps: Vec::new() },
            Command::PWalkToEntity => C::WalkToEntity { x: 1, y: 2, steps: Vec::new() },
            Command::PLogout => C::Logout,
            Command::PConfirmLogout => C::ConfirmLogout,
            Command::PTake => C::Take { x: 1, y: 2, item: 3 },
            Command::PAnswer => C::Answer { option: 1 },
            Command::PCombatStyle => C::CombatStyle { style: 1 },
            Command::PSleepWord => C::SleepWord { word: String::new() },
            Command::PNpcTalk => C::NpcTalk { npc: 1 },
            Command::PNpcCommand => C::NpcCommand { npc: 1 },
            Command::PNpcCommand2 => C::NpcCommand2 { npc: 1 },
            Command::PNpcAttack => C::NpcAttack { npc: 1 },
            Command::PNpcUseItem => C::NpcUseItem { npc: 1, slot: 2 },
            Command::PNpcCast => C::NpcCast { spell: 1, npc: 2 },
            Command::PObjectCommand => C::ObjectCommand { x: 1, y: 2 },
            Command::PObjectCommand2 => C::ObjectCommand2 { x: 1, y: 2 },
            Command::PObjectUseItem => C::ObjectUseItem { x: 1, y: 2, slot: 3 },
            Command::PObjectCast => C::ObjectCast { spell: 1, x: 2, y: 3 },
            Command::PBoundaryCommand => C::BoundaryCommand { x: 1, y: 2, dir: 3 },
            Command::PBoundaryCommand2 => C::BoundaryCommand2 { x: 1, y: 2, dir: 3 },
            Command::PBoundaryUseItem => C::BoundaryUseItem { x: 1, y: 2, dir: 3, item: s() },
            Command::PGroundUseItem => C::GroundUseItem { x: 1, y: 2, slot: 3, item: 4 },
            Command::PGroundCast => C::GroundCast { spell: 1, x: 2, y: 3, item: 4 },
            Command::PLandCast => C::LandCast { spell: 1, x: 2, y: 3 },
            Command::PSelfCast => C::SelfCast { spell: 1 },
            Command::PItemCast => C::ItemCast { spell: 1, slot: 2 },
            Command::PItemUseItem => C::ItemUseItem { on: 1, using: 2 },
            Command::PItemCommand => C::ItemCommand { item: s(), amount: 1, command: 0 },
            Command::PItemDrop => C::ItemDrop { item: s(), amount: 1 },
            Command::PEquip => C::Equip { slot: 1 },
            Command::PUnequip => C::Unequip { slot: 1 },
            Command::PRemoveWorn => C::RemoveWorn { slot: 1 },
            Command::PPrayerOn => C::PrayerOn { prayer: 1 },
            Command::PPrayerOff => C::PrayerOff { prayer: 1 },
            Command::PBankClose => C::BankClose,
            Command::PBankWithdraw => C::BankWithdraw { item: 1, amount: 2, noted: false },
            Command::PBankDeposit => C::BankDeposit { item: 1, amount: 2 },
            Command::PBankDepositInventory => C::BankDepositInventory,
            Command::PBankDepositWorn => C::BankDepositWorn,
            Command::PBankWear => C::BankWear { index: 1 },
            Command::PBankDepositWornItem => C::BankDepositWornItem { slot: 1 },
            Command::PBankSavePreset => C::BankSavePreset { preset: 1 },
            Command::PBankLoadPreset => C::BankLoadPreset { preset: 1 },
            Command::PBankCertMode => C::BankCertMode { on: true },
            Command::PBankNoteMode => C::BankNoteMode { on: true },
            Command::PItemMove => C::ItemMove { how: Move::BankSwap, from: 1, to: 2 },
            Command::PCancelBatch => C::CancelBatch,
            Command::PBankPin => C::BankPin { pin: Some("1234".into()) },
            Command::PAuctionBuy => C::Auction(Auction::Buy { auction: 1, amount: 2 }),
            Command::PAuctionCreate => C::Auction(Auction::Create { item: 1, amount: 2, price: 3 }),
            Command::PAuctionCancel => C::Auction(Auction::Cancel { auction: 1 }),
            Command::PAuctionRefresh => C::Auction(Auction::Refresh),
            Command::PAuctionClose => C::Auction(Auction::Close),
            Command::PShopClose => C::ShopClose,
            Command::PShopBuy => C::ShopBuy { item: 1, stock: 2, amount: 3 },
            Command::PShopSell => C::ShopSell { item: 1, stock: 2, amount: 3 },
            Command::PPlayerAttack => C::PlayerAttack { player: 1 },
            Command::PPlayerFollow => C::PlayerFollow { player: 1 },
            Command::PPlayerUseItem => C::PlayerUseItem { player: 1, slot: 2 },
            Command::PPlayerCast => C::PlayerCast { spell: 1, player: 2 },
            Command::PTradeRequest => C::TradeRequest { player: 1 },
            Command::PTradeAccept => C::TradeAccept,
            Command::PTradeConfirm => C::TradeConfirm,
            Command::PTradeDecline => C::TradeDecline,
            Command::PTradeOffer => C::TradeOffer(Vec::new()),
            Command::PDuelRequest => C::DuelRequest { player: 1 },
            Command::PDuelRules => {
                C::DuelRules { no_retreat: true, no_magic: false, no_prayer: true, no_weapons: false }
            }
            Command::PDuelOffer => C::DuelOffer(Vec::new()),
            Command::PDuelAccept => C::DuelAccept,
            Command::PDuelConfirm => C::DuelConfirm,
            Command::PDuelDecline => C::DuelDecline,
            Command::PChat => C::Chat { text: String::new() },
            Command::PCommand => C::ChatCommand { line: String::new() },
            Command::PPrivateMessage => C::PrivateMessage { name: String::new(), text: String::new() },
            Command::PFriendAdd => C::FriendAdd { name: String::new() },
            Command::PFriendRemove => C::FriendRemove { name: String::new() },
            Command::PIgnoreAdd => C::IgnoreAdd { name: String::new() },
            Command::PIgnoreRemove => C::IgnoreRemove { name: String::new() },
            Command::PIgnoreAddDelayed => C::IgnoreAddDelayed { name: String::new() },
            Command::PPrivacy => C::Privacy { chat: 1, private: 0, trade: 1, duel: 0 },
            Command::PGameSetting => C::GameSetting { index: 1, value: 1 },
            Command::PAppearance => C::Appearance([1; 10]),
            Command::PSkipTutorial => C::SkipTutorial,
            Command::PLeaveBlackHole => C::LeaveBlackHole,
            _ => unreachable!("bot.{} is no packet call", cmd.as_str()),
        }
    }

    /// api.rs's bytes of each call's command, which its `command_cost` holds, are the writer's.
    #[test]
    fn each_calls_bytes_as_the_cost_holds_them_are_the_writers() {
        let mut out = Out(Vec::new());
        let mut n = 0;
        for &cmd in Command::ALL.iter().filter(|c| c.is_packet()) {
            let c = smallest(cmd);
            assert_eq!(charge(cmd, &c, &mut out), 0, "bot.{}: {} bytes", cmd.as_str(), out.0.len());
            assert_eq!(out.0.len() as u32, cmd.packet_bytes(), "bot.{}", cmd.as_str());
            n += 1;
        }
        assert_eq!(n, 84, "every command of the link but the heartbeat, the auction's one a call each");
    }

    /// The rest of a command's bytes, its lists' and its texts', are charged a byte each.
    #[test]
    fn a_walks_steps_a_lines_bytes_and_an_offers_items_are_charged_a_byte_each() {
        let mut out = Out(Vec::new());
        let walk = C::Walk { x: 1, y: 2, steps: vec![(1, 1); PACKET_STEPS] };
        assert_eq!(charge(Command::PWalk, &walk, &mut out), PACKET_BYTE * 2 * PACKET_STEPS as u32);
        let chat = C::Chat { text: "é".repeat(PACKET_LINE) };
        assert_eq!(charge(Command::PChat, &chat, &mut out), PACKET_BYTE * 2 * PACKET_LINE as u32);
        let item = Offered { item: 10, amount: 5, noted: false };
        let offer = C::TradeOffer(vec![item; PACKET_TRADE_ITEMS]);
        assert_eq!(charge(Command::PTradeOffer, &offer, &mut out), PACKET_BYTE * 7 * PACKET_TRADE_ITEMS as u32);
        let cancel = C::BankPin { pin: None };
        assert_eq!(charge(Command::PBankPin, &cancel, &mut out), 2 * PACKET_BYTE, "the client's \"cancel\"");
    }
}
