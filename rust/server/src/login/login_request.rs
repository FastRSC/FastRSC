//! A login as the login executor takes it (`fastrsc.server.login.LoginRequest`).

use crate::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_prelogin::login::{self, Buf, Rev177, Rev203, Rev235};
use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_prelogin::usernames;
use fastrsc_world::defs::Definitions;

/// `ClientLimitations`' fields the login packet sets (LoginPacketHandler.java:510-534), in its order; the Android
/// flag only when bytes are left after them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientLimits {
    pub max_animation_id: i32,
    pub max_item_id: i32,
    pub max_npc_id: i32,
    pub max_scenery_id: i32,
    pub max_prayer_id: i32,
    pub max_spell_id: i32,
    pub max_skill_id: i32,
    pub max_roof_id: i32,
    pub max_texture_id: i32,
    pub max_tile_id: i32,
    pub max_boundary_id: i32,
    pub max_tele_bubble_id: i32,
    pub max_projectile_sprite: i32,
    pub max_skin_color: i32,
    pub max_hair_color: i32,
    pub max_clothing_color: i32,
    pub max_quest_id: i32,
    pub number_of_sounds: i32,
    pub supports_mod_sprites: i32,
    pub max_dialogue_options: i32,
    pub max_bank_items: i32,
    pub map_hash: String,
    pub android_client: bool,
}

/// A login packet read (LoginPacketHandler.java:476-570 for a custom client's, the inauthentic branch): the
/// reconnect flag, the client version, the username, and the password.
///
/// `session` is the connection's ordinal. `arrival` is the order the pass handed it over in, behind the username in
/// the batch's sort. `limits` are a custom client's limitations as the packet gives them
/// (LoginPacketHandler.java:509-535), none when it ends before them, as a client version past every known one leaves
/// them. `rev235` is a 235 client's login block (LoginPacketHandler.java:145-233), its ISAAC keys and nonces.
/// `isaac_keys` are an ISAAC family's keys, from its login block. `session_id` is the session id a client of 93 to
/// 177 logged in with (LoginPacketHandler.java:389), 0 for any other. `uid` is a custom client's uid, which upstream
/// reads and drops (LoginPacketHandler.java:506), for the login history alone.
#[derive(Clone, Debug, PartialEq)]
pub struct LoginRequest {
    pub session: u32,
    pub reconnecting: bool,
    pub client_version: i32,
    pub username: String,
    pub password: String,
    pub arrival: i64,
    pub limits: Option<ClientLimits>,
    pub rev235: Option<Rev235>,
    pub isaac_keys: Option<[i32; 4]>,
    pub session_id: i32,
    pub uid: Option<i64>,
}

impl LoginRequest {
    /// A 235 client's login (LoginPacketHandler.java:196): authentic, reconnecting when the opcode was RELOGIN, the
    /// username sanitized later as every login's is.
    pub fn of235(session: u32, relogin: bool, block: Rev235, arrival: i64) -> LoginRequest {
        LoginRequest {
            session,
            reconnecting: relogin,
            client_version: block.version,
            username: block.username.clone(),
            password: block.password.clone(),
            arrival,
            limits: None,
            isaac_keys: Some(block.keys),
            rev235: Some(block),
            session_id: 0,
            uid: None,
        }
    }

    /// A login of 178 to 204 (LoginPacketHandler.java:275): authentic, reconnecting when the opcode was RELOGIN, no
    /// nonces.
    pub fn of_legacy(session: u32, relogin: bool, block: &Rev203, arrival: i64) -> LoginRequest {
        LoginRequest {
            session,
            reconnecting: relogin,
            client_version: block.version,
            username: block.username.clone(),
            password: block.password.clone(),
            arrival,
            limits: None,
            rev235: None,
            isaac_keys: Some(block.keys),
            session_id: 0,
            uid: None,
        }
    }

    /// A login of 93 to 177 (LoginPacketHandler.java:365): authentic, reconnecting when the opcode was RELOGIN, no
    /// keys, the session id the blocks were held to.
    pub fn of177(session: u32, relogin: bool, block: &Rev177, arrival: i64) -> LoginRequest {
        LoginRequest {
            session,
            reconnecting: relogin,
            client_version: block.version,
            username: block.username.clone(),
            password: block.password.clone(),
            arrival,
            limits: None,
            rev235: None,
            isaac_keys: None,
            session_id: block.session_id,
            uid: None,
        }
    }

    /// A login of 14 to 92 (LoginPacketHandler.java:433): authentic, reconnecting when the opcode was RELOGIN, no
    /// keys.
    pub fn of_retro(
        session: u32,
        relogin: bool,
        version: i32,
        username: String,
        password: String,
        arrival: i64,
    ) -> LoginRequest {
        LoginRequest {
            session,
            reconnecting: relogin,
            client_version: version,
            username,
            password,
            arrival,
            limits: None,
            rev235: None,
            isaac_keys: None,
            session_id: 0,
            uid: None,
        }
    }

