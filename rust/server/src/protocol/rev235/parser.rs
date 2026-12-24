//! `Payload235Parser` (parsers/impl/Payload235Parser.java): a 235 client's packets into their records.
//!
//! - Its map (:22-266), the four shared opcodes resolved by state at parse time (:268-306).
//! - No length test: a payload too short for its fields throws on the read, and so does an opcode outside the map,
//!   on the `switch` of a null enum (:314).
//! - LOGIN, REGISTER_ACCOUNT, FORGOT_PASSWORD and RECOVERY_ATTEMPT have no case, so they parse to null (:723-729).

use crate::fault::Fault;
use crate::net::Frame;
use crate::protocol::decoder::Decoder;
use crate::protocol::inbound::{self, Inbound, Op, Point};
use crate::protocol::malformed_packet::malformed;
use crate::protocol::packet_reader::PacketReader;
use crate::protocol::parse_context::ParseContext;
use fastrsc_java::string as jstr;
use std::collections::BTreeSet;

pub struct Parser;

const PAIRS: [(u8, Op); 70] = [
    (67, Op::Heartbeat),
    (16, Op::WalkToEntity),
    (187, Op::WalkToPoint),
    (31, Op::ConfirmLogout),
    (102, Op::Logout),
    (59, Op::Blink),
    (29, Op::CombatStyleChanged),
    (116, Op::QuestionDialogAnswer),
    (235, Op::PlayerAppearanceChange),
    (132, Op::SocialAddIgnore),
    (195, Op::SocialAddFriend),
    (218, Op::SocialSendPrivateMessage),
    (167, Op::SocialRemoveFriend),
    (241, Op::SocialRemoveIgnore),
    (176, Op::DuelFirstAccepted),
    (33, Op::DuelOfferItem),
    (77, Op::DuelSecondAccepted),
    (14, Op::InteractWithBoundary),
    (127, Op::InteractWithBoundary2),
    (180, Op::CastOnBoundary),
    (161, Op::UseWithBoundary),
    (153, Op::NpcTalkTo),
    (202, Op::NpcCommand),
    (190, Op::NpcAttack),
    (50, Op::CastOnNpc),
    (135, Op::NpcUseItem),
    (229, Op::PlayerCastPvp),
    (113, Op::PlayerUseItem),
    (171, Op::PlayerAttack),
    (103, Op::PlayerDuel),
    (142, Op::PlayerInitTradeRequest),
    (165, Op::PlayerFollow),
    (249, Op::CastOnGroundItem),
    (53, Op::GroundItemUseItem),
    (91, Op::ItemUseItem),
    (170, Op::ItemUnequipFromInventory),
    (169, Op::ItemEquipFromInventory),
    (90, Op::ItemCommand),
    (246, Op::ItemDrop),
    (137, Op::CastOnSelf),
    (158, Op::CastOnLand),
    (136, Op::ObjectCommand),
    (79, Op::ObjectCommand2),
    (99, Op::CastOnScenery),
    (115, Op::UseItemOnScenery),
    (166, Op::ShopClose),
    (236, Op::ShopBuy),
    (221, Op::ShopSell),
    (55, Op::PlayerAcceptedInitTradeRequest),
    (230, Op::PlayerDeclinedTrade),
    (46, Op::PlayerAddedItemsToTradeOffer),
    (104, Op::PlayerAcceptedTrade),
    (60, Op::PrayerActivated),
    (254, Op::PrayerDeactivated),
    (111, Op::GameSettingsChanged),
    (216, Op::ChatMessage),
    (38, Op::Command),
    (64, Op::PrivacySettingsChanged),
    (206, Op::ReportAbuse),
    (212, Op::BankClose),
    (22, Op::BankWithdraw),
    (23, Op::BankDeposit),
    (45, Op::SleepwordEntered),
    (84, Op::SkipTutorial),
    (0, Op::Login),
    (2, Op::RegisterAccount),
    (25, Op::ChangePass),
    (208, Op::SetRecovery),
    (253, Op::SetDetails),
    (196, Op::CancelRecoveryRequest),
];

const MAP: [Option<Op>; 256] = {
    let mut map = [None; 256];
    let mut i = 0;
    while i < PAIRS.len() {
        map[PAIRS[i].0 as usize] = Some(PAIRS[i].1);
        i += 1;
    }
    map
};

