//! A client packet as the engine takes it: one of upstream's incoming structs (net/rsc/struct/incoming/*.java) as a
//! struct with the struct's field names and defaults, and the [`Op`] it was parsed as. Every protocol's decoder
//! makes these; handlers read nothing else.

/// `OpcodeIn` (net/rsc/enums/OpcodeIn.java), in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Op {
    Heartbeat,
    WalkToEntity,
    WalkToPoint,
    ConfirmLogout,
    Logout,
    Blink,
    CombatStyleChanged,
    QuestionDialogAnswer,
    PlayerAppearanceChange,
    SocialAddIgnore,
    SocialAddDelayedIgnore,
    SocialAddFriend,
    SocialSendPrivateMessage,
    SocialRemoveFriend,
    SocialRemoveIgnore,
    DuelFirstSettingsChanged,
    DuelFirstAccepted,
    DuelDeclined,
    DuelOfferItem,
    DuelSecondAccepted,
    InteractWithBoundary,
    InteractWithBoundary2,
    CastOnBoundary,
    UseWithBoundary,
    NpcTalkTo,
    NpcCommand,
    NpcCommand2,
    NpcAttack,
    CastOnNpc,
    NpcUseItem,
    PlayerCastPvp,
    PlayerUseItem,
    PlayerAttack,
    PlayerDuel,
    PlayerInitTradeRequest,
    PlayerFollow,
    CastOnGroundItem,
    GroundItemUseItem,
    GroundItemTake,
    CastOnInventoryItem,
    ItemUseItem,
    ItemUnequipFromInventory,
    ItemEquipFromInventory,
    ItemUnequipFromEquipment,
    ItemEquipFromBank,
    ItemRemoveToBank,
    ItemCommand,
    ItemDrop,
    CastOnSelf,
    CastOnLand,
    ObjectCommand,
    ObjectCommand2,
    CastOnScenery,
    UseItemOnScenery,
    ShopClose,
    ShopBuy,
    ShopSell,
    PlayerAcceptedInitTradeRequest,
    PlayerDeclinedTrade,
    PlayerAddedItemsToTradeOffer,
    PlayerAcceptedTrade,
    PrayerActivated,
    PrayerDeactivated,
    GameSettingsChanged,
    ChatMessage,
    Command,
    PrivacySettingsChanged,
    ReportAbuse,
    BankClose,
    BankWithdraw,
    BankDeposit,
    BankDepositAllFromInventory,
    BankDepositAllFromEquipment,
    BankSavePreset,
    BankLoadPreset,
    InterfaceOptions,
    SleepwordEntered,
    SkipTutorial,
    OnBlackHole,
    NpcDefinitionRequest,
    Login,
    Relogin,
    RegisterAccount,
    ForgotPassword,
    RecoveryAttempt,
    ChangeRecoveryRequest,
    ChangeDetailsRequest,
    ChangePass,
    SetRecovery,
    SetDetails,
    CancelRecoveryRequest,
    SendDebugInfo,
    KnownPlayers,
}

