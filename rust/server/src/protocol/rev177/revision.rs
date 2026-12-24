//! Upstream's three families from 93 to 177 (115, 140, 177): their own parsers and generators (parsers/impl,
//! generators/impl), nearly the same reads and writes under nearly the same maps, framed without ISAAC, and what
//! tells them apart. 115 and 140 read a class byte after the appearance and code chat their own ways; 115 has the
//! fewest packets.

use super::chat115;
use crate::fault::Fault;
use crate::protocol::chat_compression;
use crate::protocol::client_profile::Family;
use crate::protocol::inbound::Op;
use crate::protocol::rev203::{ChatCode, Layout};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Revision {
    R115,
    R140,
    R177,
}

// 115: Payload115Parser.java:27-247; Payload115Generator.java:28-105.
const IN_115: [(usize, Op); 72] = [
    (0, Op::Login),
    (1, Op::ConfirmLogout),
    (2, Op::RegisterAccount),
    (3, Op::ChatMessage),
    (4, Op::ForgotPassword),
    (5, Op::Heartbeat),
    (6, Op::Logout),
    (7, Op::Command),
    (8, Op::RecoveryAttempt),
    (17, Op::SendDebugInfo),
    (19, Op::Login),
    (25, Op::ChangePass),
    (26, Op::SocialAddFriend),
    (27, Op::SocialRemoveFriend),
    (28, Op::SocialSendPrivateMessage),
    (29, Op::SocialAddIgnore),
    (30, Op::SocialRemoveIgnore),
    (31, Op::PrivacySettingsChanged),
    (198, Op::DuelSecondAccepted),
    (199, Op::DuelFirstAccepted),
    (200, Op::DuelFirstSettingsChanged),
    (201, Op::DuelOfferItem),
    (202, Op::PlayerAcceptedTrade),
    (203, Op::DuelDeclined),
    (204, Op::PlayerDuel),
    (205, Op::BankDeposit),
    (206, Op::BankWithdraw),
    (207, Op::BankClose),
    (208, Op::SetRecovery),
    (211, Op::PrayerDeactivated),
    (212, Op::PrayerActivated),
    (213, Op::GameSettingsChanged),
    (214, Op::PlayerFollow),
    (215, Op::WalkToEntity),
    (216, Op::ShopSell),
    (217, Op::ShopBuy),
    (218, Op::ShopClose),
    (219, Op::PlayerUseItem),
    (220, Op::CastOnInventoryItem),
    (221, Op::CastOnLand),
    (222, Op::CastOnScenery),
    (223, Op::CastOnBoundary),
    (224, Op::CastOnGroundItem),
    (225, Op::CastOnNpc),
    (226, Op::PlayerCastPvp),
    (227, Op::CastOnSelf),
    (228, Op::PlayerAttack),
    (229, Op::InteractWithBoundary2),
    (230, Op::ObjectCommand2),
    (231, Op::CombatStyleChanged),
    (232, Op::PlayerAcceptedInitTradeRequest),
    (233, Op::PlayerDeclinedTrade),
    (234, Op::PlayerAddedItemsToTradeOffer),
    (235, Op::PlayerInitTradeRequest),
    (236, Op::PlayerAppearanceChange),
    (237, Op::QuestionDialogAnswer),
    (238, Op::InteractWithBoundary),
    (239, Op::UseWithBoundary),
    (240, Op::ItemUseItem),
    (241, Op::UseItemOnScenery),
    (242, Op::ObjectCommand),
    (243, Op::NpcUseItem),
    (244, Op::NpcAttack),
    (245, Op::NpcTalkTo),
    (246, Op::ItemCommand),
    (248, Op::ItemUnequipFromInventory),
    (249, Op::ItemEquipFromInventory),
    (250, Op::GroundItemUseItem),
    (251, Op::ItemDrop),
    (252, Op::GroundItemTake),
    (254, Op::KnownPlayers),
    (255, Op::WalkToPoint),
];

