//! `PayloadCustomParser` (parsers/impl/PayloadCustomParser.java): the custom client's packets into their records.
//!
//! - Its map (:22-304), with the four opcodes two ops share resolved by state at parse time (:306-344).
//! - `isPossiblyValid`'s length tests (:346-460): a packet that fails one parses to none, so nothing runs and an
//!   open menu stays open (:475-478, Player.java:2515).
//! - An opcode outside the map throws there, on its `switch` of a null enum (:347-348); so does a read past the
//!   payload, and an interface option, or its sub-option, that has no constant (:878-879).
//! - The ops the map has and the parse does not (LOGIN, REGISTER_ACCOUNT, FORGOT_PASSWORD, RECOVERY_ATTEMPT,
//!   NPC_DEFINITION_REQUEST) parse to none (:1064-1068).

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

const PAIRS: [(u8, Op); 82] = [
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
    (194, Op::SocialAddDelayedIgnore),
    (176, Op::DuelFirstAccepted),
    (33, Op::DuelOfferItem),
    (77, Op::DuelSecondAccepted),
    (14, Op::InteractWithBoundary),
    (127, Op::InteractWithBoundary2),
    (180, Op::CastOnBoundary),
    (161, Op::UseWithBoundary),
    (153, Op::NpcTalkTo),
    (202, Op::NpcCommand),
    (203, Op::NpcCommand2),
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
    (168, Op::ItemUnequipFromEquipment),
    (172, Op::ItemEquipFromBank),
    (173, Op::ItemRemoveToBank),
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
    (24, Op::BankDepositAllFromInventory),
    (26, Op::BankDepositAllFromEquipment),
    (27, Op::BankSavePreset),
    (28, Op::BankLoadPreset),
    (199, Op::InterfaceOptions),
    (45, Op::SleepwordEntered),
    (84, Op::SkipTutorial),
    (86, Op::OnBlackHole),
    (89, Op::NpcDefinitionRequest),
    (0, Op::Login),
    (2, Op::RegisterAccount),
    (25, Op::ChangePass),
    (208, Op::SetRecovery),
    (253, Op::SetDetails),
    (196, Op::CancelRecoveryRequest),
];

static MAP: [Option<Op>; 256] = {
    let mut map = [None; 256];
    let mut i = 0;
    while i < PAIRS.len() {
        map[PAIRS[i].0 as usize] = Some(PAIRS[i].1);
        i += 1;
    }
    map
};

impl Parser {
    /// `toOpcodeEnum` and `resolveOpcode` (:22-344): none outside the map.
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

