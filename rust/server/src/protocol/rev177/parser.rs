//! `Payload177Parser.parse` (parsers/impl/Payload177Parser.java:277-711) and the 115 and 140 parsers it was copied
//! from, under each family's map.
//!
//! - Nothing is caught: an opcode outside the map is a `switch` on a null enum, and a read past the payload throws,
//!   as the custom parser's do (:283), so the rest of the player's tick is skipped.
//! - LOGIN, REGISTER_ACCOUNT, FORGOT_PASSWORD, RECOVERY_ATTEMPT and SEND_DEBUG_INFO have no case and parse to none.
//! - Names are username hashes, chat is [`chat_compression`]'s code (115's [`chat115`]), commands and sleep words
//!   newline strings. The security blocks carry the session id the player logged in with (:555).
//! - 115 and 140 read a class byte after the appearance (Payload140Parser.java:300-319); 115 reads a shop's stock as
//!   a short (Payload115Parser.java:347), 140 a report without its reason (Payload140Parser.java:677-683).

use super::chat115;
use super::revision::Revision;
use crate::fault::{Fault, Kind};
use crate::net::Frame;
use crate::protocol::chat_compression;
use crate::protocol::decoder::Decoder;
use crate::protocol::inbound::{self, Inbound, Op, Point};
use crate::protocol::malformed_packet::malformed;
use crate::protocol::names::hash_to_username;
use crate::protocol::packet_reader::PacketReader;
use crate::protocol::parse_context::ParseContext;
use crate::protocol::rev235;
use fastrsc_java::string as jstr;

/// The `Classes` ordinal of each class index 115 and 140 send (Payload140Parser.java:302-318).
const CLASSES: [i32; 5] = [0, 1, 2, 4, 5];

pub struct Parser {
    revision: Revision,
}

impl Parser {
    pub fn of(r: Revision) -> Parser {
        Parser { revision: r }
    }

    /// The record, or none where upstream's parse returns null.
    ///
    /// A `MalformedPacket` for an opcode outside the family's map; an error where upstream's reads throw.
    pub fn parse(r: Revision, opcode: i32, payload: &[u8], c: &dyn ParseContext) -> Result<Option<Inbound>, Fault> {
        let Some(op) = r.op(opcode) else {
            return Err(malformed(format!("opcode {opcode} is not in {}'s map", r.name())));
        };
        read(r, op, &mut PacketReader::new(payload), c)
    }
}

impl Decoder for Parser {
    fn decode(&self, f: &Frame, c: &dyn ParseContext) -> Result<Option<Inbound>, Fault> {
        Parser::parse(self.revision, f.opcode, &f.payload, c)
    }
}

/// `new int[count]`, which throws for a count below 0.
fn array(count: i32) -> Result<Vec<i32>, Fault> {
    if count < 0 {
        return Err(Fault::new(Kind::Runtime, "java.lang.NegativeArraySizeException", Some(count.to_string())));
    }
    Ok(vec![0; count as usize])
}