const OUT_115: [(Out, i32); 50] = [
    (Out::SendPlayerCoords, 255),
    (Out::SendGroundItemHandler, 254),
    (Out::SendSceneryHandler, 253),
    (Out::SendInventory, 252),
    (Out::SendUpdatePlayers, 250),
    (Out::SendBoundaryHandler, 249),
    (Out::SendNpcCoords, 248),
    (Out::SendUpdateNpc, 247),
    (Out::SendOptionsMenuOpen, 246),
    (Out::SendOptionsMenuClose, 245),
    (Out::SendWorldInfo, 244),
    (Out::SendStats, 243),
    (Out::SendEquipmentStats, 242),
    (Out::SendDeath, 241),
    (Out::SendRemoveWorldEntity, 240),
    (Out::SendAppearanceScreen, 239),
    (Out::SendTradeWindow, 238),
    (Out::SendTradeClose, 237),
    (Out::SendTradeOtherItems, 236),
    (Out::SendTradeOtherAccepted, 235),
    (Out::SendShopOpen, 234),
    (Out::SendShopClose, 233),
    (Out::SendTradeAccepted, 229),
    (Out::SendGameSettings, 228),
    (Out::SendPrayersActive, 227),
    (Out::SendQuests, 226),
    (Out::SendOpenRecovery, 224),
    (Out::SendBankOpen, 222),
    (Out::SendBankClose, 221),
    (Out::SendExperience, 220),
    (Out::SendDuelWindow, 219),
    (Out::SendDuelClose, 218),
    (Out::SendTradeOpenConfirm, 217),
    (Out::SendDuelOpponentsItems, 216),
    (Out::SendDuelSettings, 215),
    (Out::SendBankUpdate, 214),
    (Out::SendInventoryUpdateitem, 213),
    (Out::SendInventoryRemoveItem, 212),
    (Out::SendStat, 211),
    (Out::SendDuelOtherAccepted, 210),
    (Out::SendDuelAccepted, 209),
    (Out::SendDuelConfirmwindow, 208),
    (Out::SendServerMessage, 8),
    (Out::SendLogoutRequestConfirm, 9),
    (Out::SendCantLogout, 10),
    (Out::SendFriendList, 23),
    (Out::SendFriendUpdate, 24),
    (Out::SendIgnoreList, 26),
    (Out::SendPrivacySettings, 27),
    (Out::SendPrivateMessage, 28),
];

// 140: Payload140Parser.java:27-272; Payload140Generator.java:28-106.
const IN_140: [(usize, Op); 77] = [
    (0, Op::Login),
    (1, Op::ConfirmLogout),
    (2, Op::RegisterAccount),
    (3, Op::ChatMessage),
    (4, Op::ForgotPassword),
    (5, Op::Heartbeat),
    (6, Op::Logout),
    (7, Op::Command),
    (8, Op::RecoveryAttempt),
    (10, Op::ReportAbuse),
    (17, Op::SendDebugInfo),
    (19, Op::Login),
    (25, Op::ChangePass),
    (26, Op::SocialAddFriend),
    (27, Op::SocialRemoveFriend),
    (28, Op::SocialSendPrivateMessage),
    (29, Op::SocialAddIgnore),
    (30, Op::SocialRemoveIgnore),
    (31, Op::PrivacySettingsChanged),
    (193, Op::SleepwordEntered),
    (194, Op::WalkToPoint),
    (195, Op::NpcCommand),
    (196, Op::CancelRecoveryRequest),
    (197, Op::ChangeRecoveryRequest),
    (198, Op::DuelSecondAccepted),
    (199, Op::DuelFirstAccepted),
    (200, Op::DuelFirstSettingsChanged),
    (201, Op::DuelOfferItem),
    (202, Op::PlayerAcceptedTrade),
    (203, Op::DuelDeclined),
    (204, Op::PlayerDuel),
    (205, Op::BankDeposit),
    (206, Op::BankWithdraw),
    (207, Op::BankClose),
    (208, Op::SetRecovery),
    (211, Op::PrayerDeactivated),
    (212, Op::PrayerActivated),
    (213, Op::GameSettingsChanged),
    (214, Op::PlayerFollow),
    (215, Op::WalkToEntity),
    (216, Op::ShopSell),
    (217, Op::ShopBuy),
    (218, Op::ShopClose),
    (219, Op::PlayerUseItem),
    (220, Op::CastOnInventoryItem),
    (221, Op::CastOnLand),
    (222, Op::CastOnScenery),
    (223, Op::CastOnBoundary),
    (224, Op::CastOnGroundItem),
    (225, Op::CastOnNpc),
    (226, Op::PlayerCastPvp),
    (227, Op::CastOnSelf),
    (228, Op::PlayerAttack),
    (229, Op::InteractWithBoundary2),
    (230, Op::ObjectCommand2),
    (231, Op::CombatStyleChanged),
    (232, Op::PlayerAcceptedInitTradeRequest),
    (233, Op::PlayerDeclinedTrade),
    (234, Op::PlayerAddedItemsToTradeOffer),
    (235, Op::PlayerInitTradeRequest),
    (236, Op::PlayerAppearanceChange),
    (237, Op::QuestionDialogAnswer),
    (238, Op::InteractWithBoundary),
    (239, Op::UseWithBoundary),
    (240, Op::ItemUseItem),
    (241, Op::UseItemOnScenery),
    (242, Op::ObjectCommand),
    (243, Op::NpcUseItem),
    (244, Op::NpcAttack),
    (245, Op::NpcTalkTo),
    (246, Op::ItemCommand),
    (248, Op::ItemUnequipFromInventory),
    (249, Op::ItemEquipFromInventory),
    (250, Op::GroundItemUseItem),
    (251, Op::ItemDrop),
    (252, Op::GroundItemTake),
    (254, Op::KnownPlayers),
];