impl Op {
    /// Every op, in `OpcodeIn`'s order.
    pub const VALUES: [Op; 93] = [
        Op::Heartbeat,
        Op::WalkToEntity,
        Op::WalkToPoint,
        Op::ConfirmLogout,
        Op::Logout,
        Op::Blink,
        Op::CombatStyleChanged,
        Op::QuestionDialogAnswer,
        Op::PlayerAppearanceChange,
        Op::SocialAddIgnore,
        Op::SocialAddDelayedIgnore,
        Op::SocialAddFriend,
        Op::SocialSendPrivateMessage,
        Op::SocialRemoveFriend,
        Op::SocialRemoveIgnore,
        Op::DuelFirstSettingsChanged,
        Op::DuelFirstAccepted,
        Op::DuelDeclined,
        Op::DuelOfferItem,
        Op::DuelSecondAccepted,
        Op::InteractWithBoundary,
        Op::InteractWithBoundary2,
        Op::CastOnBoundary,
        Op::UseWithBoundary,
        Op::NpcTalkTo,
        Op::NpcCommand,
        Op::NpcCommand2,
        Op::NpcAttack,
        Op::CastOnNpc,
        Op::NpcUseItem,
        Op::PlayerCastPvp,
        Op::PlayerUseItem,
        Op::PlayerAttack,
        Op::PlayerDuel,
        Op::PlayerInitTradeRequest,
        Op::PlayerFollow,
        Op::CastOnGroundItem,
        Op::GroundItemUseItem,
        Op::GroundItemTake,
        Op::CastOnInventoryItem,
        Op::ItemUseItem,
        Op::ItemUnequipFromInventory,
        Op::ItemEquipFromInventory,
        Op::ItemUnequipFromEquipment,
        Op::ItemEquipFromBank,
        Op::ItemRemoveToBank,
        Op::ItemCommand,
        Op::ItemDrop,
        Op::CastOnSelf,
        Op::CastOnLand,
        Op::ObjectCommand,
        Op::ObjectCommand2,
        Op::CastOnScenery,
        Op::UseItemOnScenery,
        Op::ShopClose,
        Op::ShopBuy,
        Op::ShopSell,
        Op::PlayerAcceptedInitTradeRequest,
        Op::PlayerDeclinedTrade,
        Op::PlayerAddedItemsToTradeOffer,
        Op::PlayerAcceptedTrade,
        Op::PrayerActivated,
        Op::PrayerDeactivated,
        Op::GameSettingsChanged,
        Op::ChatMessage,
        Op::Command,
        Op::PrivacySettingsChanged,
        Op::ReportAbuse,
        Op::BankClose,
        Op::BankWithdraw,
        Op::BankDeposit,
        Op::BankDepositAllFromInventory,
        Op::BankDepositAllFromEquipment,
        Op::BankSavePreset,
        Op::BankLoadPreset,
        Op::InterfaceOptions,
        Op::SleepwordEntered,
        Op::SkipTutorial,
        Op::OnBlackHole,
        Op::NpcDefinitionRequest,
        Op::Login,
        Op::Relogin,
        Op::RegisterAccount,
        Op::ForgotPassword,
        Op::RecoveryAttempt,
        Op::ChangeRecoveryRequest,
        Op::ChangeDetailsRequest,
        Op::ChangePass,
        Op::SetRecovery,
        Op::SetDetails,
        Op::CancelRecoveryRequest,
        Op::SendDebugInfo,
        Op::KnownPlayers,
    ];

    /// `Enum.ordinal`.
    pub fn ordinal(self) -> usize {
        self as usize
    }

    /// `Enum.name`: the constant as `OpcodeIn` spells it.
    pub fn name(self) -> &'static str {
        NAMES[self as usize]
    }

    /// Whether the op leaves an open menu open: the answer, heartbeat, known players, chat, private messages,
    /// combat style, game and privacy settings (PayloadProcessorManager.java:174-188). Every other op cancels it.
    pub fn keeps_menu(self) -> bool {
        matches!(
            self,
            Op::QuestionDialogAnswer
                | Op::Heartbeat
                | Op::KnownPlayers
                | Op::ChatMessage
                | Op::SocialSendPrivateMessage
                | Op::CombatStyleChanged
                | Op::GameSettingsChanged
                | Op::PrivacySettingsChanged
        )
    }
}