    /// The client's profile: its version's family, with a custom client's limits; none for a version of no family.
    /// `web_socket` is the session's connection's transport.
    pub fn profile(&self, web_socket: bool) -> Option<ClientProfile> {
        self.profile_as(self.client_version, web_socket)
    }

    /// [`LoginRequest::profile`] as though the client were of `version`.
    pub fn profile_as(&self, version: i32, web_socket: bool) -> Option<ClientProfile> {
        ClientProfile::of(version, self.limits(), web_socket)
    }

    /// The limits a profile is chosen from: the packet's, zeros when it sent none.
    pub fn limits(&self) -> LoginLimits {
        match &self.limits {
            None => LoginLimits::NONE,
            Some(l) => LoginLimits {
                max_item_id: l.max_item_id,
                max_npc_id: l.max_npc_id,
                max_scenery_id: l.max_scenery_id,
                max_boundary_id: l.max_boundary_id,
                max_animation_id: l.max_animation_id,
                max_skin_color: l.max_skin_color,
                android_client: l.android_client,
            },
        }
    }

    /// The batch's sort key ahead of the arrival: the username, sanitized.
    pub fn order_key(&self) -> String {
        usernames::sanitize(&self.username)
    }

    /// None where upstream's handler throws: a read past the packet's end, the uid's and the limitations' included
    /// (the ByteBuf's IndexOutOfBoundsException, Packet.java:107-150), or an empty RSA block. The caller then closes
    /// the connection unanswered, as the channel's exception handler does (RSCConnectionHandler.java:154-173).
    pub fn parse(session: u32, payload: &[u8], keys: &RsaKeys, arrival: i64) -> Option<LoginRequest> {
        let login = login::custom(payload, &|b| keys.decrypt(b))?;
        let mut input = Buf::new(&login.limits);
        let mut limits = None;
        if input.remaining() > 0 {
            let mut read = ClientLimits {
                max_animation_id: i32::from(input.short().ok()?),
                max_item_id: input.int().ok()?,
                max_npc_id: input.int().ok()?,
                max_scenery_id: input.int().ok()?,
                max_prayer_id: i32::from(input.short().ok()?),
                max_spell_id: i32::from(input.short().ok()?),
                max_skill_id: i32::from(input.get().ok()?),
                max_roof_id: i32::from(input.short().ok()?),
                max_texture_id: i32::from(input.short().ok()?),
                max_tile_id: i32::from(input.short().ok()?),
                max_boundary_id: input.int().ok()?,
                max_tele_bubble_id: i32::from(input.get().ok()?),
                max_projectile_sprite: i32::from(input.short().ok()?),
                max_skin_color: input.int().ok()?,
                max_hair_color: input.int().ok()?,
                max_clothing_color: input.int().ok()?,
                max_quest_id: i32::from(input.short().ok()?),
                number_of_sounds: input.int().ok()?,
                supports_mod_sprites: i32::from(input.get().ok()?),
                max_dialogue_options: i32::from(input.get().ok()?),
                max_bank_items: input.int().ok()?,
                map_hash: login::line(&mut input),
                android_client: false,
            };
            if input.remaining() > 0 {
                read.android_client = input.get().ok()? != 0;
            }
            limits = Some(read);
        }
        Some(LoginRequest {
            session,
            reconnecting: login.reconnecting,
            client_version: login.version,
            username: login.username,
            password: login.password,
            arrival,
            limits,
            rev235: None,
            isaac_keys: None,
            session_id: 0,
            uid: Some(login.uid),
        })
    }
}

/// The limitations a custom client built on the world's own definitions sends after its login
/// (mudclient.java:15581-15605), in [`ClientLimits`]' order: the highest id it can show of each kind the world
/// defines, so none is refused, and a desktop client's fixed lengths for the rest. A map control's login carries them
/// (docs/2026-11-24-world-map.md §7.8).
pub fn world_limits(d: &Definitions, skills: i32) -> Vec<u8> {
    fn short(o: &mut Vec<u8>, v: i32) {
        o.extend_from_slice(&(v as i16).to_be_bytes());
    }
    fn int(o: &mut Vec<u8>, v: i32) {
        o.extend_from_slice(&v.to_be_bytes());
    }
    fn last(len: usize) -> i32 {
        len as i32 - 1
    }
    let mut o = Vec::with_capacity(80);
    short(&mut o, 1000);
    int(&mut o, last(d.items.len()));
    int(&mut o, last(d.npcs.len()));
    int(&mut o, last(d.game_objects.len()));
    short(&mut o, last(d.prayers.len()));
    short(&mut o, last(d.spells.len()));
    o.push((skills - 1) as u8);
    short(&mut o, 100);
    short(&mut o, 100);
    short(&mut o, last(d.tiles.len()));
    int(&mut o, last(d.doors.len()));
    o.push(1);
    short(&mut o, 10);
    int(&mut o, 4);
    int(&mut o, 9);
    int(&mut o, 14);
    short(&mut o, 60);
    int(&mut o, 40);
    o.push(1);
    o.push(20);
    int(&mut o, 1200);
    o.push(b'\n');
    o.push(0);
    o
}
