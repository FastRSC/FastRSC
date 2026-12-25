//! `HostedEncoder`: a custom client's packet, as the custom parser read it, into the hosted command that
//! [`hosted_decoder`] reads into the same record in the same parse state (docs/hosted-engine.md §4): what a replay that
//! plays a recorded custom connection as a seat sends in its place.
//! A deliberate deviation (design §2, D-hosted-engine).

use crate::fault::Fault;
use crate::net::Frame;
use crate::protocol::chat_cipher;
use crate::protocol::decoder::Decoder;
use crate::protocol::hosted_decoder as hd;
use crate::protocol::inbound::{self, Inbound, Op, Point};
use crate::protocol::malformed_packet::MALFORMED_PACKET;
use crate::protocol::parse_context::ParseContext;

/// The command, its kind then its fields, that reads into `in_` under `c`; none where none does: an op no command
/// makes, or a field no command carries (a line that is not UTF-8, a sleep word's other delay). An error where the
/// decoder fails other than as a malformed packet.
pub fn command(in_: &Inbound, c: &dyn ParseContext) -> Result<Option<Vec<u8>>, Fault> {
    let mut o = Out { b: Vec::new() };
    let made = match in_ {
        Inbound::NoPayload(n) => match n.op {
            Op::Heartbeat => o.kind(hd::HEARTBEAT),
            Op::Logout => o.kind(hd::LOGOUT),
            Op::ConfirmLogout => o.kind(hd::CONFIRM_LOGOUT),
            Op::SkipTutorial => o.kind(hd::SKIP_TUTORIAL),
            Op::OnBlackHole => o.kind(hd::LEAVE_BLACK_HOLE),
            _ => false,
        },
        Inbound::Walk(w) => walk(&mut o, w),
        Inbound::TargetPosition(t) => {
            t.op == Op::GroundItemTake && o.kind(hd::TAKE) && o.point(Some(t.coordinate)) && o.u16(t.item_id)
        }
        Inbound::MenuOption(m) => o.kind(hd::ANSWER) && o.u8(m.option),
        Inbound::CombatStyle(s) => o.kind(hd::COMBAT_STYLE) && o.u8(s.style),
        Inbound::Sleep(s) => sleep_word(&mut o, s),
        Inbound::TargetMob(t) => {
            (match t.op {
                Op::NpcTalkTo => o.kind(hd::NPC_TALK),
                Op::NpcCommand => o.kind(hd::NPC_COMMAND),
                Op::NpcCommand2 => o.kind(hd::NPC_COMMAND2),
                Op::NpcAttack => o.kind(hd::NPC_ATTACK),
                Op::PlayerAttack => o.kind(hd::PLAYER_ATTACK),
                Op::PlayerFollow => o.kind(hd::PLAYER_FOLLOW),
                _ => false,
            }) && o.u16(t.server_index)
        }
        Inbound::ItemOnMob(m) => {
            (match m.op {
                Op::NpcUseItem => o.kind(hd::NPC_USE_ITEM),
                Op::PlayerUseItem => o.kind(hd::PLAYER_USE_ITEM),
                _ => false,
            }) && o.u16(m.server_index)
                && o.u16(m.slot_index)
        }
        Inbound::Spell(s) => spell(&mut o, s, c),
        Inbound::TargetObject(t) => match t.op {
            Op::ObjectCommand => o.kind(hd::OBJECT_COMMAND) && o.point(Some(t.coord_object)),
            Op::ObjectCommand2 => o.kind(hd::OBJECT_COMMAND2) && o.point(Some(t.coord_object)),
            Op::InteractWithBoundary => {
                o.kind(hd::BOUNDARY_COMMAND) && o.point(Some(t.coord_object)) && o.u8(t.direction)
            }
            Op::InteractWithBoundary2 => {
                o.kind(hd::BOUNDARY_COMMAND2) && o.point(Some(t.coord_object)) && o.u8(t.direction)
            }
            _ => false,
        },
        Inbound::ItemOnObject(i) => match i.op {
            Op::UseItemOnScenery => o.kind(hd::OBJECT_USE_ITEM) && o.point(Some(i.coord_object)) && o.u16(i.slot_id),
            Op::UseWithBoundary => {
                o.kind(hd::BOUNDARY_USE_ITEM)
                    && o.point(Some(i.coord_object))
                    && o.u8(i.direction)
                    && o.u16(i.slot_id)
                    && o.u16(i.item_id)
            }
            _ => false,
        },
        Inbound::ItemOnGroundItem(g) => {
            o.kind(hd::GROUND_USE_ITEM)
                && o.point(Some(g.ground_item_coord))
                && o.u16(g.slot_index)
                && o.u16(g.ground_item_id)
        }
        Inbound::ItemOnItem(i) => o.kind(hd::ITEM_USE_ITEM) && o.u16(i.slot_index1) && o.u16(i.slot_index2),
        Inbound::ItemCommand(i) => match i.op {
            Op::ItemCommand => {
                o.kind(hd::ITEM_COMMAND)
                    && o.u16(i.index)
                    && o.u32(i.amount)
                    && o.u16(i.real_index)
                    && o.u8(i.command_index)
            }
            // Without drop amounts the record's worn item's id is the amount's high half.
            Op::ItemDrop => {
                o.kind(hd::ITEM_DROP)
                    && o.u16(i.index)
                    && if c.want_drop_x() {
                        o.u32(i.amount) && o.u16(i.real_index)
                    } else {
                        o.u32(i.real_index << 16 | 1) && o.u16(0)
                    }
            }
            _ => false,
        },
        Inbound::Equip(e) => match e.op {
            Op::ItemEquipFromInventory => o.kind(hd::EQUIP) && o.u16(e.slot_index),
            Op::ItemUnequipFromInventory => o.kind(hd::UNEQUIP) && o.u16(e.slot_index),
            Op::ItemUnequipFromEquipment => o.kind(hd::REMOVE_WORN) && o.u8(e.slot_index),
            Op::ItemEquipFromBank => o.kind(hd::BANK_WEAR) && o.u16(e.slot_index),
            Op::ItemRemoveToBank => o.kind(hd::BANK_DEPOSIT_WORN_ITEM) && o.u8(e.slot_index),
            _ => false,
        },
        Inbound::Prayer(p) => {
            (match p.op {
                Op::PrayerActivated => o.kind(hd::PRAYER_ON),
                Op::PrayerDeactivated => o.kind(hd::PRAYER_OFF),
                _ => false,
            }) && o.u8(p.prayer_id)
        }
        Inbound::Bank(b) => match b.op {
            Op::BankClose => o.kind(hd::BANK_CLOSE),
            Op::BankWithdraw => {
                o.kind(hd::BANK_WITHDRAW) && o.u16(b.catalog_id) && o.u32(b.amount) && o.u8(i32::from(b.noted))
            }
            Op::BankDeposit => o.kind(hd::BANK_DEPOSIT) && o.u16(b.catalog_id) && o.u32(b.amount),
            Op::BankDepositAllFromInventory => o.kind(hd::BANK_DEPOSIT_INVENTORY),
            Op::BankDepositAllFromEquipment => o.kind(hd::BANK_DEPOSIT_WORN),
            Op::BankSavePreset => o.kind(hd::BANK_SAVE_PRESET) && o.u16(b.preset_slot),
            Op::BankLoadPreset => o.kind(hd::BANK_LOAD_PRESET) && o.u16(b.preset_slot),
            _ => false,
        },
        Inbound::Options(x) => options(&mut o, x),
        Inbound::Shop(s) => match s.op {
            Op::ShopClose => o.kind(hd::SHOP_CLOSE),
            Op::ShopBuy => o.kind(hd::SHOP_BUY) && o.u16(s.catalog_id) && o.u16(s.stock_amount) && o.u16(s.amount),
            Op::ShopSell => o.kind(hd::SHOP_SELL) && o.u16(s.catalog_id) && o.u16(s.stock_amount) && o.u16(s.amount),
            _ => false,
        },
        Inbound::PlayerTrade(t) => match t.op {
            Op::PlayerInitTradeRequest => o.kind(hd::TRADE_REQUEST) && o.u16(t.target_player_id),
            Op::PlayerAcceptedInitTradeRequest => o.kind(hd::TRADE_ACCEPT),
            Op::PlayerAcceptedTrade => o.kind(hd::TRADE_CONFIRM),
            Op::PlayerDeclinedTrade => o.kind(hd::TRADE_DECLINE),
            Op::PlayerAddedItemsToTradeOffer => {
                o.kind(hd::TRADE_OFFER)
                    && o.offer(
                        t.trade_count,
                        t.trade_catalog_ids.as_deref(),
                        t.trade_amounts.as_deref(),
                        t.trade_noted.as_deref(),
                    )
            }
            _ => false,
        },
        Inbound::PlayerDuel(d) => match d.op {
            Op::PlayerDuel => o.kind(hd::DUEL_REQUEST) && o.u16(d.target_player_id),
            Op::DuelFirstSettingsChanged => {
                o.kind(hd::DUEL_RULES)
                    && o.u8(d.disallow_retreat)
                    && o.u8(d.disallow_magic)
                    && o.u8(d.disallow_prayer)
                    && o.u8(d.disallow_weapons)
            }
            Op::DuelOfferItem => {
                o.kind(hd::DUEL_OFFER)
                    && o.offer(
                        d.duel_count,
                        d.duel_catalog_ids.as_deref(),
                        d.duel_amounts.as_deref(),
                        d.duel_noted.as_deref(),
                    )
            }
            Op::DuelFirstAccepted => o.kind(hd::DUEL_ACCEPT),
            Op::DuelSecondAccepted => o.kind(hd::DUEL_CONFIRM),
            Op::DuelDeclined => o.kind(hd::DUEL_DECLINE),
            _ => false,
        },
        // Opcode 197 with no duel to decline.
        Inbound::SecuritySettings(s) => {
            s.op == Op::ChangeRecoveryRequest && !c.duel_declinable() && o.kind(hd::DUEL_DECLINE)
        }
        Inbound::Chat(m) => o.kind(hd::CHAT) && o.str(&m.message),
        Inbound::Command(m) => o.kind(hd::COMMAND) && o.line(&m.command),
        Inbound::Friend(f) => match f.op {
            Op::SocialSendPrivateMessage => {
                o.kind(hd::PRIVATE_MESSAGE)
                    && o.line(&f.player)
                    && o.str(f.message.as_deref().expect("a private message's record holds its line"))
            }
            Op::SocialAddFriend => o.kind(hd::FRIEND_ADD) && o.line(&f.player),
            Op::SocialRemoveFriend => o.kind(hd::FRIEND_REMOVE) && o.null_line(&f.player, &[]),
            Op::SocialAddIgnore => o.kind(hd::IGNORE_ADD) && o.line(&f.player),
            Op::SocialRemoveIgnore => o.kind(hd::IGNORE_REMOVE) && o.null_line(&f.player, &[]),
            Op::SocialAddDelayedIgnore => o.kind(hd::IGNORE_ADD_DELAYED) && o.line(&f.player),
            _ => false,
        },
        Inbound::PrivacySettings(p) => {
            o.kind(hd::PRIVACY)
                && o.u8(p.block_chat)
                && o.u8(p.block_private)
                && o.u8(p.block_trade)
                && o.u8(p.block_duel)
        }
        Inbound::GameSetting(g) => o.kind(hd::GAME_SETTING) && o.u8(g.index) && o.u8(g.value),
        Inbound::PlayerAppearance(a) => {
            o.kind(hd::APPEARANCE)
                && o.u8(a.head_restrictions)
                && o.u8(a.head_type)
                && o.u8(a.body_type)
                && o.u8(a.must_equal2)
                && o.u8(a.hair_colour)
                && o.u8(a.top_colour)
                && o.u8(a.trouser_colour)
                && o.u8(a.skin_colour)
                && o.u8(a.ironman_mode)
                && o.u8(a.is_one_xp)
        }
        _ => false,
    };
    if !made {
        return Ok(None);
    }
    let out = o.b;
    // A record a field cannot carry (out of a field's range, a text the client never writes) is no command's.
    let fields = out[1..].to_vec();
    let frame = Frame {
        opcode: i32::from(out[0]),
        length: fields.len() as i32,
        payload: fields,
        joined: true,
        hosted: true,
        relabel: false,
        map: false,
    };
    match hd::INSTANCE.decode(&frame, c) {
        Ok(back) => Ok(if same(in_, back.as_ref()) { Some(out) } else { None }),
        Err(e) if e.exception == MALFORMED_PACKET => Ok(None),
        Err(e) => Err(e),
    }
}

