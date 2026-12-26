//! A family's encoding of the view updates (docs/protocol-layer.md §4.3), the bytes upstream's `GameStateUpdater`
//! puts in its structs for the viewer's client and its generator packs. The engine decides who and what is in view
//! and what changed; the generator writes each packet's frame into the viewer's outbox, its entries in the order the
//! engine gives them. One per world and family, for the game thread: an implementation may keep what it encoded for
//! one viewer for the next while the world's `view_epoch` stands, which the engine passes as `epoch`.
//!
//! Offsets are the entity's tile less the viewer's. A mob's entries ([`ViewGenerator::kept`],
//! [`ViewGenerator::moved`], [`ViewGenerator::turned`], [`ViewGenerator::removed`]) go between a `players_begin` or
//! `npcs_begin` and [`ViewGenerator::mobs_end`]; a handler's between its `begin` and
//! [`ViewGenerator::handler_end`].
//!
//! What a generator reads of a player or an NPC it reads through [`ViewPlayer`] and [`ViewNpc`], as the packet is
//! written: the engine's player model implements them.

use super::client_profile::ClientProfile;
use super::outbox::Outbox;
use crate::fault::Fault;
use crate::not_built::unreachable;
use std::collections::BTreeSet;

/// A mob as an update names it: `isNpc()` and `index()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MobKey {
    pub npc: bool,
    pub index: i32,
}

/// A caster's `projectile`: `caster.index()`, `projectile.victim()` and `projectile.type()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    pub caster: i32,
    pub victim: MobKey,
    pub kind: i32,
}

/// A mob's `chat`: `recipient()`, `muted()` and `message()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatLine<'a> {
    pub recipient: Option<MobKey>,
    pub muted: bool,
    pub message: &'a str,
}

/// `a`'s skin colour as `viewer`'s client is sent it, `Player.shownSkinColour(viewer)`: within the viewer's limit,
/// a player's own past it the nearest within it, as an NPC's is (design §2, U260).
pub fn shown_skin(a: &dyn ViewPlayer, viewer: &ClientProfile) -> i32 {
    let skin = a.shown_skin_colour(viewer.max_skin_color);
    if a.impersonating_npc() || skin <= viewer.max_skin_color || !viewer.known_limits {
        skin
    } else {
        crate::model::player::npc_appearance::nearest_skin(skin, viewer.max_skin_color)
    }
}

/// What the view generators read of a player, the viewer or one it is shown.
pub trait ViewPlayer {
    /// `index`.
    fn index(&self) -> i32;
    /// `username`.
    fn username(&self) -> &str;
    /// `usernameHash`.
    fn username_hash(&self) -> i64;
    /// `appearanceId`.
    fn appearance_id(&self) -> i32;
    /// `profile`.
    fn profile(&self) -> &ClientProfile;
    /// `isAdmin()`.
    fn is_admin(&self) -> bool;
    /// `hasElevatedPrivileges()`.
    fn has_elevated_privileges(&self) -> bool;
    /// `knownPlayer(index)`: whether this player's client knows the appearance of the player at `index`.
    fn known_player(&self, index: i32) -> bool;
    /// `actionBubble`.
    fn action_bubble(&self) -> i32;
    /// `damageUpdate`.
    fn damage_update(&self) -> i32;
    /// `hpUpdate`.
    fn hp_update(&self) -> i32;
    /// `level[skill]`.
    fn level(&self, skill: usize) -> i32;
    /// `maxLevel[skill]`.
    fn max_level(&self, skill: usize) -> i32;
    /// `chat`.
    fn chat(&self) -> ChatLine<'_>;
    /// `inBounds(x1, y1, x2, y2)`.
    fn in_bounds(&self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool;
    /// `impersonation.npc != null`.
    fn impersonating_npc(&self) -> bool;
    /// `possessing != null`.
    fn possessing(&self) -> bool;
    /// `wornItems`.
    fn worn_items(&self) -> &[i32];
    /// `shownHairColour()`.
    fn shown_hair_colour(&self) -> i32;
    /// `shownTopColour()`.
    fn shown_top_colour(&self) -> i32;
    /// `shownTrouserColour()`.
    fn shown_trouser_colour(&self) -> i32;
    /// `shownSkinColour(limit)`.
    fn shown_skin_colour(&self, limit: i32) -> i32;
    /// `skulled()`.
    fn skulled(&self) -> bool;
    /// `cacheBool(key, default)`.
    fn cache_bool(&self, key: &str, default: bool) -> bool;
    /// `cacheInt(key, default)`.
    fn cache_int(&self, key: &str, default: i32) -> i32;
    /// `groupId`.
    fn group_id(&self) -> i32;
    /// `ViewUpdater.icon(world, player)`.
    fn icon(&self) -> i32;
    /// `ViewUpdater.iconAuthentic(player)`.
    fn icon_authentic(&self) -> i32;
    /// `ViewUpdater.combatLevel(world, player)`, an error where it throws.
    fn combat_level(&self) -> Result<i32, Fault>;
    /// `world.clanTag.apply(player)`.
    fn clan_tag(&self) -> Option<String>;
    /// `Mutes.isMuted(world, player)`.
    fn is_muted(&self) -> bool;
}

/// What the view generators read of an NPC.
pub trait ViewNpc {
    /// `index`.
    fn index(&self) -> i32;
    /// `chat`.
    fn chat(&self) -> ChatLine<'_>;
    /// `damageUpdate`.
    fn damage_update(&self) -> i32;
    /// `level[Npc.HITS]`.
    fn hits(&self) -> i32;
    /// `maxLevel[Npc.HITS]`.
    fn max_hits(&self) -> i32;
    /// `projectile`, as the custom client is shown an NPC's.
    fn shot(&self) -> Shot;
}

/// One viewer's player updates by kind, in upstream's lists' order (GameStateUpdater.java:580-704); the engine fills
/// them, cleared, for each viewer. A player is told from another by its index.
#[derive(Default)]
pub struct PlayerUpdates<'a> {
    pub bubbles: Vec<&'a dyn ViewPlayer>,
    pub chats: Vec<&'a dyn ViewPlayer>,
    /// By position in `chats`: a line its speaker said in an earlier tick, which waited for room over the viewer's
    /// mobs (U256); none, or past the end, for the line the speaker says now.
    pub chat_lines: Vec<Option<ChatLine<'a>>>,
    pub damages: Vec<&'a dyn ViewPlayer>,
    pub projectiles: Vec<Shot>,
    pub appearances: Vec<&'a dyn ViewPlayer>,
    /// Those of `appearances` the viewer is sent for the first time, the players new to its view.
    pub first_appearances: Vec<&'a dyn ViewPlayer>,
    /// A party member's hits, the custom client's own (GameStateUpdater.java:1025-1034).
    pub hp_updates: Vec<&'a dyn ViewPlayer>,
    /// What the generator gives back: those of `appearances` the client's buffer had no room for, in their order,
    /// not sent, a deliberate deviation (design §2, U101). Once one does not fit, every later one but the
    /// [pinned](PlayerUpdates::pinned) waits too.
    pub deferred: Vec<&'a dyn ViewPlayer>,
}