impl Parser {
    /// `toOpcodeEnum` and `resolveOpcode` (:22-306): none outside the map.
    pub fn op(opcode: i32, length: i32, c: &dyn ParseContext) -> Option<Op> {
        match opcode {
            4 => Some(if c.logged_in() { Op::CastOnInventoryItem } else { Op::ForgotPassword }),
            8 => Some(if c.logged_in() { Op::DuelFirstSettingsChanged } else { Op::RecoveryAttempt }),
            197 => Some(if c.duel_declinable() { Op::DuelDeclined } else { Op::ChangeRecoveryRequest }),
            247 => Some(if length > 1 { Op::GroundItemTake } else { Op::ChangeDetailsRequest }),
            _ => {
                if (0..256).contains(&opcode) {
                    MAP[opcode as usize]
                } else {
                    None
                }
            }
        }
    }

    /// Every op the map or the shared opcodes' resolutions give.
    pub fn ops() -> BTreeSet<Op> {
        let mut out = BTreeSet::from([
            Op::CastOnInventoryItem,
            Op::ForgotPassword,
            Op::DuelFirstSettingsChanged,
            Op::RecoveryAttempt,
            Op::DuelDeclined,
            Op::ChangeRecoveryRequest,
            Op::GroundItemTake,
            Op::ChangeDetailsRequest,
        ]);
        for o in MAP.into_iter().flatten() {
            out.insert(o);
        }
        out
    }