fn walk(o: &mut Out, w: &inbound::Walk) -> bool {
    let kind = match w.op {
        Op::WalkToPoint => hd::WALK,
        Op::WalkToEntity => hd::WALK_TO_ENTITY,
        _ => 0,
    };
    if kind == 0 || w.steps.len() > 255 {
        return false;
    }
    o.kind(kind);
    o.point(Some(w.first_step));
    o.u8(w.steps.len() as i32);
    for p in &w.steps {
        o.u8(p.x);
        o.u8(p.y);
    }
    true
}

fn spell(o: &mut Out, s: &inbound::Spell, c: &dyn ParseContext) -> bool {
    match s.op {
        Op::CastOnNpc => o.kind(hd::NPC_CAST) && o.u16(s.spell) && o.u16(s.target_index),
        Op::PlayerCastPvp => o.kind(hd::PLAYER_CAST) && o.u16(s.spell) && o.u16(s.target_index),
        Op::CastOnScenery => o.kind(hd::OBJECT_CAST) && o.u16(s.spell) && o.point(s.target_coord),
        Op::CastOnLand => o.kind(hd::LAND_CAST) && o.u16(s.spell) && o.point(s.target_coord),
        Op::CastOnGroundItem => {
            o.kind(hd::GROUND_CAST) && o.u16(s.spell) && o.point(s.target_coord) && o.u16(s.target_index)
        }
        Op::CastOnSelf => o.kind(hd::SELF_CAST) && o.u16(s.spell),
        Op::CastOnInventoryItem => c.logged_in() && o.kind(hd::ITEM_CAST) && o.u16(s.spell) && o.u16(s.target_index),
        _ => false,
    }
}