    /// `isPossiblyValid` (:346-460).
    pub(super) fn possibly_valid(op: Op, length: i32, c: &dyn ParseContext) -> bool {
        match op {
            Op::CombatStyleChanged
            | Op::QuestionDialogAnswer
            | Op::ItemUnequipFromEquipment
            | Op::ItemRemoveToBank
            | Op::PrayerActivated
            | Op::PrayerDeactivated => length == 1,
            Op::PlayerAppearanceChange => length == 10,
            Op::BankSavePreset
            | Op::BankLoadPreset
            | Op::ItemUnequipFromInventory
            | Op::ItemEquipFromInventory
            | Op::ItemEquipFromBank
            | Op::NpcAttack
            | Op::NpcCommand
            | Op::NpcCommand2
            | Op::NpcTalkTo
            | Op::PlayerAttack
            | Op::PlayerFollow
            | Op::CastOnSelf
            | Op::PlayerDuel
            | Op::PlayerInitTradeRequest
            | Op::GameSettingsChanged => length == 2,
            Op::BankWithdraw => length >= if c.want_bank_notes() { 7 } else { 6 },
            Op::BankDeposit => length >= 6,
            Op::ShopBuy
            | Op::ShopSell
            | Op::UseItemOnScenery
            | Op::GroundItemTake
            | Op::CastOnScenery
            | Op::CastOnLand => length == 6,
            Op::GroundItemUseItem | Op::CastOnGroundItem => length == 8,
            Op::ItemUseItem
            | Op::NpcUseItem
            | Op::PlayerUseItem
            | Op::Blink
            | Op::ObjectCommand
            | Op::ObjectCommand2
            | Op::PlayerCastPvp
            | Op::CastOnNpc
            | Op::CastOnInventoryItem
            | Op::DuelFirstSettingsChanged
            | Op::PrivacySettingsChanged => length == 4,
            Op::UseWithBoundary | Op::ItemCommand => length >= 7,
            Op::ItemDrop => length >= if c.want_drop_x() { 6 } else { 4 },
            Op::InteractWithBoundary | Op::InteractWithBoundary2 => length == 5,
            Op::CastOnBoundary => length == 7,
            Op::DuelOfferItem | Op::PlayerAddedItemsToTradeOffer => length >= 1,
            Op::PlayerAcceptedInitTradeRequest
            | Op::PlayerAcceptedTrade
            | Op::PlayerDeclinedTrade
            | Op::DuelFirstAccepted
            | Op::DuelDeclined
            | Op::DuelSecondAccepted
            | Op::Heartbeat
            | Op::SkipTutorial
            | Op::OnBlackHole
            | Op::Logout
            | Op::ConfirmLogout => length == 0,
            Op::WalkToPoint | Op::WalkToEntity => length >= 4,
            _ => true,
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
        for o in MAP.iter().flatten() {
            out.insert(*o);
        }
        out
    }

    /// `parse` (:462-1070).
    pub fn parse(opcode: i32, payload: &[u8], length: i32, c: &dyn ParseContext) -> Result<Option<Inbound>, Fault> {
        let Some(op) = Parser::op(opcode, length, c) else {
            return Err(malformed(format!("opcode {opcode} is not in the custom map")));
        };
        if !Parser::possibly_valid(op, length, c) {
            return Ok(None);
        }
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
                ironman_mode: r.read_byte()?,
                is_one_xp: r.read_byte()?,
            }),
            Op::QuestionDialogAnswer => Inbound::MenuOption(inbound::MenuOption { op, option: r.read_byte()? }),
            Op::ChatMessage => Inbound::Chat(inbound::Chat { op, message: r.read_encrypted_string()? }),
            Op::Command => Inbound::Command(inbound::Command { op, command: r.read_string() }),
            Op::SocialAddFriend
            | Op::SocialRemoveFriend
            | Op::SocialAddIgnore
            | Op::SocialRemoveIgnore
            | Op::SocialAddDelayedIgnore => {
                Inbound::Friend(inbound::Friend { op, player: r.read_string(), message: None })
            }
            Op::SocialSendPrivateMessage => Inbound::Friend(inbound::Friend {
                op,
                player: r.read_string(),
                message: Some(r.read_encrypted_string()?),
            }),
            Op::BankClose | Op::BankDepositAllFromInventory | Op::BankDepositAllFromEquipment => {
                Inbound::Bank(inbound::Bank {
                    op,
                    catalog_id: 0,
                    amount: 0,
                    noted: false,
                    magic_number: 0,
                    preset_slot: 0,
                })
            }
            Op::BankWithdraw | Op::BankDeposit => {
                let id = r.read_short()?;
                let amount = r.read_int()?;
                let noted = op == Op::BankWithdraw && c.want_bank_notes() && r.read_byte()? == 1;
                Inbound::Bank(inbound::Bank { op, catalog_id: id, amount, noted, magic_number: 0, preset_slot: 0 })
            }
            Op::BankSavePreset | Op::BankLoadPreset => Inbound::Bank(inbound::Bank {
                op,
                catalog_id: 0,
                amount: 0,
                noted: false,
                magic_number: 0,
                preset_slot: r.read_short()?,
            }),
            Op::ShopClose => Inbound::Shop(inbound::Shop { op, catalog_id: 0, stock_amount: 0, price: 0, amount: 0 }),
            Op::ShopBuy | Op::ShopSell => Inbound::Shop(inbound::Shop {
                op,
                catalog_id: r.read_short()?,
                stock_amount: r.read_unsigned_short()?,
                price: 0,
                amount: r.read_unsigned_short()?,
            }),
            Op::ItemUnequipFromInventory | Op::ItemEquipFromInventory | Op::ItemEquipFromBank => {
                Inbound::Equip(inbound::Equip { op, slot_index: r.read_short()? })
            }
            Op::ItemUnequipFromEquipment | Op::ItemRemoveToBank => {
                Inbound::Equip(inbound::Equip { op, slot_index: r.read_byte()? })
            }
            Op::GroundItemUseItem => Inbound::ItemOnGroundItem(inbound::ItemOnGroundItem {
                op,
                ground_item_coord: point(r)?,
                slot_index: r.read_short()?,
                ground_item_id: r.read_short()?,
            }),
            Op::ItemUseItem => Inbound::ItemOnItem(inbound::ItemOnItem {
                op,
                slot_index1: r.read_short()?,
                slot_index2: r.read_short()?,
            }),
            Op::UseWithBoundary => {
                let at = point(r)?;
                let direction = r.read_byte()?;
                let slot = r.read_short()?;
                // A slot of -1 on a tab world is followed by the worn item's id (:601-605).
                let item_id =
                    if c.want_equipment_tab() && slot == -1 && r.readable() >= 2 { r.read_short()? } else { 0 };
                Inbound::ItemOnObject(inbound::ItemOnObject { op, coord_object: at, direction, slot_id: slot, item_id })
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
            Op::ItemCommand => {
                let index = r.read_short()?;
                let amount = r.read_int()?;
                let real_index = if index == -1 && r.readable() >= 2 { r.read_short()? } else { 0 };
                Inbound::ItemCommand(inbound::ItemCommand {
                    op,
                    index,
                    amount,
                    real_index,
                    command_index: r.read_byte()?,
                })
            }
            Op::ItemDrop => {
                let index = r.read_short()?;
                let amount = if c.want_drop_x() { r.read_int()? } else { 1 };
                let real_index = if index == -1 && r.readable() >= 2 { r.read_short()? } else { 0 };
                Inbound::ItemCommand(inbound::ItemCommand { op, index, amount, real_index, command_index: 0 })
            }
            Op::ObjectCommand | Op::ObjectCommand2 => {
                Inbound::TargetObject(inbound::TargetObject { op, coord_object: point(r)?, direction: 0 })
            }
            Op::InteractWithBoundary | Op::InteractWithBoundary2 => {
                Inbound::TargetObject(inbound::TargetObject { op, coord_object: point(r)?, direction: r.read_byte()? })
            }
            Op::NpcAttack | Op::NpcCommand | Op::NpcCommand2 | Op::NpcTalkTo | Op::PlayerAttack | Op::PlayerFollow => {
                Inbound::TargetMob(inbound::TargetMob { op, server_index: r.read_short()? })
            }
            Op::CastOnSelf => Inbound::Spell(inbound::Spell {
                op,
                spell: r.read_short()?,
                target_index: 0,
                target_coord: None,
                direction: 0,
            }),
            Op::PlayerCastPvp | Op::CastOnNpc | Op::CastOnInventoryItem => Inbound::Spell(inbound::Spell {
                op,
                spell: r.read_short()?,
                target_index: r.read_short()?,
                target_coord: None,
                direction: 0,
            }),
            Op::CastOnBoundary => {
                let spell = r.read_short()?;
                let at = point(r)?;
                Inbound::Spell(inbound::Spell {
                    op,
                    spell,
                    target_index: 0,
                    target_coord: Some(at),
                    direction: r.read_byte()?,
                })
            }
            Op::CastOnScenery | Op::CastOnLand => {
                let spell = r.read_short()?;
                Inbound::Spell(inbound::Spell {
                    op,
                    spell,
                    target_index: 0,
                    target_coord: Some(point(r)?),
                    direction: 0,
                })
            }
            Op::CastOnGroundItem => {
                let spell = r.read_short()?;
                let at = point(r)?;
                Inbound::Spell(inbound::Spell {
                    op,
                    spell,
                    target_index: r.read_short()?,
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
            Op::DuelOfferItem => {
                let count = r.read_byte()?;
                let mut ids = items(count)?;
                let mut amounts = vec![0; count as usize];
                let mut noted = vec![false; count as usize];
                read_offer(r, &mut ids, &mut amounts, &mut noted)?;
                Inbound::PlayerDuel(inbound::PlayerDuel {
                    op,
                    target_player_id: 0,
                    duel_count: count,
                    duel_catalog_ids: Some(ids),
                    duel_amounts: Some(amounts),
                    duel_noted: Some(noted),
                    disallow_retreat: 0,
                    disallow_magic: 0,
                    disallow_prayer: 0,
                    disallow_weapons: 0,
                })
            }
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
            Op::PlayerAddedItemsToTradeOffer => {
                let count = r.read_byte()?;
                let mut ids = items(count)?;
                let mut amounts = vec![0; count as usize];
                let mut noted = vec![false; count as usize];
                read_offer(r, &mut ids, &mut amounts, &mut noted)?;
                Inbound::PlayerTrade(inbound::PlayerTrade {
                    op,
                    target_player_id: 0,
                    trade_count: count,
                    trade_catalog_ids: Some(ids),
                    trade_amounts: Some(amounts),
                    trade_noted: Some(noted),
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
            Op::ChangePass => {
                let old = jstr::trim(&r.read_string()).to_string();
                let next = jstr::trim(&r.read_string()).to_string();
                Inbound::SecuritySettings(inbound::SecuritySettings {
                    op,
                    passwords: Some(vec![old, next]),
                    questions: None,
                    answers: None,
                    details: None,
                })
            }
            Op::SetRecovery => {
                let mut questions = Vec::with_capacity(5);
                let mut answers = Vec::with_capacity(5);
                for _ in 0..5 {
                    questions.push(jstr::trim(&r.read_string()).to_string());
                    answers.push(Parser::normalize(&r.read_string(), 50));
                }
                Inbound::SecuritySettings(inbound::SecuritySettings {
                    op,
                    passwords: None,
                    questions: Some(questions),
                    answers: Some(answers),
                    details: None,
                })
            }
            Op::SetDetails => {
                let mut details = Vec::with_capacity(4);
                for _ in 0..4 {
                    details.push(r.read_string());
                }
                Inbound::SecuritySettings(inbound::SecuritySettings {
                    op,
                    passwords: None,
                    questions: None,
                    answers: None,
                    details: Some(details),
                })
            }
            Op::CancelRecoveryRequest | Op::ChangeRecoveryRequest | Op::ChangeDetailsRequest => {
                Inbound::SecuritySettings(inbound::SecuritySettings {
                    op,
                    passwords: None,
                    questions: None,
                    answers: None,
                    details: None,
                })
            }
            Op::InterfaceOptions => options(op, r)?,
            Op::ReportAbuse => Inbound::Report(inbound::Report {
                op,
                target_player_name: r.read_string(),
                reason: r.read_byte()?,
                suggests_or_mutes: r.read_byte()?,
            }),
            // The delay is the parser's own placeholder (:1034).
            Op::SleepwordEntered => {
                Inbound::Sleep(inbound::Sleep { op, sleep_delay: 100, sleep_word: r.read_string() })
            }
            Op::Heartbeat | Op::SkipTutorial | Op::OnBlackHole | Op::Logout | Op::ConfirmLogout => {
                Inbound::NoPayload(inbound::NoPayload { op })
            }
            Op::WalkToPoint | Op::WalkToEntity => walk(op, r)?,
            _ => return Ok(None),
        }))
    }

    /// `InterfaceOptions`' ids (constants/custom/InterfaceOptions.java).
    pub const SWAP_CERT: i32 = 0;
    pub const SWAP_NOTE: i32 = 1;
    pub const BANK_SWAP: i32 = 2;
    pub const BANK_INSERT: i32 = 3;
    pub const INVENTORY_INSERT: i32 = 4;
    pub const INVENTORY_SWAP: i32 = 5;
    pub const CANCEL_BATCH: i32 = 6;
    pub const IRONMAN_MODE: i32 = 7;
    pub const BANK_PIN: i32 = 8;
    pub const UNUSED: i32 = 9;
    pub const AUCTION: i32 = 10;
    pub const CLAN: i32 = 11;
    pub const PARTY: i32 = 12;
    pub const POINTS: i32 = 13;

    /// `DataConversions.normalize` (DataConversions.java:193-202).
    pub fn normalize(s: &str, len: i32) -> String {
        let s: Vec<u16> = s.encode_utf16().collect();
        let mut padded = String::new();
        for j in 0..len.max(0) as usize {
            if j >= s.len() {
                padded.push(' ');
            } else {
                let ch = s[j];
                let alphanumeric = (u16::from(b'a')..=u16::from(b'z')).contains(&ch)
                    || (u16::from(b'A')..=u16::from(b'Z')).contains(&ch)
                    || (u16::from(b'0')..=u16::from(b'9')).contains(&ch);
                padded.push(if alphanumeric { char::from(ch as u8) } else { '_' });
            }
        }
        // `replaceAll("[\\s_]+", "_")`, of the letters, digits, underscores and spaces `padded` holds.
        let mut replaced = String::new();
        let mut run = false;
        for ch in padded.chars() {
            if ch == ' ' || ch == '_' {
                if !run {
                    replaced.push('_');
                }
                run = true;
            } else {
                replaced.push(ch);
                run = false;
            }
        }
        let mut chars: Vec<char> = jstr::trim(&replaced).chars().collect();
        if !chars.is_empty() && chars[0] == '_' {
            chars[0] = ' ';
        }
        if !chars.is_empty() && chars[chars.len() - 1] == '_' {
            let last = chars.len() - 1;
            chars[last] = ' ';
        }
        let s: String = chars.into_iter().collect();
        jstr::trim(&jstr::to_lower_case(&s)).to_string()
    }
}

impl Decoder for Parser {
    fn decode(&self, f: &Frame, c: &dyn ParseContext) -> Result<Option<Inbound>, Fault> {
        Parser::parse(f.opcode, &f.payload, f.length, c)
    }
}

fn point(r: &mut PacketReader<'_>) -> Result<Point, Fault> {
    let x = r.read_short()?;
    Ok(Point::new(x, r.read_short()?))
}

/// `new int[count]`, which throws on a negative count (:759, :796).
fn items(count: i32) -> Result<Vec<i32>, Fault> {
    if count < 0 {
        return Err(malformed(format!("negative offer count {count}")));
    }
    Ok(vec![0; count as usize])
}

/// An offer's items (:762-769, :799-806): whole items of eight bytes while they last, the rest left at their zeros.
fn read_offer(r: &mut PacketReader<'_>, ids: &mut [i32], amounts: &mut [i32], noted: &mut [bool]) -> Result<(), Fault> {
    for slot in 0..ids.len() {
        if r.readable() < 8 {
            break;
        }
        ids[slot] = r.read_short()?;
        amounts[slot] = r.read_int()?;
        noted[slot] = r.read_short()? == 1;
    }
    Ok(())
}

/// WALK_TO_POINT and WALK_TO_ENTITY (:1048-1061): the first step, then a pair of offset bytes while two remain.
fn walk(op: Op, r: &mut PacketReader<'_>) -> Result<Inbound, Fault> {
    let first = point(r)?;
    let n = r.readable() / 2;
    let mut steps = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let dx = r.read_byte()?;
        steps.push(Point::new(dx, r.read_byte()?));
    }
    Ok(Inbound::Walk(inbound::Walk { op, first_step: first, steps }))
}

/// INTERFACE_OPTIONS (:875-1022): the option, then what its kind carries; an unknown kind throws.
fn options(op: Op, r: &mut PacketReader<'_>) -> Result<Inbound, Fault> {
    let index = r.read_byte()?;
    let mut value = 0;
    let mut value2 = 0;
    let mut value3 = 0;
    let mut slot = 0;
    let mut to = 0;
    let mut pin = None;
    let mut id = 0;
    let mut amount = 0;
    let mut price = 0;
    let mut name = None;
    let mut tag = None;
    let mut player = None;
    match index {
        Parser::SWAP_CERT | Parser::SWAP_NOTE => value = r.read_byte()?,
        Parser::BANK_SWAP | Parser::BANK_INSERT | Parser::INVENTORY_INSERT | Parser::INVENTORY_SWAP => {
            slot = r.read_int()?;
            to = r.read_int()?;
        }
        Parser::CANCEL_BATCH | Parser::UNUSED => {}
        Parser::IRONMAN_MODE => {
            value = r.read_byte()?;
            if value == 0 || value == 1 {
                value2 = r.read_byte()?;
            }
        }
        Parser::BANK_PIN => {
            value = r.read_byte()?;
            if value == 0 {
                pin = Some(r.read_string());
            }
        }
        Parser::AUCTION => {
            value = r.read_byte()?;
            match value {
                0 => {
                    id = r.read_int()?;
                    amount = r.read_int()?;
                }
                1 => {
                    id = r.read_int()?;
                    amount = r.read_int()?;
                    price = r.read_int()?;
                }
                2 | 5 => id = r.read_int()?,
                3 | 4 => {}
                _ => return Err(unknown("auction", value)),
            }
        }
        Parser::CLAN => {
            value = r.read_byte()?;
            match value {
                0 => {
                    name = Some(r.read_string());
                    tag = Some(r.read_string());
                }
                1 | 3 | 4 | 8 => {}
                2 | 5 => player = Some(r.read_string()),
                6 => {
                    player = Some(r.read_string());
                    value2 = r.read_byte()?;
                }
                7 => {
                    value2 = r.read_byte()?;
                    if (0..=3).contains(&value2) {
                        value3 = r.read_byte()?;
                    }
                }
                _ => return Err(unknown("clan", value)),
            }
        }
        Parser::PARTY => {
            value = r.read_byte()?;
            match value {
                2 => {
                    id = r.read_short()?;
                    name = Some(r.read_string());
                    tag = Some(r.read_string());
                }
                0 | 1 | 3 | 4 | 8 => {}
                5 => player = Some(r.read_string()),
                6 => {
                    player = Some(r.read_string());
                    value2 = r.read_byte()?;
                }
                7 => {
                    value2 = r.read_byte()?;
                    if (0..=3).contains(&value2) {
                        value3 = r.read_byte()?;
                    }
                }
                9 => {
                    player = Some(r.read_string());
                    name = Some(r.read_string());
                    tag = Some(r.read_string());
                }
                _ => return Err(unknown("party", value)),
            }
        }
        Parser::POINTS => {
            // PointsOptions runs to LOAD_PRESET5, 18; the presets read no amount (PayloadCustomParser.java:998-1017).
            value = r.read_byte()?;
            if !(0..=18).contains(&value) {
                return Err(unknown("points", value));
            }
            if value <= 13 {
                amount = r.read_int()?;
            }
        }
        _ => return Err(unknown("interface", index)),
    }
    Ok(Inbound::Options(inbound::Options {
        op,
        index,
        value,
        value2,
        value3,
        slot,
        to,
        pin,
        id,
        amount,
        price,
        name,
        tag,
        player,
    }))
}

/// A kind's `getById` null, which its `switch` throws on.
fn unknown(kind: &str, value: i32) -> Fault {
    malformed(format!("a {kind} option {value} that PayloadCustomParser cannot read"))
}
