//! `HostedDecoder`: a hosted bot's typed commands into the records the custom client's packets make
//! (docs/hosted-engine.md §4). A frame of a seat ([`Frame::hosted`]) is a command's kind as its opcode and its fields as
//! its payload, read in the player's own turn as any packet of its connection is. Each command is the fields of one of
//! the custom client's packets, and reads into the record the custom parser ([`crate::protocol::custom::parser`])
//! makes of the packet the custom client writes for those fields, in the same parse state: where the parser's reading
//! turns on the player or the world (logged in, a duel to decline, bank notes, drop amounts, the equipment tab), so
//! does the command's. It makes only ops the custom client sends; a command it cannot read is a `MalformedPacket`, as
//! a packet is. A deliberate deviation (design §2, D-hosted-engine).
//!
//! Fields are big-endian, each read as the parser reads the packet's field: signed unless the parser reads it
//! unsigned. A `str` is a u16 length and the text's UTF-8 bytes: a name or a line as the client writes it, ended by the
//! parser at a newline, which it may not hold.

use crate::fault::Fault;
use crate::net::Frame;
use crate::protocol::chat_cipher;
use crate::protocol::decoder::Decoder;
use crate::protocol::inbound::{self, Inbound, Op, Point};
use crate::protocol::malformed_packet::malformed;
use crate::protocol::packet_reader::{PacketReader, byte_char};
use crate::protocol::parse_context::ParseContext;

/// The decoder; [`INSTANCE`] is the one there is.
pub struct HostedDecoder(());

pub static INSTANCE: HostedDecoder = HostedDecoder(());