fn options(o: &mut Out, x: &inbound::Options) -> bool {
    match x.index {
        0 => o.kind(hd::BANK_CERT_MODE) && o.u8(x.value),
        1 => o.kind(hd::BANK_NOTE_MODE) && o.u8(x.value),
        2..=5 => o.kind(hd::ITEM_MOVE) && o.u8(x.index) && o.u32(x.slot) && o.u32(x.to),
        6 => o.kind(hd::CANCEL_BATCH),
        8 => o.kind(hd::BANK_PIN) && o.u8(x.value) && o.line(x.pin.as_deref().unwrap_or("")),
        10 => o.kind(hd::AUCTION) && o.u8(x.value) && o.u32(x.id) && o.u32(x.amount) && o.u32(x.price),
        _ => false,
    }
}

/// The word, its delay byte the client's.
fn sleep_word(o: &mut Out, s: &inbound::Sleep) -> bool {
    let units: Vec<u16> = s.sleep_word.encode_utf16().collect();
    s.op == Op::SleepwordEntered
        && units.len() >= 2
        && units[0] == 1
        && o.kind(hd::SLEEP_WORD)
        && o.null_line_units(&units[1..], &[])
}

/// Whether two records are equal: opcode 197's record by its op alone, as it carries no fields.
fn same(a: &Inbound, b: Option<&Inbound>) -> bool {
    match (a, b) {
        (Inbound::SecuritySettings(x), Some(Inbound::SecuritySettings(y))) => {
            x.op == y.op
                && x.passwords.is_none()
                && y.passwords.is_none()
                && x.questions.is_none()
                && y.questions.is_none()
                && x.answers.is_none()
                && y.answers.is_none()
                && x.details.is_none()
                && y.details.is_none()
        }
        (a, Some(b)) => a == b,
        (_, None) => false,
    }
}

