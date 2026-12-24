//! `Payload203Parser.parse` (parsers/impl/Payload203Parser.java:48-485) under a family's map, as the 196 to 202
//! parsers hand it their packets; for 196 to 201 `Payload201Parser`'s bank reads first
//! (Payload201Parser.java:50-72).
//!
//! - Nothing throws: the whole switch sits in a `try` that swallows any exception (:54, :476-477), so a payload too
//!   short for its fields, an opcode outside the map (the `switch` of a null enum) and a chat line that does not
//!   decode all parse to none.
//! - LOGIN, opcodes 0 and 1, has no case, so it parses to none too (:483).
//! - Names are username hashes, chat is [`chat_compression`]'s code, commands and sleep words newline strings.

use super::revision::Revision;
use crate::fault::{Fault, Kind};
use crate::net::Frame;
use crate::protocol::chat_compression;
use crate::protocol::decoder::Decoder;
use crate::protocol::inbound::{self, Inbound, Op, Point};
use crate::protocol::names::hash_to_username;
use crate::protocol::packet_reader::PacketReader;
use crate::protocol::parse_context::ParseContext;

pub struct Parser {
    revision: Revision,
}

/// `new int[count]`, and `new boolean[count]`, of a count read from the packet: a negative one throws.
fn array_length(count: i32) -> Result<usize, Fault> {
    usize::try_from(count)
        .map_err(|_| Fault::new(Kind::Runtime, "java.lang.NegativeArraySizeException", Some(count.to_string())))
}

impl Parser {
    pub fn of(r: Revision) -> Parser {
        Parser { revision: r }
    }

    /// The record, or none where upstream's parse returns null.
    pub fn parse(r: Revision, opcode: i32, payload: &[u8]) -> Result<Option<Inbound>, Fault> {
        let Some(op) = r.op(opcode) else {
            return Ok(None);
        };
        match Parser::read(r, op, &mut PacketReader::new(payload)) {
            Err(e) if e.is_runtime() => Ok(None),
            other => other,
        }
    }