/// The client's keepalive.
pub const HEARTBEAT: i32 = 1;
/// A walk to a point: the first step (u16 x, u16 y), a u8 count, then each later step's offset from it (i8 dx, i8 dy).
pub const WALK: i32 = 2;
/// The logout request.
pub const LOGOUT: i32 = 3;
/// A take of the ground item of an id on a tile: u16 x, u16 y, u16 item.
pub const TAKE: i32 = 4;
/// A walk toward a thing to act on, as [`WALK`].
pub const WALK_TO_ENTITY: i32 = 5;
/// The logout confirmed.
pub const CONFIRM_LOGOUT: i32 = 6;
/// A menu's option: u8.
pub const ANSWER: i32 = 7;
/// The combat style: u8.
pub const COMBAT_STYLE: i32 = 8;
/// The sleep screen's word: str.
pub const SLEEP_WORD: i32 = 9;
/// An NPC's talk, first and second command and attack: u16 the NPC's server index.
pub const NPC_TALK: i32 = 10;
pub const NPC_COMMAND: i32 = 11;
pub const NPC_COMMAND2: i32 = 12;
pub const NPC_ATTACK: i32 = 13;
/// An item used on an NPC: u16 the NPC, u16 the inventory slot.
pub const NPC_USE_ITEM: i32 = 14;
/// A spell cast on an NPC: u16 spell, u16 the NPC.
pub const NPC_CAST: i32 = 15;
/// A scenery's first and second command: u16 x, u16 y.
pub const OBJECT_COMMAND: i32 = 16;
pub const OBJECT_COMMAND2: i32 = 17;
/// An item used on a scenery: u16 x, u16 y, u16 slot.
pub const OBJECT_USE_ITEM: i32 = 18;
/// A spell cast on a scenery: u16 spell, u16 x, u16 y.
pub const OBJECT_CAST: i32 = 19;
/// A boundary's first and second command: u16 x, u16 y, u8 direction.
pub const BOUNDARY_COMMAND: i32 = 20;
pub const BOUNDARY_COMMAND2: i32 = 21;
/// An item used on a boundary: u16 x, u16 y, u8 direction, u16 slot, u16 the worn item's id: the slot -1 for a worn
/// item, whose id the client sends after it.
pub const BOUNDARY_USE_ITEM: i32 = 22;
/// An item used on a ground item: u16 x, u16 y, u16 slot, u16 the ground item's id.
pub const GROUND_USE_ITEM: i32 = 23;
/// A spell cast on a ground item: u16 spell, u16 x, u16 y, u16 the item's id.
pub const GROUND_CAST: i32 = 24;
/// A spell cast on a tile: u16 spell, u16 x, u16 y.
pub const LAND_CAST: i32 = 25;
/// A spell cast on oneself: u16 spell.
pub const SELF_CAST: i32 = 26;
/// A spell cast on an inventory item: u16 spell, u16 slot.
pub const ITEM_CAST: i32 = 27;
/// An item used on another: u16 the slot clicked, u16 the slot in use.
pub const ITEM_USE_ITEM: i32 = 28;
/// An item's command: u16 slot (-1 for a worn one), u32 amount, u16 the worn item's id, u8 the command's index.
pub const ITEM_COMMAND: i32 = 29;
/// An item dropped: u16 slot (-1 for a worn one), u32 amount, u16 the worn item's id.
pub const ITEM_DROP: i32 = 30;
/// An inventory item worn, and taken off: u16 slot.
pub const EQUIP: i32 = 31;
pub const UNEQUIP: i32 = 32;
/// A worn item taken off from the equipment tab: u8 its slot there.
pub const REMOVE_WORN: i32 = 33;
/// A prayer on, and off: u8.
pub const PRAYER_ON: i32 = 34;
pub const PRAYER_OFF: i32 = 35;
pub const BANK_CLOSE: i32 = 36;
/// u16 item, u32 amount, u8 noted (1 for notes).
pub const BANK_WITHDRAW: i32 = 37;
/// u16 item, u32 amount.
pub const BANK_DEPOSIT: i32 = 38;
pub const BANK_DEPOSIT_INVENTORY: i32 = 39;
pub const BANK_DEPOSIT_WORN: i32 = 40;
/// The bank's item at an index worn: u16 index.
pub const BANK_WEAR: i32 = 41;
/// A worn item into the bank: u8 its equipment slot.
pub const BANK_DEPOSIT_WORN_ITEM: i32 = 42;
/// A bank preset saved, and loaded: u16 preset.
pub const BANK_SAVE_PRESET: i32 = 43;
pub const BANK_LOAD_PRESET: i32 = 44;
/// The custom bank's certificate and note modes: u8 value.
pub const BANK_CERT_MODE: i32 = 45;
pub const BANK_NOTE_MODE: i32 = 46;
/// An item moved in the bank or the inventory: u8 the interface option (2 to 5), u32 from, u32 to.
pub const ITEM_MOVE: i32 = 47;
/// A batched action cancelled.
pub const CANCEL_BATCH: i32 = 48;
/// The bank PIN screen: u8 value (0 a PIN, 1 cancel), str the PIN.
pub const BANK_PIN: i32 = 49;
/// The auction house: u8 action (0 buy: the auction, the amount; 1 create: the item, the amount, the price; 2 cancel:
/// the auction; 3 refresh; 4 close), then u32 a, u32 b, u32 c, as many of them as the action reads.
pub const AUCTION: i32 = 50;
pub const SHOP_CLOSE: i32 = 51;
/// u16 item, u16 the stock the client holds, u16 amount.
pub const SHOP_BUY: i32 = 52;
pub const SHOP_SELL: i32 = 53;
/// A player's attack and follow: u16 the player's server index.
pub const PLAYER_ATTACK: i32 = 54;
pub const PLAYER_FOLLOW: i32 = 55;
/// An item used on a player: u16 the player, u16 slot.
pub const PLAYER_USE_ITEM: i32 = 56;
/// A spell cast on a player: u16 spell, u16 the player.
pub const PLAYER_CAST: i32 = 57;
/// A trade asked of a player: u16 the player.
pub const TRADE_REQUEST: i32 = 58;
/// The trade's first screen accepted, its second confirmed, and the trade declined.
pub const TRADE_ACCEPT: i32 = 59;
pub const TRADE_CONFIRM: i32 = 60;
pub const TRADE_DECLINE: i32 = 61;
/// The whole offer: u8 count, then each item u16 id, u32 amount, u8 noted.
pub const TRADE_OFFER: i32 = 62;
/// A duel asked of a player: u16 the player.
pub const DUEL_REQUEST: i32 = 63;
/// The duel's rules: u8 no retreat, u8 no magic, u8 no prayer, u8 no weapons.
pub const DUEL_RULES: i32 = 64;
/// The whole stake, as [`TRADE_OFFER`].
pub const DUEL_OFFER: i32 = 65;
pub const DUEL_ACCEPT: i32 = 66;
pub const DUEL_CONFIRM: i32 = 67;
pub const DUEL_DECLINE: i32 = 68;
/// A public chat line: str.
pub const CHAT: i32 = 69;
/// A command line, without its `::`: str.
pub const COMMAND: i32 = 70;
/// A private message: str the player's name, str the line.
pub const PRIVATE_MESSAGE: i32 = 71;
/// The friend and ignore lists: str the player's name.
pub const FRIEND_ADD: i32 = 72;
pub const FRIEND_REMOVE: i32 = 73;
pub const IGNORE_ADD: i32 = 74;
pub const IGNORE_REMOVE: i32 = 75;
pub const IGNORE_ADD_DELAYED: i32 = 76;
/// The privacy settings: u8 chat, u8 private messages, u8 trades, u8 duels.
pub const PRIVACY: i32 = 77;
/// A game setting: u8 index, u8 value.
pub const GAME_SETTING: i32 = 78;
/// The character's design: ten u8, as the client sends them.
pub const APPEARANCE: i32 = 79;
pub const SKIP_TUTORIAL: i32 = 80;
pub const LEAVE_BLACK_HOLE: i32 = 81;