fn read(r: Revision, op: Op, r#in: &mut PacketReader, c: &dyn ParseContext) -> Result<Option<Inbound>, Fault> {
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
            let mut chosen_class = -1;
            if r != Revision::R177 {
                let index = r#in.read_byte()?;
                chosen_class = if index >= 0 && index < CLASSES.len() as i32 { CLASSES[index as usize] } else { -1 };
            }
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
                pk_mode: 0,
                ironman_mode: -1,
                is_one_xp: -1,
            })
        }
        Op::QuestionDialogAnswer => Inbound::MenuOption(inbound::MenuOption { op, option: r#in.read_byte()? }),
        Op::ChatMessage => Inbound::Chat(inbound::Chat { op, message: chat(r, &r#in.rest()?, c)? }),
        Op::Command => Inbound::Command(inbound::Command { op, command: r#in.read_string() }),
        Op::SocialAddFriend | Op::SocialRemoveFriend | Op::SocialAddIgnore | Op::SocialRemoveIgnore => {
            Inbound::Friend(inbound::Friend { op, player: hash_to_username(r#in.read_long()?), message: None })
        }
        Op::SocialSendPrivateMessage => {
            let player = hash_to_username(r#in.read_long()?);
            Inbound::Friend(inbound::Friend { op, player, message: Some(chat(r, &r#in.rest()?, c)?) })
        }
        Op::BankClose => {
            Inbound::Bank(inbound::Bank { op, catalog_id: 0, amount: 0, noted: false, magic_number: 0, preset_slot: 0 })
        }
        Op::BankWithdraw | Op::BankDeposit => Inbound::Bank(inbound::Bank {
            op,
            catalog_id: r#in.read_short()?,
            amount: r#in.read_short()?,
            noted: false,
            magic_number: 0,
            preset_slot: 0,
        }),
        Op::ShopClose => Inbound::Shop(inbound::Shop { op, catalog_id: 0, stock_amount: 0, price: 0, amount: 0 }),
        Op::ShopBuy | Op::ShopSell => Inbound::Shop(inbound::Shop {
            op,
            catalog_id: r#in.read_short()?,
            stock_amount: if r == Revision::R115 { r#in.read_short()? } else { r#in.read_int()? },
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
        // The target first and the spell last (:437-460).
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
            let mut ids = array(count)?;
            let mut amounts = array(count)?;
            read_offer(r#in, &mut ids, &mut amounts)?;
            Inbound::PlayerDuel(inbound::PlayerDuel {
                op,
                target_player_id: 0,
                duel_count: count,
                duel_catalog_ids: Some(ids),
                duel_amounts: Some(amounts),
                duel_noted: Some(vec![false; count as usize]),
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
        Op::DuelFirstAccepted | Op::DuelDeclined | Op::DuelSecondAccepted => Inbound::PlayerDuel(inbound::PlayerDuel {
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
        }),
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
            let mut ids = array(count)?;
            let mut amounts = array(count)?;
            read_offer(r#in, &mut ids, &mut amounts)?;
            Inbound::PlayerTrade(inbound::PlayerTrade {
                op,
                target_player_id: 0,
                trade_count: count,
                trade_catalog_ids: Some(ids),
                trade_amounts: Some(amounts),
                trade_noted: Some(vec![false; count as usize]),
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
            // 115 has no sound setting (Payload115Parser.java:512-522).
            let sound = if index == 3 && r != Revision::R115 { value } else { 0 };
            Inbound::GameSetting(inbound::GameSetting {
                op,
                index,
                value,
                camera_mode_auto: if index == 0 { value } else { 0 },
                player_killer: 0,
                mouse_button_one: if index == 2 { value } else { 0 },
                sound_disabled: sound,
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
        Op::ChangePass => change_password(op, r#in, c)?,
        Op::SetRecovery => set_recovery(op, r#in, c)?,
        Op::SetDetails => rev235::Parser::set_details(op, r#in)?,
        Op::CancelRecoveryRequest | Op::ChangeRecoveryRequest | Op::ChangeDetailsRequest => {
            Inbound::SecuritySettings(inbound::SecuritySettings {
                op,
                passwords: None,
                questions: None,
                answers: None,
                details: None,
            })
        }
        // 177 sends the reason, 64 added apart from the later eras' (:657-663); 140 none
        // (Payload140Parser.java:677-683).
        Op::ReportAbuse => {
            let target = hash_to_username(r#in.read_long()?);
            Inbound::Report(inbound::Report {
                op,
                target_player_name: target,
                reason: if r == Revision::R177 { i32::from((r#in.read_byte()? | 64) as i8) } else { 0 },
                suggests_or_mutes: 0,
            })
        }
        Op::SleepwordEntered => Inbound::Sleep(inbound::Sleep { op, sleep_delay: 0, sleep_word: r#in.read_string() }),
        Op::Heartbeat | Op::Logout | Op::ConfirmLogout => Inbound::NoPayload(inbound::NoPayload { op }),
        Op::WalkToPoint | Op::WalkToEntity => {
            let first = point(r#in)?;
            let n = r#in.readable() / 2;
            let mut steps: Vec<Point> = Vec::with_capacity(n as usize);
            for _ in 0..n {
                let dx = r#in.read_byte()?;
                steps.push(Point::new(dx, r#in.read_byte()?));
            }
            Inbound::Walk(inbound::Walk { op, first_step: first, steps })
        }
        Op::KnownPlayers => {
            let count = r#in.read_short()?;
            let mut indices = array(count)?;
            let mut appearances = array(count)?;
            for i in 0..count as usize {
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

fn chat(r: Revision, data: &[u8], c: &dyn ParseContext) -> Result<String, Fault> {
    if r == Revision::R115 { Ok(chat115::decode(data, c.jag_words())) } else { chat_compression::decompress(data) }
}

fn point(r#in: &mut PacketReader) -> Result<Point, Fault> {
    let x = r#in.read_short()?;
    Ok(Point::new(x, r#in.read_short()?))
}

/// An offer's items (:476-480, :503-507): each an id and an amount, none noted.
fn read_offer(r#in: &mut PacketReader, ids: &mut [i32], amounts: &mut [i32]) -> Result<(), Fault> {
    for slot in 0..ids.len() {
        ids[slot] = r#in.read_short()?;
        amounts[slot] = r#in.read_int()?;
    }
    Ok(())
}

/// CHANGE_PASS (:549-589): six RSA blocks of seven characters each, held to the player's session id.
fn change_password(op: Op, r#in: &mut PacketReader, c: &dyn ParseContext) -> Result<Inbound, Fault> {
    if !c.security_change_allowed(op) {
        return rev235::Parser::skip_blocks(op, r#in, 6);
    }
    let mut data = [0u8; 42];
    let mut session = c.session_id();
    let errored = rev235::Parser::blocks(r#in, c, 6, &mut data, &mut session)?;
    let old = jstr::trim(&jstr::decode_utf8(&data[0..20])).to_string();
    let next = jstr::trim(&jstr::decode_utf8(&data[20..42])).to_string();
    Ok(Inbound::SecuritySettings(inbound::SecuritySettings {
        op,
        passwords: if errored { None } else { Some(vec![old, next]) },
        questions: None,
        answers: None,
        details: None,
    }))
}

/// SET_RECOVERY (:590-639): per question its length and text, then its answer's length and RSA blocks.
fn set_recovery(op: Op, r#in: &mut PacketReader, c: &dyn ParseContext) -> Result<Inbound, Fault> {
    let mut session = c.session_id();
    let mut errored = false;
    // Undeciphered when the handler would refuse it (D-change-password-rate).
    let decipher = c.security_change_allowed(op);
    let mut questions: Vec<String> = vec![String::new(); 5];
    let mut answers: Vec<String> = vec![String::new(); 5];
    for i in 0..5 {
        let length = r#in.read_unsigned_byte()?;
        questions[i] = jstr::decode_utf8(&r#in.read_bytes(length)?);
        let answer_length = r#in.read_unsigned_byte()?;
        let blocks = (f64::from(answer_length) / 7.0).ceil() as i32;
        let mut data = vec![0u8; blocks as usize * 7];
        if !decipher {
            rev235::Parser::skip(r#in, blocks)?;
            continue;
        }
        errored |= rev235::Parser::blocks(r#in, c, blocks, &mut data, &mut session)?;
        answers[i] = jstr::trim(&jstr::decode_utf8(&data)).to_string();
    }
    Ok(Inbound::SecuritySettings(if errored || !decipher {
        inbound::SecuritySettings { op, passwords: None, questions: None, answers: None, details: None }
    } else {
        inbound::SecuritySettings {
            op,
            passwords: None,
            questions: Some(questions),
            answers: Some(answers),
            details: None,
        }
    }))
}