/// The command's bytes; each write answers true, so a record's fields chain with `&&`.
struct Out {
    b: Vec<u8>,
}

impl Out {
    fn kind(&mut self, k: i32) -> bool {
        self.u8(k)
    }

    fn u8(&mut self, v: i32) -> bool {
        self.b.push(v as u8);
        true
    }

    fn u16(&mut self, v: i32) -> bool {
        self.b.push((v >> 8) as u8);
        self.b.push(v as u8);
        true
    }

    fn u32(&mut self, v: i32) -> bool {
        self.u16(((v as u32) >> 16) as i32) && self.u16(v)
    }

    fn point(&mut self, p: Option<Point>) -> bool {
        match p {
            Some(p) => self.u16(p.x) && self.u16(p.y),
            None => false,
        }
    }

    fn str(&mut self, s: &str) -> bool {
        let x = s.as_bytes();
        if x.len() > 0xFFFF {
            return false;
        }
        self.u16(x.len() as i32);
        self.b.extend_from_slice(x);
        true
    }

    /// A line as the parser read it, each byte a char: its bytes, which the client wrote as UTF-8.
    fn line(&mut self, s: &str) -> bool {
        let x: Vec<u8> = s.encode_utf16().map(|u| u as u8).collect();
        self.str(&String::from_utf8_lossy(&x))
    }

    /// A name the client wrote between zeros, each char as its byte, read back after `before`.
    fn null_line(&mut self, s: &str, before: &[u16]) -> bool {
        let units: Vec<u16> = s.encode_utf16().collect();
        self.null_line_units(&units, before)
    }

    fn null_line_units(&mut self, s: &[u16], before: &[u16]) -> bool {
        let lead = before.len() + 1;
        if !(s.starts_with(before) && s.get(before.len()) == Some(&0) && s.ends_with(&[0]) && s.len() > lead) {
            return false;
        }
        let inner = &s[lead..s.len() - 1];
        let t: String = inner.iter().map(|ch| chat_cipher::client_char(*ch as u8)).collect();
        self.str(&t)
    }

    fn offer(&mut self, n: i32, ids: Option<&[i32]>, amounts: Option<&[i32]>, noted: Option<&[bool]>) -> bool {
        let Some(ids) = ids else {
            return false;
        };
        if n < 0 || n > i32::from(i8::MAX) || ids.len() != n as usize {
            return false;
        }
        let amounts = amounts.expect("an offer's record holds its amounts");
        let noted = noted.expect("an offer's record holds its notes");
        self.u8(n);
        for i in 0..n as usize {
            self.u16(ids[i]);
            self.u32(amounts[i]);
            self.u8(i32::from(noted[i]));
        }
        true
    }
}