const OUT_140: [(Out, i32); 60] = [
    (Out::SendPlayerCoords, 255),
    (Out::SendGroundItemHandler, 254),
    (Out::SendSceneryHandler, 253),
    (Out::SendInventory, 252),
    (Out::SendUpdatePlayers, 250),
    (Out::SendBoundaryHandler, 249),
    (Out::SendNpcCoords, 248),
    (Out::SendUpdateNpc, 247),
    (Out::SendOptionsMenuOpen, 246),
    (Out::SendOptionsMenuClose, 245),
    (Out::SendWorldInfo, 244),
    (Out::SendStats, 243),
    (Out::SendEquipmentStats, 242),
    (Out::SendDeath, 241),
    (Out::SendRemoveWorldEntity, 240),
    (Out::SendAppearanceScreen, 239),
    (Out::SendTradeWindow, 238),
    (Out::SendTradeClose, 237),
    (Out::SendTradeOtherItems, 236),
    (Out::SendTradeOtherAccepted, 235),
    (Out::SendShopOpen, 234),
    (Out::SendShopClose, 233),
    (Out::SendTradeAccepted, 229),
    (Out::SendGameSettings, 228),
    (Out::SendPrayersActive, 227),
    (Out::SendQuests, 226),
    (Out::SendOpenRecovery, 224),
    (Out::SendBankOpen, 222),
    (Out::SendBankClose, 221),
    (Out::SendExperience, 220),
    (Out::SendDuelWindow, 219),
    (Out::SendDuelClose, 218),
    (Out::SendTradeOpenConfirm, 217),
    (Out::SendDuelOpponentsItems, 216),
    (Out::SendDuelSettings, 215),
    (Out::SendBankUpdate, 214),
    (Out::SendInventoryUpdateitem, 213),
    (Out::SendInventoryRemoveItem, 212),
    (Out::SendStat, 211),
    (Out::SendDuelOtherAccepted, 210),
    (Out::SendDuelAccepted, 209),
    (Out::SendDuelConfirmwindow, 208),
    (Out::SendPlaySound, 207),
    (Out::SendBubble, 206),
    (Out::SendWelcomeInfo, 205),
    (Out::SendBox2, 204),
    (Out::SendBox, 203),
    (Out::SendFatigue, 202),
    (Out::SendSleepscreen, 201),
    (Out::SendSleepFatigue, 200),
    (Out::SendStopsleep, 199),
    (Out::SendSleepwordIncorrect, 198),
    (Out::SendServerMessage, 8),
    (Out::SendLogoutRequestConfirm, 9),
    (Out::SendCantLogout, 10),
    (Out::SendFriendList, 23),
    (Out::SendFriendUpdate, 24),
    (Out::SendIgnoreList, 26),
    (Out::SendPrivacySettings, 27),
    (Out::SendPrivateMessage, 28),
];