    fn read(r: Revision, op: Op, r#in: &mut PacketReader) -> Result<Option<Inbound>, Fault> {
        Ok(Some(match op {
            Op::CombatStyleChanged => Inbound::CombatStyle(inbound::CombatStyle { op, style: r#in.read_byte()? }),
            Op::PlayerAppearanceChange => Inbound::PlayerAppearance(inbound::PlayerAppearance {
                op,
                head_restrictions: r#in.read_byte()?,
                head_type: r#in.read_byte()?,
                body_type: r#in.read_byte()?,
                must_equal2: r#in.read_byte()?,
                hair_colour: r#in.read_byte()?,
                top_colour: r#in.read_byte()?,
                trouser_colour: r#in.read_byte()?,
                skin_colour: r#in.read_byte()?,
                chosen_class: -1,
                pk_mode: 0,
                ironman_mode: -1,
                is_one_xp: -1,
            }),
            Op::QuestionDialogAnswer => Inbound::MenuOption(inbound::MenuOption { op, option: r#in.read_byte()? }),
            Op::ChatMessage => {
                Inbound::Chat(inbound::Chat { op, message: chat_compression::decompress(&r#in.rest()?)? })
            }
            Op::Command => Inbound::Command(inbound::Command { op, command: r#in.read_string() }),
            Op::SocialAddFriend | Op::SocialRemoveFriend | Op::SocialAddIgnore | Op::SocialRemoveIgnore => {
                Inbound::Friend(inbound::Friend { op, player: hash_to_username(r#in.read_long()?), message: None })
            }
            Op::SocialSendPrivateMessage => {
                let player = hash_to_username(r#in.read_long()?);
                Inbound::Friend(inbound::Friend {
                    op,
                    player,
                    message: Some(chat_compression::decompress(&r#in.rest()?)?),
                })
            }
            Op::BankClose => Inbound::Bank(inbound::Bank {
                op,
                catalog_id: 0,
                amount: 0,
                noted: false,
                magic_number: 0,
                preset_slot: 0,
            }),
            // 196 to 201: the id and the amount, no magic number (Payload201Parser.java:56-62).
            Op::BankWithdraw | Op::BankDeposit => {
                if r.bank_without_magic() {
                    Inbound::Bank(inbound::Bank {
                        op,
                        catalog_id: r#in.read_short()?,
                        amount: r#in.read_short()?,
                        noted: false,
                        magic_number: 0,
                        preset_slot: 0,
                    })
                } else {
                    Inbound::Bank(inbound::Bank {
                        op,
                        catalog_id: r#in.read_short()?,
                        amount: r#in.read_short()?,
                        noted: false,
                        magic_number: r#in.read_int()?,
                        preset_slot: 0,
                    })
                }
            }
            Op::ShopClose => Inbound::Shop(inbound::Shop { op, catalog_id: 0, stock_amount: 0, price: 0, amount: 0 }),
            Op::ShopBuy | Op::ShopSell => Inbound::Shop(inbound::Shop {
                op,
                catalog_id: r#in.read_short()?,
                stock_amount: r#in.read_int()?,
                price: 0,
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
            Op::Blink => Inbound::TargetPosition(inbound::TargetPosition { op, coordinate: point(r#in)?, item_id: 0 }),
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
            Op::NpcAttack | Op::NpcCommand | Op::NpcTalkTo | Op::PlayerAttack | Op::PlayerFollow => {
                Inbound::TargetMob(inbound::TargetMob { op, server_index: r#in.read_short()? })
            }
            // The target first and the spell last (:210-232).
            Op::CastOnSelf => Inbound::Spell(inbound::Spell {
                op,
                spell: r#in.read_short()?,
                target_index: 0,
                target_coord: None,
                direction: 0,
            }),
            Op::PlayerCastPvp | Op::CastOnNpc | Op::CastOnInventoryItem => {
                let target = r#in.read_short()?;
                Inbound::Spell(inbound::Spell {
                    op,
                    spell: r#in.read_short()?,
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
                    spell: r#in.read_short()?,
                    target_index: 0,
                    target_coord: Some(at),
                    direction,
                })
            }
            Op::CastOnScenery | Op::CastOnLand => {
                let at = point(r#in)?;
                Inbound::Spell(inbound::Spell {
                    op,
                    spell: r#in.read_short()?,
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
                    spell: r#in.read_short()?,
                    target_index: target,
                    target_coord: Some(at),
                    direction: 0,
                })
            }
            Op::PlayerDuel => Inbound::PlayerDuel(inbound::PlayerDuel {
                op,
                target_player_id: r#in.read_short()?,
                duel_count: 0,
                duel_catalog_ids: None,
                duel_amounts: None,
                duel_noted: None,
                disallow_retreat: 0,
                disallow_magic: 0,
                disallow_prayer: 0,
                disallow_weapons: 0,
            }),
            Op::DuelOfferItem => {
                let count = r#in.read_byte()?;
                let mut ids = vec![0; array_length(count)?];
                let mut amounts = vec![0; array_length(count)?];
                read_offer(r#in, &mut ids, &mut amounts)?;
                Inbound::PlayerDuel(inbound::PlayerDuel {
                    op,
                    target_player_id: 0,
                    duel_count: count,
                    duel_catalog_ids: Some(ids),
                    duel_amounts: Some(amounts),
                    duel_noted: Some(vec![false; array_length(count)?]),
                    disallow_retreat: 0,
                    disallow_magic: 0,
                    disallow_prayer: 0,
                    disallow_weapons: 0,
                })
            }
            Op::DuelFirstSettingsChanged => Inbound::PlayerDuel(inbound::PlayerDuel {
                op,
                target_player_id: 0,
                duel_count: 0,
                duel_catalog_ids: None,
                duel_amounts: None,
                duel_noted: None,
                disallow_retreat: r#in.read_byte()?,
                disallow_magic: r#in.read_byte()?,
                disallow_prayer: r#in.read_byte()?,
                disallow_weapons: r#in.read_byte()?,
            }),
            Op::DuelFirstAccepted | Op::DuelDeclined | Op::DuelSecondAccepted => {
                Inbound::PlayerDuel(inbound::PlayerDuel {
                    op,
                    target_player_id: 0,
                    duel_count: 0,
                    duel_catalog_ids: None,
                    duel_amounts: None,
                    duel_noted: None,
                    disallow_retreat: 0,
                    disallow_magic: 0,
                    disallow_prayer: 0,
                    disallow_weapons: 0,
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
            Op::PlayerAddedItemsToTradeOffer => {
                let count = r#in.read_byte()?;
                let mut ids = vec![0; array_length(count)?];
                let mut amounts = vec![0; array_length(count)?];
                read_offer(r#in, &mut ids, &mut amounts)?;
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
            Op::PlayerAcceptedInitTradeRequest | Op::PlayerAcceptedTrade | Op::PlayerDeclinedTrade => {
                Inbound::PlayerTrade(inbound::PlayerTrade {
                    op,
                    target_player_id: 0,
                    trade_count: 0,
                    trade_catalog_ids: None,
                    trade_amounts: None,
                    trade_noted: None,
                    trade_accepted: 0,
                })
            }
            Op::PrayerActivated | Op::PrayerDeactivated => {
                Inbound::Prayer(inbound::Prayer { op, prayer_id: r#in.read_byte()? })
            }
            Op::GameSettingsChanged => {
                let index = r#in.read_byte()?;
                let value = r#in.read_byte()?;
                Inbound::GameSetting(inbound::GameSetting {
                    op,
                    index,
                    value,
                    camera_mode_auto: if index == 0 { value } else { 0 },
                    player_killer: 0,
                    mouse_button_one: if index == 2 { value } else { 0 },
                    sound_disabled: if index == 3 { value } else { 0 },
                })
            }
            Op::PrivacySettingsChanged => Inbound::PrivacySettings(inbound::PrivacySettings {
                op,
                hide_status: 0,
                block_chat: r#in.read_byte()?,
                block_private: r#in.read_byte()?,
                block_trade: r#in.read_byte()?,
                block_duel: r#in.read_byte()?,
            }),
            // The reason with 32 added, apart from the other eras' reasons (:430-436).
            Op::ReportAbuse => Inbound::Report(inbound::Report {
                op,
                target_player_name: hash_to_username(r#in.read_long()?),
                reason: i32::from((r#in.read_byte()? | 32) as i8),
                suggests_or_mutes: r#in.read_byte()?,
            }),
            Op::SleepwordEntered => {
                Inbound::Sleep(inbound::Sleep { op, sleep_delay: 0, sleep_word: r#in.read_string() })
            }
            Op::Heartbeat | Op::Logout | Op::ConfirmLogout => Inbound::NoPayload(inbound::NoPayload { op }),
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
            _ => return Ok(None),
        }))
    }

    /// `isPossiblyValid` (Payload203Parser.java:492-655) under the family's map, as the decoder asks it of a frame
    /// with a one-byte length (RSCProtocolDecoder.java:189-204); for 196 to 201 a bank packet is four bytes
    /// (Payload201Parser.java:74-87). `length` counts the opcode. An op with no case, LOGIN's, is invalid.
    pub fn possibly_valid(r: Revision, opcode: i32, length: i32) -> bool {
        let Some(op) = r.op(opcode) else {
            return false;
        };
        let n = length.wrapping_sub(1);
        match op {
            Op::Heartbeat
            | Op::ConfirmLogout
            | Op::Logout
            | Op::DuelFirstAccepted
            | Op::DuelDeclined
            | Op::DuelSecondAccepted
            | Op::ShopClose
            | Op::PlayerAcceptedInitTradeRequest
            | Op::PlayerDeclinedTrade
            | Op::PlayerAcceptedTrade
            | Op::BankClose => n == 0,
            Op::WalkToEntity | Op::WalkToPoint => n >= 4,
            Op::CombatStyleChanged | Op::QuestionDialogAnswer | Op::PrayerActivated | Op::PrayerDeactivated => n == 1,
            Op::PlayerAppearanceChange | Op::CastOnGroundItem | Op::GroundItemUseItem => n == 8,
            Op::SocialAddIgnore
            | Op::SocialAddFriend
            | Op::SocialSendPrivateMessage
            | Op::SocialRemoveFriend
            | Op::SocialRemoveIgnore => n >= 8,
            Op::DuelFirstSettingsChanged
            | Op::CastOnNpc
            | Op::NpcUseItem
            | Op::PlayerCastPvp
            | Op::PlayerUseItem
            | Op::CastOnInventoryItem
            | Op::ItemUseItem
            | Op::ObjectCommand
            | Op::ObjectCommand2
            | Op::PrivacySettingsChanged => n == 4,
            Op::DuelOfferItem
            | Op::PlayerAddedItemsToTradeOffer
            | Op::ChatMessage
            | Op::Command
            | Op::SleepwordEntered => n >= 1,
            Op::InteractWithBoundary | Op::InteractWithBoundary2 => n == 5,
            Op::CastOnBoundary | Op::UseWithBoundary => n == 7,
            Op::NpcTalkTo
            | Op::NpcCommand
            | Op::NpcAttack
            | Op::PlayerAttack
            | Op::PlayerDuel
            | Op::PlayerInitTradeRequest
            | Op::PlayerFollow
            | Op::ItemUnequipFromInventory
            | Op::ItemEquipFromInventory
            | Op::ItemCommand
            | Op::ItemDrop
            | Op::CastOnSelf
            | Op::GameSettingsChanged => n == 2,
            // A genuine client bug, garbage after the item, between 179 and 204 (:575-580).
            Op::GroundItemTake => n >= 6,
            Op::CastOnLand | Op::CastOnScenery | Op::UseItemOnScenery | Op::ShopBuy | Op::ShopSell => n == 6,
            Op::ReportAbuse => n == 10,
            Op::BankWithdraw | Op::BankDeposit => {
                if r.bank_without_magic() {
                    n == 4
                } else {
                    n >= 8
                }
            }
            Op::KnownPlayers => n >= 2,
            _ => false,
        }
    }
}

impl Decoder for Parser {
    fn decode(&self, f: &Frame, _c: &dyn ParseContext) -> Result<Option<Inbound>, Fault> {
        Parser::parse(self.revision, f.opcode, &f.payload)
    }
}

fn point(r#in: &mut PacketReader) -> Result<Point, Fault> {
    let x = r#in.read_short()?;
    Ok(Point::new(x, r#in.read_short()?))
}

/// An offer's items (:249-253, :276-280): each an id and an amount, none noted.
fn read_offer(r#in: &mut PacketReader, ids: &mut [i32], amounts: &mut [i32]) -> Result<(), Fault> {
    for slot in 0..ids.len() {
        ids[slot] = r#in.read_short()?;
        amounts[slot] = r#in.read_int()?;
    }
    Ok(())
}