const NAMES: [&str; 93] = [
    "HEARTBEAT",
    "WALK_TO_ENTITY",
    "WALK_TO_POINT",
    "CONFIRM_LOGOUT",
    "LOGOUT",
    "BLINK",
    "COMBAT_STYLE_CHANGED",
    "QUESTION_DIALOG_ANSWER",
    "PLAYER_APPEARANCE_CHANGE",
    "SOCIAL_ADD_IGNORE",
    "SOCIAL_ADD_DELAYED_IGNORE",
    "SOCIAL_ADD_FRIEND",
    "SOCIAL_SEND_PRIVATE_MESSAGE",
    "SOCIAL_REMOVE_FRIEND",
    "SOCIAL_REMOVE_IGNORE",
    "DUEL_FIRST_SETTINGS_CHANGED",
    "DUEL_FIRST_ACCEPTED",
    "DUEL_DECLINED",
    "DUEL_OFFER_ITEM",
    "DUEL_SECOND_ACCEPTED",
    "INTERACT_WITH_BOUNDARY",
    "INTERACT_WITH_BOUNDARY2",
    "CAST_ON_BOUNDARY",
    "USE_WITH_BOUNDARY",
    "NPC_TALK_TO",
    "NPC_COMMAND",
    "NPC_COMMAND2",
    "NPC_ATTACK",
    "CAST_ON_NPC",
    "NPC_USE_ITEM",
    "PLAYER_CAST_PVP",
    "PLAYER_USE_ITEM",
    "PLAYER_ATTACK",
    "PLAYER_DUEL",
    "PLAYER_INIT_TRADE_REQUEST",
    "PLAYER_FOLLOW",
    "CAST_ON_GROUND_ITEM",
    "GROUND_ITEM_USE_ITEM",
    "GROUND_ITEM_TAKE",
    "CAST_ON_INVENTORY_ITEM",
    "ITEM_USE_ITEM",
    "ITEM_UNEQUIP_FROM_INVENTORY",
    "ITEM_EQUIP_FROM_INVENTORY",
    "ITEM_UNEQUIP_FROM_EQUIPMENT",
    "ITEM_EQUIP_FROM_BANK",
    "ITEM_REMOVE_TO_BANK",
    "ITEM_COMMAND",
    "ITEM_DROP",
    "CAST_ON_SELF",
    "CAST_ON_LAND",
    "OBJECT_COMMAND",
    "OBJECT_COMMAND2",
    "CAST_ON_SCENERY",
    "USE_ITEM_ON_SCENERY",
    "SHOP_CLOSE",
    "SHOP_BUY",
    "SHOP_SELL",
    "PLAYER_ACCEPTED_INIT_TRADE_REQUEST",
    "PLAYER_DECLINED_TRADE",
    "PLAYER_ADDED_ITEMS_TO_TRADE_OFFER",
    "PLAYER_ACCEPTED_TRADE",
    "PRAYER_ACTIVATED",
    "PRAYER_DEACTIVATED",
    "GAME_SETTINGS_CHANGED",
    "CHAT_MESSAGE",
    "COMMAND",
    "PRIVACY_SETTINGS_CHANGED",
    "REPORT_ABUSE",
    "BANK_CLOSE",
    "BANK_WITHDRAW",
    "BANK_DEPOSIT",
    "BANK_DEPOSIT_ALL_FROM_INVENTORY",
    "BANK_DEPOSIT_ALL_FROM_EQUIPMENT",
    "BANK_SAVE_PRESET",
    "BANK_LOAD_PRESET",
    "INTERFACE_OPTIONS",
    "SLEEPWORD_ENTERED",
    "SKIP_TUTORIAL",
    "ON_BLACK_HOLE",
    "NPC_DEFINITION_REQUEST",
    "LOGIN",
    "RELOGIN",
    "REGISTER_ACCOUNT",
    "FORGOT_PASSWORD",
    "RECOVERY_ATTEMPT",
    "CHANGE_RECOVERY_REQUEST",
    "CHANGE_DETAILS_REQUEST",
    "CHANGE_PASS",
    "SET_RECOVERY",
    "SET_DETAILS",
    "CANCEL_RECOVERY_REQUEST",
    "SEND_DEBUG_INFO",
    "KNOWN_PLAYERS",
];

/// `Point`, as a struct holds a coordinate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub fn new(x: i32, y: i32) -> Point {
        Point { x, y }
    }
}

/// `BankStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bank {
    pub op: Op,
    pub catalog_id: i32,
    pub amount: i32,
    pub noted: bool,
    pub magic_number: i32,
    pub preset_slot: i32,
}

/// `ChatStruct`: the line deciphered (`DataConversions.getEncryptedString`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    pub op: Op,
    pub message: String,
}

/// `CombatStyleStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatStyle {
    pub op: Op,
    pub style: i32,
}

/// `CommandStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub op: Op,
    pub command: String,
}

/// `DebugInfoStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugInfo {
    pub op: Op,
    pub info_string: String,
}

/// `EquipStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Equip {
    pub op: Op,
    pub slot_index: i32,
}

/// `FriendStruct`: the name, and for a private message its line deciphered, else none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Friend {
    pub op: Op,
    pub player: String,
    pub message: Option<String>,
}

/// `GameSettingStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameSetting {
    pub op: Op,
    pub index: i32,
    pub value: i32,
    pub camera_mode_auto: i32,
    pub player_killer: i32,
    pub mouse_button_one: i32,
    pub sound_disabled: i32,
}

/// `ItemCommandStruct`: `amount` 1 unless the packet carries one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemCommand {
    pub op: Op,
    pub index: i32,
    pub amount: i32,
    pub real_index: i32,
    pub command_index: i32,
}

/// `ItemOnGroundItemStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemOnGroundItem {
    pub op: Op,
    pub ground_item_coord: Point,
    pub slot_index: i32,
    pub ground_item_id: i32,
}

/// `ItemOnItemStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemOnItem {
    pub op: Op,
    pub slot_index1: i32,
    pub slot_index2: i32,
}