    /// `parse` (:308-731).
    ///
    /// `length` is `Packet.getLength`, which tells the two packets opcode 247 is apart (:297-303).
    pub fn parse(opcode: i32, payload: &[u8], length: i32, c: &dyn ParseContext) -> Result<Option<Inbound>, Fault> {
        let Some(op) = Parser::op(opcode, length, c) else {
            return Err(malformed(format!("opcode {opcode} is not in the 235 map")));
        };
        let mut r = PacketReader::new(payload);
        let r = &mut r;
        Ok(Some(match op {
            Op::CombatStyleChanged => Inbound::CombatStyle(inbound::CombatStyle { op, style: r.read_byte()? }),
            Op::PlayerAppearanceChange => Inbound::PlayerAppearance(inbound::PlayerAppearance {
                op,
                head_restrictions: r.read_byte()?,
                head_type: r.read_byte()?,
                body_type: r.read_byte()?,
                must_equal2: r.read_byte()?,
                hair_colour: r.read_byte()?,
                top_colour: r.read_byte()?,
                trouser_colour: r.read_byte()?,
                skin_colour: r.read_byte()?,
                chosen_class: -1,
                pk_mode: 0,
                ironman_mode: -1,
                is_one_xp: -1,
            }),
            Op::QuestionDialogAnswer => Inbound::MenuOption(inbound::MenuOption { op, option: r.read_byte()? }),
            Op::ChatMessage => Inbound::Chat(inbound::Chat { op, message: r.read_encrypted_string()? }),
            Op::Command => Inbound::Command(inbound::Command { op, command: r.read_zero_padded_string()? }),
            Op::SocialAddFriend | Op::SocialRemoveFriend | Op::SocialAddIgnore | Op::SocialRemoveIgnore => {
                Inbound::Friend(inbound::Friend { op, player: r.read_zero_padded_string()?, message: None })
            }
            Op::SocialSendPrivateMessage => Inbound::Friend(inbound::Friend {
                op,
                player: r.read_zero_padded_string()?,
                message: Some(r.read_encrypted_string()?),
            }),
            Op::BankClose => Inbound::Bank(inbound::Bank {
                op,
                catalog_id: 0,
                amount: 0,
                noted: false,
                magic_number: 0,
                preset_slot: 0,
            }),
            Op::BankWithdraw | Op::BankDeposit => Inbound::Bank(inbound::Bank {
                op,
                catalog_id: r.read_short()?,
                amount: r.read_int()?,
                noted: false,
                magic_number: r.read_int()?,
                preset_slot: 0,
            }),
            Op::ShopClose => Inbound::Shop(inbound::Shop { op, catalog_id: 0, stock_amount: 0, price: 0, amount: 0 }),
            Op::ShopBuy | Op::ShopSell => Inbound::Shop(inbound::Shop {
                op,
                catalog_id: r.read_short()?,
                stock_amount: r.read_unsigned_short()?,
                price: 0,
                amount: r.read_unsigned_short()?,
            }),
            Op::ItemUnequipFromInventory | Op::ItemEquipFromInventory => {
                Inbound::Equip(inbound::Equip { op, slot_index: r.read_short()? })
            }
            Op::GroundItemUseItem => {
                let at = point(r)?;
                let ground_item_id = r.read_short()?;
                Inbound::ItemOnGroundItem(inbound::ItemOnGroundItem {
                    op,
                    ground_item_coord: at,
                    slot_index: r.read_short()?,
                    ground_item_id,
                })
            }
            Op::ItemUseItem => Inbound::ItemOnItem(inbound::ItemOnItem {
                op,
                slot_index1: r.read_short()?,
                slot_index2: r.read_short()?,
            }),
            Op::UseWithBoundary => {
                let at = point(r)?;
                let direction = r.read_byte()?;
                Inbound::ItemOnObject(inbound::ItemOnObject {
                    op,
                    coord_object: at,
                    direction,
                    slot_id: r.read_short()?,
                    item_id: 0,
                })
            }
            Op::UseItemOnScenery => Inbound::ItemOnObject(inbound::ItemOnObject {
                op,
                coord_object: point(r)?,
                direction: 0,
                slot_id: r.read_short()?,
                item_id: 0,
            }),
            Op::NpcUseItem | Op::PlayerUseItem => Inbound::ItemOnMob(inbound::ItemOnMob {
                op,
                server_index: r.read_short()?,
                slot_index: r.read_short()?,
            }),
            Op::Blink => Inbound::TargetPosition(inbound::TargetPosition { op, coordinate: point(r)?, item_id: 0 }),
            Op::GroundItemTake => {
                Inbound::TargetPosition(inbound::TargetPosition { op, coordinate: point(r)?, item_id: r.read_short()? })
            }
            Op::ItemCommand | Op::ItemDrop => Inbound::ItemCommand(inbound::ItemCommand {
                op,
                index: r.read_short()?,
                amount: 1,
                real_index: 0,
                command_index: 0,
            }),
            Op::ObjectCommand | Op::ObjectCommand2 => {
                Inbound::TargetObject(inbound::TargetObject { op, coord_object: point(r)?, direction: 0 })
            }
            Op::InteractWithBoundary | Op::InteractWithBoundary2 => {
                Inbound::TargetObject(inbound::TargetObject { op, coord_object: point(r)?, direction: r.read_byte()? })
            }
            Op::NpcAttack | Op::NpcCommand | Op::NpcTalkTo | Op::PlayerAttack | Op::PlayerFollow => {
                Inbound::TargetMob(inbound::TargetMob { op, server_index: r.read_short()? })
            }
            // The target first and the spell last (:478-497).
            Op::CastOnSelf => Inbound::Spell(inbound::Spell {
                op,
                spell: r.read_short()?,
                target_index: 0,
                target_coord: None,
                direction: 0,
            }),
            Op::PlayerCastPvp | Op::CastOnNpc | Op::CastOnInventoryItem => {
                let target = r.read_short()?;
                Inbound::Spell(inbound::Spell {
                    op,
                    spell: r.read_short()?,
                    target_index: target,
                    target_coord: None,
                    direction: 0,
                })
            }
            Op::CastOnBoundary => {
                let at = point(r)?;
                let direction = r.read_byte()?;
                Inbound::Spell(inbound::Spell {
                    op,
                    spell: r.read_short()?,
                    target_index: 0,
                    target_coord: Some(at),
                    direction,
                })
            }
            Op::CastOnScenery | Op::CastOnLand => {
                let at = point(r)?;
                Inbound::Spell(inbound::Spell {
                    op,
                    spell: r.read_short()?,
                    target_index: 0,
                    target_coord: Some(at),
                    direction: 0,
                })
            }
            Op::CastOnGroundItem => {
                let at = point(r)?;
                let target = r.read_short()?;
                Inbound::Spell(inbound::Spell {
                    op,
                    spell: r.read_short()?,
                    target_index: target,
                    target_coord: Some(at),
                    direction: 0,
                })
            }
            Op::PlayerDuel => Inbound::PlayerDuel(inbound::PlayerDuel {
                op,
                target_player_id: r.read_short()?,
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
                let count = r.read_byte()?;
                let mut ids = items(count)?;
                let mut amounts = vec![0; count as usize];
                read_offer(r, &mut ids, &mut amounts)?;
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
                disallow_retreat: r.read_byte()?,
                disallow_magic: r.read_byte()?,
                disallow_prayer: r.read_byte()?,
                disallow_weapons: r.read_byte()?,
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
                target_player_id: r.read_short()?,
                trade_count: 0,
                trade_catalog_ids: None,
                trade_amounts: None,
                trade_noted: None,
                trade_accepted: 0,
            }),
            Op::PlayerAddedItemsToTradeOffer => {
                let count = r.read_byte()?;
                let mut ids = items(count)?;
                let mut amounts = vec![0; count as usize];
                read_offer(r, &mut ids, &mut amounts)?;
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
                Inbound::Prayer(inbound::Prayer { op, prayer_id: r.read_byte()? })
            }
            Op::GameSettingsChanged => {
                let index = r.read_byte()?;
                let value = r.read_byte()?;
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
                block_chat: r.read_byte()?,
                block_private: r.read_byte()?,
                block_trade: r.read_byte()?,
                block_duel: r.read_byte()?,
            }),
            Op::ChangePass => change_password(op, r, c)?,
            Op::SetRecovery => set_recovery(op, r, c)?,
            Op::SetDetails => Parser::set_details(op, r)?,
            Op::CancelRecoveryRequest | Op::ChangeRecoveryRequest | Op::ChangeDetailsRequest => {
                Inbound::SecuritySettings(inbound::SecuritySettings {
                    op,
                    passwords: None,
                    questions: None,
                    answers: None,
                    details: None,
                })
            }
            Op::ReportAbuse => Inbound::Report(inbound::Report {
                op,
                target_player_name: r.read_zero_padded_string()?,
                reason: r.read_byte()?,
                suggests_or_mutes: r.read_byte()?,
            }),
            Op::SleepwordEntered => Inbound::Sleep(inbound::Sleep {
                op,
                sleep_delay: r.read_unsigned_byte()?,
                sleep_word: r.read_zero_padded_string()?,
            }),
            Op::Heartbeat | Op::SkipTutorial | Op::Logout | Op::ConfirmLogout => {
                Inbound::NoPayload(inbound::NoPayload { op })
            }
            Op::WalkToPoint | Op::WalkToEntity => {
                let first = point(r)?;
                let n = r.readable() / 2;
                let mut steps = Vec::with_capacity(n as usize);
                for _ in 0..n {
                    let dx = r.read_byte()?;
                    steps.push(Point::new(dx, r.read_byte()?));
                }
                Inbound::Walk(inbound::Walk { op, first_step: first, steps })
            }
            _ => return Ok(None),
        }))
    }

    /// A CHANGE_PASS whose `n` blocks are read past undeciphered, its passwords none: the player may not change its
    /// password now, so the handler refuses it without deciphering them,
    /// a deliberate deviation (design §2, D-change-password-rate).
    pub fn skip_blocks(op: Op, r: &mut PacketReader, n: i32) -> Result<Inbound, Fault> {
        Parser::skip(r, n)?;
        Ok(Inbound::SecuritySettings(inbound::SecuritySettings {
            op,
            passwords: None,
            questions: None,
            answers: None,
            details: None,
        }))
    }

    /// `n` RSA blocks read past undeciphered.
    pub fn skip(r: &mut PacketReader, n: i32) -> Result<(), Fault> {
        for _ in 0..n {
            let length = r.read_unsigned_byte()?;
            let _ = r.read_bytes(length)?;
        }
        Ok(())
    }

    /// Upstream's block loop: each block's length and RSA bytes, the session id at bytes 4 to 8 of the first block of
    /// 15 taken and every later one held to it, seven characters from byte 8 copied while nothing has failed. True
    /// once one has failed.
    pub fn blocks(
        r: &mut PacketReader,
        c: &dyn ParseContext,
        n: i32,
        data: &mut [u8],
        session: &mut i32,
    ) -> Result<bool, Fault> {
        let mut errored = false;
        for i in 0..n {
            let length = r.read_unsigned_byte()?;
            let dec = c.decrypt_rsa(&r.read_bytes(length)?)?;
            if dec.len() < 4 {
                return Err(Fault::index_out_of_bounds(format!(
                    "arraycopy: length {} is negative",
                    dec.len() as i32 - 4
                )));
            }
            let mut four = [0u8; 4];
            for (k, b) in four.iter_mut().enumerate() {
                *b = dec.get(4 + k).copied().unwrap_or(0);
            }
            let received = i32::from_be_bytes(four);
            if *session == -1 && dec.len() == 15 {
                *session = received;
            } else if *session != received || dec.len() != 15 {
                errored = true;
            }
            if !errored {
                let at = i as usize * 7;
                data[at..at + 7].copy_from_slice(&dec[8..15]);
            }
        }
        Ok(errored)
    }

    /// SET_DETAILS (:672-685): four strings each after its length, any cut short failing the lot.
    pub fn set_details(op: Op, r: &mut PacketReader) -> Result<Inbound, Fault> {
        let mut details: Vec<String> = Vec::with_capacity(4);
        let mut errored = false;
        for _ in 0..4 {
            let length = r.read_unsigned_byte()?;
            let detail = jstr::decode_utf8(&r.read_bytes(length)?);
            if jstr::length(&detail) as i32 != length {
                errored = true;
            }
            details.push(detail);
        }
        Ok(Inbound::SecuritySettings(inbound::SecuritySettings {
            op,
            passwords: None,
            questions: None,
            answers: None,
            details: if errored { None } else { Some(details) },
        }))
    }
}

