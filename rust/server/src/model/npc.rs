//! One NPC.

use super::mob::Mob;
use super::{MobRef, PlayerId};
use crate::event::EventId;
use crate::login::skill_table;
use crate::npc::npc_ai::State;
use crate::rng::StreamId;
use fastrsc_world::defs::NpcDef;
use fastrsc_world::spawn::NpcLoc;

/// Waypoints a path holds at most, its start included (`Path.java:11`, `:193`).
pub const MAX_PATH: usize = 50;
pub const ATTACK: usize = 0;
pub const DEFENSE: usize = 1;
pub const STRENGTH: usize = 2;
pub const HITS: usize = 3;
pub const RANGED: usize = 4;
/// The skills an NPC's stat restoration walks (`StatRestorationEvent.java:32`).
pub const RESTORED_SKILLS: usize = 4;

/// A damager map: by `new UUID(0, usernameHash)`, the running total and the username hash.
pub type Damagers = fastrsc_java::map::HashMap<i64, [i64; 2]>;

/// A death listener: told the killer and the NPC.
pub type DeathListener =
    std::rc::Rc<dyn Fn(&mut super::GameWorld, PlayerId, super::NpcId) -> Result<(), crate::fault::Fault>>;

/// `NpcInteraction`: what a player is doing with an NPC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interaction {
    NpcAttack,
    NpcTalkTo,
    NpcOp,
    NpcUseItem,
    NpcKill,
    NpcCastSpell,
    NpcGnomeballOp,
}

/// One NPC, at its server index. The fields are upstream's `Npc`, `Mob` and `NpcBehavior` state that the engine
/// reads so far; timers are game-time epoch ms, as upstream keeps them, so every comparison is upstream's
/// arithmetic. Its definition is the world image's for [`Npc::id`].
pub struct Npc {
    pub mob: Mob,
    /// `Entity.index`: its slot in the world's list; 0 before it is registered, -1 once unregistered.
    pub index: i32,
    pub id: i32,
    pub loc: NpcLoc,
    /// A world spawn on the tile of a 2001 spawn of its type: its box is Jagex's square, and its idle walk's target
    /// is drawn over the whole of it (U241).
    pub wander2001: bool,
    /// Every skill the world has, as upstream's `Skills` keeps an NPC's: `levels` and `maxStatsMob`.
    pub level: Vec<i32>,
    pub max_level: Vec<i32>,
    /// `Skills.exps`: what a level of each skill's minimum takes, 0 at level 1 (Skills.java:45-51). Nothing in the
    /// engine moves it; content's `Skills.setExperience` on an NPC does.
    pub xp: Vec<i32>,
    pub respawning: bool,
    pub unregistering: bool,
    /// `Npc.shouldRespawn`: false for an NPC a command or fixture spawned.
    pub should_respawn: bool,
    /// `Npc.deathListeners` (Npc.java:47): an NPC loot event's prize NPC has its event here, told of a kill by a
    /// player once the drops are down (Npc.java:371-373); every death clears them.
    pub death_listeners: Vec<DeathListener>,
    /// `NpcBehavior.lastMovement`: the last tick of a chase; the roam waits five ticks after it (U193).
    pub last_movement: i64,
    /// `NpcBehavior.lastTackleAttempt`: a gnome baller's last tackle, game ms (NpcBehavior.java:29).
    pub last_tackle_attempt: i64,
    /// The walking queue's steps, packed tiles, from [`Npc::path_head`]; none when [`Npc::path_len`] is 0.
    pub path: [i32; MAX_PATH],
    pub path_head: usize,
    pub path_len: usize,
    /// Whether a step of this walk that a mob blocks waits for the tile (U230): an idle walk's or a retreat's.
    pub walk_holds: bool,
    /// Whether the last step waited on a mob, its walk kept (U230).
    pub held: bool,
    /// An UndeadOne's or a Rowdy Guard's players within its hunt range at this turn and at its turn before, the
    /// hunt's entry test (U231); none for any other NPC.
    pub hunt_near: Option<Vec<PlayerId>>,
    pub hunt_near_before: Option<Vec<PlayerId>>,
    /// The player an UndeadOne's or a Rowdy Guard's own scan set it on, while that chase lasts (U231).
    pub hunt_target: Option<MobRef>,
    /// Whether a Rowdy Guard's hunt has passed its catch test once and sent its line, the fight to start at the next
    /// (U231).
    pub hunt_caught: bool,
    /// `Mob.interactingPlayer`, `Mob.npcInteraction`.
    pub interacting_player: Option<PlayerId>,
    pub npc_interaction: Option<Interaction>,
    /// `Npc.multiTimeout`: game ms a menu opened with this NPC, -1 for none.
    pub multi_timeout: i64,
    /// `Npc.playerWantsNpc`.
    pub player_wants_npc: bool,
    /// `Npc.executedAggroScript`.
    pub executed_aggro_script: bool,
    /// `Npc.combatDamagers` (Npc.java:73-81): melee damage by player, keyed as upstream keys it, `new UUID(0,
    /// usernameHash)` (Player.java:452), so it iterates in upstream's order: such a UUID hashes and compares as its
    /// low half does. Each value is the running total and the damager's username hash.
    pub combat_damagers: Damagers,
    /// `Npc.rangeDamagers` and `Npc.mageDamagers`, keyed as `combat_damagers`.
    pub range_damagers: Damagers,
    pub mage_damagers: Damagers,
    /// `NpcBehavior`'s state and target.
    pub state: State,
    pub target: Option<MobRef>,
    /// NpcAi's: whether the type is a gnome baller, 0 until asked, then 1 for no and 2 for yes.
    pub gnome_baller: u8,
    /// `Mob.rangeEventNpc` (Mob.java:50): the NPC's ranging event, none for none; a stopped one stays until
    /// replaced.
    pub range_event_npc: Option<EventId>,
    /// This NPC's `npc-roam` stream, while the world's key stands.
    pub roam_stream: Option<StreamId>,
    /// This NPC's `npc-roam-start` stream, while the world's key stands.
    pub roam_start_stream: Option<StreamId>,
    pub(super) region: i32,
    pub(super) region_prev: Option<super::NpcId>,
    pub(super) region_next: Option<super::NpcId>,
    /// The tile within its region this NPC is counted on ([`super::Regions`]), -1 for none.
    pub(super) counted_tile: i32,
    /// The NPCs before and after it on its counted tile, in last-move order ([`super::Regions`]).
    pub(super) tile_prev: Option<super::NpcId>,
    pub(super) tile_next: Option<super::NpcId>,
}