/// The command kinds there are: 1 to this.
pub const LAST: i32 = LEAVE_BLACK_HOLE;

// The interface options' ids the commands send (`InterfaceOptions`).
const SWAP_CERT: i32 = 0;
const SWAP_NOTE: i32 = 1;
const BANK_SWAP: i32 = 2;
const INVENTORY_SWAP: i32 = 5;
const CANCEL_BATCHED: i32 = 6;
const PIN: i32 = 8;
const AUCTIONS: i32 = 10;

/// The sleep word's first byte as the client sends it, its `sleepWordDelay` set (mudclient.java:662, :12494).
const SLEEP_WORD_DELAY: u16 = 1;

impl Decoder for HostedDecoder {
    fn decode(&self, f: &Frame, c: &dyn ParseContext) -> Result<Option<Inbound>, Fault> {
        let mut r = PacketReader::new(&f.payload);
        let in_ = &mut r;
        let out = match f.opcode {
            HEARTBEAT => Some(none(Op::Heartbeat)),
            WALK => Some(walk(Op::WalkToPoint, in_)?),
            LOGOUT => Some(none(Op::Logout)),
            TAKE => {
                let coordinate = point(in_)?;
                let item_id = in_.read_short()?;
                Some(Inbound::TargetPosition(inbound::TargetPosition { op: Op::GroundItemTake, coordinate, item_id }))
            }
            WALK_TO_ENTITY => Some(walk(Op::WalkToEntity, in_)?),
            CONFIRM_LOGOUT => Some(none(Op::ConfirmLogout)),
            ANSWER => Some(Inbound::MenuOption(inbound::MenuOption {
                op: Op::QuestionDialogAnswer,
                option: in_.read_byte()?,
            })),
            COMBAT_STYLE => {
                Some(Inbound::CombatStyle(inbound::CombatStyle { op: Op::CombatStyleChanged, style: in_.read_byte()? }))
            }
            SLEEP_WORD => Some(sleep_word(in_)?),
            NPC_TALK => Some(mob(Op::NpcTalkTo, in_)?),
            NPC_COMMAND => Some(mob(Op::NpcCommand, in_)?),
            NPC_COMMAND2 => Some(mob(Op::NpcCommand2, in_)?),
            NPC_ATTACK => Some(mob(Op::NpcAttack, in_)?),
            NPC_USE_ITEM => Some(item_on_mob(Op::NpcUseItem, in_)?),
            NPC_CAST => {
                let spell = in_.read_short()?;
                let target_index = in_.read_short()?;
                Some(spell_of(Op::CastOnNpc, spell, target_index, None))
            }
            OBJECT_COMMAND => Some(target_object(Op::ObjectCommand, point(in_)?, 0)),
            OBJECT_COMMAND2 => Some(target_object(Op::ObjectCommand2, point(in_)?, 0)),
            OBJECT_USE_ITEM => {
                let coord_object = point(in_)?;
                let slot_id = in_.read_short()?;
                Some(Inbound::ItemOnObject(inbound::ItemOnObject {
                    op: Op::UseItemOnScenery,
                    coord_object,
                    direction: 0,
                    slot_id,
                    item_id: 0,
                }))
            }
            OBJECT_CAST => Some(spell_at(Op::CastOnScenery, in_)?),
            BOUNDARY_COMMAND => {
                let at = point(in_)?;
                Some(target_object(Op::InteractWithBoundary, at, in_.read_byte()?))
            }
            BOUNDARY_COMMAND2 => {
                let at = point(in_)?;
                Some(target_object(Op::InteractWithBoundary2, at, in_.read_byte()?))
            }
            BOUNDARY_USE_ITEM => {
                let at = point(in_)?;
                let direction = in_.read_byte()?;
                let slot = in_.read_short()?;
                let worn = in_.read_short()?;
                // The worn item's id is read on a world with the equipment tab alone.
                Some(Inbound::ItemOnObject(inbound::ItemOnObject {
                    op: Op::UseWithBoundary,
                    coord_object: at,
                    direction,
                    slot_id: slot,
                    item_id: if c.want_equipment_tab() && slot == -1 { worn } else { 0 },
                }))
            }
            GROUND_USE_ITEM => {
                let at = point(in_)?;
                let slot_index = in_.read_short()?;
                let ground_item_id = in_.read_short()?;
                Some(Inbound::ItemOnGroundItem(inbound::ItemOnGroundItem {
                    op: Op::GroundItemUseItem,
                    ground_item_coord: at,
                    slot_index,
                    ground_item_id,
                }))
            }
            GROUND_CAST => {
                let spell = in_.read_short()?;
                let at = point(in_)?;
                let target_index = in_.read_short()?;
                Some(spell_of(Op::CastOnGroundItem, spell, target_index, Some(at)))
            }
            LAND_CAST => Some(spell_at(Op::CastOnLand, in_)?),
            SELF_CAST => Some(spell_of(Op::CastOnSelf, in_.read_short()?, 0, None)),
            ITEM_CAST => {
                let spell = in_.read_short()?;
                let slot = in_.read_short()?;
                // Opcode 4 is a cast on an item only when logged in; else an op the parser makes nothing of.
                if c.logged_in() { Some(spell_of(Op::CastOnInventoryItem, spell, slot, None)) } else { None }
            }
            ITEM_USE_ITEM => {
                let slot_index1 = in_.read_short()?;
                let slot_index2 = in_.read_short()?;
                Some(Inbound::ItemOnItem(inbound::ItemOnItem { op: Op::ItemUseItem, slot_index1, slot_index2 }))
            }
            ITEM_COMMAND => {
                let slot = in_.read_short()?;
                let amount = in_.read_int()?;
                let worn = in_.read_short()?;
                let command_index = in_.read_byte()?;
                Some(item_command(Op::ItemCommand, slot, amount, if slot == -1 { worn } else { 0 }, command_index))
            }
            ITEM_DROP => {
                let slot = in_.read_short()?;
                let amount = in_.read_int()?;
                let worn = in_.read_short()?;
                // The client sends the amount on every world. Without drop amounts the parser reads none, and a worn
                // item's id from the amount's high half.
                Some(if c.want_drop_x() {
                    item_command(Op::ItemDrop, slot, amount, if slot == -1 { worn } else { 0 }, 0)
                } else {
                    let high = i32::from(((amount as u32) >> 16) as u16 as i16);
                    item_command(Op::ItemDrop, slot, 1, if slot == -1 { high } else { 0 }, 0)
                })
            }
            EQUIP => Some(equip(Op::ItemEquipFromInventory, in_.read_short()?)),
            UNEQUIP => Some(equip(Op::ItemUnequipFromInventory, in_.read_short()?)),
            REMOVE_WORN => Some(equip(Op::ItemUnequipFromEquipment, in_.read_byte()?)),
            PRAYER_ON => Some(prayer(Op::PrayerActivated, in_.read_byte()?)),
            PRAYER_OFF => Some(prayer(Op::PrayerDeactivated, in_.read_byte()?)),
            BANK_CLOSE => Some(bank(Op::BankClose)),
            BANK_WITHDRAW => {
                let id = in_.read_short()?;
                let amount = in_.read_int()?;
                let noted = in_.read_byte()?;
                Some(Inbound::Bank(inbound::Bank {
                    op: Op::BankWithdraw,
                    catalog_id: id,
                    amount,
                    noted: c.want_bank_notes() && noted == 1,
                    magic_number: 0,
                    preset_slot: 0,
                }))
            }
            BANK_DEPOSIT => {
                let id = in_.read_short()?;
                let amount = in_.read_int()?;
                Some(Inbound::Bank(inbound::Bank {
                    op: Op::BankDeposit,
                    catalog_id: id,
                    amount,
                    noted: false,
                    magic_number: 0,
                    preset_slot: 0,
                }))
            }
            BANK_DEPOSIT_INVENTORY => Some(bank(Op::BankDepositAllFromInventory)),
            BANK_DEPOSIT_WORN => Some(bank(Op::BankDepositAllFromEquipment)),
            BANK_WEAR => Some(equip(Op::ItemEquipFromBank, in_.read_short()?)),
            BANK_DEPOSIT_WORN_ITEM => Some(equip(Op::ItemRemoveToBank, in_.read_byte()?)),
            BANK_SAVE_PRESET => Some(preset(Op::BankSavePreset, in_.read_short()?)),
            BANK_LOAD_PRESET => Some(preset(Op::BankLoadPreset, in_.read_short()?)),
            BANK_CERT_MODE => Some(options(SWAP_CERT, in_.read_byte()?, 0, 0, None, 0, 0, 0)),
            BANK_NOTE_MODE => Some(options(SWAP_NOTE, in_.read_byte()?, 0, 0, None, 0, 0, 0)),
            ITEM_MOVE => {
                let option = in_.read_byte()?;
                if !(BANK_SWAP..=INVENTORY_SWAP).contains(&option) {
                    return Err(malformed(format!("hosted item move of interface option {option}")));
                }
                let from = in_.read_int()?;
                let to = in_.read_int()?;
                Some(options(option, 0, from, to, None, 0, 0, 0))
            }
            CANCEL_BATCH => Some(options(CANCEL_BATCHED, 0, 0, 0, None, 0, 0, 0)),
            BANK_PIN => {
                let value = in_.read_byte()?;
                let pin = line(in_)?;
                Some(options(PIN, value, 0, 0, if value == 0 { Some(pin) } else { None }, 0, 0, 0))
            }
            AUCTION => Some(auction(in_)?),
            SHOP_CLOSE => Some(Inbound::Shop(inbound::Shop {
                op: Op::ShopClose,
                catalog_id: 0,
                stock_amount: 0,
                price: 0,
                amount: 0,
            })),
            SHOP_BUY => Some(shop(Op::ShopBuy, in_)?),
            SHOP_SELL => Some(shop(Op::ShopSell, in_)?),
            PLAYER_ATTACK => Some(mob(Op::PlayerAttack, in_)?),
            PLAYER_FOLLOW => Some(mob(Op::PlayerFollow, in_)?),
            PLAYER_USE_ITEM => Some(item_on_mob(Op::PlayerUseItem, in_)?),
            PLAYER_CAST => {
                let spell = in_.read_short()?;
                let target_index = in_.read_short()?;
                Some(spell_of(Op::PlayerCastPvp, spell, target_index, None))
            }
            TRADE_REQUEST => {
                let target = in_.read_short()?;
                Some(Inbound::PlayerTrade(inbound::PlayerTrade {
                    target_player_id: target,
                    ..trade_of(Op::PlayerInitTradeRequest)
                }))
            }
            TRADE_ACCEPT => Some(trade(Op::PlayerAcceptedInitTradeRequest)),
            TRADE_CONFIRM => Some(trade(Op::PlayerAcceptedTrade)),
            TRADE_DECLINE => Some(trade(Op::PlayerDeclinedTrade)),
            TRADE_OFFER => {
                let o = offer(in_)?;
                Some(Inbound::PlayerTrade(inbound::PlayerTrade {
                    trade_count: o.ids.len() as i32,
                    trade_catalog_ids: Some(o.ids),
                    trade_amounts: Some(o.amounts),
                    trade_noted: Some(o.noted),
                    ..trade_of(Op::PlayerAddedItemsToTradeOffer)
                }))
            }
            DUEL_REQUEST => {
                let target = in_.read_short()?;
                Some(Inbound::PlayerDuel(inbound::PlayerDuel { target_player_id: target, ..duel_of(Op::PlayerDuel) }))
            }
            DUEL_RULES => {
                let retreat = in_.read_byte()?;
                let magic = in_.read_byte()?;
                let prayer = in_.read_byte()?;
                let weapons = in_.read_byte()?;
                // Opcode 8 is the duel's rules only when logged in; else an op the parser makes nothing of.
                if c.logged_in() {
                    Some(Inbound::PlayerDuel(inbound::PlayerDuel {
                        disallow_retreat: retreat,
                        disallow_magic: magic,
                        disallow_prayer: prayer,
                        disallow_weapons: weapons,
                        ..duel_of(Op::DuelFirstSettingsChanged)
                    }))
                } else {
                    None
                }
            }
            DUEL_OFFER => {
                let o = offer(in_)?;
                Some(Inbound::PlayerDuel(inbound::PlayerDuel {
                    duel_count: o.ids.len() as i32,
                    duel_catalog_ids: Some(o.ids),
                    duel_amounts: Some(o.amounts),
                    duel_noted: Some(o.noted),
                    ..duel_of(Op::DuelOfferItem)
                }))
            }
            DUEL_ACCEPT => Some(duel(Op::DuelFirstAccepted)),
            DUEL_CONFIRM => Some(duel(Op::DuelSecondAccepted)),
            // Opcode 197 is a duel's decline only while one can be declined; else the recovery change's request.
            DUEL_DECLINE => Some(if c.duel_declinable() {
                duel(Op::DuelDeclined)
            } else {
                Inbound::SecuritySettings(inbound::SecuritySettings {
                    op: Op::ChangeRecoveryRequest,
                    passwords: None,
                    questions: None,
                    answers: None,
                    details: None,
                })
            }),
            CHAT => Some(Inbound::Chat(inbound::Chat { op: Op::ChatMessage, message: enciphered(in_)? })),
            COMMAND => Some(Inbound::Command(inbound::Command { op: Op::Command, command: line(in_)? })),
            PRIVATE_MESSAGE => {
                let name = line(in_)?;
                Some(friend(Op::SocialSendPrivateMessage, name, Some(enciphered(in_)?)))
            }
            FRIEND_ADD => Some(friend(Op::SocialAddFriend, line(in_)?, None)),
            FRIEND_REMOVE => Some(friend(Op::SocialRemoveFriend, null_line(in_, &[])?, None)),
            IGNORE_ADD => Some(friend(Op::SocialAddIgnore, line(in_)?, None)),
            IGNORE_REMOVE => Some(friend(Op::SocialRemoveIgnore, null_line(in_, &[])?, None)),
            IGNORE_ADD_DELAYED => Some(friend(Op::SocialAddDelayedIgnore, line(in_)?, None)),
            PRIVACY => {
                let chat = in_.read_byte()?;
                let pm = in_.read_byte()?;
                let trade = in_.read_byte()?;
                let duel = in_.read_byte()?;
                Some(Inbound::PrivacySettings(inbound::PrivacySettings {
                    op: Op::PrivacySettingsChanged,
                    hide_status: 0,
                    block_chat: chat,
                    block_private: pm,
                    block_trade: trade,
                    block_duel: duel,
                }))
            }
            GAME_SETTING => {
                let index = in_.read_byte()?;
                let value = in_.read_byte()?;
                Some(Inbound::GameSetting(inbound::GameSetting {
                    op: Op::GameSettingsChanged,
                    index,
                    value,
                    camera_mode_auto: if index == 0 { value } else { 0 },
                    player_killer: 0,
                    mouse_button_one: if index == 2 { value } else { 0 },
                    sound_disabled: if index == 3 { value } else { 0 },
                }))
            }
            APPEARANCE => {
                let mut b = [0i32; 10];
                for v in &mut b {
                    *v = in_.read_byte()?;
                }
                Some(Inbound::PlayerAppearance(inbound::PlayerAppearance {
                    op: Op::PlayerAppearanceChange,
                    head_restrictions: b[0],
                    head_type: b[1],
                    body_type: b[2],
                    must_equal2: b[3],
                    hair_colour: b[4],
                    top_colour: b[5],
                    trouser_colour: b[6],
                    skin_colour: b[7],
                    chosen_class: -1,
                    pk_mode: 0,
                    ironman_mode: b[8],
                    is_one_xp: b[9],
                }))
            }
            SKIP_TUTORIAL => Some(none(Op::SkipTutorial)),
            LEAVE_BLACK_HOLE => Some(none(Op::OnBlackHole)),
            other => return Err(malformed(format!("hosted command {other} is not one"))),
        };
        if r.readable() != 0 {
            return Err(malformed(format!("hosted command {} has {} B past its fields", f.opcode, r.readable())));
        }
        Ok(out)
    }
}

