//! What a player's client can do, chosen once at login from its family, its version, the limits a custom client
//! sends in its login packet (LoginPacketHandler.java:509-535) and the transport. The engine and content read
//! capabilities only; the family is the protocol layer's, which picks the decoder and the generator by it.
//!
//! The authentic values are `ClientLimitations.setKnownLimitations`' (net/rsc/ClientLimitations.java:31-205) and the
//! version tests of upstream's game logic, each listed with the capability that replaces it in
//! docs/protocol-layer-appendices.md, Appendix B.

/// Upstream's 13 parser and generator families (Player.java:2486-2512, ActionSender.java:56-85), by the versions
/// each serves (Player.java:3952-4010). Only the protocol layer reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Family {
    Custom,
    R38,
    R69,
    R115,
    R140,
    R177,
    R196,
    R198,
    R199,
    R201,
    R202,
    R203,
    R235,
}

impl Family {
    /// Every family, in its order.
    pub const VALUES: [Family; 13] = [
        Family::Custom,
        Family::R38,
        Family::R69,
        Family::R115,
        Family::R140,
        Family::R177,
        Family::R196,
        Family::R198,
        Family::R199,
        Family::R201,
        Family::R202,
        Family::R203,
        Family::R235,
    ];

    /// `Enum.ordinal`.
    pub fn ordinal(self) -> usize {
        self as usize
    }

    /// `Enum.name`.
    pub fn name(self) -> &'static str {
        ["CUSTOM", "R38", "R69", "R115", "R140", "R177", "R196", "R198", "R199", "R201", "R202", "R203", "R235"]
            [self as usize]
    }

    /// The family of a version; none for any other, which upstream silently serves as custom (ActionSender.java:83,
    /// Player.java:2511) and fastrsc refuses at login.
    pub fn of(version: i32) -> Option<Family> {
        if version > 10000 && version < 20000 {
            return Some(Family::Custom);
        }
        match version {
            38..=40 => Some(Family::R38),
            69 => Some(Family::R69),
            115 => Some(Family::R115),
            140 => Some(Family::R140),
            177 => Some(Family::R177),
            196 => Some(Family::R196),
            197 | 198 => Some(Family::R198),
            199 => Some(Family::R199),
            200 | 201 => Some(Family::R201),
            202 => Some(Family::R202),
            203 => Some(Family::R203),
            233..=235 => Some(Family::R235),
            _ => None,
        }
    }
}

/// The login code table: below 93, 93 to 204 through `translateNewToOld`, or the 0x40-bit codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginCodes {
    Retro,
    Legacy,
    Modern,
}

/// The setting that refuses a version other than `client_version` (LoginRequest.java:218-224): custom is
/// `enforce_custom_client_version`, sprites `want_custom_sprites`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionGate {
    Custom,
    Sprites,
}

/// `max_menu_options` for a client with no limit.
pub const UNBOUNDED: i32 = i32::MAX;

/// `ClientLimitations`' fields a custom client's login packet sets; zeros when it sent none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoginLimits {
    pub max_item_id: i32,
    pub max_npc_id: i32,
    pub max_scenery_id: i32,
    pub max_boundary_id: i32,
    pub max_animation_id: i32,
    pub max_skin_color: i32,
    pub android_client: bool,
}

