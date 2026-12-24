//! What a player and an NPC share.

use super::{GameWorld, MobRef};
use crate::event::EventId;

/// `UpdateFlags.damage` has no damage this tick.
pub const NO_DAMAGE: i32 = i32::MIN;

/// `CombatState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombatState {
    Waiting,
    Running,
    Won,
    Lost,
    Error,
}

/// `ChatMessage`: the line, who it is said to (none for public chat; a plugin's `say` and `npcsay` name the other
/// side), whether it was muted (tutorial island, a mute, baby mode), and whether someone typed it. Only the world
/// feed reads `typed`: it shows the public map a line the server or a plugin says, and never one typed in public
/// chat (ChatHandler.java:55-73), whoever's head it is over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatLine {
    pub message: String,
    pub recipient: Option<MobRef>,
    pub muted: bool,
    pub typed: bool,
}

impl ChatLine {
    /// A line typed in public chat, over the head of whoever said it or whatever a moderator possesses.
    pub fn typed(message: String, recipient: Option<MobRef>, muted: bool) -> ChatLine {
        ChatLine { message, recipient, muted, typed: true }
    }

    /// A line the server or a plugin says for the mob: an NPC's, or a player's side of a dialogue.
    pub fn said(message: String, recipient: Option<MobRef>) -> ChatLine {
        ChatLine { message, recipient, muted: false, typed: false }
    }
}

/// An attribute's value: whatever object its setter put.
pub type Attribute = std::rc::Rc<dyn std::any::Any>;

/// `Entity.attributes` (Entity.java:24) of an entity that is no mob, a scenery's, a boundary's or a ground item's:
/// content's state alone, which core never reads. It goes with its entity.
#[derive(Clone, Default)]
pub struct Attributes(pub std::collections::HashMap<String, Attribute>);

impl std::fmt::Debug for Attributes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut keys: Vec<&String> = self.0.keys().collect();
        keys.sort();
        f.debug_set().entries(keys).finish()
    }
}

/// `Projectile` as the mob that fired it keeps it: the victim, and the type (1 magic, 2 ranged).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Projectile {
    pub victim: MobRef,
    pub r#type: i32,
}