fn none(op: Op) -> Inbound {
    Inbound::NoPayload(inbound::NoPayload { op })
}

fn bank(op: Op) -> Inbound {
    Inbound::Bank(inbound::Bank { op, catalog_id: 0, amount: 0, noted: false, magic_number: 0, preset_slot: 0 })
}

fn preset(op: Op, preset_slot: i32) -> Inbound {
    Inbound::Bank(inbound::Bank { op, catalog_id: 0, amount: 0, noted: false, magic_number: 0, preset_slot })
}

fn trade_of(op: Op) -> inbound::PlayerTrade {
    inbound::PlayerTrade {
        op,
        target_player_id: 0,
        trade_count: 0,
        trade_catalog_ids: None,
        trade_amounts: None,
        trade_noted: None,
        trade_accepted: 0,
    }
}

fn trade(op: Op) -> Inbound {
    Inbound::PlayerTrade(trade_of(op))
}

fn duel_of(op: Op) -> inbound::PlayerDuel {
    inbound::PlayerDuel {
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
    }
}

fn duel(op: Op) -> Inbound {
    Inbound::PlayerDuel(duel_of(op))
}

fn mob(op: Op, in_: &mut PacketReader) -> Result<Inbound, Fault> {
    Ok(Inbound::TargetMob(inbound::TargetMob { op, server_index: in_.read_short()? }))
}