/// `ItemOnMobStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemOnMob {
    pub op: Op,
    pub server_index: i32,
    pub slot_index: i32,
}

/// `ItemOnObjectStruct`: `direction` 0 unless the packet carries one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemOnObject {
    pub op: Op,
    pub coord_object: Point,
    pub direction: i32,
    pub slot_id: i32,
    pub item_id: i32,
}

/// `KnownPlayersStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownPlayers {
    pub op: Op,
    pub player_count: i32,
    pub player_server_index: Vec<i32>,
    pub player_server_appearance_id: Vec<i32>,
}

/// `MenuOptionStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuOption {
    pub op: Op,
    pub option: i32,
}

/// `NoPayloadStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoPayload {
    pub op: Op,
}

/// `OptionsStruct`: `value`, `value2` and `value3` are bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub op: Op,
    pub index: i32,
    pub value: i32,
    pub value2: i32,
    pub value3: i32,
    pub slot: i32,
    pub to: i32,
    pub pin: Option<String>,
    pub id: i32,
    pub amount: i32,
    pub price: i32,
    pub name: Option<String>,
    pub tag: Option<String>,
    pub player: Option<String>,
}

/// `PlayerAppearanceStruct`: `chosen_class` is the `Classes` ordinal, -1 for none, and `ironman_mode` and
/// `is_one_xp` -1 unless the packet carries them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerAppearance {
    pub op: Op,
    pub head_restrictions: i32,
    pub head_type: i32,
    pub body_type: i32,
    pub must_equal2: i32,
    pub hair_colour: i32,
    pub top_colour: i32,
    pub trouser_colour: i32,
    pub skin_colour: i32,
    pub chosen_class: i32,
    pub pk_mode: i32,
    pub ironman_mode: i32,
    pub is_one_xp: i32,
}

/// `PlayerDuelStruct`: the arrays none unless the packet is an offer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerDuel {
    pub op: Op,
    pub target_player_id: i32,
    pub duel_count: i32,
    pub duel_catalog_ids: Option<Vec<i32>>,
    pub duel_amounts: Option<Vec<i32>>,
    pub duel_noted: Option<Vec<bool>>,
    pub disallow_retreat: i32,
    pub disallow_magic: i32,
    pub disallow_prayer: i32,
    pub disallow_weapons: i32,
}

/// `PlayerTradeStruct`: the arrays none unless the packet is an offer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerTrade {
    pub op: Op,
    pub target_player_id: i32,
    pub trade_count: i32,
    pub trade_catalog_ids: Option<Vec<i32>>,
    pub trade_amounts: Option<Vec<i32>>,
    pub trade_noted: Option<Vec<bool>>,
    pub trade_accepted: i32,
}

/// `PrayerStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prayer {
    pub op: Op,
    pub prayer_id: i32,
}

/// `PrivacySettingsStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivacySettings {
    pub op: Op,
    pub hide_status: i32,
    pub block_chat: i32,
    pub block_private: i32,
    pub block_trade: i32,
    pub block_duel: i32,
}

/// `ReportStruct`: `reason` and `suggests_or_mutes` are bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub op: Op,
    pub target_player_name: String,
    pub reason: i32,
    pub suggests_or_mutes: i32,
}

/// `SecuritySettingsStruct`: each array none unless the op carries it and it was read whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecuritySettings {
    pub op: Op,
    pub passwords: Option<Vec<String>>,
    pub questions: Option<Vec<String>>,
    pub answers: Option<Vec<String>>,
    pub details: Option<Vec<String>>,
}

/// `ShopStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shop {
    pub op: Op,
    pub catalog_id: i32,
    pub stock_amount: i32,
    pub price: i32,
    pub amount: i32,
}

/// `SleepStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sleep {
    pub op: Op,
    pub sleep_delay: i32,
    pub sleep_word: String,
}

/// `SpellStruct`, with the spell's id as sent: `Constants.spellToEnum` gives null for an unknown id
/// (constants/Constants.java:283-297) and `SpellHandler` acts on that null (SpellHandler.java:192), so the handler
/// looks it up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spell {
    pub op: Op,
    pub spell: i32,
    pub target_index: i32,
    pub target_coord: Option<Point>,
    pub direction: i32,
}