impl LoginLimits {
    pub const NONE: LoginLimits = LoginLimits {
        max_item_id: 0,
        max_npc_id: 0,
        max_scenery_id: 0,
        max_boundary_id: 0,
        max_animation_id: 0,
        max_skin_color: 0,
        android_client: false,
    };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientProfile {
    pub family: Family,
    /// The version the client logged in with, for the logs and the `logins` row.
    pub version: i32,
    /// Whether the connection came over WebSocket.
    pub web_socket: bool,
    /// The client draws notes; otherwise a note shows as a Shantay pass and a noted offer is spelt out.
    pub noted_items: bool,
    /// Privacy settings are the custom 0 to 2, not the authentic flag mapped through the block-all caches
    /// (PlayerSettings.java:70-71).
    pub custom_privacy_options: bool,
    /// The PIN keypad; otherwise PINs go through five-option menus.
    pub bank_pin_interface: bool,
    /// The PIN opt-out banter (plugins/Functions.java:1009).
    pub custom_client_dialogue: bool,
    /// A random sleep word; otherwise always "asleep".
    pub custom_sleep_captcha: bool,
    /// The drop amount is honoured, on a world that wants it.
    pub drop_x: bool,
    /// The equipment tab's slot -1 actions are honoured, on a world that wants it.
    pub equipment_tab: bool,
    /// The unlocked-appearances packet and the skin colours past 4.
    pub player_unlocked_appearances: bool,
    /// A withdraw adds to the inventory before it takes from the bank (Bank.java:499).
    pub bank_withdraw_inventory_first: bool,
    /// NPC indices are sent modulo it (GameStateUpdater.java:137-139); 0 for none.
    pub npc_index_modulo: i32,
    /// The furthest a mob is shown when `VIEW_DISTANCE` is past 2 (Mob.java:377-379); -1 for no limit but the view
    /// distance.
    pub max_view_radius: i32,
    /// The options a menu shows (ActionSender.java:1212).
    pub max_menu_options: i32,
    /// The "Unable to display all items" warning past 48 slots, or 192 on a members world
    /// (ActionSender.java:1886-1890, :1915).
    pub bank_display_limit: bool,
    /// Quest points are shown (Player.java:3956-3957).
    pub quest_points: bool,
    /// The pre-205 shop price model (Shop.java:179).
    pub retro_shop_prices: bool,
    /// A buy or sell of more than one.
    pub shop_multi_buy: bool,
    /// A private message refused or to an account offline is answered "is offline or has privacy mode enabled", a
    /// client of 204 or below (GameStateUpdater.java:1345-1346, :1359-1363).
    pub legacy_private_message_feedback: bool,
    /// The client applies a rename itself.
    pub friend_renames: bool,
    /// The current password is asked for (PasswordChangeRequest.java:80).
    pub old_password_on_change: bool,
    pub retro_appearance_ids: bool,
    pub retro_world_layout: bool,
    /// A depleted rock is shown as one (GameStateUpdater.java:1111-1116).
    pub depleted_rock_scenery: bool,
    pub max_item_id: i32,
    pub max_npc_id: i32,
    pub max_scenery_id: i32,
    pub max_boundary_id: i32,
    /// The highest sprite index the client has, its sprites less one; a worn sprite goes out as its index plus one, 0
    /// for none, and one past the last is sent as 0 (design §2, U260). 38's is its sprites' count, but 38 is sent its
    /// own conversion of them.
    pub max_animation_id: i32,
    pub max_skin_color: i32,
    /// The most friends the client's list holds, its arrays' length; a name past it crashes the client.
    pub max_friends: i32,
    /// The most ignores the client's list holds, its arrays' length; a name past it crashes the client.
    pub max_ignore: i32,
    /// The friend list is one packet the client takes in place of its own; otherwise it is sent one update per friend,
    /// each kept by the client, a name it does not hold added at its list's end.
    pub friend_list_whole: bool,
    /// `ClientLimitations.supportsSkillUpdate`.
    pub skill_update_packet: bool,
    pub message_box: bool,
    pub system_update_timer: bool,
    pub trade_confirm_screen: bool,
    pub item_bank: bool,
    pub click_mine: bool,
    pub click_fish: bool,
    pub click_woodcut: bool,
    pub typed_pickaxes: bool,
    pub android_client: bool,
    pub login_response_codes: LoginCodes,
    pub enforce_client_version: VersionGate,
    /// The version was guessed, and `::setversion` may change it (RegularPlayer.java:1276-1296).
    pub guessed_client_version: bool,
    /// The game setting indices are the authentic 0 camera, 1 PK mode, 2 mouse, 3 sound, not the custom client's own.
    pub authentic_game_settings: bool,
    /// A bank slot's update is followed by the whole bank on a custom-bank world, for clients 10009 and 10010 only
    /// (ActionSender.java:2007).
    pub whole_bank_after_update: bool,
    /// The highest item a shop lists, the lower of it and `restrict_item_id`; -1 for any. A custom client's is the
    /// limit its login sent, -1 when it sent none, a deliberate deviation (design §2, U89).
    pub shop_max_item_id: i32,
    /// A spell's checks run before its kind is looked at, so a cast on a boundary is checked before it is refused;
    /// without it, the cast is refused first (SpellHandler.java:261, :369-380, :441-447).
    pub spell_checks_first: bool,
    /// The 8-tile cells within which scenery is added to the view; -1 for the view distance
    /// (GameStateUpdater.java:1084-1090).
    pub scenery_grid_range: i32,
    /// While the appearance screen is open the view is the keepalive alone (GameStateUpdater.java:63-65).
    pub appearance_keepalive: bool,
    /// The client shows its own public chat itself, so the server sends it back only when a plugin said it
    /// (GameStateUpdater.java:603-614).
    pub echoes_own_chat: bool,
    /// An inventory slot's change or removal goes as its own packet; a 38 or 69 client is sent the whole inventory
    /// instead (ActionSender.java:113-116, :1329-1337, :1825-1829).
    pub inventory_slot_updates: bool,
    /// The mobs in view are 38's (GameStateUpdater.java:147-198, :303-382, :687-1043): each one shown sent whole
    /// every tick, those dropped cleared by index first, a moving player dropped and shown anew, and appearances in
    /// a packet apart.
    pub retro_view: bool,
    /// The longest packet, opcode and payload, the client's read buffer holds; a longer one crashes it. A player
    /// update is kept within it, a deliberate deviation (design §2, U101).
    pub max_packet_length: i32,
    /// The most players the view holds: 251 for an authentic client, as Jagex's server held it, 255 for the custom
    /// client, the most its 8-bit count can say, tested before a player is added;
    /// a deliberate deviation (design §2, U45).
    pub max_players_in_view: i32,
    /// The most ground items the viewer is shown: the share of its client's scene sprites a frame left when its view
    /// is full of players and NPCs and its client holds its teleport bubbles, and no more than its client's list of
    /// ground items.
    pub max_ground_items: i32,
    /// The most scenery the viewer is shown, its client's list of scenery.
    pub max_scenery: i32,
    /// The most boundaries the viewer is shown, its client's list of boundaries; past each of the three the viewer is
    /// shown the nearest, a deliberate deviation (design §2, U257).
    pub max_boundaries: i32,
    /// The entries the client draws over the mobs in its view each frame, of each kind (chat lines, action bubbles,
    /// health bars), its own among them; one past them crashes it. The view keeps each kind within them,
    /// deliberate deviations (design §2, U254, U255, U256).
    pub overhead_slots: i32,
    /// The ids the client has are known: an authentic family's, or those a custom client's login sent; a custom
    /// client that sent none is sent every id.
    pub known_limits: bool,
    /// The skills the client's stat arrays hold, in the server's numbering; a stat or experience update of a skill
    /// past them is not sent (design §2, U260). The custom client's are the world's own, as the server sends them it.
    pub skills: i32,
    /// The projectiles in flight the viewer is shown at once, its own among them: the share of its client's scene
    /// sprites kept for them, which `max_ground_items` leaves; past them the viewer's own, those aimed at it and the
    /// nearest are shown, a deliberate deviation (design §2, U261).
    pub projectile_slots: i32,
}

/// The custom client's read buffer: `packetsIncoming`, 30,000 bytes, into which `readIncomingPacket` reads the frame's
/// length less its own two bytes, the opcode and the payload.
const CUSTOM_PACKET_BUFFER: i32 = 30_000;

/// The custom client's view: as many players as its 8-bit count says.
const CUSTOM_VIEW: i32 = 255;

/// An authentic client's view, every family alike: none of 14.2 million SEND_PLAYER_COORDS in Jagex's 10,034 archive
/// recordings holds more than 251 players, and ten stay at exactly 251, one player in for each one out (design §2,
/// U45).
const AUTHENTIC_VIEW: i32 = 251;

/// The custom client's overhead arrays, 150 entries of each kind (Client_Base mudclient.java:104-113, :417-419), which
/// each frame fills from the players and NPCs in its lists without a bound.
const CUSTOM_OVERHEADS: i32 = 150;

/// The authentic families' overhead arrays, 38 to 235 in Family's order: 50 entries of each kind in every client at
/// hand. 38: `receivedMessages`, `actionBubbleX` and `healthBarX` (mudclient38-deob mudclient.java:6468-6479). 177:
/// `field_408` to `field_422` (mudclient177-deob mudclient.java:12825-12827, filled at :6726-6757 and :7057-7095).
/// 235: the counters `Ef`, `jc` and `Bc` into their arrays of 50 (rsclassic-1091943135.jar). No 69, 115, 140 or 196
/// to 203 client is at hand: theirs are taken as the clients' on either side, all 50.
const OVERHEADS: [i32; 12] = [50, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50, 50];

/// The authentic families' read buffers, 38 to 235 in Family's order: every Jagex client at hand reads a packet, its
/// opcode and payload, into one of 5,000 bytes. 38: `pdata` (mudclient38-deob GameConnection.java:20, read at
/// :234-239). 177: `incomingBytes` (mudclient177-deob GameConnection.java:715, read by Packet.java:158-178). 203:
/// rsc-c's `incoming_packet`, its port of the 204 client built for 177, 203 or 204 (packet-stream.h:47,
/// mudclient.h:642). 235: `client.mg = new ja(5000)`, the buffer its packet handlers read
/// (rsclassic-1091943135.jar), and its own report of a longer packet, "length == 6971 off == 0 buffer length ==
/// 5000" (docs/real-client.md §5.1). No 69, 115, 140 or 196 to 202 client is at hand: theirs are taken as the
/// clients' on either side, all 5,000.
const PACKET_BUFFER: [i32; 12] = [5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000];

/// The sprites a client's scene draws a frame, every family alike: `new Scene(surface, 15000, 15000, 1000)` in
/// mudclient38-deob (mudclient.java:340) and mudclient177-deob (mudclient.java:886), rsc-c's `scene_new(..., 15000,
/// 15000, 1000)` (mudclient.c:2626), 235's `lb(li, 15000, 15000, 1000)` (rsclassic-1091943135.jar), and Client_Base's
/// `new Scene(surface, 25000, 50000, 1000)` (mudclient.java:17753). A frame draws a sprite for each player the client
/// holds, the viewer among them, one for each of their projectiles in flight (the custom client's NPCs' too), one for
/// each NPC, ground item and teleport bubble; the next past the scene's arrays throws.
const SCENE_SPRITES: i32 = 1000;

/// The teleport bubbles a client holds: each family tests its 50 before it adds one (mudclient177-deob
/// mudclient.java:5757).
const TELEPORT_BUBBLES: i32 = 50;

/// The NPCs a view holds, every family alike (`ViewUpdater::update_npcs`).
const NPCS_IN_VIEW: i32 = 255;

/// The scene sprites kept for projectiles in flight, every family alike. Each client keeps one projectile a mob, set by
/// the update that shows it and drawn for 40 logic cycles, 0.8 s, while its caster is in the client's lists, whether on
/// screen or not: `field_634` to `field_637` of each player, drawn at mudclient177-deob mudclient.java:6220-6247 and
/// counted down at :3273-3290; 38's `projectileRange` (mudclient38-deob mudclient.java:3124-3147, `uz = 40` at
/// :6454); 235's `ta.w` against `nc = 40` (rsclassic-1091943135.jar, the players' loop before the NPCs');
/// Client_Base's for its players and its NPCs (mudclient.java:5172-5239, `projectileMaxRange = 40`). A view full of
/// players, each with one in flight, reaches 252 more sprites (the custom client's 256, and its 255 NPCs' too). Jagex's
/// server showed a 235 viewer at most 5 in flight at once in 10,034 recordings; 50 is ten times that, and leaves a full
/// view 393 ground items.
const PROJECTILE_SLOTS: i32 = 50;

/// The authentic families' lists of ground items, 38 to 235 in Family's order: 38's `maxGroundItems = 500`
/// (mudclient38-deob mudclient.java:6397); 177's 5,000 (mudclient177-deob mudclient.java:12686), rsc-c's
/// `GROUND_ITEMS_MAX` (mudclient.h:172) and 235's `new int[5000]` (client.java:55305 decompiled). The families with
/// no client at hand are taken as the clients' on either side.
const GROUND_ITEMS: [i32; 12] = [500, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000];

/// The custom client's list of ground items: `groundItemID = new int[5000]` (Client_Base mudclient.java:127).
const CUSTOM_GROUND_ITEMS: i32 = 5000;

/// An authentic client's list of scenery: 38's `maxObjects = 1500` (mudclient38-deob mudclient.java:6402), 177's
/// (mudclient177-deob mudclient.java:12691), rsc-c's `OBJECTS_MAX` (mudclient.h:167) and 235's `new ca[1500]`
/// (client.java:55392 decompiled).
const SCENERY: i32 = 1500;

/// The custom client's list of scenery: `gameObjectInstanceID = new int[5000]` (Client_Base mudclient.java:124).
const CUSTOM_SCENERY: i32 = 5000;

/// Every family's list of boundaries: 38's `maxWallObjects = 500` (mudclient38-deob mudclient.java:6410), 177's
/// (mudclient177-deob mudclient.java:12699), rsc-c's `WALL_OBJECTS_MAX` (mudclient.h:166), 235's `new ca[500]`
/// (client.java:55429 decompiled) and Client_Base's (mudclient.java:227).
const BOUNDARIES: i32 = 500;

/// The ground items a client of `view` players in view and a list of `list` is shown: the scene's sprites less the
/// viewer's own, the view's players and NPCs, the teleport bubbles and the projectiles' slots,
/// 1000 - (1 + 251) - 255 - 50 - 50 = 393 for an authentic client and 1000 - (1 + 255) - 255 - 50 - 50 = 389 for the
/// custom client, within its list.
fn ground_items(view: i32, list: i32) -> i32 {
    list.min(SCENE_SPRITES - (1 + view) - NPCS_IN_VIEW - TELEPORT_BUBBLES - PROJECTILE_SLOTS)
}

// The authentic families' limits, 38 to 235 in Family's order (ClientLimitations.java:31-205).
const NPC_INDEX_MODULO: [i32; 12] = [1000, 1000, 1500, 2500, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000];
const MAX_ITEM_ID: [i32; 12] = [306, 382, 581, 736, 1289, 1289, 1289, 1289, 1289, 1289, 1289, 1289];
const MAX_NPC_ID: [i32; 12] = [157, 173, 249, 371, 793, 793, 793, 793, 793, 793, 793, 793];
const MAX_SCENERY_ID: [i32; 12] = [179, 194, 260, 381, 1188, 1188, 1188, 1188, 1188, 1188, 1188, 1188];
const MAX_BOUNDARY_ID: [i32; 12] = [46, 47, 73, 112, 213, 213, 213, 213, 213, 213, 213, 213];
const MAX_ANIMATION_ID: [i32; 12] = [115, 122, 122, 174, 228, 228, 228, 228, 228, 228, 228, 228];
/// The authentic families' friend and ignore lists, 38 to 235 in Family's order, the lengths of each client's arrays,
/// which it writes past without a test: 38, 39, 40 and 69 hold 50 and 50 (mudclient38-deob GameConnection.java:26-29,
/// the 39, 40 and 69 jars' `long[50]` pairs); 115 to 177, 100 and 50 (the 106, 115, 136, 149 and 175 jars,
/// mudclient177-deob GameConnection.java:716-718); 196 to 199, 200 and 50 (the 196, 197 and 198 jars, the 199 deob);
/// 201 to 235, 200 and 100 (the 201 jar; rsc-c's `SOCIAL_LIST_MAX * 2` and `SOCIAL_LIST_MAX`, mudclient.h:159,
/// :621-624; the 235 client's `String[200]` friend and `String[100]` ignore arrays). They are `ClientLimitations`'
/// too (ClientLimitations.java:32-33, :171-205). No 140 client is at hand: its lists are taken as 136's and 149's.
const MAX_FRIENDS: [i32; 12] = [50, 50, 100, 100, 100, 200, 200, 200, 200, 200, 200, 200];
const MAX_IGNORE: [i32; 12] = [50, 50, 50, 50, 50, 50, 50, 50, 100, 100, 100, 100];

/// The authentic families' stat arrays, 38 to 235 in Family's order: 18 in 177 (mudclient177-deob
/// mudclient.java:12714-12716), rsc-c (`PLAYER_SKILL_COUNT`, mudclient.h:174) and 235 (`new int[18]`,
/// client.java:55322 decompiled), and as many as each family's stats packet fills: 115's 16, 140's 18 (rev177's
/// generator), 69's 16 (rev69's), 38's attack to thieving of the server's numbering (rev38's). 38 and 69 are sent no
/// single stat.
const SKILLS: [i32; 12] = [18, 16, 16, 18, 18, 18, 18, 18, 18, 18, 18, 18];

/// The hair colours every client holds, ten: 38's `characterHairColors` (mudclient38-deob mudclient.java:6463),
/// 177's `field_436` (mudclient177-deob mudclient.java:12837), 235's `Dg` (client.java:55321 decompiled) and
/// Client_Base's `playerHairColors` (mudclient.java:147); and the top and trouser colours, fifteen, in the arrays
/// beside them.
const MAX_HAIR_COLOUR: i32 = 9;
const MAX_CLOTHING_COLOUR: i32 = 14;

/// An authentic client's bank: its count in a byte, its arrays 256 long in the 177 client.
const AUTHENTIC_BANK: i32 = 255;

impl ClientProfile {
    /// The most bank items the client is shown, its first ones: 255 for an authentic client, every one for the custom
    /// client, whose bank holds the largest a world has; the rest stay in the bank unshown.
    /// A deliberate deviation (design §2, U258).
    pub fn max_bank_shown(&self) -> i32 {
        if self.family == Family::Custom { UNBOUNDED } else { AUTHENTIC_BANK }
    }
}

impl ClientProfile {
    /// The profile of a client of `version`; none for a version of no family.
    pub fn of(version: i32, limits: LoginLimits, web_socket: bool) -> Option<ClientProfile> {
        let f = Family::of(version)?;
        if f == Family::Custom {
            return Some(ClientProfile {
                family: f,
                version,
                web_socket,
                noted_items: true,
                custom_privacy_options: true,
                bank_pin_interface: true,
                custom_client_dialogue: true,
                custom_sleep_captcha: true,
                drop_x: true,
                equipment_tab: true,
                player_unlocked_appearances: version >= 10009,
                bank_withdraw_inventory_first: false,
                npc_index_modulo: 0,
                max_view_radius: -1,
                max_menu_options: UNBOUNDED,
                bank_display_limit: false,
                quest_points: true,
                retro_shop_prices: false,
                shop_multi_buy: true,
                legacy_private_message_feedback: false,
                friend_renames: true,
                old_password_on_change: true,
                retro_appearance_ids: false,
                retro_world_layout: false,
                depleted_rock_scenery: true,
                max_item_id: limits.max_item_id,
                max_npc_id: limits.max_npc_id,
                max_scenery_id: limits.max_scenery_id,
                max_boundary_id: limits.max_boundary_id,
                max_animation_id: limits.max_animation_id,
                max_skin_color: limits.max_skin_color,
                max_friends: 200,
                max_ignore: 100,
                friend_list_whole: false,
                skill_update_packet: true,
                message_box: true,
                system_update_timer: true,
                trade_confirm_screen: true,
                item_bank: true,
                click_mine: true,
                click_fish: true,
                click_woodcut: true,
                typed_pickaxes: true,
                android_client: limits.android_client,
                login_response_codes: LoginCodes::Modern,
                enforce_client_version: VersionGate::Custom,
                guessed_client_version: false,
                authentic_game_settings: false,
                whole_bank_after_update: version == 10009 || version == 10010,
                shop_max_item_id: if limits.max_item_id > 0 { limits.max_item_id } else { -1 },
                spell_checks_first: true,
                scenery_grid_range: -1,
                appearance_keepalive: false,
                echoes_own_chat: false,
                inventory_slot_updates: true,
                retro_view: false,
                max_packet_length: CUSTOM_PACKET_BUFFER,
                max_players_in_view: CUSTOM_VIEW,
                max_ground_items: ground_items(CUSTOM_VIEW, CUSTOM_GROUND_ITEMS),
                max_scenery: CUSTOM_SCENERY,
                max_boundaries: BOUNDARIES,
                overhead_slots: CUSTOM_OVERHEADS,
                known_limits: limits != LoginLimits::NONE,
                skills: UNBOUNDED,
                projectile_slots: PROJECTILE_SLOTS,
            });
        }
        let i = f.ordinal() - 1;
        let r235 = f == Family::R235;
        let from115 = f >= Family::R115;
        let from140 = f >= Family::R140;
        let from177 = f >= Family::R177;
        let retro = f == Family::R38 || f == Family::R69;
        Some(ClientProfile {
            family: f,
            version,
            web_socket,
            noted_items: false,
            custom_privacy_options: false,
            bank_pin_interface: false,
            custom_client_dialogue: false,
            custom_sleep_captcha: false,
            drop_x: false,
            equipment_tab: false,
            player_unlocked_appearances: false,
            bank_withdraw_inventory_first: true,
            npc_index_modulo: NPC_INDEX_MODULO[i],
            max_view_radius: 15,
            max_menu_options: 5,
            bank_display_limit: true,
            quest_points: f != Family::R38 || version != 38,
            retro_shop_prices: !r235,
            shop_multi_buy: r235,
            legacy_private_message_feedback: !r235,
            friend_renames: r235,
            old_password_on_change: f != Family::R38 && f != Family::R69,
            retro_appearance_ids: f == Family::R38,
            retro_world_layout: retro,
            depleted_rock_scenery: from177,
            max_item_id: MAX_ITEM_ID[i],
            max_npc_id: MAX_NPC_ID[i],
            max_scenery_id: MAX_SCENERY_ID[i],
            max_boundary_id: MAX_BOUNDARY_ID[i],
            max_animation_id: MAX_ANIMATION_ID[i],
            max_skin_color: 4,
            max_friends: MAX_FRIENDS[i],
            max_ignore: MAX_IGNORE[i],
            friend_list_whole: !r235,
            skill_update_packet: from115,
            message_box: from140,
            system_update_timer: f >= Family::R196,
            trade_confirm_screen: from115,
            item_bank: from115,
            click_mine: from140,
            click_fish: from140,
            click_woodcut: from140,
            typed_pickaxes: from177,
            android_client: false,
            login_response_codes: if retro {
                LoginCodes::Retro
            } else if r235 {
                LoginCodes::Modern
            } else {
                LoginCodes::Legacy
            },
            enforce_client_version: VersionGate::Sprites,
            guessed_client_version: retro,
            authentic_game_settings: true,
            whole_bank_after_update: false,
            shop_max_item_id: MAX_ITEM_ID[i],
            spell_checks_first: false,
            scenery_grid_range: 4,
            appearance_keepalive: r235,
            echoes_own_chat: (92..=204).contains(&version),
            inventory_slot_updates: !retro,
            retro_view: f == Family::R38,
            max_packet_length: PACKET_BUFFER[i],
            max_players_in_view: AUTHENTIC_VIEW,
            max_ground_items: ground_items(AUTHENTIC_VIEW, GROUND_ITEMS[i]),
            max_scenery: SCENERY,
            max_boundaries: BOUNDARIES,
            overhead_slots: OVERHEADS[i],
            known_limits: true,
            skills: SKILLS[i],
            projectile_slots: PROJECTILE_SLOTS,
        })
    }