fn item_on_mob(op: Op, in_: &mut PacketReader) -> Result<Inbound, Fault> {
    let server_index = in_.read_short()?;
    let slot_index = in_.read_short()?;
    Ok(Inbound::ItemOnMob(inbound::ItemOnMob { op, server_index, slot_index }))
}

fn target_object(op: Op, coord_object: Point, direction: i32) -> Inbound {
    Inbound::TargetObject(inbound::TargetObject { op, coord_object, direction })
}

fn item_command(op: Op, index: i32, amount: i32, real_index: i32, command_index: i32) -> Inbound {
    Inbound::ItemCommand(inbound::ItemCommand { op, index, amount, real_index, command_index })
}

fn equip(op: Op, slot_index: i32) -> Inbound {
    Inbound::Equip(inbound::Equip { op, slot_index })
}

fn prayer(op: Op, prayer_id: i32) -> Inbound {
    Inbound::Prayer(inbound::Prayer { op, prayer_id })
}

fn friend(op: Op, player: String, message: Option<String>) -> Inbound {
    Inbound::Friend(inbound::Friend { op, player, message })
}

fn spell_of(op: Op, spell: i32, target_index: i32, target_coord: Option<Point>) -> Inbound {
    Inbound::Spell(inbound::Spell { op, spell, target_index, target_coord, direction: 0 })
}