// 177: Payload177Parser.java:27-272; Payload177Generator.java:29-107.
const IN_177: [(usize, Op); 79] = [
    (0, Op::Login),
    (1, Op::ConfirmLogout),
    (2, Op::RegisterAccount),
    (3, Op::ChatMessage),
    (4, Op::ForgotPassword),
    (5, Op::Heartbeat),
    (6, Op::Logout),
    (7, Op::Command),
    (8, Op::RecoveryAttempt),
    (17, Op::SendDebugInfo),
    (19, Op::Login),
    (25, Op::ChangePass),
    (26, Op::SocialAddFriend),
    (27, Op::SocialRemoveFriend),
    (28, Op::SocialSendPrivateMessage),
    (29, Op::SocialAddIgnore),
    (30, Op::SocialRemoveIgnore),
    (31, Op::PrivacySettingsChanged),
    (51, Op::ReportAbuse),
    (193, Op::SleepwordEntered),
    (194, Op::WalkToPoint),
    (195, Op::NpcCommand),
    (196, Op::CancelRecoveryRequest),
    (197, Op::ChangeRecoveryRequest),
    (198, Op::DuelSecondAccepted),
    (199, Op::DuelFirstAccepted),
    (200, Op::DuelFirstSettingsChanged),
    (201, Op::DuelOfferItem),
    (202, Op::PlayerAcceptedTrade),
    (203, Op::DuelDeclined),
    (204, Op::PlayerDuel),
    (205, Op::BankDeposit),
    (206, Op::BankWithdraw),
    (207, Op::BankClose),
    (208, Op::SetRecovery),
    (211, Op::PrayerDeactivated),
    (212, Op::PrayerActivated),
    (213, Op::GameSettingsChanged),
    (214, Op::PlayerFollow),
    (215, Op::WalkToEntity),
    (216, Op::ShopSell),
    (217, Op::ShopBuy),
    (218, Op::ShopClose),
    (219, Op::PlayerUseItem),
    (220, Op::CastOnInventoryItem),
    (221, Op::CastOnLand),
    (222, Op::CastOnScenery),
    (223, Op::CastOnBoundary),
    (224, Op::CastOnGroundItem),
    (225, Op::CastOnNpc),
    (226, Op::PlayerCastPvp),
    (227, Op::CastOnSelf),
    (228, Op::PlayerAttack),
    (229, Op::InteractWithBoundary2),
    (230, Op::ObjectCommand2),
    (231, Op::CombatStyleChanged),
    (232, Op::PlayerAcceptedInitTradeRequest),
    (233, Op::PlayerDeclinedTrade),
    (234, Op::PlayerAddedItemsToTradeOffer),
    (235, Op::PlayerInitTradeRequest),
    (236, Op::PlayerAppearanceChange),
    (237, Op::QuestionDialogAnswer),
    (238, Op::InteractWithBoundary),
    (239, Op::UseWithBoundary),
    (240, Op::ItemUseItem),
    (241, Op::UseItemOnScenery),
    (242, Op::ObjectCommand),
    (243, Op::NpcUseItem),
    (244, Op::NpcAttack),
    (245, Op::NpcTalkTo),
    (246, Op::ItemCommand),
    (247, Op::ChangeDetailsRequest),
    (248, Op::ItemUnequipFromInventory),
    (249, Op::ItemEquipFromInventory),
    (250, Op::GroundItemUseItem),
    (251, Op::ItemDrop),
    (252, Op::GroundItemTake),
    (253, Op::SetDetails),
    (254, Op::KnownPlayers),
];