/// What a player and an NPC share as upstream's `Mob` (model/entity/Mob.java): the tile, the sprite and its update
/// flags, the busy flag, following and the combat state. Timers are game-time epoch ms, as upstream keeps them.
/// Owned by the game thread.
pub struct Mob {
    pub x: i32,
    pub y: i32,
    /// The mob sprite: 0-7 facing, 8 and 9 fighting.
    pub sprite: i32,
    pub has_moved: bool,
    pub sprite_changed: bool,
    pub teleporting: bool,
    pub busy: bool,
    /// `Entity.isRemoved`.
    pub removed: bool,
    /// The world's count of moves into a region list when this mob last went to the end of its region's
    /// ([`super::Regions::moved`]): the region's last-move order, as the hosted engine's feed carries it. Read by no
    /// game rule.
    pub last_move: i64,
    /// `Mob.combatTimer`: game ms, 0 for never.
    pub combat_timer: i64,
    /// `Entity.attributes` (Entity.java:24): transient state core and content both set and read, a `HashMap` in its
    /// order.
    pub attributes: fastrsc_java::map::HashMap<String, Attribute>,
    /// `Mob.following`, and its follow event while one runs.
    pub following: Option<MobRef>,
    pub follow_event: Option<EventId>,
    /// `Mob.endFollowRadius`: -1 for a follow that does not end on arrival.
    pub end_follow_radius: i32,
    /// Staff's possession (Mob.java:108-126): the mob possessed, its name as last taken, whether the moderator was
    /// told its player left, the latest possession event and the automatic possession (`LAINEvent`); content makes
    /// the events, the follow's reset ends them.
    pub possessing: Option<MobRef>,
    pub possessing_username: Option<String>,
    pub knows_possessee_logged_out: bool,
    pub possession_event: Option<EventId>,
    pub lain_event: Option<EventId>,
    /// `Mob.opponent` and its combat event while a fight runs.
    pub opponent: Option<MobRef>,
    pub combat_event: Option<EventId>,
    /// `Mob.hitsMade`: rounds this mob has swung in the current fight.
    pub hits_made: i32,
    /// `Mob.lastOpponent`.
    pub last_opponent: Option<MobRef>,
    /// `Mob.lastCombatState`.
    pub combat_state: CombatState,
    /// `Mob.ranAwayTimer`: the tick of the last retreat, 0 for none (Mob.java:1137-1143).
    pub ran_away_timer: i64,
    /// `Mob.lastMovementTime`: game ms of the last step taken with `want_custom_walking_speed` (Mob.java:43).
    pub last_movement_time: i64,
    /// `Mob.killType`.
    pub kill_type: i32,
    /// `Mob.poisonDamage`: the power the next poison event starts at.
    pub poison_damage: i32,
    /// The `poisonEvent` attribute: the running poison event, none for none.
    pub poison_event: Option<EventId>,
    /// `Mob.killed`: dying, until the respawn (an NPC) or "Reset Killed" (a player).
    pub killed: bool,
    /// The content view's own `killed` (content-api's Mob.java:37), which content alone reads and writes; the view
    /// lives as long as the mob does.
    pub view_killed: bool,
    /// `UpdateFlags.damage`: the damage taken this tick, [`NO_DAMAGE`] for none; reset at cleanup. It can be below
    /// 0: `::hp` raising the hits sets the difference as it is (Admins.java:1370), and the update writes it as a
    /// byte (GameStateUpdater.java:804-811).
    pub damage_update: i32,
    /// `UpdateFlags.chatMessage`: this tick's chat line, none for none; a second replaces the first; reset at
    /// cleanup.
    pub chat: Option<ChatLine>,
    /// `UpdateFlags.pluginChatMessage`: a plugin's `say` set the line; reset at cleanup.
    pub plugin_chat: bool,
    /// `UpdateFlags.projectile`: the projectile this mob fired this tick, none for none; reset at cleanup.
    pub projectile: Option<Projectile>,
}

impl Mob {
    pub fn at_tile(x: i32, y: i32) -> Mob {
        Mob {
            x,
            y,
            sprite: 0,
            has_moved: false,
            sprite_changed: false,
            teleporting: false,
            busy: false,
            removed: false,
            last_move: 0,
            combat_timer: 0,
            attributes: fastrsc_java::map::HashMap::new(),
            following: None,
            follow_event: None,
            end_follow_radius: -1,
            possessing: None,
            possessing_username: None,
            knows_possessee_logged_out: false,
            possession_event: None,
            lain_event: None,
            opponent: None,
            combat_event: None,
            hits_made: 0,
            last_opponent: None,
            combat_state: CombatState::Waiting,
            ran_away_timer: 0,
            last_movement_time: 0,
            kill_type: 0,
            poison_damage: 0,
            poison_event: None,
            killed: false,
            view_killed: false,
            damage_update: NO_DAMAGE,
            chat: None,
            plugin_chat: false,
            projectile: None,
        }
    }

    /// `Mob.updatePosition`'s test (Mob.java:679-687): every step without `want_custom_walking_speed`; with it, once
    /// `walking_tick` ms have passed since the last, which is then now.
    pub fn step_due(&mut self, now: i64, custom_walk_speed: bool, walking_tick: i32) -> bool {
        if custom_walk_speed && now < self.last_movement_time + i64::from(walking_tick) {
            return false;
        }
        self.last_movement_time = now;
        true
    }

    /// `Mob.inCombat`: an opponent and a sprite of 8 or 9 (Mob.java:1095-1097).
    pub fn in_combat(&self) -> bool {
        self.opponent.is_some() && (self.sprite == 8 || self.sprite == 9)
    }

    /// `Mob.isFollowing` (Mob.java:1107-1109).
    pub fn is_following(&self) -> bool {
        self.follow_event.is_some() && self.following.is_some()
    }

    /// `Mob.setSprite`: the flag only on a change.
    pub fn set_sprite(&mut self, s: i32) {
        if self.sprite != s {
            self.sprite_changed = true;
            self.sprite = s;
        }
    }