fn point(in_: &mut PacketReader) -> Result<Point, Fault> {
    let x = in_.read_short()?;
    Ok(Point::new(x, in_.read_short()?))
}

fn spell_at(op: Op, in_: &mut PacketReader) -> Result<Inbound, Fault> {
    let spell = in_.read_short()?;
    Ok(spell_of(op, spell, 0, Some(point(in_)?)))
}

fn shop(op: Op, in_: &mut PacketReader) -> Result<Inbound, Fault> {
    let id = in_.read_short()?;
    let stock = in_.read_unsigned_short()?;
    let amount = in_.read_unsigned_short()?;
    Ok(Inbound::Shop(inbound::Shop { op, catalog_id: id, stock_amount: stock, price: 0, amount }))
}

#[allow(clippy::too_many_arguments)]
fn options(
    index: i32,
    value: i32,
    slot: i32,
    to: i32,
    pin: Option<String>,
    id: i32,
    amount: i32,
    price: i32,
) -> Inbound {
    Inbound::Options(inbound::Options {
        op: Op::InterfaceOptions,
        index,
        value,
        value2: 0,
        value3: 0,
        slot,
        to,
        pin,
        id,
        amount,
        price,
        name: None,
        tag: None,
        player: None,
    })
}

/// The auction house's actions as the parser reads each: buy, create, cancel, refresh and close; not a moderator's
/// delete.
fn auction(in_: &mut PacketReader) -> Result<Inbound, Fault> {
    let action = in_.read_byte()?;
    let a = in_.read_int()?;
    let b = in_.read_int()?;
    let c = in_.read_int()?;
    match action {
        0 => Ok(options(AUCTIONS, action, 0, 0, None, a, b, 0)),
        1 => Ok(options(AUCTIONS, action, 0, 0, None, a, b, c)),
        2 => Ok(options(AUCTIONS, action, 0, 0, None, a, 0, 0)),
        3 | 4 => Ok(options(AUCTIONS, action, 0, 0, None, 0, 0, 0)),
        _ => Err(malformed(format!("hosted auction action {action}"))),
    }
}

