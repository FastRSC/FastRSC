//! The model's players and NPCs as the view generators read them.

use crate::fault::Fault;
use crate::model::npc::HITS;
use crate::model::{self, GameWorld, MobRef, NpcId, PlayerId};
use crate::protocol::client_profile::ClientProfile;
use crate::protocol::view_generator::{ChatLine, MobKey, Shot, ViewNpc, ViewPlayer};

/// A mob as an update names it.
pub fn mob_key(world: &GameWorld, m: MobRef) -> MobKey {
    MobKey { npc: !m.is_player(), index: world.mob_index(m) }
}

fn chat_line<'a>(world: &GameWorld, chat: &'a Option<model::ChatLine>) -> ChatLine<'a> {
    line(world, chat.as_ref().expect("an update's chat list holds only mobs with a line"))
}

/// `line` as the view generators read it, its recipient as it stands now.
pub fn line<'a>(world: &GameWorld, line: &'a model::ChatLine) -> ChatLine<'a> {
    ChatLine { recipient: line.recipient.map(|m| mob_key(world, m)), muted: line.muted, message: &line.message }
}

/// The projectile `caster`, whose index is `index`, fired this tick.
pub fn shot(world: &GameWorld, index: i32, mob: &model::Mob) -> Shot {
    let p = mob.projectile.expect("an update's projectile list holds only mobs that fired one");
    Shot { caster: index, victim: mob_key(world, p.victim), kind: p.r#type }
}

/// A player of the world, the viewer or one it is shown.
#[derive(Clone, Copy)]
pub struct PlayerInView<'a> {
    pub world: &'a GameWorld,
    pub id: PlayerId,
}

impl PlayerInView<'_> {
    fn player(&self) -> &model::Player {
        self.world.player(self.id)
    }
}

impl ViewPlayer for PlayerInView<'_> {
    fn index(&self) -> i32 {
        self.player().index
    }

    fn username(&self) -> &str {
        &self.player().username
    }

    fn username_hash(&self) -> i64 {
        self.player().username_hash
    }

    fn appearance_id(&self) -> i32 {
        self.player().appearance_id
    }

    fn profile(&self) -> &ClientProfile {
        &self.player().profile
    }

    fn is_admin(&self) -> bool {
        self.player().is_admin()
    }

    fn has_elevated_privileges(&self) -> bool {
        self.player().has_elevated_privileges()
    }

    fn known_player(&self, index: i32) -> bool {
        self.player().known_player(index)
    }

    fn action_bubble(&self) -> i32 {
        self.player().action_bubble
    }

    fn damage_update(&self) -> i32 {
        self.player().mob.damage_update
    }

    fn hp_update(&self) -> i32 {
        self.player().hp_update
    }

    fn level(&self, skill: usize) -> i32 {
        self.player().level[skill]
    }

    fn max_level(&self, skill: usize) -> i32 {
        self.player().max_level[skill]
    }

    fn chat(&self) -> ChatLine<'_> {
        chat_line(self.world, &self.player().mob.chat)
    }

    fn in_bounds(&self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        self.player().in_bounds(x1, y1, x2, y2)
    }

    fn impersonating_npc(&self) -> bool {
        self.player().impersonation.npc.is_some()
    }

    fn possessing(&self) -> bool {
        self.player().mob.possessing.is_some()
    }

    fn worn_items(&self) -> &[i32] {
        &self.player().worn_items
    }

    fn shown_hair_colour(&self) -> i32 {
        self.player().shown_hair_colour()
    }

    fn shown_top_colour(&self) -> i32 {
        self.player().shown_top_colour()
    }

    fn shown_trouser_colour(&self) -> i32 {
        self.player().shown_trouser_colour()
    }

    fn shown_skin_colour(&self, limit: i32) -> i32 {
        self.player().shown_skin_colour(limit)
    }

    fn skulled(&self) -> bool {
        self.player().skulled()
    }

    fn cache_bool(&self, key: &str, default: bool) -> bool {
        self.player().cache_bool(key, default)
    }

    fn cache_int(&self, key: &str, default: i32) -> i32 {
        self.player().cache_int(key, default)
    }

    fn group_id(&self) -> i32 {
        self.player().group_id
    }

    fn icon(&self) -> i32 {
        super::icon(self.world, self.player())
    }

    fn icon_authentic(&self) -> i32 {
        super::icon_authentic(self.player())
    }

    fn combat_level(&self) -> Result<i32, Fault> {
        super::player_combat_level(self.world, self.id)
    }

    /// `GameWorld.clanTag`, which the clans set.
    fn clan_tag(&self) -> Option<String> {
        crate::player::clans::clan_tag(self.world, self.id)
    }

    /// `Mutes.isMuted` (Player.java:2120-2128): a mute stored that is for good (-1) or has not ended, on wall time.
    fn is_muted(&self) -> bool {
        match self.player().flags.mute_expires.unwrap_or(0) {
            0 => false,
            -1 => true,
            expires => expires - self.world.wall_time() > 0,
        }
    }
}

/// An NPC of the world.
#[derive(Clone, Copy)]
pub struct NpcInView<'a> {
    pub world: &'a GameWorld,
    pub id: NpcId,
}

impl ViewNpc for NpcInView<'_> {
    fn index(&self) -> i32 {
        self.world.npc(self.id).index
    }

    fn chat(&self) -> ChatLine<'_> {
        chat_line(self.world, &self.world.npc(self.id).mob.chat)
    }

    fn damage_update(&self) -> i32 {
        self.world.npc(self.id).mob.damage_update
    }

    fn hits(&self) -> i32 {
        self.world.npc(self.id).level[HITS]
    }

    fn max_hits(&self) -> i32 {
        self.world.npc(self.id).max_level[HITS]
    }

    fn shot(&self) -> Shot {
        let n = self.world.npc(self.id);
        shot(self.world, n.index, &n.mob)
    }
}