impl Npc {
    /// `min_levels`: the world's skills' minimum levels, where `Skills` starts every level; an NPC's maximum starts
    /// at 0 (Skills.java:35-53, :330-341).
    pub fn new(index: i32, loc: NpcLoc, def: &NpcDef, min_levels: &[i32]) -> Npc {
        let mut level = min_levels.to_vec();
        let mut max_level = vec![0; min_levels.len()];
        let xp =
            min_levels.iter().map(|&min| if min == 1 { 0 } else { skill_table::experience_for_level(min) }).collect();
        let mut mob = Mob::at_tile(loc.start_x, loc.start_y);
        // Placed as a teleport (Npc.java:129), so a view first sends it as new until the tick's cleanup.
        mob.teleporting = true;
        // Npc.java:131-135: attack, defense, ranged, strength, hits from the definition (setLevelTo,
        // Skills.java:368-381).
        for (skill, value) in [
            (ATTACK, def.attack),
            (DEFENSE, def.defense),
            (RANGED, def.ranged),
            (STRENGTH, def.strength),
            (HITS, def.hits),
        ] {
            level[skill] = value;
            max_level[skill] = value;
        }
        Npc {
            mob,
            index,
            id: loc.id,
            loc,
            wander2001: false,
            level,
            max_level,
            xp,
            respawning: false,
            unregistering: false,
            should_respawn: true,
            death_listeners: Vec::with_capacity(1),
            last_movement: 0,
            last_tackle_attempt: 0,
            path: [0; MAX_PATH],
            path_head: 0,
            path_len: 0,
            walk_holds: false,
            held: false,
            hunt_near: None,
            hunt_near_before: None,
            hunt_target: None,
            hunt_caught: false,
            interacting_player: None,
            npc_interaction: None,
            multi_timeout: -1,
            player_wants_npc: false,
            executed_aggro_script: false,
            combat_damagers: Damagers::new(),
            range_damagers: Damagers::new(),
            mage_damagers: Damagers::new(),
            state: State::Roam,
            target: None,
            gnome_baller: 0,
            range_event_npc: None,
            roam_stream: None,
            roam_start_stream: None,
            region: -1,
            region_prev: None,
            region_next: None,
            counted_tile: -1,
            tile_prev: None,
            tile_next: None,
        }
    }

    /// `Npc.addCombatDamage` (Npc.java:149-155): the running total and the damager's username hash.
    pub fn add_combat_damage(&mut self, username_hash: i64, damage: i32) {
        add(&mut self.combat_damagers, username_hash, damage);
    }

    /// `Npc.addRangeDamage` (Npc.java:174-180).
    pub fn add_range_damage(&mut self, username_hash: i64, damage: i32) {
        add(&mut self.range_damagers, username_hash, damage);
    }

    /// `Npc.addMageDamage` (Npc.java:160-166).
    pub fn add_mage_damage(&mut self, username_hash: i64, damage: i32) {
        add(&mut self.mage_damagers, username_hash, damage);
    }

    pub fn finished_path(&self) -> bool {
        self.path_len == 0
    }

    pub fn reset_path(&mut self) {
        self.path_len = 0;
        self.path_head = 0;
        self.held = false;
    }

    pub fn region(&self) -> i32 {
        self.region
    }

    /// The next NPC in its region's last-move order.
    pub fn region_next(&self) -> Option<super::NpcId> {
        self.region_next
    }
}

impl super::GameWorld {
    /// `NpcBehavior.target` set, the hold moved with it.
    pub fn set_npc_target(&mut self, n: super::NpcId, target: Option<MobRef>) {
        self.hold_mob(target);
        let old = std::mem::replace(&mut self.npc_mut(n).target, target);
        self.release_mob(old);
    }

    /// The player its own scan set it on (U231), the hold moved with it.
    pub fn set_npc_hunt_target(&mut self, n: super::NpcId, target: Option<MobRef>) {
        self.hold_mob(target);
        let old = std::mem::replace(&mut self.npc_mut(n).hunt_target, target);
        self.release_mob(old);
    }

    /// `Mob.interactingPlayer` of an NPC set, the hold moved with it.
    pub fn set_npc_interacting_player(&mut self, n: super::NpcId, player: Option<PlayerId>) {
        if let Some(p) = player {
            self.hold_player(p);
        }
        if let Some(old) = std::mem::replace(&mut self.npc_mut(n).interacting_player, player) {
            self.release_player(old);
        }
    }
}

/// `Npc.toString`.
impl std::fmt::Display for Npc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[NPC:{}:{} @ ({}, {})]", self.index, self.id, self.mob.x, self.mob.y)
    }
}

fn add(damagers: &mut Damagers, username_hash: i64, damage: i32) {
    let total = damagers.get(&username_hash).map_or(0, |v| v[0]);
    damagers.put(username_hash, [total.wrapping_add(i64::from(damage)), username_hash]);
}