struct Offer {
    ids: Vec<i32>,
    amounts: Vec<i32>,
    noted: Vec<bool>,
}

/// An offer or a stake: its count a byte the parser reads signed, so at most 127.
fn offer(in_: &mut PacketReader) -> Result<Offer, Fault> {
    let n = in_.read_unsigned_byte()?;
    if n > i32::from(i8::MAX) {
        return Err(malformed(format!("negative offer count {}", n as i8)));
    }
    let n = n as usize;
    let mut o = Offer { ids: vec![0; n], amounts: vec![0; n], noted: vec![false; n] };
    for i in 0..n {
        o.ids[i] = in_.read_short()?;
        o.amounts[i] = in_.read_int()?;
        o.noted[i] = in_.read_byte()? == 1;
    }
    Ok(o)
}

fn walk(op: Op, in_: &mut PacketReader) -> Result<Inbound, Fault> {
    let first_step = point(in_)?;
    let n = in_.read_unsigned_byte()?;
    let mut steps = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let dx = in_.read_byte()?;
        steps.push(Point::new(dx, in_.read_byte()?));
    }
    Ok(Inbound::Walk(inbound::Walk { op, first_step, steps }))
}

/// A str's text, whose bytes must be its UTF-8.
fn utf8(in_: &mut PacketReader) -> Result<String, Fault> {
    let n = in_.read_unsigned_short()?;
    String::from_utf8(in_.read_bytes(n)?).map_err(|_| malformed("a hosted string not UTF-8"))
}

