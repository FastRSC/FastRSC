//! The 69 and 38 families' parser (`fastrsc.server.protocol.rev69.Parser`).
//!
//! - Nothing is caught: an opcode outside the map is a `switch` on a null enum, and a read past the payload throws.
//! - LOGIN and REGISTER_ACCOUNT have no case and parse to none.
//! - Chat is plain text to a newline; a line starting with "/" or "::" is a command (:246-263). A private message is
//!   a name hash, a length byte and that many characters (:264-275); the length is read unsigned, a
//!   deliberate deviation (design §2, U50).
//! - A spell is its book and its index there ([`inbound::Spell::RETRO`]); a shop packet the price; a trade offer's
//!   amounts are unsigned shorts; the appearance carries a class and a PK mode, the privacy settings the hidden
//!   status and a byte the parser skips, a password change only the new password.

use super::revision;
use crate::fault::{Fault, Kind};
use crate::net::Frame;
use crate::protocol::decoder::Decoder;
use crate::protocol::inbound::{self, Inbound, Op, Point};
use crate::protocol::malformed_packet::malformed;
use crate::protocol::names::hash_to_username;
use crate::protocol::packet_reader::PacketReader;
use crate::protocol::parse_context::ParseContext;
use fastrsc_java::string as jstr;

pub struct Parser;

/// `new int[count]`, and `new boolean[count]`, of a count read from the packet: a negative one throws.
fn array_length(count: i32) -> Result<usize, Fault> {
    usize::try_from(count)
        .map_err(|_| Fault::new(Kind::Runtime, "java.lang.NegativeArraySizeException", Some(count.to_string())))
}

impl Decoder for Parser {
    fn decode(&self, f: &Frame, _c: &dyn ParseContext) -> Result<Option<Inbound>, Fault> {
        Parser::parse(f.opcode, &f.payload)
    }
}

impl Parser {
    /// The record, or none where upstream's parse returns null.
    ///
    /// An error: a `MalformedPacket` for an opcode outside the map, and where upstream's reads throw.
    pub fn parse(opcode: i32, payload: &[u8]) -> Result<Option<Inbound>, Fault> {
        let Some(op) = revision::op(opcode) else {
            return Err(malformed(format!("opcode {opcode} is not in 69's map")));
        };
        read(op, &mut PacketReader::new(payload))
    }
}