impl<'a> PlayerUpdates<'a> {
    pub fn new() -> PlayerUpdates<'a> {
        PlayerUpdates::default()
    }

    pub fn clear(&mut self) -> &mut PlayerUpdates<'a> {
        self.bubbles.clear();
        self.chats.clear();
        self.chat_lines.clear();
        self.damages.clear();
        self.projectiles.clear();
        self.appearances.clear();
        self.first_appearances.clear();
        self.hp_updates.clear();
        self.deferred.clear();
        self
    }

    /// The line of `chats`' entry `i`, if one that waited.
    pub fn waited(&self, i: usize) -> Option<ChatLine<'a>> {
        self.chat_lines.get(i).copied().flatten()
    }

    /// The updates but the party hits.
    pub fn count(&self) -> usize {
        self.bubbles.len() + self.chats.len() + self.damages.len() + self.projectiles.len() + self.appearances.len()
    }

    /// The appearances never left for a later tick (design §2, U101), by their players' indices: `viewer`'s own,
    /// which the client names itself from, and the first appearance of a player that carries a chat line or a
    /// bubble this tick, which the client would otherwise show with no name. Each goes in the tick, in a further
    /// packet if it must, as the tick's events do.
    pub fn pinned(&self, viewer: &dyn ViewPlayer) -> BTreeSet<i32> {
        let carriers: BTreeSet<i32> = self.chats.iter().chain(&self.bubbles).map(|p| p.index()).collect();
        let mut out = BTreeSet::new();
        out.insert(viewer.index());
        for a in &self.first_appearances {
            if carriers.contains(&a.index()) {
                out.insert(a.index());
            }
        }
        out
    }
}

pub trait ViewGenerator {
    /// `sendAppearanceKeepalive` (GameStateUpdater.java:1255-1258): what the view is while the appearance screen is
    /// open.
    fn appearance_keepalive(&mut self, o: &mut Outbox);

    /// SEND_PLAYER_COORDS (GameStateUpdater.java:384-393): the viewer's tile and sprite, and how many it knew of.
    fn players_begin(&mut self, o: &mut Outbox, x: i32, y: i32, sprite: i32, known: i32);

    /// A player new to the view (GameStateUpdater.java:434-443); `viewer`'s, whose client may know it (:441-443).
    fn player_added(&mut self, o: &mut Outbox, viewer: &dyn ViewPlayer, index: i32, dx: i32, dy: i32, sprite: i32);

    /// SEND_NPC_COORDS (GameStateUpdater.java:207): how many NPCs the viewer knew of, which a retro view does not
    /// send.
    fn npcs_begin(&mut self, o: &mut Outbox, known: i32);