impl Spell {
    /// Where a retro book's spell is numbered from, past any id a short carries: 38 and 69 name a spell by its book
    /// and its index there (Payload69Parser.java:389-430), a `Spells` constant no `spellMap` id gives, carried as
    /// this plus its place in [`Spell::RETRO_SPELLS`].
    pub const RETRO: i32 = 1 << 16;

    /// The good book's five, then the evil book's (Payload69Parser.java:392-429).
    pub const RETRO_SPELLS: [&'static str; 10] = [
        "CHILL_BOLT",
        "BURST_OF_STRENGTH",
        "CAMOFLAUGE",
        "ROCK_SKIN",
        "WIND_BOLT_R",
        "CONFUSE_R",
        "THICK_SKIN",
        "SHOCK_BOLT",
        "ELEMENTAL_BOLT",
        "FEAR",
    ];
}

/// `TargetMobStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetMob {
    pub op: Op,
    pub server_index: i32,
}

/// `TargetObjectStruct`: `direction` 0 unless the packet carries one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetObject {
    pub op: Op,
    pub coord_object: Point,
    pub direction: i32,
}

/// `TargetPositionStruct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetPosition {
    pub op: Op,
    pub coordinate: Point,
    pub item_id: i32,
}

/// `WalkStruct`: the first step, then each step's offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Walk {
    pub op: Op,
    pub first_step: Point,
    pub steps: Vec<Point>,
}

/// A client packet, parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inbound {
    Bank(Bank),
    Chat(Chat),
    CombatStyle(CombatStyle),
    Command(Command),
    DebugInfo(DebugInfo),
    Equip(Equip),
    Friend(Friend),
    GameSetting(GameSetting),
    ItemCommand(ItemCommand),
    ItemOnGroundItem(ItemOnGroundItem),
    ItemOnItem(ItemOnItem),
    ItemOnMob(ItemOnMob),
    ItemOnObject(ItemOnObject),
    KnownPlayers(KnownPlayers),
    MenuOption(MenuOption),
    NoPayload(NoPayload),
    Options(Options),
    PlayerAppearance(PlayerAppearance),
    PlayerDuel(PlayerDuel),
    PlayerTrade(PlayerTrade),
    Prayer(Prayer),
    PrivacySettings(PrivacySettings),
    Report(Report),
    SecuritySettings(SecuritySettings),
    Shop(Shop),
    Sleep(Sleep),
    Spell(Spell),
    TargetMob(TargetMob),
    TargetObject(TargetObject),
    TargetPosition(TargetPosition),
    Walk(Walk),
}

impl Inbound {
    pub fn op(&self) -> Op {
        match self {
            Inbound::Bank(r) => r.op,
            Inbound::Chat(r) => r.op,
            Inbound::CombatStyle(r) => r.op,
            Inbound::Command(r) => r.op,
            Inbound::DebugInfo(r) => r.op,
            Inbound::Equip(r) => r.op,
            Inbound::Friend(r) => r.op,
            Inbound::GameSetting(r) => r.op,
            Inbound::ItemCommand(r) => r.op,
            Inbound::ItemOnGroundItem(r) => r.op,
            Inbound::ItemOnItem(r) => r.op,
            Inbound::ItemOnMob(r) => r.op,
            Inbound::ItemOnObject(r) => r.op,
            Inbound::KnownPlayers(r) => r.op,
            Inbound::MenuOption(r) => r.op,
            Inbound::NoPayload(r) => r.op,
            Inbound::Options(r) => r.op,
            Inbound::PlayerAppearance(r) => r.op,
            Inbound::PlayerDuel(r) => r.op,
            Inbound::PlayerTrade(r) => r.op,
            Inbound::Prayer(r) => r.op,
            Inbound::PrivacySettings(r) => r.op,
            Inbound::Report(r) => r.op,
            Inbound::SecuritySettings(r) => r.op,
            Inbound::Shop(r) => r.op,
            Inbound::Sleep(r) => r.op,
            Inbound::Spell(r) => r.op,
            Inbound::TargetMob(r) => r.op,
            Inbound::TargetObject(r) => r.op,
            Inbound::TargetPosition(r) => r.op,
            Inbound::Walk(r) => r.op,
        }
    }
}

use super::text::{FromValue, ToValue, Value, record_text};

impl FromValue for Op {
    fn from_value(v: &Value) -> Result<Op, String> {
        match v {
            Value::Name(n) => Op::VALUES.iter().copied().find(|o| o.name() == n).ok_or_else(|| format!("no op {n}")),
            _ => Err(format!("{v:?} is no op")),
        }
    }
}