    // A client is sent no id it lacks, a deliberate deviation (design §2, U260): the view and the stat updates test these.

    /// Whether the client has the NPC of `id`; one it lacks is not added to the view (design §2, U260).
    pub fn has_npc(&self, id: i32) -> bool {
        id <= self.max_npc_id || !self.known_limits
    }

    /// Whether the client has the scenery of `id`; one it lacks is not sent (design §2, U260).
    pub fn has_scenery(&self, id: i32) -> bool {
        id <= self.max_scenery_id || !self.known_limits
    }

    /// Whether the client has the boundary of `id`; one it lacks is not sent (design §2, U260).
    pub fn has_boundary(&self, id: i32) -> bool {
        id <= self.max_boundary_id || !self.known_limits
    }

    /// Whether the client has the item of `id`, to draw in an action bubble or on the ground (design §2, U260).
    pub fn has_item(&self, id: i32) -> bool {
        id <= self.max_item_id || !self.known_limits
    }

    /// The worn sprite `id`, its index plus one, as the client is sent it: 0 past its sprites (design §2, U260).
    pub fn worn(&self, id: i32) -> i32 {
        if id - 1 <= self.max_animation_id || !self.known_limits { id } else { 0 }
    }

    /// Whether the client's stat arrays hold `skill` (design §2, U260).
    pub fn has_skill(&self, skill: i32) -> bool {
        skill < self.skills
    }

    /// A hair colour as a client is sent it: past the ten every client holds, the last (design §2, U260).
    pub fn hair_colour(colour: i32) -> i32 {
        colour.min(MAX_HAIR_COLOUR)
    }

    /// A top or trouser colour as a client is sent it: past the fifteen every client holds, the last (design §2, U260).
    pub fn clothing_colour(colour: i32) -> i32 {
        colour.min(MAX_CLOTHING_COLOUR)
    }

    /// `safeNPCIndex` (GameStateUpdater.java:137-142): the index the client is told an NPC by.
    pub fn npc_index(&self, index: i32) -> i32 {
        if self.npc_index_modulo == 0 { index } else { index % self.npc_index_modulo }
    }

    /// Whether the client speaks the custom protocol: content's `isUsingCustomClient` (Player.java:4008-4010).
    pub fn custom_client(&self) -> bool {
        self.family == Family::Custom
    }
}
