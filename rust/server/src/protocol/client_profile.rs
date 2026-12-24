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
    pub max_animation_id: i32,
    pub max_skin_color: i32,
    pub max_friends: i32,
    pub max_ignore: i32,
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

/// The authentic families' read buffers, 38 to 235 in Family's order: every Jagex client at hand reads a packet, its
/// opcode and payload, into one of 5,000 bytes. 38: `pdata` (mudclient38-deob GameConnection.java:20, read at
/// :234-239). 177: `incomingBytes` (mudclient177-deob GameConnection.java:715, read by Packet.java:158-178). 203:
/// rsc-c's `incoming_packet`, its port of the 204 client built for 177, 203 or 204 (packet-stream.h:47,
/// mudclient.h:642). 235: `client.mg = new ja(5000)`, the buffer its packet handlers read
/// (rsclassic-1091943135.jar), and its own report of a longer packet, "length == 6971 off == 0 buffer length ==
/// 5000" (docs/real-client.md §5.1). No 69, 115, 140 or 196 to 202 client is at hand: theirs are taken as the
/// clients' on either side, all 5,000.
const PACKET_BUFFER: [i32; 12] = [5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000];

// The authentic families' limits, 38 to 235 in Family's order (ClientLimitations.java:31-205).
const NPC_INDEX_MODULO: [i32; 12] = [1000, 1000, 1500, 2500, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000];
const MAX_ITEM_ID: [i32; 12] = [306, 382, 581, 736, 1289, 1289, 1289, 1289, 1289, 1289, 1289, 1289];
const MAX_NPC_ID: [i32; 12] = [157, 173, 249, 371, 793, 793, 793, 793, 793, 793, 793, 793];
const MAX_SCENERY_ID: [i32; 12] = [179, 194, 260, 381, 1188, 1188, 1188, 1188, 1188, 1188, 1188, 1188];
const MAX_BOUNDARY_ID: [i32; 12] = [46, 47, 73, 112, 213, 213, 213, 213, 213, 213, 213, 213];
const MAX_ANIMATION_ID: [i32; 12] = [115, 122, 122, 174, 228, 228, 228, 228, 228, 228, 228, 228];
const MAX_FRIENDS: [i32; 12] = [50, 50, 100, 100, 100, 200, 200, 200, 200, 200, 200, 200];
const MAX_IGNORE: [i32; 12] = [50, 50, 50, 50, 50, 50, 50, 50, 100, 100, 100, 100];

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
        })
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