fn ended() -> Fault {
    malformed("a hosted string the parser would end early")
}

/// `putString` read by `readString`: the text's bytes and a newline, each byte as a char.
fn line(in_: &mut PacketReader) -> Result<String, Fault> {
    let b = utf8(in_)?;
    let mut s = String::with_capacity(b.len());
    for x in b.bytes() {
        if x == 10 {
            return Err(ended());
        }
        s.push(byte_char(x));
    }
    Ok(s)
}

/// `putNullThenString` read by `readString`: a zero, each char as the client's byte, a zero, after `before`'s chars;
/// each byte as a char. The client refuses a text holding a zero.
fn null_line(in_: &mut PacketReader, before: &[u16]) -> Result<String, Fault> {
    let text = utf8(in_)?;
    let mut s: Vec<u16> = Vec::with_capacity(before.len() + text.len() + 2);
    s.extend_from_slice(before);
    s.push(0);
    for ch in text.encode_utf16() {
        let b = chat_cipher::client_byte(ch);
        if ch == 0 || b == 10 {
            return Err(ended());
        }
        s.push(byte_char(b as u8) as u16);
    }
    s.push(0);
    Ok(String::from_utf16(&s).expect("a client's bytes are no surrogates"))
}

/// `putEncryptedString` read by `getEncryptedString`.
fn enciphered(in_: &mut PacketReader) -> Result<String, Fault> {
    let text = utf8(in_)?;
    let b = chat_cipher::encode(&text).map_err(|_| {
        malformed(format!("a hosted line the client cannot encipher: {} chars", text.encode_utf16().count()))
    })?;
    Ok(chat_cipher::decode(&b))
}

/// The sleep word: the client's delay byte, then the word as `putNullThenString` writes it.
fn sleep_word(in_: &mut PacketReader) -> Result<Inbound, Fault> {
    // The parser's own placeholder delay (PayloadCustomParser.java:1034).
    Ok(Inbound::Sleep(inbound::Sleep {
        op: Op::SleepwordEntered,
        sleep_delay: 100,
        sleep_word: null_line(in_, &[SLEEP_WORD_DELAY])?,
    }))
}
