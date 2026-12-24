//! Upstream's family of 69: Payload69Parser's map (parsers/impl/Payload69Parser.java:19-188) and Payload69Generator's
//! (generators/impl/Payload69Generator.java:27-64), framed by a u16 length both ways.

use crate::protocol::inbound::Op;
use crate::protocol::rev203::Layout;

pub const VERSION: i32 = 69;

const IN_PAIRS: &[(i32, Op)] = &[
    (0, Op::Login),
    (1, Op::ConfirmLogout),
    (2, Op::RegisterAccount),
    (3, Op::ChatMessage),
    (5, Op::Heartbeat),
    (17, Op::SendDebugInfo),
    (19, Op::Login),
    (25, Op::ChangePass),
    (26, Op::SocialAddFriend),
    (27, Op::SocialRemoveFriend),
    (28, Op::SocialSendPrivateMessage),
    (29, Op::SocialAddIgnore),
    (30, Op::SocialRemoveIgnore),
    (31, Op::PrivacySettingsChanged),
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
const IN: [Option<Op>; 256] = {
    let mut r#in = [None; 256];
    let mut i = 0;
    while i < IN_PAIRS.len() {
        r#in[IN_PAIRS[i].0 as usize] = Some(IN_PAIRS[i].1);
        i += 1;
    }
    r#in
};

/// The `OpcodeOut`s the family maps, each by the custom generator's opcode the records name it by (-1 for the retro
/// ones no record is), and its wire opcode.
pub struct Out {
    pub custom: i32,
    pub wire: i32,
}

impl Out {
    const fn new(custom: i32, wire: i32) -> Out {
        Out { custom, wire }
    }

    pub const SEND_SERVER_MESSAGE: Out = Out::new(131, 8);
    pub const SEND_FRIEND_LIST: Out = Out::new(71, 23);
    pub const SEND_FRIEND_UPDATE: Out = Out::new(149, 24);
    pub const SEND_IGNORE_LIST: Out = Out::new(109, 26);
    pub const SEND_PRIVACY_SETTINGS: Out = Out::new(51, 27);
    pub const SEND_PRIVATE_MESSAGE: Out = Out::new(120, 28);
    pub const SEND_INVENTORY_SIZE: Out = Out::new(-1, 223);
    pub const SEND_YOPTIN: Out = Out::new(-1, 225);
    pub const SEND_GAME_SETTINGS: Out = Out::new(240, 228);
    pub const SEND_TRADE_ACCEPTED: Out = Out::new(15, 229);
    pub const RUNESCAPE_UPDATED: Out = Out::new(-1, 230);
    pub const SEND_REMOVE_WORLD_NPC: Out = Out::new(-1, 231);
    pub const SEND_REMOVE_WORLD_PLAYER: Out = Out::new(-1, 232);
    pub const SEND_SHOP_CLOSE: Out = Out::new(137, 233);
    pub const SEND_SHOP_OPEN: Out = Out::new(101, 234);
    pub const SEND_TRADE_OTHER_ACCEPTED: Out = Out::new(162, 235);
    pub const SEND_TRADE_OTHER_ITEMS: Out = Out::new(97, 236);
    pub const SEND_TRADE_CLOSE: Out = Out::new(128, 237);
    pub const SEND_TRADE_WINDOW: Out = Out::new(92, 238);
    pub const SEND_APPEARANCE_SCREEN: Out = Out::new(59, 239);
    pub const SEND_REMOVE_WORLD_ENTITY: Out = Out::new(211, 240);
    pub const SEND_DEATH: Out = Out::new(83, 241);
    pub const SEND_EQUIPMENT_STATS: Out = Out::new(153, 242);
    pub const SEND_STATS: Out = Out::new(156, 243);
    pub const SEND_WORLD_INFO: Out = Out::new(25, 244);
    pub const SEND_OPTIONS_MENU_CLOSE: Out = Out::new(252, 245);
    pub const SEND_OPTIONS_MENU_OPEN: Out = Out::new(245, 246);
    pub const SEND_UPDATE_NPC: Out = Out::new(104, 247);
    pub const SEND_NPC_COORDS: Out = Out::new(79, 248);
    pub const SEND_BOUNDARY_HANDLER: Out = Out::new(91, 249);
    pub const SEND_UPDATE_PLAYERS: Out = Out::new(234, 250);
    pub const SEND_UPDATE_PLAYERS_RETRO: Out = Out::new(-1, 251);
    pub const SEND_INVENTORY: Out = Out::new(53, 252);
    pub const SEND_SCENERY_HANDLER: Out = Out::new(48, 253);
    pub const SEND_GROUND_ITEM_HANDLER: Out = Out::new(99, 254);
    pub const SEND_PLAYER_COORDS: Out = Out::new(191, 255);

    const VALUES: [Out; 36] = [
        Out::SEND_SERVER_MESSAGE,
        Out::SEND_FRIEND_LIST,
        Out::SEND_FRIEND_UPDATE,
        Out::SEND_IGNORE_LIST,
        Out::SEND_PRIVACY_SETTINGS,
        Out::SEND_PRIVATE_MESSAGE,
        Out::SEND_INVENTORY_SIZE,
        Out::SEND_YOPTIN,
        Out::SEND_GAME_SETTINGS,
        Out::SEND_TRADE_ACCEPTED,
        Out::RUNESCAPE_UPDATED,
        Out::SEND_REMOVE_WORLD_NPC,
        Out::SEND_REMOVE_WORLD_PLAYER,
        Out::SEND_SHOP_CLOSE,
        Out::SEND_SHOP_OPEN,
        Out::SEND_TRADE_OTHER_ACCEPTED,
        Out::SEND_TRADE_OTHER_ITEMS,
        Out::SEND_TRADE_CLOSE,
        Out::SEND_TRADE_WINDOW,
        Out::SEND_APPEARANCE_SCREEN,
        Out::SEND_REMOVE_WORLD_ENTITY,
        Out::SEND_DEATH,
        Out::SEND_EQUIPMENT_STATS,
        Out::SEND_STATS,
        Out::SEND_WORLD_INFO,
        Out::SEND_OPTIONS_MENU_CLOSE,
        Out::SEND_OPTIONS_MENU_OPEN,
        Out::SEND_UPDATE_NPC,
        Out::SEND_NPC_COORDS,
        Out::SEND_BOUNDARY_HANDLER,
        Out::SEND_UPDATE_PLAYERS,
        Out::SEND_UPDATE_PLAYERS_RETRO,
        Out::SEND_INVENTORY,
        Out::SEND_SCENERY_HANDLER,
        Out::SEND_GROUND_ITEM_HANDLER,
        Out::SEND_PLAYER_COORDS,
    ];
}

const OUT: [i32; 256] = {
    let mut out = [-1; 256];
    let mut i = 0;
    while i < Out::VALUES.len() {
        let o = &Out::VALUES[i];
        if o.custom >= 0 {
            out[o.custom as usize] = o.wire;
        }
        i += 1;
    }
    out
};

/// The op the family maps `opcode` to, or none.
pub fn op(opcode: i32) -> Option<Op> {
    if (0..256).contains(&opcode) { IN[opcode as usize] } else { None }
}

/// The family's wire opcode for the `OpcodeOut` the custom generator numbers `custom`, or -1.
pub fn wire_of(custom: i32) -> i32 {
    if (0..256).contains(&custom) { OUT[custom as usize] } else { -1 }
}

/// The family's view packets: the viewer's own position in 10 and 12 bits (GameStateUpdater.java:386-389), an added
/// NPC's index in 12 and its id in 10 (:266-274); a player's chat and an NPC's as the length and the text, the
/// player's a deliberate deviation (design §2, U49), [`Layout::write_chat`]; no scenery past 179, boundary past 46 or
/// ground item past 306.
pub fn layout() -> Layout {
    Layout {
        player_coords: wire_of(191),
        npc_coords: wire_of(79),
        update_players: wire_of(234),
        update_npc: wire_of(104),
        scenery: wire_of(48),
        boundaries: wire_of(91),
        ground_items: wire_of(99),
        clear_locations: wire_of(211),
        own_x_bits: 10,
        npc_index_bits: 12,
        npc_id_bits: 10,
        chat: None,
        npc_chat_as_text: true,
        max_scenery: 179,
        max_boundary: 46,
        max_item: 306,
    }
}