    /// `Mob.face(x, y)` through `Formulae.getDirection` (Formulae.java:134-164).
    pub fn face(&mut self, tx: i32, ty: i32) {
        let dir = direction(self.x, self.y, tx, ty);
        if dir != -1 {
            self.set_sprite(dir);
        }
    }

    /// `Entity.withinRange(entity, radius)`: within the radius on both axes (Entity.java:58-66), not
    /// `Point.withinRange`'s distance, which a corner tile three or more away falls outside of.
    pub fn within_range_of(&self, other: &Mob, radius: i32) -> bool {
        (self.x - other.x).abs() <= radius && (self.y - other.y).abs() <= radius
    }

    pub fn at(&self, tx: i32, ty: i32) -> bool {
        self.x == tx && self.y == ty
    }
}

impl GameWorld {
    /// What a player and an NPC share, of either.
    pub fn mob(&self, m: MobRef) -> &Mob {
        match m {
            MobRef::Player(p) => &self.player(p).mob,
            MobRef::Npc(n) => &self.npc(n).mob,
        }
    }

    pub fn mob_mut(&mut self, m: MobRef) -> &mut Mob {
        match m {
            MobRef::Player(p) => &mut self.player_mut(p).mob,
            MobRef::Npc(n) => &mut self.npc_mut(n).mob,
        }
    }

    /// A mob's handle kept past the tick: a player's object is held ([`super::arena`]), an NPC's is never taken
    /// back.
    pub fn hold_mob(&mut self, m: Option<MobRef>) {
        if let Some(MobRef::Player(p)) = m {
            self.hold_player(p);
        }
    }

    /// [`GameWorld::hold_mob`] let go.
    pub fn release_mob(&mut self, m: Option<MobRef>) {
        if let Some(MobRef::Player(p)) = m {
            self.release_player(p);
        }
    }

    /// `Mob.following` set, the hold moved with it.
    pub fn set_following(&mut self, m: MobRef, following: Option<MobRef>) {
        self.hold_mob(following);
        let old = std::mem::replace(&mut self.mob_mut(m).following, following);
        self.release_mob(old);
    }

    /// `Mob.opponent` set, the hold moved with it.
    pub fn set_opponent(&mut self, m: MobRef, opponent: Option<MobRef>) {
        self.hold_mob(opponent);
        let old = std::mem::replace(&mut self.mob_mut(m).opponent, opponent);
        self.release_mob(old);
    }

    /// `Mob.lastOpponent` set, the hold moved with it.
    pub fn set_last_opponent(&mut self, m: MobRef, opponent: Option<MobRef>) {
        self.hold_mob(opponent);
        let old = std::mem::replace(&mut self.mob_mut(m).last_opponent, opponent);
        self.release_mob(old);
    }

    /// `Mob.possessing` set, the hold moved with it.
    pub fn set_possessing(&mut self, m: MobRef, possessing: Option<MobRef>) {
        self.hold_mob(possessing);
        let old = std::mem::replace(&mut self.mob_mut(m).possessing, possessing);
        self.release_mob(old);
    }
}

/// `Formulae.getDirection`: -1 for the mob's own tile.
pub fn direction(from_x: i32, from_y: i32, to_x: i32, to_y: i32) -> i32 {
    let delta_x = from_x - to_x;
    let delta_y = from_y - to_y;
    if delta_x < 0 {
        if delta_y > 0 {
            1
        } else if delta_y == 0 {
            2
        } else {
            3
        }
    } else if delta_x > 0 {
        if delta_y < 0 {
            5
        } else if delta_y == 0 {
            6
        } else {
            7
        }
    } else if delta_y > 0 {
        0
    } else if delta_y < 0 {
        4
    } else {
        -1
    }
}

/// `Point.withinRange`: the truncated Euclidean distance (Point.java:210-217).
pub fn within_range(x1: i32, y1: i32, x2: i32, y2: i32, radius: i32) -> bool {
    let d = (f64::from(x1 - x2).powi(2) + f64::from(y1 - y2).powi(2)).sqrt() as i32;
    d <= radius
}