    /// An NPC new to the view (GameStateUpdater.java:262-276).
    fn npc_added(&mut self, o: &mut Outbox, index: i32, dx: i32, dy: i32, sprite: i32, id: i32);

    /// A known mob that has not moved or turned.
    fn kept(&mut self, o: &mut Outbox);

    /// A known mob that took a step, facing `sprite`.
    fn moved(&mut self, o: &mut Outbox, sprite: i32);

    /// A known mob that turned to `sprite` in place.
    fn turned(&mut self, o: &mut Outbox, sprite: i32);

    /// A known mob the view drops.
    fn removed(&mut self, o: &mut Outbox);

    fn mobs_end(&mut self, o: &mut Outbox);

    /// SEND_PLAYER_COORDS of a retro view (GameStateUpdater.java:306-382): the viewer's index, tile and sprite; then
    /// each player shown, kept or new alike, by [`ViewGenerator::player_added`], and [`ViewGenerator::mobs_end`].
    /// Only 38's view is retro.
    fn retro_players_begin(
        &mut self,
        _o: &mut Outbox,
        _index: i32,
        _x: i32,
        _y: i32,
        _sprite: i32,
    ) -> Result<(), Fault> {
        Err(unreachable("only 38's profile has a retro view, and its generator writes a retro view's players"))
    }

    /// SEND_REMOVE_WORLD_PLAYER or SEND_REMOVE_WORLD_NPC (GameStateUpdater.java:283-285, :454-456): `indices`, the
    /// mobs a retro view drops, sent before its positions.
    fn mobs_cleared(&mut self, _o: &mut Outbox, _npcs: bool, _indices: &[i32]) -> Result<(), Fault> {
        Err(unreachable("only 38's profile has a retro view, and its generator writes a retro view's clears"))
    }

    /// SEND_UPDATE_PLAYERS (`updatePlayerAppearances`, GameStateUpdater.java:580-704): the updates the viewer is
    /// shown, at least one of the first five kinds, within the client's buffer
    /// ([`PlayerUpdateFrame`](super::PlayerUpdateFrame)). The appearances that do not fit go into
    /// [`PlayerUpdates::deferred`], but the [`PlayerUpdates::pinned`].
    fn player_updates<'a>(
        &mut self,
        o: &mut Outbox,
        viewer: &dyn ViewPlayer,
        u: &mut PlayerUpdates<'a>,
        epoch: i32,
    ) -> Result<(), Fault>;

    /// SEND_UPDATE_NPC (`updateNpcAppearances`, GameStateUpdater.java:460-578) of the known NPCs' chat, damage and
    /// projectiles; nothing when the client is shown none of them. `waited` holds, by position in `chats`, a line
    /// that waited for room over the viewer's mobs (U256), as [`PlayerUpdates::chat_lines`] does.
    #[allow(clippy::too_many_arguments)]
    fn npc_updates(
        &mut self,
        o: &mut Outbox,
        viewer: &dyn ViewPlayer,
        chats: &[&dyn ViewNpc],
        waited: &[Option<ChatLine<'_>>],
        damaged: &[&dyn ViewNpc],
        projectiles: &[&dyn ViewNpc],
        epoch: i32,
    ) -> Result<(), Fault>;

    /// SEND_SCENERY_HANDLER (GameStateUpdater.java:1048-1108).
    fn scenery_begin(&mut self, o: &mut Outbox);

    fn scenery_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, direction: i32);

    /// A scenery the view drops within offset range.
    fn scenery_removed(&mut self, o: &mut Outbox, dx: i32, dy: i32, direction: i32);

    /// SEND_BOUNDARY_HANDLER (GameStateUpdater.java:1173-1253).
    fn boundaries_begin(&mut self, o: &mut Outbox);

    fn boundary_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, direction: i32);

    /// A boundary the view drops within offset range; whether the client is told, which makes the packet a change.
    fn boundary_removed(&mut self, o: &mut Outbox, dx: i32, dy: i32, direction: i32) -> bool;

    /// SEND_GROUND_ITEM_HANDLER (GameStateUpdater.java:1124-1171).
    fn items_begin(&mut self, o: &mut Outbox);

    fn item_added(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, noted: bool);

    /// An item taken or hidden.
    fn item_removed(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, noted: bool);

    /// An item the view drops out of grid range, within offset range; `id` is the item's, which no client is sent.
    fn item_out_of_range(&mut self, o: &mut Outbox, id: i32, dx: i32, dy: i32, noted: bool);

    /// A handler's end: sent when anything changed, else dropped (GameStateUpdater.java:1105-1107, :1168-1170,
    /// :1250-1252).
    fn handler_end(&mut self, o: &mut Outbox, changed: bool);

    /// SEND_REMOVE_WORLD_ENTITY (`sendClearLocations`, GameStateUpdater.java:1260-1273).
    fn clears_begin(&mut self, o: &mut Outbox);

    fn clear(&mut self, o: &mut Outbox, dx: i32, dy: i32);

    fn clears_end(&mut self, o: &mut Outbox);
}