fn read(op: Op, r#in: &mut PacketReader) -> Result<Option<Inbound>, Fault> {
    Ok(Some(match op {
        Op::CombatStyleChanged => Inbound::CombatStyle(inbound::CombatStyle { op, style: r#in.read_byte()? }),
        Op::PlayerAppearanceChange => {
            let head_restrictions = r#in.read_byte()?;
            let head_type = r#in.read_byte()?;
            let body_type = r#in.read_byte()?;
            let must_equal2 = r#in.read_byte()?;
            let hair = r#in.read_byte()?;
            let top = r#in.read_byte()?;
            let trousers = r#in.read_byte()?;
            let skin = r#in.read_byte()?;
            // Adventurer, warrior, wizard, necromancer and ranger, Classes' first five (:217-234).
            let index = r#in.read_byte()?;
            let chosen_class = if (0..=4).contains(&index) { index } else { -1 };
            Inbound::PlayerAppearance(inbound::PlayerAppearance {
                op,
                head_restrictions,
                head_type,
                body_type,
                must_equal2,
                hair_colour: hair,
                top_colour: top,
                trouser_colour: trousers,
                skin_colour: skin,
                chosen_class,
                pk_mode: r#in.read_byte()?,
                ironman_mode: -1,
                is_one_xp: -1,
            })
        }
        Op::QuestionDialogAnswer => Inbound::MenuOption(inbound::MenuOption { op, option: r#in.read_byte()? }),
        Op::ChatMessage => {
            let message = r#in.read_string();
            if let Some(command) = message.strip_prefix('/') {
                return Ok(Some(Inbound::Command(inbound::Command { op: Op::Command, command: command.to_string() })));
            }
            if let Some(command) = message.strip_prefix("::") {
                return Ok(Some(Inbound::Command(inbound::Command { op: Op::Command, command: command.to_string() })));
            }
            Inbound::Chat(inbound::Chat { op, message })
        }
        Op::SocialAddFriend | Op::SocialRemoveFriend | Op::SocialAddIgnore | Op::SocialRemoveIgnore => {
            Inbound::Friend(inbound::Friend { op, player: hash_to_username(r#in.read_long()?), message: None })
        }
        Op::SocialSendPrivateMessage => {
            let player = hash_to_username(r#in.read_long()?);
            let length = r#in.read_unsigned_byte()?;
            Inbound::Friend(inbound::Friend { op, player, message: Some(r#in.read_fixed_string(length)) })
        }
        Op::ShopClose => Inbound::Shop(inbound::Shop { op, catalog_id: 0, stock_amount: 0, price: 0, amount: 0 }),
        Op::ShopBuy | Op::ShopSell => Inbound::Shop(inbound::Shop {
            op,
            catalog_id: r#in.read_short()?,
            stock_amount: 0,
            price: r#in.read_unsigned_short()?,
            amount: 1,
        }),
        Op::ItemUnequipFromInventory | Op::ItemEquipFromInventory => {
            Inbound::Equip(inbound::Equip { op, slot_index: r#in.read_short()? })
        }
        Op::GroundItemUseItem => {
            let at = point(r#in)?;
            let ground_item_id = r#in.read_short()?;
            Inbound::ItemOnGroundItem(inbound::ItemOnGroundItem {
                op,
                ground_item_coord: at,
                slot_index: r#in.read_short()?,
                ground_item_id,
            })
        }
        Op::ItemUseItem => Inbound::ItemOnItem(inbound::ItemOnItem {
            op,
            slot_index1: r#in.read_short()?,
            slot_index2: r#in.read_short()?,
        }),
        Op::UseWithBoundary => {
            let at = point(r#in)?;
            let direction = r#in.read_byte()?;
            Inbound::ItemOnObject(inbound::ItemOnObject {
                op,
                coord_object: at,
                direction,
                slot_id: r#in.read_short()?,
                item_id: 0,
            })
        }
        Op::UseItemOnScenery => Inbound::ItemOnObject(inbound::ItemOnObject {
            op,
            coord_object: point(r#in)?,
            direction: 0,
            slot_id: r#in.read_short()?,
            item_id: 0,
        }),
        Op::NpcUseItem | Op::PlayerUseItem => Inbound::ItemOnMob(inbound::ItemOnMob {
            op,
            server_index: r#in.read_short()?,
            slot_index: r#in.read_short()?,
        }),
        Op::GroundItemTake => Inbound::TargetPosition(inbound::TargetPosition {
            op,
            coordinate: point(r#in)?,
            item_id: r#in.read_short()?,
        }),
        Op::ItemCommand | Op::ItemDrop => Inbound::ItemCommand(inbound::ItemCommand {
            op,
            index: r#in.read_short()?,
            amount: 1,
            real_index: 0,
            command_index: 0,
        }),
        Op::ObjectCommand | Op::ObjectCommand2 => {
            Inbound::TargetObject(inbound::TargetObject { op, coord_object: point(r#in)?, direction: 0 })
        }
        Op::InteractWithBoundary | Op::InteractWithBoundary2 => Inbound::TargetObject(inbound::TargetObject {
            op,
            coord_object: point(r#in)?,
            direction: r#in.read_byte()?,
        }),
        Op::NpcAttack | Op::NpcTalkTo | Op::PlayerAttack | Op::PlayerFollow => {
            Inbound::TargetMob(inbound::TargetMob { op, server_index: r#in.read_short()? })
        }
        Op::CastOnSelf => Inbound::Spell(inbound::Spell {
            op,
            spell: spell(r#in)?,
            target_index: 0,
            target_coord: None,
            direction: 0,
        }),
        Op::PlayerCastPvp | Op::CastOnNpc | Op::CastOnInventoryItem => {
            let target = r#in.read_short()?;
            Inbound::Spell(inbound::Spell {
                op,
                spell: spell(r#in)?,
                target_index: target,
                target_coord: None,
                direction: 0,
            })
        }
        Op::CastOnBoundary => {
            let at = point(r#in)?;
            let direction = r#in.read_byte()?;
            Inbound::Spell(inbound::Spell {
                op,
                spell: spell(r#in)?,
                target_index: 0,
                target_coord: Some(at),
                direction,
            })
        }
        Op::CastOnScenery | Op::CastOnLand => {
            let at = point(r#in)?;
            Inbound::Spell(inbound::Spell {
                op,
                spell: spell(r#in)?,
                target_index: 0,
                target_coord: Some(at),
                direction: 0,
            })
        }
        Op::CastOnGroundItem => {
            let at = point(r#in)?;
            let target = r#in.read_short()?;
            Inbound::Spell(inbound::Spell {
                op,
                spell: spell(r#in)?,
                target_index: target,
                target_coord: Some(at),
                direction: 0,
            })
        }
        Op::PlayerInitTradeRequest => Inbound::PlayerTrade(inbound::PlayerTrade {
            op,
            target_player_id: r#in.read_short()?,
            trade_count: 0,
            trade_catalog_ids: None,
            trade_amounts: None,
            trade_noted: None,
            trade_accepted: 0,
        }),
        Op::PlayerAcceptedInitTradeRequest => Inbound::PlayerTrade(inbound::PlayerTrade {
            op,
            target_player_id: 0,
            trade_count: 0,
            trade_catalog_ids: None,
            trade_amounts: None,
            trade_noted: None,
            trade_accepted: r#in.read_byte()?,
        }),
        Op::PlayerDeclinedTrade => Inbound::PlayerTrade(inbound::PlayerTrade {
            op,
            target_player_id: 0,
            trade_count: 0,
            trade_catalog_ids: None,
            trade_amounts: None,
            trade_noted: None,
            trade_accepted: 0,
        }),
        Op::PlayerAddedItemsToTradeOffer => {
            let count = r#in.read_byte()?;
            let mut ids = vec![0; array_length(count)?];
            let mut amounts = vec![0; array_length(count)?];
            for slot in 0..ids.len() {
                ids[slot] = r#in.read_short()?;
                amounts[slot] = r#in.read_unsigned_short()?;
            }
            Inbound::PlayerTrade(inbound::PlayerTrade {
                op,
                target_player_id: 0,
                trade_count: count,
                trade_catalog_ids: Some(ids),
                trade_amounts: Some(amounts),
                trade_noted: Some(vec![false; array_length(count)?]),
                trade_accepted: 0,
            })
        }
        Op::KnownPlayers => {
            let count = r#in.read_short()?;
            let mut indices = vec![0; array_length(count)?];
            let mut appearances = vec![0; array_length(count)?];
            for i in 0..indices.len() {
                indices[i] = r#in.read_short()?;
                appearances[i] = r#in.read_short()?;
            }
            Inbound::KnownPlayers(inbound::KnownPlayers {
                op,
                player_count: count,
                player_server_index: indices,
                player_server_appearance_id: appearances,
            })
        }
        // 1 is the PK mode, and there is no sound setting (:469-482).
        Op::GameSettingsChanged => {
            let index = r#in.read_byte()?;
            let value = r#in.read_byte()?;
            Inbound::GameSetting(inbound::GameSetting {
                op,
                index,
                value,
                camera_mode_auto: if index == 0 { value } else { 0 },
                player_killer: if index == 1 { value } else { 0 },
                mouse_button_one: if index == 2 { value } else { 0 },
                sound_disabled: 0,
            })
        }
        Op::PrivacySettingsChanged => {
            let hide_status = r#in.read_byte()?;
            let block_chat = r#in.read_byte()?;
            let block_private = r#in.read_byte()?;
            let block_trade = r#in.read_byte()?;
            r#in.read_byte()?;
            Inbound::PrivacySettings(inbound::PrivacySettings {
                op,
                hide_status,
                block_chat,
                block_private,
                block_trade,
                block_duel: 0,
            })
        }
        Op::ChangePass => Inbound::SecuritySettings(inbound::SecuritySettings {
            op,
            passwords: Some(vec![String::new(), jstr::trim(&r#in.read_fixed_string(20)).to_string()]),
            questions: None,
            answers: None,
            details: None,
        }),
        Op::Heartbeat | Op::ConfirmLogout => Inbound::NoPayload(inbound::NoPayload { op }),
        Op::WalkToPoint | Op::WalkToEntity => {
            let first = point(r#in)?;
            let n = r#in.readable() / 2;
            let mut steps = Vec::with_capacity(n as usize);
            for _ in 0..n {
                let dx = r#in.read_byte()?;
                steps.push(Point::new(dx, r#in.read_byte()?));
            }
            Inbound::Walk(inbound::Walk { op, first_step: first, steps })
        }
        Op::SendDebugInfo => Inbound::DebugInfo(inbound::DebugInfo { op, info_string: r#in.read_string() }),
        _ => return Ok(None),
    }))
}

/// The book byte, 1 for the evil book and anything else the good one, then the index in it
/// (Payload69Parser.java:389-430); -1 for an index past the book's five, which upstream parses to a null spell.
fn spell(r#in: &mut PacketReader) -> Result<i32, Fault> {
    let evil = r#in.read_byte()? == 1;
    let index = r#in.read_byte()?;
    if !(0..=4).contains(&index) {
        return Ok(-1);
    }
    Ok(inbound::Spell::RETRO + (if evil { 5 } else { 0 }) + index)
}

fn point(r#in: &mut PacketReader) -> Result<Point, Fault> {
    let x = r#in.read_short()?;
    Ok(Point::new(x, r#in.read_short()?))
}