const OUT_177: [(Out, i32); 61] = [
    (Out::SendPlayerCoords, 255),
    (Out::SendGroundItemHandler, 254),
    (Out::SendSceneryHandler, 253),
    (Out::SendInventory, 252),
    (Out::SendUpdatePlayers, 250),
    (Out::SendBoundaryHandler, 249),
    (Out::SendNpcCoords, 248),
    (Out::SendUpdateNpc, 247),
    (Out::SendOptionsMenuOpen, 246),
    (Out::SendOptionsMenuClose, 245),
    (Out::SendWorldInfo, 244),
    (Out::SendStats, 243),
    (Out::SendEquipmentStats, 242),
    (Out::SendDeath, 241),
    (Out::SendRemoveWorldEntity, 240),
    (Out::SendAppearanceScreen, 239),
    (Out::SendTradeWindow, 238),
    (Out::SendTradeClose, 237),
    (Out::SendTradeOtherItems, 236),
    (Out::SendTradeOtherAccepted, 235),
    (Out::SendShopOpen, 234),
    (Out::SendShopClose, 233),
    (Out::SendOpenDetails, 232),
    (Out::SendTradeAccepted, 229),
    (Out::SendGameSettings, 228),
    (Out::SendPrayersActive, 227),
    (Out::SendQuests, 226),
    (Out::SendOpenRecovery, 224),
    (Out::SendBankOpen, 222),
    (Out::SendBankClose, 221),
    (Out::SendExperience, 220),
    (Out::SendDuelWindow, 219),
    (Out::SendDuelClose, 218),
    (Out::SendTradeOpenConfirm, 217),
    (Out::SendDuelOpponentsItems, 216),
    (Out::SendDuelSettings, 215),
    (Out::SendBankUpdate, 214),
    (Out::SendInventoryUpdateitem, 213),
    (Out::SendInventoryRemoveItem, 212),
    (Out::SendStat, 211),
    (Out::SendDuelOtherAccepted, 210),
    (Out::SendDuelAccepted, 209),
    (Out::SendDuelConfirmwindow, 208),
    (Out::SendPlaySound, 207),
    (Out::SendBubble, 206),
    (Out::SendWelcomeInfo, 205),
    (Out::SendBox2, 204),
    (Out::SendBox, 203),
    (Out::SendFatigue, 202),
    (Out::SendSleepscreen, 201),
    (Out::SendSleepFatigue, 200),
    (Out::SendStopsleep, 199),
    (Out::SendSleepwordIncorrect, 198),
    (Out::SendServerMessage, 8),
    (Out::SendLogoutRequestConfirm, 9),
    (Out::SendCantLogout, 10),
    (Out::SendFriendList, 23),
    (Out::SendFriendUpdate, 24),
    (Out::SendIgnoreList, 26),
    (Out::SendPrivacySettings, 27),
    (Out::SendPrivateMessage, 28),
];

/// The `OpcodeOut`s these families map, each by the custom generator's opcode, which the records name it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    SendLogoutRequestConfirm = 4,
    SendQuests = 5,
    SendDuelOpponentsItems = 6,
    SendTradeAccepted = 15,
    SendTradeOpenConfirm = 20,
    SendWorldInfo = 25,
    SendDuelSettings = 30,
    SendExperience = 33,
    SendBubble = 36,
    SendBankOpen = 42,
    SendSceneryHandler = 48,
    SendPrivacySettings = 51,
    SendInventory = 53,
    SendAppearanceScreen = 59,
    SendFriendList = 71,
    SendNpcCoords = 79,
    SendDeath = 83,
    SendStopsleep = 84,
    SendBox2 = 89,
    SendInventoryUpdateitem = 90,
    SendBoundaryHandler = 91,
    SendTradeWindow = 92,
    SendTradeOtherItems = 97,
    SendGroundItemHandler = 99,
    SendShopOpen = 101,
    SendUpdateNpc = 104,
    SendIgnoreList = 109,
    SendFatigue = 114,
    SendSleepscreen = 117,
    SendPrivateMessage = 120,
    SendInventoryRemoveItem = 123,
    SendTradeClose = 128,
    SendServerMessage = 131,
    SendShopClose = 137,
    SendFriendUpdate = 149,
    SendEquipmentStats = 153,
    SendStats = 156,
    SendStat = 159,
    SendTradeOtherAccepted = 162,
    SendDuelConfirmwindow = 172,
    SendDuelWindow = 176,
    SendWelcomeInfo = 182,
    SendCantLogout = 183,
    SendPlayerCoords = 191,
    SendSleepwordIncorrect = 194,
    SendBankClose = 203,
    SendPlaySound = 204,
    SendPrayersActive = 206,
    SendDuelAccepted = 210,
    SendRemoveWorldEntity = 211,
    SendBox = 222,
    SendOpenRecovery = 224,
    SendDuelClose = 225,
    SendOpenDetails = 232,
    SendUpdatePlayers = 234,
    SendGameSettings = 240,
    SendSleepFatigue = 244,
    SendOptionsMenuOpen = 245,
    SendBankUpdate = 249,
    SendOptionsMenuClose = 252,
    SendDuelOtherAccepted = 253,
}

impl Out {
    pub fn custom(self) -> i32 {
        self as i32
    }
}