impl Decoder for Parser {
    fn decode(&self, f: &Frame, c: &dyn ParseContext) -> Result<Option<Inbound>, Fault> {
        Parser::parse(f.opcode, &f.payload, f.length, c)
    }
}

fn point(r: &mut PacketReader) -> Result<Point, Fault> {
    let x = r.read_short()?;
    Ok(Point::new(x, r.read_short()?))
}

/// `new int[count]`, which throws on a negative count (:502, :531).
fn items(count: i32) -> Result<Vec<i32>, Fault> {
    if count < 0 {
        return Err(malformed(format!("negative offer count {count}")));
    }
    Ok(vec![0; count as usize])
}

/// An offer's items (:505-509, :534-538): each an id and an amount, none noted.
fn read_offer(r: &mut PacketReader, ids: &mut [i32], amounts: &mut [i32]) -> Result<(), Fault> {
    for slot in 0..ids.len() {
        ids[slot] = r.read_short()?;
        amounts[slot] = r.read_int()?;
    }
    Ok(())
}

/// CHANGE_PASS (:581-621): six RSA blocks of seven characters each, the session id they carry -1 at first.
fn change_password(op: Op, r: &mut PacketReader, c: &dyn ParseContext) -> Result<Inbound, Fault> {
    if !c.security_change_allowed(op) {
        return Parser::skip_blocks(op, r, 6);
    }
    let mut data = [0u8; 42];
    let errored = Parser::blocks(r, c, 6, &mut data, &mut -1)?;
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

/// SET_RECOVERY (:622-671): per question its length and text, then its answer's length and RSA blocks.
fn set_recovery(op: Op, r: &mut PacketReader, c: &dyn ParseContext) -> Result<Inbound, Fault> {
    let mut session = -1;
    let mut errored = false;
    // Undeciphered when the handler would refuse it (D-change-password-rate).
    let decipher = c.security_change_allowed(op);
    let mut questions: Vec<String> = Vec::with_capacity(5);
    let mut answers: Vec<String> = Vec::with_capacity(5);
    for _ in 0..5 {
        let question_length = r.read_unsigned_byte()?;
        questions.push(jstr::decode_utf8(&r.read_bytes(question_length)?));
        let answer_length = r.read_unsigned_byte()?;
        let blocks = (f64::from(answer_length) / 7.0).ceil() as i32;
        let mut data = vec![0u8; blocks as usize * 7];
        if !decipher {
            Parser::skip(r, blocks)?;
            continue;
        }
        errored |= Parser::blocks(r, c, blocks, &mut data, &mut session)?;
        answers.push(jstr::trim(&jstr::decode_utf8(&data)).to_string());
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
