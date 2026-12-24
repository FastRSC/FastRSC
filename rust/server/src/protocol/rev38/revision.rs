//! Upstream's family of 38, 39 and 40: Payload38Parser's map, which is Payload69Parser's (Payload38Parser.java:19-188),
//! and Payload38Generator's (generators/impl/Payload38Generator.java:24-59), framed by a u16 length both ways.

use crate::protocol::rev203::Layout;

pub const VERSION: i32 = 38;

/// The `OpcodeOut`s the family maps, each by the custom generator's opcode the records name it by (-1 for the retro
/// ones no record is), and its wire opcode: 69's but SEND_INVENTORY_SIZE and SEND_YOPTIN.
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

    const VALUES: [Out; 34] = [
        Out::SEND_SERVER_MESSAGE,
        Out::SEND_FRIEND_LIST,
        Out::SEND_FRIEND_UPDATE,
        Out::SEND_IGNORE_LIST,
        Out::SEND_PRIVACY_SETTINGS,
        Out::SEND_PRIVATE_MESSAGE,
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

pub const REMOVE_WORLD_NPC: i32 = Out::SEND_REMOVE_WORLD_NPC.wire;
pub const REMOVE_WORLD_PLAYER: i32 = Out::SEND_REMOVE_WORLD_PLAYER.wire;
pub const UPDATE_PLAYERS_RETRO: i32 = Out::SEND_UPDATE_PLAYERS_RETRO.wire;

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

/// The family's wire opcode for the `OpcodeOut` the custom generator numbers `custom`, or -1.
pub fn wire_of(custom: i32) -> i32 {
    if (0..256).contains(&custom) { OUT[custom as usize] } else { -1 }
}

/// What 38's view shares with 69's, the shared generator's under these opcodes: NPC chat as its length and text
/// (`ActionSender.isRetroClient`, GameStateUpdater.java:516-518), damage as 69's; no scenery past 179, boundary past
/// 46 or ground item past 306 (Payload38Generator.java:303-345); the location clears. The rest of the layout is never
/// read: 38's own `ViewGenerator` writes the mobs and the player updates.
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