record_text!(Point { x, y });
record_text!(Bank { op, catalog_id, amount, noted, magic_number, preset_slot });
record_text!(Chat { op, message });
record_text!(CombatStyle { op, style });
record_text!(Command { op, command });
record_text!(DebugInfo { op, info_string });
record_text!(Equip { op, slot_index });
record_text!(Friend { op, player, message });
record_text!(GameSetting { op, index, value, camera_mode_auto, player_killer, mouse_button_one, sound_disabled });
record_text!(ItemCommand { op, index, amount, real_index, command_index });
record_text!(ItemOnGroundItem { op, ground_item_coord, slot_index, ground_item_id });
record_text!(ItemOnItem { op, slot_index1, slot_index2 });
record_text!(ItemOnMob { op, server_index, slot_index });
record_text!(ItemOnObject { op, coord_object, direction, slot_id, item_id });
record_text!(KnownPlayers { op, player_count, player_server_index, player_server_appearance_id });
record_text!(MenuOption { op, option });
record_text!(NoPayload { op });
record_text!(Options { op, index, value, value2, value3, slot, to, pin, id, amount, price, name, tag, player });
record_text!(PlayerAppearance {
    op,
    head_restrictions,
    head_type,
    body_type,
    must_equal2,
    hair_colour,
    top_colour,
    trouser_colour,
    skin_colour,
    chosen_class,
    pk_mode,
    ironman_mode,
    is_one_xp
});
record_text!(PlayerDuel {
    op,
    target_player_id,
    duel_count,
    duel_catalog_ids,
    duel_amounts,
    duel_noted,
    disallow_retreat,
    disallow_magic,
    disallow_prayer,
    disallow_weapons
});
record_text!(PlayerTrade {
    op,
    target_player_id,
    trade_count,
    trade_catalog_ids,
    trade_amounts,
    trade_noted,
    trade_accepted
});
record_text!(Prayer { op, prayer_id });
record_text!(PrivacySettings { op, hide_status, block_chat, block_private, block_trade, block_duel });
record_text!(Report { op, target_player_name, reason, suggests_or_mutes });
record_text!(SecuritySettings { op, passwords, questions, answers, details });
record_text!(Shop { op, catalog_id, stock_amount, price, amount });
record_text!(Sleep { op, sleep_delay, sleep_word });
record_text!(Spell { op, spell, target_index, target_coord, direction });
record_text!(TargetMob { op, server_index });
record_text!(TargetObject { op, coord_object, direction });
record_text!(TargetPosition { op, coordinate, item_id });
record_text!(Walk { op, first_step, steps });

impl ToValue for Inbound {
    fn to_value(&self) -> Value {
        match self {
            Inbound::Bank(p) => p.to_value(),
            Inbound::Chat(p) => p.to_value(),
            Inbound::CombatStyle(p) => p.to_value(),
            Inbound::Command(p) => p.to_value(),
            Inbound::DebugInfo(p) => p.to_value(),
            Inbound::Equip(p) => p.to_value(),
            Inbound::Friend(p) => p.to_value(),
            Inbound::GameSetting(p) => p.to_value(),
            Inbound::ItemCommand(p) => p.to_value(),
            Inbound::ItemOnGroundItem(p) => p.to_value(),
            Inbound::ItemOnItem(p) => p.to_value(),
            Inbound::ItemOnMob(p) => p.to_value(),
            Inbound::ItemOnObject(p) => p.to_value(),
            Inbound::KnownPlayers(p) => p.to_value(),
            Inbound::MenuOption(p) => p.to_value(),
            Inbound::NoPayload(p) => p.to_value(),
            Inbound::Options(p) => p.to_value(),
            Inbound::PlayerAppearance(p) => p.to_value(),
            Inbound::PlayerDuel(p) => p.to_value(),
            Inbound::PlayerTrade(p) => p.to_value(),
            Inbound::Prayer(p) => p.to_value(),
            Inbound::PrivacySettings(p) => p.to_value(),
            Inbound::Report(p) => p.to_value(),
            Inbound::SecuritySettings(p) => p.to_value(),
            Inbound::Shop(p) => p.to_value(),
            Inbound::Sleep(p) => p.to_value(),
            Inbound::Spell(p) => p.to_value(),
            Inbound::TargetMob(p) => p.to_value(),
            Inbound::TargetObject(p) => p.to_value(),
            Inbound::TargetPosition(p) => p.to_value(),
            Inbound::Walk(p) => p.to_value(),
        }
    }
}