/// A family's two maps.
struct Maps {
    /// The inbound map: the op of each opcode, none where the family has none.
    r#in: [Option<Op>; 256],
    /// The outbound map by the custom generator's opcode for the `OpcodeOut`: the family's, or -1 for none.
    out: [i32; 256],
}

impl Maps {
    fn new(r#in: &[(usize, Op)], out: &[(Out, i32)]) -> Maps {
        let mut m = Maps { r#in: [None; 256], out: [-1; 256] };
        for (opcode, op) in r#in {
            m.r#in[*opcode] = Some(*op);
        }
        for (o, wire) in out {
            m.out[o.custom() as usize] = *wire;
        }
        m
    }
}

/// The 115 generator's chat code, in its own dictionary.
fn chat_115(message: &str) -> Result<Vec<u8>, Fault> {
    Ok(chat115::encode(message, chat115::generator_words()))
}

impl Revision {
    /// Every revision, in its order.
    pub const VALUES: [Revision; 3] = [Revision::R115, Revision::R140, Revision::R177];

    /// `Enum.ordinal`.
    pub fn ordinal(self) -> usize {
        self as usize
    }

    /// `Enum.name`.
    pub fn name(self) -> &'static str {
        ["R115", "R140", "R177"][self as usize]
    }

    pub fn family(self) -> Family {
        match self {
            Revision::R115 => Family::R115,
            Revision::R140 => Family::R140,
            Revision::R177 => Family::R177,
        }
    }

    fn maps(self) -> &'static Maps {
        static MAPS: OnceLock<[Maps; 3]> = OnceLock::new();
        &MAPS.get_or_init(|| [Maps::new(&IN_115, &OUT_115), Maps::new(&IN_140, &OUT_140), Maps::new(&IN_177, &OUT_177)])
            [self.ordinal()]
    }

    /// The family's wire opcode for `o`, or -1.
    pub fn wire(self, o: Out) -> i32 {
        self.maps().out[o.custom() as usize]
    }

    /// The op the family maps `opcode` to, or none.
    pub fn op(self, opcode: i32) -> Option<Op> {
        if (0..256).contains(&opcode) { self.maps().r#in[opcode as usize] } else { None }
    }

    /// The family's wire opcode for the `OpcodeOut` the custom generator numbers `custom`, or -1.
    pub fn wire_of(self, custom: i32) -> i32 {
        if (0..256).contains(&custom) { self.maps().out[custom as usize] } else { -1 }
    }

    /// The family's view packets: the viewer's own position in 10 and 12 bits for 115 and 140, else 11 and 13
    /// (GameStateUpdater.java:386-393); an added NPC's index in 11 bits for 115 and 140, else 12, and its id in 8 bits
    /// for 115, 9 for 140, else 10 (:266-276); chat in 115's words, else the nibble code (Payload115Generator.java:498,
    /// Payload140Generator.java:614, Payload177Generator.java:611).
    pub fn layout(self) -> Layout {
        let early = self != Revision::R177;
        let chat: ChatCode = if self == Revision::R115 { chat_115 } else { chat_compression::compress };
        Layout {
            player_coords: self.wire_of(191),
            npc_coords: self.wire_of(79),
            update_players: self.wire_of(234),
            update_npc: self.wire_of(104),
            scenery: self.wire_of(48),
            boundaries: self.wire_of(91),
            ground_items: self.wire_of(99),
            clear_locations: self.wire_of(211),
            own_x_bits: if early { 10 } else { 11 },
            npc_index_bits: if early { 11 } else { 12 },
            npc_id_bits: if self == Revision::R115 {
                8
            } else if self == Revision::R140 {
                9
            } else {
                10
            },
            chat: Some(chat),
            npc_chat_as_text: false,
            max_scenery: -1,
            max_boundary: -1,
            max_item: -1,
        }
    }

    /// The version of the family, the one its parser and generator name.
    pub fn version(self) -> i32 {
        match self {
            Revision::R115 => 115,
            Revision::R140 => 140,
            Revision::R177 => 177,
        }
    }

    pub fn of(family: Family) -> Revision {
        match family {
            Family::R115 => Revision::R115,
            Family::R140 => Revision::R140,
            Family::R177 => Revision::R177,
            _ => panic!("{} is none of 115, 140 or 177", family.name()),
        }
    }
}
