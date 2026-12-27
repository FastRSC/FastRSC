//! `GameStateUpdater.sendUpdatePackets` (GameStateUpdater.java:60-91): the player's own position and the players it
//! sees, appearances, NPCs, scenery, boundaries, ground items, then the locations to clear. NPCs' skulls, wields and
//! bubbles are never set upstream, so no update carries them.
//!
//! What is in view, and what changed, is decided here for every client alike, its range and NPC indices by its
//! profile, but for a retro view's mobs (`ClientProfile::retro_view`), which upstream decides by rules of their own;
//! each packet's bytes are its family's [`ViewGenerator`]'s, written into the player's outbox.

use super::in_view::{self, NpcInView, PlayerInView};
use super::local_players::{self, LocalPlayers};
use super::local_set::LocalSet;
use super::overheads::{self, Overheads, Stamps};
use super::player_view::PlayerView;
use super::{ASH, BIGGUM_NPC, invisible_to, npc_invisible_to, visible_regions, within_grid, within_range};
use crate::content::{Trigger, TriggerKind};
use crate::fault::Fault;
use crate::model::mob::NO_DAMAGE;
use crate::model::regions::{self, REMOVALS_KEPT};
use crate::model::{ChatLine, GameWorld, GroundItem, ItemId, MobRef, NpcId, ObjectId, Player, PlayerId, WorldObject};
use crate::protocol::client_profile::ClientProfile;
use crate::protocol::outbox::Outbox;
use crate::protocol::view_generator::{ChatLine as ViewLine, PlayerUpdates, Shot, ViewGenerator, ViewNpc, ViewPlayer};
use crate::protocol::view_generators::ViewGenerators;
use fastrsc_world::map::world_area;
use std::collections::HashMap;
use std::rc::Rc;

/// `NpcId.NED_BOAT`.
const NED_BOAT: i32 = 194;
/// `ItemId.CHEESE`.
const CHEESE: i32 = 319;
/// `SceneryId.ROCK_GENERIC`.
const DEPLETED_ROCK: i32 = 98;

/// [`npc_hidden`]'s answers: not hidden; kept from the view; not added to it, kept where it holds it already.
pub const SHOWN: i32 = 0;
pub const HIDDEN: i32 = 1;
pub const NOT_ADDED: i32 = 2;

/// The flags of a packed entry.
const LOGGED_IN: i32 = 1;
const TELEPORTING: i32 = 2;
const IN_COMBAT: i32 = 4;
const MOVED: i32 = 8;
const SPRITE_CHANGED: i32 = 16;
/// Any of a bubble, a projectile, a chat line, damage or a hits update.
const UPDATES: i32 = 32;
/// Ints a packed entry takes: x, y, the flags, the sprite, the group, the appearance id, two unused.
const STRIDE_SHIFT: usize = 3;
const STRIDE: usize = 1 << STRIDE_SHIFT;

/// This viewer's scenery passes: none, the objects added since the last and the removals if any, or in full.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SceneryPlan {
    Settled,
    Since,
    Full,
}

/// The viewer as its own update reads it: nothing in the update moves it.
struct Viewer {
    id: PlayerId,
    x: i32,
    y: i32,
    index: i32,
    sprite: i32,
    group_id: i32,
    logged_in: bool,
    /// A trusted seat's view has no client to draw its overheads (U254, U255, U256); a hosted-family channel's has its
    /// custom client's, as its VIEW is that client's (D-hosted-family).
    hosted: bool,
    profile: Rc<ClientProfile>,
}

impl Viewer {
    fn of(world: &GameWorld, id: PlayerId) -> Viewer {
        let p = world.player(id);
        Viewer {
            id,
            x: p.mob.x,
            y: p.mob.y,
            index: p.index,
            sprite: p.mob.sprite,
            group_id: p.group_id,
            logged_in: p.logged_in,
            hosted: p.hosted && p.view_out.is_none(),
            profile: p.profile.clone(),
        }
    }
}

/// A region's players in last-move order, with their indices and their packed entries, as they stood when listed in
/// the current view epoch.
struct RegionPlayers {
    players: Vec<PlayerId>,
    indices: Vec<i32>,
    fields: Vec<i32>,
    epoch: i32,
}

/// A region's NPCs in last-move order, with their tiles, as they stood when listed in the current view epoch.
struct RegionNpcs {
    npcs: Vec<NpcId>,
    /// Each one's x and y.
    tiles: Vec<i32>,
    epoch: i32,
}

/// The view of every player of a world: its generators, and one viewer's lists and regions, each cleared before its
/// use and never kept past it. Game thread.
pub struct ViewUpdater {
    generators: ViewGenerators,
    passes: Passes,
    /// The outbox and the view of the player being updated, each in the place of the player's own for the passes,
    /// which read every other player of the world beside them.
    out: Outbox,
    view: Box<PlayerView>,
}

struct Passes {
    view_distance: i32,
    /// Each view keeps the players and the NPCs whose chat its updates carried ([`PlayerView::seen`]), for the hosted
    /// engine's checks. A deliberate deviation (design §2, D-hosted-engine).
    keep_heard: bool,
    /// The view in hand is a session's attached beside the player's first ([`Player::attached`]), whose update moves
    /// nothing the game reads (D-attach).
    attached_view: bool,
    npc_chats: Vec<NpcId>,
    npc_damages: Vec<NpcId>,
    npc_projectiles: Vec<NpcId>,
    /// The casters of the projectiles in hand, in their list's order (U261).
    shooters: Vec<MobRef>,
    /// The NPC lines of `npc_chats` that waited, by position: each one's place in `npc_delivered` (U256).
    npc_waited: Vec<Option<usize>>,
    npc_delivered: Vec<ChatLine>,
    /// The players' lines of `chats` that waited, by position: each one's place in `delivered` (U256).
    chat_waited: Vec<Option<usize>>,
    delivered: Vec<ChatLine>,
    /// The overheads' scratch (U254, U255, U256): a list's entries kept, its new ones by distance then position, the
    /// chat lines said now, and by index the speakers shown or still waiting in the update in hand.
    kept: Vec<bool>,
    by_distance: Vec<i64>,
    chats_now: Vec<PlayerId>,
    npc_chats_now: Vec<NpcId>,
    shown_players: Stamps,
    held_players: Stamps,
    shown_npcs: Stamps,
    held_npcs: Stamps,
    stamp: i64,
    regions: [i32; 4],
    region_count: usize,
    /// A retro view's mobs shown this tick, in order, and the indices it drops: at most a view's 255, and one past
    /// it.
    retro_players: Vec<PlayerId>,
    retro_npcs: Vec<NpcId>,
    /// A retro view's players dropped and not cleared this pass, by their known appearance ids (U81).
    retro_known: HashMap<PlayerId, i64>,
    cleared_indices: Vec<i32>,

    /// By server index, what the view's tests read of each player, as it stood when packed in the current view
    /// epoch. Nothing in the update phase changes it but content's appearance update of its own, which bumps the
    /// epoch first ([`ViewUpdater::player_appearances_now`]); the triggers the phase fires only queue their plugins'
    /// events. So a player is read once an epoch, not once a viewer. Each entry is checked against the player it was
    /// packed from: a view may still hold a player gone whose index another has taken. The last entry is scratch,
    /// for a player with no index.
    packed: Vec<i32>,
    packed_from: Vec<Option<PlayerId>>,
    packed_epoch: Vec<i32>,
    /// Under the test capability, every packed read is checked against the player's fields.
    check_packed: bool,
    region_players: Vec<Option<RegionPlayers>>,
    region_npcs: Vec<Option<RegionNpcs>>,

    /// One viewer's player updates by kind, in upstream's lists' order (GameStateUpdater.java:580-704).
    bubbles: Vec<PlayerId>,
    chats: Vec<PlayerId>,
    damages: Vec<PlayerId>,
    projectiles: Vec<Shot>,
    appearances: Vec<PlayerId>,
    first_appearances: Vec<PlayerId>,
    hp_updates: Vec<PlayerId>,
    /// Per appearance, in its order: the position of its player's entry in the view, none for the viewer's own, and
    /// the appearance id the entry knew before, to put back if it is not sent.
    appearance_slot: Vec<Option<usize>>,
    appearance_was: Vec<i64>,
    /// The generator's view of those lists, kept empty between viewers so that a viewer's are made in their room
    /// (`relend`).
    shown: Vec<PlayerInView<'static>>,
    updates: PlayerUpdates<'static>,

    scenery_plan: SceneryPlan,
    /// In a [`SceneryPlan::Since`] plan: whether any object was removed, and where each visible region's new objects
    /// start.
    scenery_removals: bool,
    scenery_from: [usize; 4],
    /// The world's object removals since the viewer's last plan: from the first, up to the second.
    removals_from: i64,
    removals_to: i64,
    /// The positions in the view's set of the objects a pass removes, ascending.
    removing: Vec<usize>,

    items_adding: Vec<ItemId>,
    objects_adding: Vec<ObjectId>,
    /// The ranks of a choice's candidates: the known first, in the set's order, then those to add, in theirs; -1 for
    /// one that goes (`choose`).
    shown_rank: Vec<i32>,
    rank_counts: Vec<i32>,
    /// Whether the last choice took a known one out.
    evicted: bool,
    /// The regions of a view's last ground items pass, with the items each had had placed in it then.
    last_regions: [i32; 4],
    last_placed: [i64; 4],
    items_tested: i64,
    /// Since the last [`ViewUpdater::scenery_counts`]: viewers settled, then passes run for a cell moved, regions,
    /// objects.
    scenery_counts: [i32; 4],
}

impl ViewUpdater {
    pub fn new(world: &GameWorld) -> ViewUpdater {
        ViewUpdater {
            generators: ViewGenerators::new(world.config.bank.want_bank_notes),
            passes: Passes {
                view_distance: world.config.client.view_distance,
                keep_heard: false,
                attached_view: false,
                npc_chats: Vec::new(),
                npc_damages: Vec::new(),
                npc_projectiles: Vec::new(),
                shooters: Vec::new(),
                npc_waited: Vec::new(),
                npc_delivered: Vec::new(),
                chat_waited: Vec::new(),
                delivered: Vec::new(),
                kept: Vec::new(),
                by_distance: Vec::new(),
                chats_now: Vec::new(),
                npc_chats_now: Vec::new(),
                shown_players: Stamps::default(),
                held_players: Stamps::default(),
                shown_npcs: Stamps::default(),
                held_npcs: Stamps::default(),
                stamp: 0,
                regions: [0; 4],
                region_count: 0,
                retro_players: Vec::new(),
                retro_npcs: Vec::new(),
                retro_known: HashMap::new(),
                cleared_indices: Vec::new(),
                packed: vec![0; 65 << STRIDE_SHIFT],
                packed_from: vec![None; 64],
                packed_epoch: vec![0; 64],
                check_packed: false,
                region_players: (0..world_area::REGIONS).map(|_| None).collect(),
                region_npcs: (0..world_area::REGIONS).map(|_| None).collect(),
                bubbles: Vec::new(),
                chats: Vec::new(),
                damages: Vec::new(),
                projectiles: Vec::new(),
                appearances: Vec::new(),
                first_appearances: Vec::new(),
                hp_updates: Vec::new(),
                appearance_slot: Vec::new(),
                appearance_was: Vec::new(),
                shown: Vec::new(),
                updates: PlayerUpdates::new(),
                scenery_plan: SceneryPlan::Settled,
                scenery_removals: false,
                scenery_from: [0; 4],
                removals_from: 0,
                removals_to: 0,
                removing: Vec::new(),
                items_adding: Vec::new(),
                objects_adding: Vec::new(),
                shown_rank: Vec::new(),
                rank_counts: Vec::new(),
                evicted: false,
                last_regions: [0; 4],
                last_placed: [0; 4],
                items_tested: 0,
                scenery_counts: [0; 4],
            },
            out: Outbox::new(),
            view: PlayerView::new(),
        }
    }

    /// Before a run of [`ViewUpdater::send_update_packets`] calls with no game logic between them but what bumps the
    /// epoch itself: whatever a generator encoded before may be stale.
    pub fn start_updates(&mut self, world: &mut GameWorld) {
        world.view_epoch += 1;
    }

    /// The view's own reads of each player are checked against its fields (the test capability).
    pub fn check_packed(&mut self, check: bool) {
        self.passes.check_packed = check;
    }

    /// The ground items the add passes have tested since the last call, and zero again.
    pub fn items_tested(&mut self) -> i64 {
        std::mem::take(&mut self.passes.items_tested)
    }

    /// The scenery passes' counts since the last call, and zero again.
    pub fn scenery_counts(&mut self) -> [i32; 4] {
        std::mem::take(&mut self.passes.scenery_counts)
    }

    /// Each view keeps the players and the NPCs whose chat its updates carried ([`PlayerView::seen`]), for the hosted
    /// engine's checks. A deliberate deviation (design §2, D-hosted-engine).
    pub fn keep_heard(&mut self, keep: bool) {
        self.passes.keep_heard = keep;
    }

    /// `sendUpdatePackets`' view (GameStateUpdater.java:63-87): for a 233 to 235 client changing its appearance, the
    /// keepalive alone (:64-65). Then each session attached beside the first its own view, as a socket player's.
    pub fn send_update_packets(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        let player = world.player(p);
        let profile = player.profile.clone();
        if player.hosted {
            // A hosted bot is sent no view: a deliberate deviation (design §2, D-hosted-engine). Its view moves as a
            // socket's where content reads it, its NPCs (the cannon's targets) and its zone (the zone change); the rest
            // its engine makes from the world's feed. One whose views are checked keeps the whole, what it writes dropped.
            if player.view_npcs_only {
                region_load(world, p)?;
                self.lent(world, p, None, &profile, |passes, world, me, o, v, _| {
                    passes.update_npcs(world, me, o, v, &mut NoView)
                })?;
            } else if player.view_out.is_some() {
                // The region load's plugin writes to the player's own outbox, as `update` has it.
                region_load(world, p)?;
                self.hosted_view(world, p, &profile, |passes, world, me, o, v, g| passes.update(world, me, o, v, g))?;
            } else {
                let mark = player.out.mark()?;
                self.update(world, p, &profile)?;
                world.player_mut(p).out.roll_back(mark)?;
            }
        } else if profile.appearance_keepalive && player.changing_appearance {
            self.generators.of(&profile).appearance_keepalive(&mut world.player_mut(p).out);
        } else {
            self.update(world, p, &profile)?;
        }
        if !world.player(p).attached.is_empty() {
            self.attached_updates(world, p, &profile)?;
        }
        Ok(())
    }

    fn update(&mut self, world: &mut GameWorld, p: PlayerId, profile: &ClientProfile) -> Result<(), Fault> {
        // The region load, which opens `updatePlayers` (GameStateUpdater.java:289-303), while the player's outbox is
        // still its own: the plugin it fires may write to it.
        region_load(world, p)?;
        self.lent(world, p, None, profile, |passes, world, me, o, v, g| passes.update(world, me, o, v, g))
    }

    /// The view of each session attached beside the first that has one, as a socket player's: written to that session
    /// alone, its zone change and the chat it heard read by no one. A deliberate deviation (design §2, D-attach).
    fn attached_updates(&mut self, world: &mut GameWorld, p: PlayerId, profile: &ClientProfile) -> Result<(), Fault> {
        for i in 0..world.player(p).attached.len() {
            let player = world.player(p);
            if player.attached[i].view.is_none() {
                continue;
            }
            if profile.appearance_keepalive && player.changing_appearance {
                self.generators.of(profile).appearance_keepalive(&mut world.player_mut(p).attached[i].out);
            } else {
                self.lent(world, p, Some(i), profile, |passes, world, me, o, v, g| {
                    // An attached session's view changes no zone the game reads (D-attach).
                    zone(me.x, me.y, &mut v.midpoint);
                    passes.update(world, me, o, v, g)
                })?;
            }
        }
        Ok(())
    }

    /// `run` for each session attached beside the first that has a view, its outbox and view the update's.
    fn each_attached(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        profile: &ClientProfile,
        mut run: impl FnMut(
            &mut Passes,
            &mut GameWorld,
            &Viewer,
            &mut Outbox,
            &mut PlayerView,
            &mut dyn ViewGenerator,
        ) -> Result<(), Fault>,
    ) -> Result<(), Fault> {
        for i in 0..world.player(p).attached.len() {
            if world.player(p).attached[i].view.is_some() {
                self.lent(world, p, Some(i), profile, &mut run)?;
            }
        }
        Ok(())
    }

    /// `updatePlayerAppearances(player)` on its own, as content calls it mid-tick (Admins.java:2236-2243): the update
    /// flags as they stand now. What a generator encoded before for this epoch may be stale, so the epoch moves
    /// first.
    pub fn player_appearances_now(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        world.view_epoch += 1;
        let player = world.player(p);
        let profile = player.profile.clone();
        if player.view_out.is_some() {
            self.hosted_view(world, p, &profile, |passes, world, me, o, v, g| {
                passes.update_player_appearances(world, me, o, v, g)
            })?;
        } else if !player.view_npcs_only {
            let mark = if player.hosted { Some(player.out.mark()?) } else { None };
            self.lent(world, p, None, &profile, |passes, world, me, o, v, g| {
                passes.update_player_appearances(world, me, o, v, g)
            })?;
            // A hosted bot's view moves as a socket's, what it writes dropped (D-hosted-engine).
            if let Some(mark) = mark {
                world.player_mut(p).out.roll_back(mark)?;
            }
        }
        if !world.player(p).attached.is_empty() {
            self.each_attached(world, p, &profile, |passes, world, me, o, v, g| {
                passes.update_player_appearances(world, me, o, v, g)
            })?;
        }
        Ok(())
    }

    /// `updateNpcAppearances(player)` on its own, as content calls it mid-tick (Admins.java:2571-2576).
    pub fn npc_appearances_now(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        world.view_epoch += 1;
        let player = world.player(p);
        let profile = player.profile.clone();
        if player.view_out.is_some() {
            self.hosted_view(world, p, &profile, |passes, world, me, o, v, g| {
                passes.update_npc_appearances(world, me, o, v, g)
            })?;
        } else if !player.view_npcs_only {
            let mark = if player.hosted { Some(player.out.mark()?) } else { None };
            self.lent(world, p, None, &profile, |passes, world, me, o, v, g| {
                passes.update_npc_appearances(world, me, o, v, g)
            })?;
            if let Some(mark) = mark {
                world.player_mut(p).out.roll_back(mark)?;
            }
        }
        if !world.player(p).attached.is_empty() {
            self.each_attached(world, p, &profile, |passes, world, me, o, v, g| {
                passes.update_npc_appearances(world, me, o, v, g)
            })?;
        }
        Ok(())
    }

    /// A hosted-family channel's view update: `run` writes its custom client's frames into the player's view outbox,
    /// which then go to the seat as VIEW records (D-hosted-family).
    fn hosted_view(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        profile: &ClientProfile,
        run: impl FnOnce(
            &mut Passes,
            &mut GameWorld,
            &Viewer,
            &mut Outbox,
            &mut PlayerView,
            &mut dyn ViewGenerator,
        ) -> Result<(), Fault>,
    ) -> Result<(), Fault> {
        let player = world.player_mut(p);
        let Some(mut view_out) = player.view_out.take() else {
            return Err(Fault::illegal_state("a hosted-family view without its outbox"));
        };
        std::mem::swap(&mut player.out, &mut view_out);
        let result = self.lent(world, p, None, profile, run);
        let player = world.player_mut(p);
        std::mem::swap(&mut player.out, &mut view_out);
        let frames = view_out.take();
        player.view_out = Some(view_out);
        result?;
        let (interests, index) = (player.out.hosted_interests(), player.index);
        let notes = world.config.bank.want_bank_notes;
        crate::protocol::hosted_view::write(&frames, &mut world.player_mut(p).out, interests, index, notes)
    }

    /// `run` with the outbox and the view the update writes and keeps in hand beside the world, and the player's
    /// profile's generator: `p`'s own, or with `seat` those of the session attached at `seat` beside its first
    /// ([`Player::attached`]). They are their owner's again after it, whatever it returned.
    fn lent(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        seat: Option<usize>,
        profile: &ClientProfile,
        run: impl FnOnce(
            &mut Passes,
            &mut GameWorld,
            &Viewer,
            &mut Outbox,
            &mut PlayerView,
            &mut dyn ViewGenerator,
        ) -> Result<(), Fault>,
    ) -> Result<(), Fault> {
        let me = Viewer::of(world, p);
        swap_lent(world.player_mut(p), seat, &mut self.out, &mut self.view)?;
        self.passes.attached_view = seat.is_some();
        let g = self.generators.of(profile);
        let result = run(&mut self.passes, world, &me, &mut self.out, &mut self.view, g);
        self.passes.attached_view = false;
        swap_lent(world.player_mut(p), seat, &mut self.out, &mut self.view)?;
        result
    }
}

/// The outbox and the view of `p`, or of its session attached at `seat`, swapped with `out` and `view`.
fn swap_lent(p: &mut Player, seat: Option<usize>, out: &mut Outbox, view: &mut Box<PlayerView>) -> Result<(), Fault> {
    match seat {
        None => {
            std::mem::swap(&mut p.out, out);
            std::mem::swap(&mut p.view, view);
        }
        Some(i) => {
            let a = &mut p.attached[i];
            let Some(seat_view) = a.view.as_mut() else {
                return Err(Fault::illegal_state("an attached session's view lent where it has none"));
            };
            std::mem::swap(&mut a.out, out);
            std::mem::swap(seat_view, view);
        }
    }
    Ok(())
}

/// A view written nowhere: a hosted bot's NPCs kept, of which nothing is sent.
struct NoView;

impl ViewGenerator for NoView {
    fn appearance_keepalive(&mut self, _o: &mut Outbox) {}

    fn players_begin(&mut self, _o: &mut Outbox, _x: i32, _y: i32, _sprite: i32, _known: i32) {}

    fn player_added(
        &mut self,
        _o: &mut Outbox,
        _viewer: &dyn ViewPlayer,
        _index: i32,
        _dx: i32,
        _dy: i32,
        _sprite: i32,
    ) {
    }

    fn npcs_begin(&mut self, _o: &mut Outbox, _known: i32) {}

    fn npc_added(&mut self, _o: &mut Outbox, _index: i32, _dx: i32, _dy: i32, _sprite: i32, _id: i32) {}

    fn kept(&mut self, _o: &mut Outbox) {}

    fn moved(&mut self, _o: &mut Outbox, _sprite: i32) {}

    fn turned(&mut self, _o: &mut Outbox, _sprite: i32) {}

    fn removed(&mut self, _o: &mut Outbox) {}

    fn mobs_end(&mut self, _o: &mut Outbox) {}

    fn player_updates<'a>(
        &mut self,
        _o: &mut Outbox,
        _viewer: &dyn ViewPlayer,
        _u: &mut PlayerUpdates<'a>,
        _epoch: i32,
    ) -> Result<(), Fault> {
        Ok(())
    }

    fn npc_updates(
        &mut self,
        _o: &mut Outbox,
        _viewer: &dyn ViewPlayer,
        _chats: &[&dyn ViewNpc],
        _waited: &[Option<ViewLine<'_>>],
        _damaged: &[&dyn ViewNpc],
        _projectiles: &[&dyn ViewNpc],
        _epoch: i32,
    ) -> Result<(), Fault> {
        Ok(())
    }

    fn scenery_begin(&mut self, _o: &mut Outbox) {}

    fn scenery_added(&mut self, _o: &mut Outbox, _id: i32, _dx: i32, _dy: i32, _direction: i32) {}

    fn scenery_removed(&mut self, _o: &mut Outbox, _dx: i32, _dy: i32, _direction: i32) {}

    fn boundaries_begin(&mut self, _o: &mut Outbox) {}

    fn boundary_added(&mut self, _o: &mut Outbox, _id: i32, _dx: i32, _dy: i32, _direction: i32) {}

    fn boundary_removed(&mut self, _o: &mut Outbox, _dx: i32, _dy: i32, _direction: i32) -> bool {
        false
    }

    fn items_begin(&mut self, _o: &mut Outbox) {}

    fn item_added(&mut self, _o: &mut Outbox, _id: i32, _dx: i32, _dy: i32, _noted: bool) {}

    fn item_removed(&mut self, _o: &mut Outbox, _id: i32, _dx: i32, _dy: i32, _noted: bool) {}

    fn item_out_of_range(&mut self, _o: &mut Outbox, _id: i32, _dx: i32, _dy: i32, _noted: bool) {}

    fn handler_end(&mut self, _o: &mut Outbox, _changed: bool) {}

    fn clears_begin(&mut self, _o: &mut Outbox) {}

    fn clear(&mut self, _o: &mut Outbox, _dx: i32, _dy: i32) {}

    fn clears_end(&mut self, _o: &mut Outbox) {}
}

/// The head of `updatePlayers` (GameStateUpdater.java:289-303): the region the client loads around, set anew once the
/// player is 32 tiles from it on either axis, the zone's change with it.
fn region_load(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player_mut(p);
    if zone(player.mob.x, player.mob.y, &mut player.view.midpoint) {
        change_zone(world, p)?;
    }
    Ok(())
}

/// The view's midpoint, `midpoint`, for a player at (`x`, `y`) (GameStateUpdater.java:292-301): set anew once the player
/// is 32 tiles from it on either axis, or where there is none; whether the zone changes, which it does past it.
fn zone(x: i32, y: i32, midpoint: &mut Option<[i32; 2]>) -> bool {
    match *midpoint {
        Some(mid) => {
            // `Player.inBounds`.
            let within = x >= mid[0] - 32 && x <= mid[0] + 32 && y >= mid[1] - 32 && y <= mid[1] + 32;
            if !within {
                *midpoint = Some(set_next_region_load(x, y));
            }
            !within
        }
        None => {
            *midpoint = Some(set_next_region_load(x, y));
            false
        }
    }
}

/// `Player.setNextRegionLoad` (Player.java:653-667): the midpoint for a player at (`x`, `y`).
fn set_next_region_load(x: i32, y: i32) -> [i32; 2] {
    let lx = x + 2304;
    let ly = y + 1776;
    let sx = (lx + 24) / 48;
    let sy = (ly + 24) / 48;
    [sx * 48 - 2304, sy * 48 - 1776]
}

/// `Player.changeZone` (Player.java:1974-1979): the wine fermentation's plugin, on the retro wine worlds.
fn change_zone(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let restrict = world.config.game.restrict_item_id;
    if world.config.retro.fermented_wine || (0..CHEESE).contains(&restrict) {
        world.dispatch(&Trigger { kind: TriggerKind::WineFerment, player: p, data: &[] })?;
    }
    Ok(())
}

/// What the view's tests read of `p`, a packed entry.
fn entry(p: &Player) -> [i32; STRIDE] {
    let m = &p.mob;
    let updates = p.action_bubble >= 0
        || m.projectile.is_some()
        || m.chat.is_some()
        || m.damage_update != NO_DAMAGE
        || p.hp_update >= 0;
    let flags = if p.logged_in { LOGGED_IN } else { 0 }
        | if m.teleporting { TELEPORTING } else { 0 }
        | if m.in_combat() { IN_COMBAT } else { 0 }
        | if m.has_moved { MOVED } else { 0 }
        | if m.sprite_changed { SPRITE_CHANGED } else { 0 }
        | if updates { UPDATES } else { 0 };
    [m.x, m.y, flags, m.sprite, p.group_id, p.appearance_id, 0, 0]
}

/// [`invisible_to`] for `p`, whose group is `group`, and a player viewer.
fn invisible_to_viewer(world: &GameWorld, p: PlayerId, group: i32, me: &Viewer) -> bool {
    group < me.group_id && world.player(p).cache_bool("invisible", false)
}

/// Whether `viewer` is shown `speaker`'s chat line by the privacy test (GameStateUpdater.java:646-650): `(friend &&
/// !blockAll || !friend && blockNone) && !ignoring`, or either is a moderator, or the line has a recipient. Every
/// term is pure, so they are taken cheapest first, and the friend and ignore lists only when the outcome turns on
/// them: with every line blocked the first clause is false, with none it is `!ignoring`. The speaker's hash is read
/// only for a friend list that is not empty.
pub fn chat_shown(viewer: &Player, speaker: &Player, block_all: bool, block_none: bool) -> bool {
    if viewer.is_mod() || speaker.is_mod() || speaker.mob.chat.as_ref().is_some_and(|c| c.recipient.is_some()) {
        return true;
    }
    if block_all {
        return false;
    }
    if !block_none && (viewer.friends.is_empty() || !viewer.friends.contains_key(&speaker.username_hash)) {
        return false;
    }
    !viewer.ignores.contains(speaker.username_hash)
}

/// Whether `profile`'s client has the id `w` is sent by, scenery's or a boundary's.
fn shows(profile: &ClientProfile, w: &WorldObject) -> bool {
    if w.r#type() == 0 { profile.has_scenery(retro_rock(profile, w)) } else { profile.has_boundary(w.id()) }
}

/// `retroRockConverter` (GameStateUpdater.java:1110-1122): before 157 a depleted rock shows as the rock it was.
pub fn retro_rock(profile: &ClientProfile, w: &WorldObject) -> i32 {
    if w.id() == DEPLETED_ROCK && w.perm_id != DEPLETED_ROCK && !profile.depleted_rock_scenery {
        return w.perm_id;
    }
    w.id()
}

/// Whether an NPC of `id` may be hidden from some players ([`npc_hidden`]).
pub fn may_hide(id: i32) -> bool {
    id == NED_BOAT || id == BIGGUM_NPC || id == ASH
}

/// Whether `n` is kept from `p`'s view though in range ([`Passes::update_npcs`]): [`HIDDEN`] invisible to it, or
/// [`NOT_ADDED`] the Ned boat it has not hired, which is not added; else [`SHOWN`]. For the hosted engine's seats,
/// whose view the engine makes itself.
pub fn npc_hidden(world: &GameWorld, n: NpcId, p: PlayerId) -> i32 {
    if npc_invisible_to(world, n, p) {
        return HIDDEN;
    }
    if world.npc(n).id == NED_BOAT && !world.player(p).cache.contains_key("ned_hired") { NOT_ADDED } else { SHOWN }
}

/// Whether an item of id `id` is only ever its owner's to see: a members' one on a free world, or untradable.
pub fn item_owner_only(world: &GameWorld, id: i32) -> Result<bool, Fault> {
    let Some(def) = world.image.definitions.item(id) else {
        return Err(Fault::index_out_of_bounds(format!("no item {id}")));
    };
    Ok(def.is_members_only && !world.config.game.member_world || def.is_untradable)
}

/// `GroundItem.isInvisibleTo` (GroundItem.java:147-166).
pub fn item_invisible_to(world: &GameWorld, g: &GroundItem, p: Option<&Player>) -> Result<bool, Fault> {
    Ok(world.game_time() < item_visible_from(world, g, p)?)
}

/// When `g` turns visible to `p` under `GroundItem.isInvisibleTo` (GroundItem.java:147-166): the game time from which
/// it is, `i64::MIN` for always and `i64::MAX` for never. Only the owner's time runs out; nothing else in the test
/// moves with time. With no `p`, to every player: an item no one owns at once, an owned one when its time runs out,
/// the tests of a particular player passed over.
pub fn item_visible_from(world: &GameWorld, g: &GroundItem, p: Option<&Player>) -> Result<i64, Fault> {
    let own = match p {
        None => g.owner == 0,
        Some(p) => g.belongs_to(world, p),
    };
    if own {
        return Ok(i64::MIN);
    }
    if item_owner_only(world, g.id)? {
        return Ok(i64::MAX);
    }
    if let Some(p) = p {
        if g.killer_hash == p.username_hash {
            return Ok(i64::MIN);
        }
        if g.id > p.profile.max_item_id {
            return Ok(i64::MAX);
        }
        // A pile a player's death to an NPC left: an iron man sees it, though it is not his to take.
        if p.iron_man != 0 && g.killed_by_mob != -1 {
            return Ok(i64::MIN);
        }
    }
    // 64 s at the authentic tick, as many ticks on any other (reference GroundItem.java:164-167): invisible while
    // now - spawned <= 64 s.
    Ok(g.spawned_time + world.scaled_game_ms(64000) + 1)
}

/// `sendClearLocations` (GameStateUpdater.java:1260-1273): each as an offset from where the player stands now.
fn send_clear_locations(me: &Viewer, o: &mut Outbox, v: &mut PlayerView, g: &mut dyn ViewGenerator) {
    if v.to_clear.is_empty() {
        return;
    }
    g.clears_begin(o);
    for t in v.to_clear.as_chunks::<2>().0 {
        let at = o.position();
        g.clear(o, t[0] - me.x, t[1] - me.y);
        o.entry(at, me.profile.max_packet_length);
    }
    v.cleared();
    g.clears_end(o);
}

/// The first of a region's items from `lo` to `hi`, in the order of placing, placed after `time`, by their spawn
/// `times`.
fn placed_after(times: &[i64], mut lo: usize, mut hi: usize, time: i64) -> usize {
    while lo < hi {
        let mid = (lo + hi) >> 1;
        if times[mid] > time {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

/// What one viewer's ground item add pass tests every item against.
struct ItemsPass<'a> {
    world: &'a GameWorld,
    player: &'a Player,
    known: &'a LocalSet<ItemId>,
    check_packed: bool,
    view_distance: i32,
    now: i64,
    /// At least 0: the last pass had this pass's regions, iron man mode and profile, and no shared loot then or now;
    /// the region had had that many items placed in it then.
    listed_before: i64,
    /// That pass ran at `known_at` from the cell of (`known_x`, `known_y`).
    known_x: i32,
    known_y: i32,
    known_at: i64,
    /// The pass is in place for a view that held items back (design §2, U257): an item it takes to be known may be
    /// one held back.
    held: bool,
}

impl ItemsPass<'_> {
    /// Into `out`, the items of `items` from `from` to `to` that the add pass adds for the viewer, in their order;
    /// returns the soonest, not after `until`, that one passed over turns visible.
    ///
    /// Every pass leaves the view knowing exactly the items in grid range of its cell, not removed and visible at
    /// its time: the removals take every other, the adds take each of them, and only an owner's time makes an item
    /// visible, which none takes back. So an item this pass tests is known exactly when it was placed before that
    /// pass, lies in the grid range of that cell and was visible at that time, and the set is not looked in. With
    /// `known_old` every item tested was placed then and turned visible to it by then if ever, so one in the grid
    /// range of that cell is known or never shows, and is passed over unread.
    #[allow(clippy::too_many_arguments)]
    fn items_to_add(
        &self,
        items: &[ItemId],
        cells: &[i64],
        from: usize,
        to: usize,
        mut until: i64,
        out: &mut Vec<ItemId>,
        known_old: bool,
    ) -> Result<i64, Fault> {
        let px = self.player.mob.x >> 3;
        let py = self.player.mob.y >> 3;
        let kx = self.known_x >> 3;
        let ky = self.known_y >> 3;
        let r = self.view_distance;
        for i in from..to {
            // Both grid tests of the item's tile and the viewer's, read from its cell.
            let cell = cells[i];
            if self.check_packed {
                let gi = self.world.ground.get(items[i]);
                if cell != regions::item_cell(gi.x, gi.y) {
                    return Err(Fault::illegal_state(format!("ground item {i} of its region has the cell of another")));
                }
            }
            let dx = (cell >> 32) as i32 - px;
            let dy = cell as i32 - py;
            if dx > r || dx < -r || dy > r || dy < -r {
                continue;
            }
            if known_old {
                let kdx = (cell >> 32) as i32 - kx;
                let kdy = cell as i32 - ky;
                if kdx <= r && kdx >= -r && kdy <= r && kdy >= -r {
                    continue;
                }
            }
            let gi = self.world.ground.get(items[i]);
            if gi.removed {
                continue;
            }
            // One the client has no id for is never shown, its owner's too: a deliberate deviation (design §2, U260).
            let visible_from = if self.player.profile.has_item(gi.id) {
                item_visible_from(self.world, gi, Some(self.player))?
            } else {
                i64::MAX
            };
            if self.now < visible_from {
                if visible_from != i64::MAX {
                    until = until.min(visible_from);
                }
                continue;
            }
            let known = if self.listed_before < 0 {
                self.known.contains(items[i])
            } else {
                let known = gi.placed < self.listed_before
                    && within_grid(gi.x, gi.y, self.known_x, self.known_y, self.view_distance)
                    && self.known_at >= visible_from;
                let contained = self.known.contains(items[i]);
                if self.check_packed && if self.held { !known && contained } else { known != contained } {
                    return Err(Fault::illegal_state(format!(
                        "{}'s view {} the item {} at {},{}, placed {} of {}, from the cell of {},{} at {}, visible from {}",
                        self.player.username,
                        if known { "is taken to know" } else { "is taken not to know" },
                        gi.id,
                        gi.x,
                        gi.y,
                        gi.placed,
                        self.listed_before,
                        self.known_x,
                        self.known_y,
                        self.known_at,
                        visible_from
                    )));
                }
                known
            };
            if known {
                continue;
            }
            out.push(items[i]);
        }
        Ok(until)
    }
}

impl Passes {
    /// The view's passes after its region load (`update`, GameStateUpdater.java:63-87).
    fn update(
        &mut self,
        world: &mut GameWorld,
        me: &Viewer,
        o: &mut Outbox,
        v: &mut PlayerView,
        g: &mut dyn ViewGenerator,
    ) -> Result<(), Fault> {
        self.update_players(world, me, o, v, g)?;
        self.update_player_appearances(world, me, o, v, g)?;
        self.update_npcs(world, me, o, v, g)?;
        self.update_npc_appearances(world, me, o, v, g)?;
        self.plan_scenery(world, me, v);
        self.update_game_objects(world, me, o, v, g)?;
        self.update_wall_objects(world, me, o, v, g)?;
        self.update_ground_items(world, me, o, v, g)?;
        send_clear_locations(me, o, v, g);
        Ok(())
    }

    /// Whether the view in hand keeps what `p`, its viewer, heard: not an attached session's.
    fn keeps_heard(&self, p: &Player) -> bool {
        !self.attached_view && (self.keep_heard || p.view_checked)
    }

    /// [`visible_regions`] around (`x`, `y`) into `regions`.
    fn load_regions(&mut self, x: i32, y: i32) {
        self.region_count = visible_regions(self.view_distance, x, y, &mut self.regions);
    }

    /// `Mob.withinRange(Entity)`: within `VIEW_DISTANCE * 8 - 1` (Mob.java:367-372).
    fn mob_in_range(&self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        within_range(x1, y1, x2, y2, self.view_distance * 8 - 1)
    }

    /// `Point.withinGridRange`: the 8-tile cells within the view distance (Point.java:219-225).
    fn within_grid(&self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        within_grid(x1, y1, x2, y2, self.view_distance)
    }

    /// `Mob.withinAuthenticRangeAdditionally` (Mob.java:377-385) for a mob at (`x`, `y`): an authentic client takes
    /// mobs within 15 tiles only, its offsets being 5 bits, unless the view distance is 2 or less.
    fn within_authentic_range(&self, x: i32, y: i32, me: &Viewer) -> bool {
        let radius = me.profile.max_view_radius;
        radius < 0 || self.view_distance <= 2 || within_range(x, y, me.x, me.y, radius)
    }

    // ---- players (GameStateUpdater.java:289-458) ----

    fn update_players(
        &mut self,
        world: &mut GameWorld,
        me: &Viewer,
        o: &mut Outbox,
        v: &mut PlayerView,
        g: &mut dyn ViewGenerator,
    ) -> Result<(), Fault> {
        if me.profile.retro_view {
            return self.update_players_retro(world, me, o, v, g);
        }
        g.players_begin(o, me.x, me.y, me.sprite, v.players.size() as i32);
        if me.logged_in {
            let local = &mut v.players;
            for i in 0..local.size() {
                let other = local.get(i).ok_or_else(Fault::null_pointer)?;
                let k = local.index_at(i);
                let b = self.pack(world, other, k)?;
                let pk = &self.packed;
                let (ox, oy, f, sprite, group) = (pk[b], pk[b + 1], pk[b + 2], pk[b + 3], pk[b + 4]);
                if !self.within_authentic_range(ox, oy, me)
                    || !self.mob_in_range(me.x, me.y, ox, oy)
                    || (f & LOGGED_IN) == 0
                    || k < 0
                    || (f & TELEPORTING) != 0
                    || invisible_to_viewer(world, other, group, me)
                    || (f & IN_COMBAT) != 0
                    || (f & MOVED) != 0
                {
                    g.removed(o);
                    local.drop(i);
                    world.release_player(other);
                } else if (f & (MOVED | SPRITE_CHANGED)) == 0 {
                    g.kept(o);
                } else if (f & SPRITE_CHANGED) != 0 {
                    g.turned(o, sprite);
                }
            }
            local.compact();
            // playersInView's regions and order, without its list: its range test is mobInRange's, which the loop
            // repeats.
            self.load_regions(me.x, me.y);
            'adding: for r in 0..self.region_count {
                let region = self.regions[r] as usize;
                self.list_region_players(world, region)?;
                let size = self.region_players[region].as_ref().map_or(0, |l| l.players.len());
                for j in 0..size {
                    let listed = self.region_players[region].as_ref().expect("listed above");
                    let b = j << STRIDE_SHIFT;
                    let (ox, oy) = (listed.fields[b], listed.fields[b + 1]);
                    if !self.mob_in_range(ox, oy, me.x, me.y) {
                        continue;
                    }
                    let other = listed.players[j];
                    let k = listed.indices[j];
                    let (f, sprite, group) = (listed.fields[b + 2], listed.fields[b + 3], listed.fields[b + 4]);
                    if v.players.contains(other, k)
                        || other == me.id
                        || !self.within_authentic_range(ox, oy, me)
                        || (f & LOGGED_IN) == 0
                        || k < 0
                        || invisible_to_viewer(world, other, group, me)
                        || ((f & TELEPORTING) != 0 && (f & IN_COMBAT) == 0)
                    {
                        continue;
                    }
                    // A deliberate deviation (design §2, U45): the view holds at most the client's own count, 251 for
                    // an authentic client as Jagex's server held it.
                    if v.players.size() as i32 >= me.profile.max_players_in_view {
                        break 'adding;
                    }
                    // Deliberate deviations (design §2, U254, U255, U256): one whose held overheads find no room stays out.
                    if !me.hosted
                        && v.overheads.holds_player(k)
                        && !v.overheads.may_add_player(
                            k,
                            fights(world, me.id, MobRef::Player(other)),
                            &overheads::all_slots(&me.profile),
                        )
                    {
                        continue;
                    }
                    g.player_added(o, &PlayerInView { world, id: me.id }, k, ox - me.x, oy - me.y, sprite);
                    v.players.add(other, k, || world.player(other).username.clone())?;
                    world.hold_player(other);
                }
            }
        }
        g.mobs_end(o);
        Ok(())
    }

    /// The offset in `packed` of `p`'s entry, whose index is `k`; packed first if it is not this epoch's.
    fn pack(&mut self, world: &GameWorld, p: PlayerId, k: i32) -> Result<usize, Fault> {
        if k < 0 {
            let scratch = self.packed_from.len() << STRIDE_SHIFT;
            self.packed[scratch..scratch + STRIDE].copy_from_slice(&entry(world.player(p)));
            return Ok(scratch);
        }
        let k = k as usize;
        if k >= self.packed_from.len() {
            let n = (self.packed_from.len() * 2).max(k + 1);
            self.packed.resize((n + 1) << STRIDE_SHIFT, 0);
            self.packed_from.resize(n, None);
            self.packed_epoch.resize(n, 0);
        }
        let b = k << STRIDE_SHIFT;
        if self.packed_from[k] != Some(p) || self.packed_epoch[k] != world.view_epoch {
            self.packed[b..b + STRIDE].copy_from_slice(&entry(world.player(p)));
            self.packed_from[k] = Some(p);
            self.packed_epoch[k] = world.view_epoch;
        } else if self.check_packed {
            let now = entry(world.player(p));
            let was = &self.packed[b..b + STRIDE];
            if now != was {
                return Err(Fault::illegal_state(format!(
                    "{} changed within view epoch {}: packed {was:?}, now {now:?}",
                    world.player(p).username,
                    world.view_epoch
                )));
            }
        }
        Ok(b)
    }

    /// The region's players, listed once an epoch: the update phase moves no player. Each one listed is packed too,
    /// and its entry kept with it, which a later [`Passes::pack`] of it gives again within the epoch.
    fn list_region_players(&mut self, world: &GameWorld, region: usize) -> Result<(), Fault> {
        let e = world.view_epoch;
        let mut listed = self.region_players[region].take().unwrap_or(RegionPlayers {
            players: Vec::new(),
            indices: Vec::new(),
            fields: Vec::new(),
            epoch: -1,
        });
        if listed.epoch == e && !self.check_packed {
            self.region_players[region] = Some(listed);
            return Ok(());
        }
        let same = listed.epoch == e;
        let changed = |name: &str, what: &str| {
            Fault::illegal_state(format!("region {region} changed within view epoch {e} at {name}{what}"))
        };
        let mut n = 0;
        let mut at = world.regions.first_player(region as i32);
        while let Some(id) = at {
            let q = world.player(id);
            if same && (n >= listed.players.len() || listed.players[n] != id || listed.indices[n] != q.index) {
                return Err(changed(&q.username, ""));
            }
            let b = self.pack(world, id, q.index)?;
            let fields = &self.packed[b..b + STRIDE];
            if same && fields != &listed.fields[n << STRIDE_SHIFT..(n + 1) << STRIDE_SHIFT] {
                return Err(changed(&q.username, "'s entry"));
            }
            if !same {
                if n == 0 {
                    listed.players.clear();
                    listed.indices.clear();
                    listed.fields.clear();
                }
                listed.players.push(id);
                listed.indices.push(q.index);
                listed.fields.extend_from_slice(fields);
            }
            n += 1;
            at = q.region_next;
        }
        if same && n != listed.players.len() {
            return Err(Fault::illegal_state(format!(
                "region {region} changed within view epoch {e}: {} then {n}",
                listed.players.len()
            )));
        }
        if n == 0 {
            listed.players.clear();
            listed.indices.clear();
            listed.fields.clear();
        }
        listed.epoch = e;
        self.region_players[region] = Some(listed);
        Ok(())
    }

    /// `updatePlayers`' branch for 38 to 40 (GameStateUpdater.java:306-382). Every player shown is sent whole each
    /// tick, and a known one that moved, fought, teleported or is logging out leaves the view (:320-328), to be
    /// shown anew by the adding loop the same tick unless it is out of reach. Each one dropped is cleared by its
    /// index, but one that fights or moved within range (:323-326), in a packet before the positions (:454-457). The
    /// viewer's own entry (:335-339, :363-367) never comes: the view never holds its own player.
    ///
    /// One dropped but not cleared and shown anew in the same pass keeps its known appearance, a
    /// deliberate deviation (design §2, U81), so the appearance of a player who moves is not sent again every tick.
    /// The 38 client keeps such a player by its index (mudclient38-deob mudclient.java:2042-2064).
    fn update_players_retro(
        &mut self,
        world: &mut GameWorld,
        me: &Viewer,
        o: &mut Outbox,
        v: &mut PlayerView,
        g: &mut dyn ViewGenerator,
    ) -> Result<(), Fault> {
        self.retro_players.clear();
        self.retro_known.clear();
        self.cleared_indices.clear();
        let observer = MobRef::Player(me.id);
        if me.logged_in {
            let local = &mut v.players;
            for i in 0..local.size() {
                let other = local.get(i).ok_or_else(Fault::null_pointer)?;
                let q = world.player(other);
                let in_range = self.within_authentic_range(q.mob.x, q.mob.y, me)
                    && self.mob_in_range(me.x, me.y, q.mob.x, q.mob.y);
                if !in_range
                    || !q.logged_in
                    || q.index < 0
                    || q.mob.teleporting
                    || invisible_to(world, other, observer)
                    || q.mob.in_combat()
                    || q.mob.has_moved
                    || q.unregistering
                {
                    if (!q.mob.has_moved || !in_range) && !q.mob.in_combat() {
                        self.cleared_indices.push(q.index);
                    } else {
                        self.retro_known.insert(other, local.known_at(i));
                    }
                    local.drop(i);
                    world.release_player(other);
                } else {
                    self.retro_players.push(other);
                }
            }
            local.compact();
            self.load_regions(me.x, me.y);
            'adding: for r in 0..self.region_count {
                let mut at = world.regions.first_player(self.regions[r]);
                while let Some(other) = at {
                    let q = world.player(other);
                    at = q.region_next;
                    if !self.mob_in_range(q.mob.x, q.mob.y, me.x, me.y)
                        || v.players.contains(other, q.index)
                        || other == me.id
                        || !self.within_authentic_range(q.mob.x, q.mob.y, me)
                        || !q.logged_in
                        || q.unregistering
                        || q.index < 0
                        || invisible_to(world, other, observer)
                        || (q.mob.teleporting && !q.mob.in_combat())
                    {
                        continue;
                    }
                    // The cap tested before the add, as in updatePlayers, a deliberate deviation (design §2, U45).
                    if v.players.size() as i32 >= me.profile.max_players_in_view {
                        break 'adding;
                    }
                    let k = q.index;
                    // Deliberate deviations (design §2, U254, U255, U256): one whose held overheads find no room stays out.
                    if !me.hosted
                        && v.overheads.holds_player(k)
                        && !v.overheads.may_add_player(
                            k,
                            fights(world, me.id, MobRef::Player(other)),
                            &overheads::all_slots(&me.profile),
                        )
                    {
                        continue;
                    }
                    self.retro_players.push(other);
                    v.players.add(other, k, || q.username.clone())?;
                    world.hold_player(other);
                    if let Some(&known) = self.retro_known.get(&other) {
                        v.players.known(k, known);
                    }
                }
            }
        }
        if !self.cleared_indices.is_empty() {
            g.mobs_cleared(o, false, &self.cleared_indices)?;
        }
        g.retro_players_begin(o, me.index, me.x, me.y, me.sprite)?;
        for &other in &self.retro_players {
            let q = world.player(other);
            g.player_added(
                o,
                &PlayerInView { world, id: me.id },
                q.index,
                q.mob.x - me.x,
                q.mob.y - me.y,
                q.mob.sprite,
            );
        }
        g.mobs_end(o);
        Ok(())
    }

    // ---- appearances (GameStateUpdater.java:580-1046) ----

    /// `a`'s appearance into the update, its entry at `slot` having known `was`.
    fn appearance(&mut self, a: PlayerId, slot: Option<usize>, was: i64) {
        self.appearance_slot.push(slot);
        self.appearance_was.push(was);
        self.appearances.push(a);
    }

    /// `updatePlayerAppearances` (GameStateUpdater.java:580-670), but for the appearances the client's buffer has no
    /// room for, a deliberate deviation (design §2, U101). Each one left out stays not
    /// sent, its entry knowing the appearance it knew before, and goes first in the next update, after the viewer's
    /// own, in its order; one that has left the view meanwhile is forgotten. The viewer's own, and the first of a
    /// player with a chat line or a bubble this tick, are never left out (`PlayerUpdates::pinned`).
    fn update_player_appearances(
        &mut self,
        world: &mut GameWorld,
        me: &Viewer,
        o: &mut Outbox,
        v: &mut PlayerView,
        g: &mut dyn ViewGenerator,
    ) -> Result<(), Fault> {
        let mut feed = world.feed.take();
        let result = self.player_appearances(world, &mut feed, me, o, v, g);
        world.feed = feed;
        result
    }

    /// [`Passes::update_player_appearances`], the world's feed out of it for the pass.
    fn player_appearances(
        &mut self,
        world: &GameWorld,
        feed: &mut Option<Box<crate::feed::FeedRecorder>>,
        me: &Viewer,
        o: &mut Outbox,
        v: &mut PlayerView,
        g: &mut dyn ViewGenerator,
    ) -> Result<(), Fault> {
        self.bubbles.clear();
        self.chats.clear();
        self.damages.clear();
        self.projectiles.clear();
        self.shooters.clear();
        self.appearances.clear();
        self.first_appearances.clear();
        self.hp_updates.clear();
        self.appearance_slot.clear();
        self.appearance_was.clear();
        self.chat_waited.clear();
        self.delivered.clear();
        if !me.hosted {
            v.overheads.tick_players(|k| v.players.holds(k), world.tick());
        }
        let p = world.player(me.id);
        // A bubble of an item the client lacks is not sent, a deliberate deviation (design §2, U260).
        if p.action_bubble >= 0 && me.profile.has_item(p.action_bubble) {
            self.bubbles.push(me.id);
        }
        if let Some(shot) = p.mob.projectile
            && p.index >= 0
            && world.mob_index(shot.victim) != -1
        {
            self.projectiles.push(in_view::shot(world, p.index, &p.mob));
            self.shooters.push(MobRef::Player(me.id));
        }
        // The player's own line, unless muted, and unless its client echoes its own public chat and no plugin said it
        // (GameStateUpdater.java:599-616).
        if let Some(chat) = &p.mob.chat
            && (!chat.muted || p.has_elevated_privileges())
        {
            let echoed = me.profile.echoes_own_chat && chat.recipient.is_none_or(MobRef::is_player);
            if !echoed || p.mob.plugin_chat {
                self.chats.push(me.id);
            }
        }
        if p.mob.damage_update != NO_DAMAGE {
            self.damages.push(me.id);
        }
        if p.appearance_changed || v.own_appearance_deferred {
            self.appearance(me.id, None, 0);
        }
        v.own_appearance_deferred = false;
        if p.hp_update >= 0 {
            self.hp_updates.push(me.id);
        }
        let local = &mut v.players;
        for (d, index) in std::mem::take(&mut v.deferred) {
            let Some(i) = local.position_of(d, index) else { continue };
            let b = self.pack(world, d, local.index_at(i))?;
            let was = local.known_at(i);
            if local.appearance_changed(i, self.packed[b + 5]) {
                self.appearance(d, Some(i), was);
                if was == local_players::UNKNOWN {
                    self.first_appearances.push(d);
                }
            }
        }
        // PRIVACY_BLOCK_CHAT_MESSAGES (GameStateUpdater.java:632-635): 0 none, 1 non-friends, 2 all.
        let privacy = p.privacy_setting(0, me.profile.custom_privacy_options);
        let block_all = privacy == 2;
        let block_none = privacy == 0;
        for i in 0..local.size() {
            let other = local.get(i).ok_or_else(Fault::null_pointer)?;
            let b = self.pack(world, other, local.index_at(i))?;
            if (self.packed[b + 2] & UPDATES) != 0 {
                let q = world.player(other);
                if q.action_bubble >= 0 && me.profile.has_item(q.action_bubble) {
                    self.bubbles.push(other);
                }
                if q.mob.projectile.is_some() {
                    self.projectiles.push(in_view::shot(world, q.index, &q.mob));
                    self.shooters.push(MobRef::Player(other));
                }
                if let Some(chat) = &q.mob.chat
                    && chat_shown(p, q, block_all, block_none)
                    && (!chat.muted || p.has_elevated_privileges())
                {
                    self.chats.push(other);
                    // The world feed's heard lines (`FeedRecorder.heardPublic`): a socket player's own view's alone.
                    if let Some(feed) = feed
                        && !p.hosted
                        && !self.attached_view
                    {
                        feed.heard_public(world, me.id, other);
                    }
                }
                if q.mob.damage_update != NO_DAMAGE {
                    self.damages.push(other);
                }
                if q.hp_update >= 0 {
                    self.hp_updates.push(other);
                }
            }
            let was = local.known_at(i);
            if local.appearance_changed(i, self.packed[b + 5]) {
                self.appearance(other, Some(i), was);
                if was == local_players::UNKNOWN {
                    self.first_appearances.push(other);
                }
            }
        }
        if !me.hosted {
            // Deliberate deviations (design §2, U254, U255, U256): each kind stays within the client's overhead slots.
            let slots = me.profile.overhead_slots;
            let ov = &mut v.overheads;
            cap_players(
                world,
                me,
                ov,
                overheads::BUBBLES,
                &mut self.bubbles,
                &mut self.kept,
                &mut self.by_distance,
                slots,
            );
            cap_players(
                world,
                me,
                ov,
                overheads::BARS,
                &mut self.damages,
                &mut self.kept,
                &mut self.by_distance,
                slots,
            );
            self.cap_player_chats(world, me, v, slots);
            // A deliberate deviation (design §2, U261): the projectiles in flight stay within the client's slots for them.
            cap_shots(world, me, &mut v.overheads, &self.shooters, &mut self.kept, &mut self.by_distance);
            keep_marked(&mut self.projectiles, &self.kept);
        }
        if self.keeps_heard(p) {
            for &q in &self.chats {
                v.heard_players.push(world.player(q).index);
            }
        }
        let count = self.bubbles.len()
            + self.chats.len()
            + self.damages.len()
            + self.projectiles.len()
            + self.appearances.len();
        if !me.logged_in || count == 0 {
            return Ok(());
        }
        // Each list's players as the generator reads them, one after another in the lists' order.
        let lists =
            [&self.bubbles, &self.chats, &self.damages, &self.appearances, &self.first_appearances, &self.hp_updates];
        let mut shown = relend_shown(std::mem::take(&mut self.shown));
        shown.extend(lists.iter().flat_map(|l| l.iter()).map(|&id| PlayerInView { world, id }));
        let mut u = relend_updates(std::mem::take(&mut self.updates));
        let mut from = 0;
        for (n, to) in [
            (self.bubbles.len(), &mut u.bubbles),
            (self.chats.len(), &mut u.chats),
            (self.damages.len(), &mut u.damages),
            (self.appearances.len(), &mut u.appearances),
            (self.first_appearances.len(), &mut u.first_appearances),
            (self.hp_updates.len(), &mut u.hp_updates),
        ] {
            to.extend(shown[from..from + n].iter().map(|s| s as &dyn ViewPlayer));
            from += n;
        }
        u.projectiles.extend_from_slice(&self.projectiles);
        if self.chat_waited.iter().any(Option::is_some) {
            let delivered = &self.delivered;
            u.chat_lines.extend(self.chat_waited.iter().map(|w| w.map(|j| in_view::line(world, &delivered[j]))));
        }
        g.player_updates(o, &PlayerInView { world, id: me.id }, &mut u, world.view_epoch)?;
        if !u.deferred.is_empty() {
            // The appearances the generator left out, `u.deferred` in `u.appearances`' order, not sent and kept.
            let mut j = 0;
            for (n, a) in u.appearances.iter().enumerate() {
                if j == u.deferred.len() {
                    break;
                }
                if !std::ptr::addr_eq(*a as *const dyn ViewPlayer, u.deferred[j] as *const dyn ViewPlayer) {
                    continue;
                }
                j += 1;
                match self.appearance_slot[n] {
                    None => v.own_appearance_deferred = true,
                    Some(slot) => {
                        v.players.set_known_at(slot, self.appearance_was[n]);
                        v.defer(self.appearances[n], v.players.index_at(slot));
                    }
                }
            }
            if j != u.deferred.len() {
                return Err(Fault::illegal_state("deferred appearances out of the update's order"));
            }
        }
        self.updates = relend_updates(u);
        self.shown = relend_shown(shown);
        Ok(())
    }

    // ---- NPCs (GameStateUpdater.java:144-287) ----

    fn update_npcs(
        &mut self,
        world: &mut GameWorld,
        me: &Viewer,
        o: &mut Outbox,
        v: &mut PlayerView,
        g: &mut dyn ViewGenerator,
    ) -> Result<(), Fault> {
        if me.profile.retro_view {
            return self.update_npcs_retro(world, me, o, v, g);
        }
        let world: &GameWorld = world;
        let local = &mut v.npcs;
        local.compact();
        g.npcs_begin(o, local.size() as i32);
        for i in 0..local.size() {
            let id = local.get(i).ok_or_else(Fault::null_pointer)?;
            let n = world.npc(id);
            // An invisible NPC is removed, and then also gets the entry below for whatever else it did this tick
            // (GameStateUpdater.java:211-235).
            let invisible = npc_invisible_to(world, id, me.id);
            if invisible {
                local.remove(i)?;
                g.removed(o);
            }
            // A fighting NPC is sent anew every tick: its sprite past 7 fits no movement update
            // (GameStateUpdater.java:218-223).
            if !self.within_authentic_range(n.mob.x, n.mob.y, me)
                || !self.mob_in_range(me.x, me.y, n.mob.x, n.mob.y)
                || n.mob.removed
                || n.mob.teleporting
                || n.mob.in_combat()
                || n.respawning
            {
                // An invisible one is removed once, a deliberate deviation (design §2, U19).
                if !invisible {
                    local.remove(i)?;
                    g.removed(o);
                }
            } else if n.mob.has_moved {
                g.moved(o, n.mob.sprite);
            } else if n.mob.sprite_changed {
                g.turned(o, n.mob.sprite);
            } else {
                g.kept(o);
            }
        }
        local.compact();
        // npcsInView's regions and order, without its list.
        self.load_regions(me.x, me.y);
        let ned_hired = world.player(me.id).cache.contains_key("ned_hired");
        'adding: for r in 0..self.region_count {
            let region = self.regions[r] as usize;
            self.list_region_npcs(world, region)?;
            let listed = self.region_npcs[region].as_ref().expect("listed above");
            for (j, &id) in listed.npcs.iter().enumerate() {
                let nx = listed.tiles[2 * j];
                let ny = listed.tiles[2 * j + 1];
                if !self.mob_in_range(nx, ny, me.x, me.y) {
                    continue;
                }
                if npc_invisible_to(world, id, me.id) {
                    continue;
                }
                let n = world.npc(id);
                // One the client has no id for is never added, a deliberate deviation (design §2, U260).
                if !me.profile.has_npc(n.id) {
                    continue;
                }
                if n.id == NED_BOAT && !ned_hired {
                    continue;
                }
                if v.npcs.contains(id) || n.mob.removed || n.respawning || !self.within_authentic_range(nx, ny, me) {
                    continue;
                } else if v.npcs.size() >= 255 {
                    break 'adding;
                }
                // Deliberate deviations (design §2, U254, U256): one whose held overheads find no room stays out.
                if !me.hosted
                    && v.overheads.holds_npc(n.index)
                    && !v.overheads.may_add_npc(
                        id,
                        n.index,
                        fights(world, me.id, MobRef::Npc(id)),
                        &overheads::all_slots(&me.profile),
                    )
                {
                    continue;
                }
                g.npc_added(o, me.profile.npc_index(n.index), nx - me.x, ny - me.y, n.mob.sprite, n.id);
                if !world.config.game.break_npc_location_cache {
                    v.npcs.add(id, n.index)?;
                }
            }
        }
        g.mobs_end(o);
        Ok(())
    }

    /// The region's NPCs, listed once an epoch, as [`Passes::list_region_players`] lists its players: nothing in the
    /// update phase moves an NPC but a plugin, which bumps the epoch first. Under the test capability each listing is
    /// made again and checked against the one it stands for.
    fn list_region_npcs(&mut self, world: &GameWorld, region: usize) -> Result<(), Fault> {
        let e = world.view_epoch;
        let listed = self.region_npcs[region].get_or_insert_with(|| RegionNpcs {
            npcs: Vec::new(),
            tiles: Vec::new(),
            epoch: -1,
        });
        if listed.epoch == e && !self.check_packed {
            return Ok(());
        }
        let same = listed.epoch == e;
        if !same {
            listed.npcs.clear();
            listed.tiles.clear();
        }
        let mut n = 0;
        let mut at = world.regions.first_npc(region as i32);
        while let Some(id) = at {
            let q = world.npc(id);
            if same {
                if n >= listed.npcs.len()
                    || listed.npcs[n] != id
                    || listed.tiles[2 * n] != q.mob.x
                    || listed.tiles[2 * n + 1] != q.mob.y
                {
                    return Err(Fault::illegal_state(format!(
                        "region {region}'s NPCs changed within view epoch {e} at NPC {}",
                        q.index
                    )));
                }
            } else {
                listed.npcs.push(id);
                listed.tiles.push(q.mob.x);
                listed.tiles.push(q.mob.y);
            }
            n += 1;
            at = q.region_next();
        }
        if same && n != listed.npcs.len() {
            return Err(Fault::illegal_state(format!(
                "region {region}'s NPCs changed within view epoch {e}: {} then {n}",
                listed.npcs.len()
            )));
        }
        listed.epoch = e;
        Ok(())
    }

    /// `updateNpcs`' branch for 38 to 40 (GameStateUpdater.java:148-198). Every NPC shown is sent whole each tick. A
    /// known one out of reach, removed, respawning, teleporting or fighting leaves the view, and is cleared unless it
    /// fights the viewer (:156-161), in a packet before the positions (:283-285); a fighting one is shown anew by the
    /// adding loop, which passes over a teleporting NPC that is not fighting (:176-178).
    ///
    /// Two deliberate deviations (design §2, U53, U82). An NPC is named by its index modulo the client's, as its chat
    /// and its damage are (U53). And an NPC invisible to the viewer leaves the view and is not shown, as in the
    /// modern loop (U82).
    fn update_npcs_retro(
        &mut self,
        world: &mut GameWorld,
        me: &Viewer,
        o: &mut Outbox,
        v: &mut PlayerView,
        g: &mut dyn ViewGenerator,
    ) -> Result<(), Fault> {
        let world: &GameWorld = world;
        self.retro_npcs.clear();
        self.cleared_indices.clear();
        let local = &mut v.npcs;
        local.compact();
        for i in 0..local.size() {
            let id = local.get(i).ok_or_else(Fault::null_pointer)?;
            let n = world.npc(id);
            if !self.within_authentic_range(n.mob.x, n.mob.y, me)
                || !self.mob_in_range(me.x, me.y, n.mob.x, n.mob.y)
                || n.mob.removed
                || n.respawning
                || n.mob.teleporting
                || n.mob.in_combat()
                || npc_invisible_to(world, id, me.id)
            {
                if !n.mob.in_combat() || n.mob.opponent != Some(MobRef::Player(me.id)) {
                    self.cleared_indices.push(me.profile.npc_index(n.index));
                }
                local.remove(i)?;
            } else {
                self.retro_npcs.push(id);
            }
        }
        local.compact();
        self.load_regions(me.x, me.y);
        let ned_hired = world.player(me.id).cache.contains_key("ned_hired");
        'adding: for r in 0..self.region_count {
            let mut at = world.regions.first_npc(self.regions[r]);
            while let Some(id) = at {
                let n = world.npc(id);
                at = n.region_next();
                if !self.mob_in_range(n.mob.x, n.mob.y, me.x, me.y) {
                    continue;
                }
                if v.npcs.contains(id)
                    || n.mob.removed
                    || n.respawning
                    || n.id == NED_BOAT && !ned_hired
                    || !self.within_authentic_range(n.mob.x, n.mob.y, me)
                    || (n.mob.teleporting && !n.mob.in_combat())
                    || npc_invisible_to(world, id, me.id)
                    // One the client has no id for is never added, a deliberate deviation (design §2, U260).
                    || !me.profile.has_npc(n.id)
                {
                    continue;
                } else if v.npcs.size() >= 255 {
                    break 'adding;
                }
                // Deliberate deviations (design §2, U254, U256): one whose held overheads find no room stays out.
                if !me.hosted
                    && v.overheads.holds_npc(n.index)
                    && !v.overheads.may_add_npc(
                        id,
                        n.index,
                        fights(world, me.id, MobRef::Npc(id)),
                        &overheads::all_slots(&me.profile),
                    )
                {
                    continue;
                }
                self.retro_npcs.push(id);
                if !world.config.game.break_npc_location_cache {
                    v.npcs.add(id, n.index)?;
                }
            }
        }
        if !self.cleared_indices.is_empty() {
            g.mobs_cleared(o, true, &self.cleared_indices)?;
        }
        g.npcs_begin(o, 0);
        for &id in &self.retro_npcs {
            let n = world.npc(id);
            g.npc_added(o, me.profile.npc_index(n.index), n.mob.x - me.x, n.mob.y - me.y, n.mob.sprite, n.id);
        }
        g.mobs_end(o);
        Ok(())
    }

    /// `updateNpcAppearances` (GameStateUpdater.java:460-578) for what is modelled: each known NPC's chat line, its
    /// damage this tick, and the projectiles it fired.
    fn update_npc_appearances(
        &mut self,
        world: &mut GameWorld,
        me: &Viewer,
        o: &mut Outbox,
        v: &mut PlayerView,
        g: &mut dyn ViewGenerator,
    ) -> Result<(), Fault> {
        let world: &GameWorld = world;
        self.npc_chats.clear();
        self.npc_damages.clear();
        self.npc_projectiles.clear();
        self.npc_waited.clear();
        self.npc_delivered.clear();
        let keeps_heard = self.keeps_heard(world.player(me.id));
        let local = &mut v.npcs;
        local.compact();
        if !me.hosted {
            v.overheads.tick_npcs(|n| local.contains(n), world.tick());
        }
        for i in 0..local.size() {
            let id = local.get(i).ok_or_else(Fault::null_pointer)?;
            let n = world.npc(id);
            if n.mob.chat.is_some() {
                self.npc_chats.push(id);
            }
            if n.mob.damage_update != NO_DAMAGE {
                self.npc_damages.push(id);
            }
            if let Some(shot) = n.mob.projectile
                && world.mob_index(shot.victim) != -1
            {
                self.npc_projectiles.push(id);
            }
        }
        if !me.hosted {
            // Deliberate deviations (design §2, U254, U256): the bars and the lines stay within the client's overhead
            // slots.
            let slots = me.profile.overhead_slots;
            cap_npc_bars(
                world,
                me,
                &mut v.overheads,
                &mut self.npc_damages,
                &mut self.kept,
                &mut self.by_distance,
                slots,
            );
            self.cap_npc_chats(world, me, v, slots);
            // A deliberate deviation (design §2, U261): only the custom client is shown an NPC's projectile.
            if me.profile.custom_client() {
                self.shooters.clear();
                self.shooters.extend(self.npc_projectiles.iter().map(|&n| MobRef::Npc(n)));
                cap_shots(world, me, &mut v.overheads, &self.shooters, &mut self.kept, &mut self.by_distance);
                keep_marked(&mut self.npc_projectiles, &self.kept);
            }
        }
        if keeps_heard {
            for &id in &self.npc_chats {
                v.heard_npcs.push(world.npc(id).index);
            }
        }
        let waited: Vec<Option<ViewLine<'_>>> = if self.npc_waited.iter().any(Option::is_some) {
            let delivered = &self.npc_delivered;
            self.npc_waited.iter().map(|w| w.map(|j| in_view::line(world, &delivered[j]))).collect()
        } else {
            Vec::new()
        };
        let lists = [&self.npc_chats, &self.npc_damages, &self.npc_projectiles];
        let shown: Vec<NpcInView<'_>> =
            lists.iter().flat_map(|l| l.iter()).map(|&id| NpcInView { world, id }).collect();
        let all: Vec<&dyn ViewNpc> = shown.iter().map(|s| s as &dyn ViewNpc).collect();
        let (chats, rest) = all.split_at(self.npc_chats.len());
        let (damaged, projectiles) = rest.split_at(self.npc_damages.len());
        g.npc_updates(o, &PlayerInView { world, id: me.id }, chats, &waited, damaged, projectiles, world.view_epoch)
    }

    /// The players' chat lines of the update within the client's slots, a deliberate deviation (design §2, U256): the
    /// viewer's own; then those that waited and now find room, in their order, each speaker's oldest; then the lines
    /// said now in the view's order, each that finds its speaker shown already or a slot free, and whose speaker has
    /// none waiting. Every other line waits in the viewer's queue, in order. A line said to the viewer takes the pinned
    /// slots.
    fn cap_player_chats(&mut self, world: &GameWorld, me: &Viewer, v: &mut PlayerView, slots: i32) {
        let mut now = std::mem::take(&mut self.chats_now);
        now.clear();
        now.append(&mut self.chats);
        self.chat_waited.clear();
        let mut from = 0;
        if now.first() == Some(&me.id) {
            self.chats.push(me.id);
            self.chat_waited.push(None);
            from = 1;
        }
        self.stamp += 1;
        let st = self.stamp;
        let ov = &mut v.overheads;
        if ov.waiting() > 0 {
            let players = &v.players;
            let (chats, waited, delivered) = (&mut self.chats, &mut self.chat_waited, &mut self.delivered);
            ov.show_waiting_players(
                |q, k| players.contains(q, k),
                |line| line.recipient == Some(MobRef::Player(me.id)),
                slots,
                |q, line| {
                    chats.push(q);
                    waited.push(Some(delivered.len()));
                    delivered.push(line);
                },
                &mut self.shown_players,
                &mut self.held_players,
                st,
            );
        }
        let again = ov.players_again();
        for &q in &now[from..] {
            let p = world.player(q);
            let k = p.index;
            let Some(line) = p.mob.chat.as_ref() else { continue };
            if again && self.shown_players.get(k) == st {
                let at = self.chats.iter().position(|&c| c == q);
                if at.and_then(|i| self.chat_waited[i]).is_some_and(|j| self.delivered[j] == *line) {
                    continue;
                }
            }
            let to_viewer = line.recipient == Some(MobRef::Player(me.id));
            if self.shown_players.get(k) == st
                || self.held_players.get(k) == st
                || !ov.show_player(overheads::CHAT, k, to_viewer, slots)
            {
                ov.hold(overheads::speaker(MobRef::Player(q)), k, line, slots);
                self.held_players.set(k, st);
            } else {
                self.chats.push(q);
                self.chat_waited.push(None);
            }
        }
        now.clear();
        self.chats_now = now;
    }

    /// [`Passes::cap_player_chats`] of the NPCs' lines, a deliberate deviation (design §2, U256).
    fn cap_npc_chats(&mut self, world: &GameWorld, me: &Viewer, v: &mut PlayerView, slots: i32) {
        let mut now = std::mem::take(&mut self.npc_chats_now);
        now.clear();
        now.append(&mut self.npc_chats);
        self.npc_waited.clear();
        self.stamp += 1;
        let st = self.stamp;
        let ov = &mut v.overheads;
        if ov.waiting() > 0 {
            let npcs = &v.npcs;
            let (chats, waited, delivered) = (&mut self.npc_chats, &mut self.npc_waited, &mut self.npc_delivered);
            ov.show_waiting_npcs(
                |q, k| npcs.contains(q) && world.npc(q).index == k,
                |line| line.recipient == Some(MobRef::Player(me.id)),
                slots,
                |q, line| {
                    chats.push(q);
                    waited.push(Some(delivered.len()));
                    delivered.push(line);
                },
                &mut self.shown_npcs,
                &mut self.held_npcs,
                st,
            );
        }
        let again = ov.npcs_again();
        for &q in &now {
            let n = world.npc(q);
            let k = n.index;
            let Some(line) = n.mob.chat.as_ref() else { continue };
            if again && self.shown_npcs.get(k) == st {
                let at = self.npc_chats.iter().position(|&c| c == q);
                if at.and_then(|i| self.npc_waited[i]).is_some_and(|j| self.npc_delivered[j] == *line) {
                    continue;
                }
            }
            let to_viewer = line.recipient == Some(MobRef::Player(me.id));
            if self.shown_npcs.get(k) == st
                || self.held_npcs.get(k) == st
                || !ov.show_npc(overheads::CHAT, q, k, to_viewer, slots)
            {
                ov.hold(overheads::speaker(MobRef::Npc(q)), k, line, slots);
                self.held_npcs.set(k, st);
            } else {
                self.npc_chats.push(q);
                self.npc_waited.push(None);
            }
        }
        now.clear();
        self.npc_chats_now = now;
    }

    // ---- scenery and boundaries (GameStateUpdater.java:1048-1105, :1173-1253) ----

    /// Plans the viewer's scenery and boundary passes from what they were last brought up to date against. In the
    /// same 8-tile cell, so the same grid range, and the same visible regions, every known object is within the grid
    /// range, and every object a pass could add was added but those added since, which end their regions' lists: a
    /// pass need only test those, and remove only if an object was removed from a region the view's objects can lie
    /// in. With neither, it would do nothing. In another cell or with other regions, the passes run in full. The key
    /// is taken.
    fn plan_scenery(&mut self, world: &GameWorld, me: &Viewer, v: &mut PlayerView) {
        let view_distance = self.view_distance;
        let cx = me.x >> 3;
        let cy = me.y >> 3;
        let cell = cx << 16 | cy;
        self.load_regions(me.x, me.y);
        let rx = me.x / 48;
        let ry = me.y / 48;
        let x0 = (rx - 1).min(((cx - view_distance) << 3) / 48);
        let x1 = (rx + 1).max((((cx + view_distance) << 3) + 7) / 48);
        let y0 = (ry - 1).min(((cy - view_distance) << 3) / 48);
        let y1 = (ry + 1).max((((cy + view_distance) << 3) + 7) / 48);
        let mut removed = 0;
        for x in x0..=x1 {
            for y in y0..=y1 {
                let r = regions::region_at(x, y);
                if r >= 0 {
                    removed += world.regions.objects_removed(r);
                }
            }
        }
        let mut same_regions = v.objects_region_count == self.region_count;
        for k in 0..self.region_count {
            same_regions = same_regions && v.objects_regions[k] == self.regions[k];
        }
        let mut added = false;
        for k in 0..self.region_count {
            let now = world.regions.objects_added(self.regions[k]);
            let size = world.regions.objects(self.regions[k]).len();
            self.scenery_from[k] =
                if same_regions { (size as i64 - (size as i64).min(now - v.objects_added[k])) as usize } else { 0 };
            added |= self.scenery_from[k] < size;
            v.objects_added[k] = now;
        }
        if v.objects_cell != cell || !same_regions {
            self.scenery_plan = SceneryPlan::Full;
            self.scenery_counts[if v.objects_cell != cell { 1 } else { 2 }] += 1;
        } else if v.objects_removed != removed || added {
            self.scenery_plan = SceneryPlan::Since;
            self.scenery_removals = v.objects_removed != removed;
            self.scenery_counts[3] += 1;
        } else {
            self.scenery_plan = SceneryPlan::Settled;
            self.scenery_counts[0] += 1;
        }
        v.objects_cell = cell;
        v.objects_removed = removed;
        v.objects_region_count = self.region_count;
        v.objects_regions[..self.region_count].copy_from_slice(&self.regions[..self.region_count]);
        self.removals_from = v.object_removals;
        self.removals_to = world.regions.object_removals();
        v.object_removals = self.removals_to;
    }

    /// Into `removing`, ascending, the positions in `known` of the objects the pass removes: those out of grid range
    /// or removed, which the set's walk meets in its order.
    ///
    /// In a [`SceneryPlan::Since`] plan the viewer is in the cell of its last plan, within grid range of which every
    /// object the set holds lies, and the set held no removed object after that plan's passes. So the set's removed
    /// objects are the ones removed since that plan that it holds, which the world's log of removals gives without
    /// the walk, while the log still holds them all and they are fewer than the set's entries.
    fn removals(
        &mut self,
        world: &GameWorld,
        me: &Viewer,
        known: &LocalSet<ObjectId>,
        full: bool,
    ) -> Result<(), Fault> {
        self.removing.clear();
        if !full && self.scenery_plan == SceneryPlan::Since && !self.scenery_removals {
            return Ok(());
        }
        let logged = self.removals_to - self.removals_from;
        if full
            || self.scenery_plan == SceneryPlan::Full
            || logged > REMOVALS_KEPT as i64
            || logged > known.count() as i64
        {
            self.walk_removals(world, me, known);
            return Ok(());
        }
        for r in self.removals_from..self.removals_to {
            let id = world.regions.removed_object(r)?;
            let w = world.scenery_changes.get(id);
            // Every object the set holds lies in grid range: one outside it is not there to find.
            if self.within_grid(me.x, me.y, w.x(), w.y())
                && let Some(at) = known.position_of(id)
            {
                self.removing.push(at);
            }
        }
        self.removing.sort_unstable();
        // An object removed twice is logged twice.
        self.removing.dedup();
        if self.check_packed {
            let logs = std::mem::take(&mut self.removing);
            self.walk_removals(world, me, known);
            if logs != self.removing {
                return Err(Fault::illegal_state(format!(
                    "{}'s scenery removals from the log, at {logs:?}, are not the walk's, at {:?}",
                    world.player(me.id).username,
                    self.removing
                )));
            }
        }
        Ok(())
    }

    fn walk_removals(&mut self, world: &GameWorld, me: &Viewer, known: &LocalSet<ObjectId>) {
        self.removing.clear();
        for i in 0..known.size() {
            if let Some(id) = known.get(i) {
                let w = world.scenery_changes.get(id);
                if !self.within_grid(me.x, me.y, w.x(), w.y()) || w.removed() {
                    self.removing.push(i);
                }
            }
        }
    }

    /// Scenery (GameStateUpdater.java:1048-1108). An authentic client is sent additions within its profile's grid
    /// range only (:1084-1090). Each object leaving the view is removed at its tile, or past 128 tiles by a location
    /// clear (catalogue P1).
    fn update_game_objects(
        &mut self,
        world: &mut GameWorld,
        me: &Viewer,
        o: &mut Outbox,
        v: &mut PlayerView,
        g: &mut dyn ViewGenerator,
    ) -> Result<(), Fault> {
        let world: &GameWorld = world;
        if self.scenery_plan == SceneryPlan::Settled {
            return Ok(());
        }
        let add_radius =
            if me.profile.scenery_grid_range < 0 { self.view_distance } else { me.profile.scenery_grid_range };
        let held = v.objects_held;
        if self.check_packed && self.scenery_plan == SceneryPlan::Since && !held {
            self.check_scenery(world, me, &v.objects, 0, add_radius)?;
        }
        let mut changed = false;
        g.scenery_begin(o);
        self.removals(world, me, &v.objects, held)?;
        let removed = self.removing.len();
        for j in 0..self.removing.len() {
            let i = self.removing[j];
            let w = world.scenery_changes.get(v.objects.get(i).ok_or_else(Fault::null_pointer)?);
            let ox = w.x() - me.x;
            let oy = w.y() - me.y;
            if ox > -128 && oy > -128 && ox < 128 && oy < 128 {
                let at = o.position();
                g.scenery_removed(o, ox, oy, w.direction());
                o.entry(at, me.profile.max_packet_length);
            } else {
                v.clear(w.x(), w.y());
            }
            v.objects.remove(i)?;
            changed = true;
        }
        v.objects.tidy();
        // objectsInView's regions and order, without its list: its grid test is withinGrid's.
        self.load_regions(me.x, me.y);
        let mut adding = std::mem::take(&mut self.objects_adding);
        adding.clear();
        for k in 0..self.region_count {
            let listed = world.regions.objects(self.regions[k]);
            let from = if self.scenery_plan == SceneryPlan::Full || held { 0 } else { self.scenery_from[k] };
            for &id in listed.iter().skip(from) {
                let w = world.scenery_changes.get(id);
                // Scenery the client has no id for is not sent, a deliberate deviation (design §2, U260).
                if !self.within_grid(me.x, me.y, w.x(), w.y())
                    || w.removed()
                    || w.r#type() != 0
                    || v.objects.contains(id)
                    || !within_grid(me.x, me.y, w.x(), w.y(), add_radius)
                    || !me.profile.has_scenery(retro_rock(&me.profile, w))
                {
                    continue;
                }
                adding.push(id);
            }
        }
        // Past the client's list: a deliberate deviation (design §2, U257).
        let cap = me.profile.max_scenery as usize;
        if if held { removed > 0 || !adding.is_empty() } else { v.objects.count() + adding.len() > cap } {
            v.objects_held = self.hold_objects(world, me, o, &mut v.objects, &mut adding, cap, g, false)?;
            changed |= self.evicted;
        }
        for &id in &adding {
            let w = world.scenery_changes.get(id);
            // A list past the client's buffer goes on in another packet, a deliberate deviation (design §2, U258).
            let at = o.position();
            g.scenery_added(o, retro_rock(&me.profile, w), w.x() - me.x, w.y() - me.y, w.direction());
            o.entry(at, me.profile.max_packet_length);
            v.objects.add(id)?;
            changed = true;
        }
        adding.clear();
        self.objects_adding = adding;
        g.handler_end(o, changed);
        Ok(())
    }

    /// Under the test capability, a pass planned on the objects added since against the full one it stands for: it
    /// removes the same, nothing when nothing was removed, and adds the same in the same order. `kind` 0 is scenery,
    /// 1 the boundaries; `add_radius` the grid range additions are taken within.
    fn check_scenery(
        &mut self,
        world: &GameWorld,
        me: &Viewer,
        known: &LocalSet<ObjectId>,
        kind: i32,
        add_radius: i32,
    ) -> Result<(), Fault> {
        let name = &world.player(me.id).username;
        let full_removes: Vec<ObjectId> = known
            .iter()
            .filter(|&id| {
                let w = world.scenery_changes.get(id);
                !self.within_grid(me.x, me.y, w.x(), w.y()) || w.removed()
            })
            .collect();
        if !self.scenery_removals && !full_removes.is_empty() {
            return Err(Fault::illegal_state(format!(
                "{name}'s view holds removed objects no removal was counted for: {full_removes:?}"
            )));
        }
        self.load_regions(me.x, me.y);
        let mut full_adds = Vec::new();
        let mut since_adds = Vec::new();
        for k in 0..self.region_count {
            for (i, &id) in world.regions.objects(self.regions[k]).iter().enumerate() {
                let w = world.scenery_changes.get(id);
                if !self.within_grid(me.x, me.y, w.x(), w.y())
                    || w.removed()
                    || w.r#type() != kind
                    || known.contains(id)
                    || !within_grid(me.x, me.y, w.x(), w.y(), add_radius)
                    || !shows(&me.profile, w)
                {
                    continue;
                }
                full_adds.push(id);
                if i >= self.scenery_from[k] {
                    since_adds.push(id);
                }
            }
        }
        if full_adds != since_adds {
            return Err(Fault::illegal_state(format!(
                "{name}'s scenery pass on the objects added since adds {since_adds:?}, the full pass {full_adds:?}"
            )));
        }
        Ok(())
    }

    /// Boundaries (GameStateUpdater.java:1173-1253): past 128 tiles a removal is a location clear.
    fn update_wall_objects(
        &mut self,
        world: &mut GameWorld,
        me: &Viewer,
        o: &mut Outbox,
        v: &mut PlayerView,
        g: &mut dyn ViewGenerator,
    ) -> Result<(), Fault> {
        let world: &GameWorld = world;
        if self.scenery_plan == SceneryPlan::Settled {
            return Ok(());
        }
        let held = v.walls_held;
        if self.check_packed && self.scenery_plan == SceneryPlan::Since && !held {
            self.check_scenery(world, me, &v.walls, 1, self.view_distance)?;
        }
        let mut changed = false;
        g.boundaries_begin(o);
        self.removals(world, me, &v.walls, held)?;
        let removed = self.removing.len();
        for j in 0..self.removing.len() {
            let i = self.removing[j];
            let w = world.scenery_changes.get(v.walls.get(i).ok_or_else(Fault::null_pointer)?);
            let ox = w.x() - me.x;
            let oy = w.y() - me.y;
            if ox > -128 && oy > -128 && ox < 128 && oy < 128 {
                let at = o.position();
                changed |= g.boundary_removed(o, ox, oy, w.direction());
                o.entry(at, me.profile.max_packet_length);
            } else {
                v.clear(w.x(), w.y());
                changed = true;
            }
            v.walls.remove(i)?;
        }
        v.walls.tidy();
        self.load_regions(me.x, me.y);
        let mut adding = std::mem::take(&mut self.objects_adding);
        adding.clear();
        for k in 0..self.region_count {
            let listed = world.regions.objects(self.regions[k]);
            let from = if self.scenery_plan == SceneryPlan::Full || held { 0 } else { self.scenery_from[k] };
            for &id in listed.iter().skip(from) {
                let w = world.scenery_changes.get(id);
                // A boundary the client has no id for is not sent, a deliberate deviation (design §2, U260).
                if !self.within_grid(me.x, me.y, w.x(), w.y())
                    || w.removed()
                    || w.r#type() != 1
                    || v.walls.contains(id)
                    || !me.profile.has_boundary(w.id())
                {
                    continue;
                }
                adding.push(id);
            }
        }
        // Past the client's list: a deliberate deviation (design §2, U257).
        let cap = me.profile.max_boundaries as usize;
        if if held { removed > 0 || !adding.is_empty() } else { v.walls.count() + adding.len() > cap } {
            v.walls_held = self.hold_objects(world, me, o, &mut v.walls, &mut adding, cap, g, true)?;
            changed |= self.evicted;
        }
        for &id in &adding {
            let w = world.scenery_changes.get(id);
            let at = o.position();
            g.boundary_added(o, w.id(), w.x() - me.x, w.y() - me.y, w.direction());
            o.entry(at, me.profile.max_packet_length);
            v.walls.add(id)?;
            changed = true;
        }
        adding.clear();
        self.objects_adding = adding;
        g.handler_end(o, changed);
        Ok(())
    }

    // ---- what a client has room for, a deliberate deviation (design §2, U257) ----

    /// The ranks a choice orders by: two classes, each by the distance in tiles of a tile in grid range.
    fn ranks(&self) -> usize {
        (2 * (8 * self.view_distance + 8)) as usize
    }

    /// The rank of a candidate at (`x`, `y`) of class 0 or 1: the class first, then the nearer.
    fn rank(&self, me: &Viewer, x: i32, y: i32, last: bool) -> i32 {
        let most = 8 * self.view_distance + 7;
        let d = most.min((x - me.x).abs().max((y - me.y).abs()));
        (if last { most + 1 } else { 0 }) + d
    }

    /// Of the candidates, at most `cap` stay: every one of a rank below that at which the count passes it, and of
    /// that rank the first in the candidates' order. Each that goes is marked rank -1.
    fn choose(&mut self, cap: usize) {
        let ranks = self.ranks();
        self.rank_counts.clear();
        self.rank_counts.resize(ranks, 0);
        for &r in &self.shown_rank {
            self.rank_counts[r as usize] += 1;
        }
        let mut at = 0;
        let mut below = 0;
        while at < ranks && below + self.rank_counts[at] as usize <= cap {
            below += self.rank_counts[at] as usize;
            at += 1;
        }
        let mut room = cap - below;
        for r in self.shown_rank.iter_mut() {
            let rank = *r as usize;
            if rank > at {
                *r = -1;
            } else if rank == at {
                if room == 0 {
                    *r = -1;
                } else {
                    room -= 1;
                }
            }
        }
    }

    /// A scenery or boundary list past the client's: of the objects `known` and those `adding`, at most `cap`, the
    /// map's before those placed since the boot, each the nearest first. The known ones that go are removed at their
    /// tiles, and `adding` keeps the rest in its order. Whether any was held back.
    #[allow(clippy::too_many_arguments)]
    fn hold_objects(
        &mut self,
        world: &GameWorld,
        me: &Viewer,
        o: &mut Outbox,
        known: &mut LocalSet<ObjectId>,
        adding: &mut Vec<ObjectId>,
        cap: usize,
        g: &mut dyn ViewGenerator,
        boundaries: bool,
    ) -> Result<bool, Fault> {
        self.shown_rank.clear();
        for id in known.iter().chain(adding.iter().copied()) {
            let w = world.scenery_changes.get(id);
            let r = self.rank(me, w.x(), w.y(), w.temporary());
            self.shown_rank.push(r);
        }
        let n = self.shown_rank.len();
        self.choose(cap);
        self.evicted = false;
        let mut c = 0;
        for i in 0..known.size() {
            let Some(id) = known.get(i) else { continue };
            let keep = self.shown_rank[c] >= 0;
            c += 1;
            if keep {
                continue;
            }
            let w = world.scenery_changes.get(id);
            // A list past the client's buffer goes on in another packet, a deliberate deviation (design §2, U258).
            let at = o.position();
            if boundaries {
                self.evicted |= g.boundary_removed(o, w.x() - me.x, w.y() - me.y, w.direction());
            } else {
                g.scenery_removed(o, w.x() - me.x, w.y() - me.y, w.direction());
                self.evicted = true;
            }
            o.entry(at, me.profile.max_packet_length);
            known.remove(i)?;
        }
        known.tidy();
        let mut kept = 0;
        for j in 0..adding.len() {
            if self.shown_rank[c + j] >= 0 {
                adding[kept] = adding[j];
                kept += 1;
            }
        }
        adding.truncate(kept);
        Ok(n > cap)
    }

    /// The ground items past the client's room: of those known and those `adding`, at most the profile's
    /// `max_ground_items`, the viewer's own before the rest, each the nearest first. The known ones that go are
    /// removed at their tiles, and `adding` keeps the rest in its order. Whether any was held back.
    fn hold_items(
        &mut self,
        world: &mut GameWorld,
        me: &Viewer,
        o: &mut Outbox,
        v: &mut PlayerView,
        g: &mut dyn ViewGenerator,
        adding: &mut Vec<ItemId>,
    ) -> Result<bool, Fault> {
        self.shown_rank.clear();
        {
            let world: &GameWorld = world;
            let p = world.player(me.id);
            for id in v.items.iter().chain(adding.iter().copied()) {
                let gi = world.ground.get(id);
                let r = self.rank(me, gi.x, gi.y, !(gi.owner != 0 && gi.belongs_to(world, p)));
                self.shown_rank.push(r);
            }
        }
        let n = self.shown_rank.len();
        let cap = me.profile.max_ground_items as usize;
        self.choose(cap);
        self.evicted = false;
        let mut c = 0;
        for i in 0..v.items.size() {
            let Some(id) = v.items.get(i) else { continue };
            let keep = self.shown_rank[c] >= 0;
            c += 1;
            if keep {
                continue;
            }
            let gi = world.ground.get(id);
            // A list past the client's buffer goes on in another packet, a deliberate deviation (design §2, U258).
            let at = o.position();
            g.item_removed(o, gi.id, gi.x - me.x, gi.y - me.y, gi.noted);
            o.entry(at, me.profile.max_packet_length);
            v.items.remove(i)?;
            world.ground.release(id);
            self.evicted = true;
        }
        v.items.tidy();
        let mut kept = 0;
        for j in 0..adding.len() {
            if self.shown_rank[c + j] >= 0 {
                adding[kept] = adding[j];
                kept += 1;
            }
        }
        adding.truncate(kept);
        Ok(n > cap)
    }

    /// Whether the regions loaded are those of the view's last ground items pass.
    fn same_item_regions(&self, v: &PlayerView) -> bool {
        v.items_region_count == self.region_count
            && v.items_regions[..self.region_count] == self.regions[..self.region_count]
    }

    // ---- ground items (GameStateUpdater.java:1124-1171) ----

    fn update_ground_items(
        &mut self,
        world: &mut GameWorld,
        me: &Viewer,
        o: &mut Outbox,
        v: &mut PlayerView,
        g: &mut dyn ViewGenerator,
    ) -> Result<(), Fault> {
        let mut changed = false;
        g.items_begin(o);
        let view_distance = self.view_distance;
        let cell = (me.x >> 3) << 16 | (me.y >> 3);
        let now = world.game_time();
        let p = world.player(me.id);
        let iron_man = p.iron_man;
        // A member of a loot-sharing party is shared an item while its owner is online and in the party, which no
        // time in the item tells, so such a viewer, now or at the last pass, never stands in place.
        let shared_loot = crate::model::ground_item::shares_loot(p);
        let same_profile = v.items_profile.as_ref().is_some_and(|was| Rc::ptr_eq(was, &me.profile));
        let mut same_mode = v.items_iron_man == iron_man && same_profile && !shared_loot && !v.items_shared_loot;
        // A view whose last pass held items back, a deliberate deviation (design §2, U257), knows only the nearest:
        // its passes take what changed in place, in the cell and regions of the last, and test everything in range
        // elsewhere.
        let held = v.items_held;
        self.load_regions(me.x, me.y);
        if held && !(v.items_cell == cell && self.same_item_regions(v)) {
            same_mode = false;
        }
        let held_pass = held && same_mode;
        let in_place = v.items_cell == cell && same_mode;
        let removals_now = world.regions.item_removals();
        self.item_removals(world, me, &v.items, same_mode, v.items_cell, v.item_removals, removals_now)?;
        let removed = self.removing.len();
        for j in 0..self.removing.len() {
            let i = self.removing[j];
            let id = v.items.get(i).ok_or_else(Fault::null_pointer)?;
            let gi = world.ground.get(id);
            let ox = gi.x - me.x;
            let oy = gi.y - me.y;
            let at = o.position();
            if !self.within_grid(me.x, me.y, gi.x, gi.y) {
                if ox > -128 && oy > -128 && ox < 128 && oy < 128 {
                    g.item_out_of_range(o, gi.id, ox, oy, gi.noted);
                } else {
                    v.clear(gi.x, gi.y);
                }
            } else {
                g.item_removed(o, gi.id, ox, oy, gi.noted);
            }
            o.entry(at, me.profile.max_packet_length);
            v.items.remove(i)?;
            world.ground.release(id);
            changed = true;
        }
        v.items.tidy();
        v.item_removals = removals_now;
        self.load_regions(me.x, me.y);
        let mut kept_regions = same_mode && v.items_region_count == self.region_count;
        for k in 0..self.region_count {
            kept_regions = kept_regions && v.items_regions[k] == self.regions[k];
        }
        let last_count = v.items_region_count;
        self.last_regions[..last_count].copy_from_slice(&v.items_regions[..last_count]);
        self.last_placed[..last_count].copy_from_slice(&v.items_placed[..last_count]);
        let same_regions = in_place && kept_regions;
        let settled = same_regions && now < v.items_until;
        let known_x = (v.items_cell >> 16) << 3;
        let known_y = (v.items_cell & 0xFFFF) << 3;
        // Past that time, an item passed over turns visible only as its owner's time runs out (item_visible_from),
        // which is its placing's time plus a fixed span, and a region's list is in the order of placing: so the ones
        // that can have turned visible since the last pass are those placed after the last pass's time less the span
        // and not after this one's, a run of the list found by its times.
        let span = world.scaled_game_ms(64000);
        let young_after = v.items_at - span - 1;
        let hidden_after = now - span - 1;
        let mut until = if settled { v.items_until } else { i64::MAX };
        let mut adding = std::mem::take(&mut self.items_adding);
        adding.clear();
        {
            let world: &GameWorld = world;
            let mut pass = ItemsPass {
                world,
                player: world.player(me.id),
                known: &v.items,
                check_packed: self.check_packed,
                view_distance,
                now,
                listed_before: -1,
                known_x,
                known_y,
                known_at: v.items_at,
                held: held_pass,
            };
            for k in 0..self.region_count {
                let region = self.regions[k];
                let listed = world.regions.items(region);
                let cells = world.regions.item_cells(region);
                let times = world.regions.item_times(region);
                if self.check_packed {
                    for (i, &id) in listed.iter().enumerate() {
                        if times[i] != world.ground.get(id).spawned_time {
                            return Err(Fault::illegal_state(format!(
                                "ground item {i} of its region has the time of another"
                            )));
                        }
                    }
                }
                let size = listed.len();
                let placed = world.regions.items_placed(region);
                // In the mode of the last pass, a region it did not list holds no item it knew: that pass's grid
                // range lies in its regions, which holds only up to a view distance of 2 (visible_regions picks one
                // neighbour per axis).
                let mut listed_before: i64 = -1;
                let mut j = 0;
                while same_mode && listed_before < 0 && j <= last_count {
                    listed_before = if j == last_count {
                        if view_distance <= 2 { 0 } else { -1 }
                    } else if self.last_regions[j] == region {
                        self.last_placed[j]
                    } else {
                        -1
                    };
                    j += 1;
                }
                pass.listed_before = listed_before;
                let since = |before: i64| (size as i64 - (size as i64).min(placed - before)).max(0) as usize;
                let mut from = 0;
                if !same_regions && listed_before > 0 {
                    // Moved: of the items placed before the last pass and too old to have turned visible since, that
                    // pass knew every one in its grid range that shows at all, so only those outside it need testing.
                    let before = since(listed_before);
                    let young = placed_after(times, 0, before, young_after);
                    self.items_tested += young as i64;
                    until = pass.items_to_add(listed, cells, 0, young, until, &mut adding, true)?;
                    from = young;
                } else if same_regions {
                    // Every item placed before the last pass that this pass could add was added by it, and items are
                    // placed at the end of a region's list, so only the last ones need testing, in the list's order.
                    from = since(v.items_placed[k]);
                    if !settled {
                        let young = placed_after(times, 0, from, young_after);
                        let hidden = placed_after(times, young, from, hidden_after);
                        self.items_tested += (hidden - young) as i64;
                        until = pass.items_to_add(listed, cells, young, hidden, until, &mut adding, false)?;
                        // The rest before the last ones stay hidden past now, none sooner than the first of them
                        // turns visible.
                        if hidden < from {
                            until = until.min(times[hidden] + span + 1);
                        }
                    }
                }
                self.items_tested += size.saturating_sub(from) as i64;
                until = pass.items_to_add(listed, cells, from, size, until, &mut adding, false)?;
                v.items_placed[k] = placed;
            }
            if self.check_packed && same_mode && !held {
                let mut full = Vec::new();
                pass.listed_before = -1;
                for k in 0..self.region_count {
                    let listed = world.regions.items(self.regions[k]);
                    let cells = world.regions.item_cells(self.regions[k]);
                    pass.items_to_add(listed, cells, 0, listed.len(), i64::MAX, &mut full, false)?;
                }
                if full != adding {
                    return Err(Fault::illegal_state(format!(
                        "the ground items added to {}{}, {adding:?}, are not the full pass's, {full:?}",
                        pass.player.username,
                        if settled {
                            " settled"
                        } else if same_regions {
                            " in place"
                        } else {
                            " moved"
                        }
                    )));
                }
            }
        }
        let cap = me.profile.max_ground_items as usize;
        if if held { removed > 0 || !adding.is_empty() } else { v.items.count() + adding.len() > cap } {
            if held_pass {
                // In place the pass found what changed; the choice is from every item in range.
                adding.clear();
                until = i64::MAX;
                let world: &GameWorld = world;
                let pass = ItemsPass {
                    world,
                    player: world.player(me.id),
                    known: &v.items,
                    check_packed: self.check_packed,
                    view_distance,
                    now,
                    listed_before: -1,
                    known_x: 0,
                    known_y: 0,
                    known_at: 0,
                    held: false,
                };
                for k in 0..self.region_count {
                    let listed = world.regions.items(self.regions[k]);
                    let cells = world.regions.item_cells(self.regions[k]);
                    self.items_tested += listed.len() as i64;
                    until = pass.items_to_add(listed, cells, 0, listed.len(), until, &mut adding, false)?;
                }
            }
            v.items_held = self.hold_items(world, me, o, v, g, &mut adding)?;
            changed |= self.evicted;
        }
        if !adding.is_empty() {
            v.items.reserve(adding.len());
        }
        for &id in &adding {
            let gi = world.ground.get(id);
            let at = o.position();
            g.item_added(o, gi.id, gi.x - me.x, gi.y - me.y, gi.noted);
            o.entry(at, me.profile.max_packet_length);
            v.items.add_tagged(id, (gi.x >> 3) << 16 | (gi.y >> 3))?;
            world.ground.hold(id);
            changed = true;
        }
        adding.clear();
        self.items_adding = adding;
        v.items_cell = cell;
        v.items_region_count = self.region_count;
        v.items_regions[..self.region_count].copy_from_slice(&self.regions[..self.region_count]);
        v.items_iron_man = iron_man;
        v.items_profile = Some(me.profile.clone());
        v.items_shared_loot = shared_loot;
        v.items_at = now;
        v.items_until = until;
        g.handler_end(o, changed);
        Ok(())
    }

    /// Into `removing`, ascending, the positions in `known` of the items the pass removes: those out of grid range,
    /// removed, or not visible to the viewer, which the set's walk meets in its order.
    ///
    /// In the last pass's mode (`same_mode`: its iron man mode and profile, no shared loot then or now), every known
    /// item lies in the grid range of that pass's cell, `last_cell`, and stays visible, since only an owner's time
    /// makes an item visible and none takes one back; and the set held no removed item after that pass. So the set's
    /// items to remove are those its entries' cells put out of grid range now, and of the rest the ones removed
    /// since, removals `from` to `to`, that it holds, which the world's log gives while it still holds them all, from
    /// the cells it keeps beside them, without reading an item, unless the walk is cheaper.
    #[allow(clippy::too_many_arguments)]
    fn item_removals(
        &mut self,
        world: &GameWorld,
        me: &Viewer,
        known: &LocalSet<ItemId>,
        same_mode: bool,
        last_cell: i32,
        from: i64,
        to: i64,
    ) -> Result<(), Fault> {
        // A logged removal costs a cell's read, a known item's walk a read of the item: some 64 cells' worth, cold.
        if !same_mode || to - from > REMOVALS_KEPT as i64 || to - from > 64 * known.count() as i64 {
            return self.walk_item_removals(world, me, known);
        }
        self.removing.clear();
        let view_distance = self.view_distance;
        let px = me.x >> 3;
        let py = me.y >> 3;
        let lx = last_cell >> 16;
        let ly = last_cell & 0xFFFF;
        let moved = lx != px || ly != py;
        if moved {
            for i in 0..known.size() {
                if known.get(i).is_none() {
                    continue;
                }
                // The entry's cell, as the pass that added it tagged it.
                let c = known.tag(i);
                let dx = (c >> 16) - px;
                let dy = (c & 0xFFFF) - py;
                if dx > view_distance || dx < -view_distance || dy > view_distance || dy < -view_distance {
                    self.removing.push(i);
                }
            }
        }
        for r in from..to {
            // Every known item lies in the last pass's grid range: one outside it is not there to find. One out of
            // range now is taken already.
            let c = world.regions.removed_item_cell(r)?;
            if self.in_grid(c, lx, ly)
                && (!moved || self.in_grid(c, px, py))
                && let Some(at) = known.position_of(world.regions.removed_item(r)?)
            {
                self.removing.push(at);
            }
        }
        self.removing.sort_unstable();
        if self.check_packed {
            let logs = std::mem::take(&mut self.removing);
            self.walk_item_removals(world, me, known)?;
            if logs != self.removing {
                return Err(Fault::illegal_state(format!(
                    "{}'s ground item removals from the log, at {logs:?}, are not the walk's, at {:?}",
                    world.player(me.id).username,
                    self.removing
                )));
            }
        }
        Ok(())
    }

    /// [`within_grid`] of a tile in `cell` and the viewer's, whose cell is (`px`, `py`), either way.
    fn in_grid(&self, cell: i64, px: i32, py: i32) -> bool {
        let dx = (cell >> 32) as i32 - px;
        let dy = cell as i32 - py;
        dx <= self.view_distance && dx >= -self.view_distance && dy <= self.view_distance && dy >= -self.view_distance
    }

    fn walk_item_removals(&mut self, world: &GameWorld, me: &Viewer, known: &LocalSet<ItemId>) -> Result<(), Fault> {
        self.removing.clear();
        let p = world.player(me.id);
        for i in 0..known.size() {
            if let Some(id) = known.get(i) {
                let gi = world.ground.get(id);
                if !self.within_grid(me.x, me.y, gi.x, gi.y) || gi.removed || item_invisible_to(world, gi, Some(p))? {
                    self.removing.push(i);
                }
            }
        }
        Ok(())
    }
}

/// Whether `m` fights the viewer `me`: its opponent, or the one whose opponent it is.
fn fights(world: &GameWorld, me: PlayerId, m: MobRef) -> bool {
    let theirs = match m {
        MobRef::Player(q) => world.player(q).mob.opponent,
        MobRef::Npc(n) => world.npc(n).mob.opponent,
    };
    world.player(me).mob.opponent == Some(m) || theirs == Some(MobRef::Player(me))
}

fn distance(me: &Viewer, x: i32, y: i32) -> i64 {
    i64::from((x - me.x).abs().max((y - me.y).abs()).min(0x7FFF))
}

/// The entries of `list` kept, by `keep`, in their order.
fn keep_marked<T>(list: &mut Vec<T>, keep: &[bool]) {
    let mut i = 0;
    list.retain(|_| {
        i += 1;
        keep[i - 1]
    });
}

/// Of `list`'s `kind`, bars or bubbles, those the viewer's client has room for: the viewer's own, those shown
/// already, then a bar of the viewer's fight, then the rest nearest first, the view's order between those as near, as
/// far as the slots go. The rest are not sent: deliberate deviations (design §2, U254, U255).
#[allow(clippy::too_many_arguments)]
fn cap_players(
    world: &GameWorld,
    me: &Viewer,
    ov: &mut Overheads,
    kind: usize,
    list: &mut Vec<PlayerId>,
    keep: &mut Vec<bool>,
    by_distance: &mut Vec<i64>,
    slots: i32,
) {
    keep.clear();
    by_distance.clear();
    for (i, &q) in list.iter().enumerate() {
        let p = world.player(q);
        if q == me.id {
            keep.push(true);
        } else if ov.is_live_player(kind, p.index) || kind == overheads::BARS && fights(world, me.id, MobRef::Player(q))
        {
            keep.push(ov.show_player(kind, p.index, true, slots));
        } else {
            keep.push(false);
            by_distance.push(distance(me, p.mob.x, p.mob.y) << 16 | i as i64);
        }
    }
    if by_distance.len() as i32 > ov.room(kind, slots) {
        by_distance.sort_unstable();
    }
    for &d in by_distance.iter() {
        let i = (d & 0xFFFF) as usize;
        keep[i] = ov.show_player(kind, world.player(list[i]).index, false, slots);
    }
    keep_marked(list, keep);
}

/// Of `casters`, into `keep`, those whose projectile the viewer's client has room for in its scene: the viewer's own;
/// a caster whose last is in flight still, the new one taking its sprite; then those aimed at the viewer; then the rest
/// nearest first, the view's order between those as near, as far as the client's projectile slots go. The rest are not
/// sent, and only what the viewer is shown changes: a deliberate deviation (design §2, U261).
fn cap_shots(
    world: &GameWorld,
    me: &Viewer,
    ov: &mut Overheads,
    casters: &[MobRef],
    keep: &mut Vec<bool>,
    by_distance: &mut Vec<i64>,
) {
    let slots = me.profile.projectile_slots;
    keep.clear();
    by_distance.clear();
    for (i, &c) in casters.iter().enumerate() {
        let (m, k) = (world.mob(c), world.mob_index(c));
        if c == MobRef::Player(me.id) {
            keep.push(true);
        } else if live_shot(ov, c, k) || m.projectile.is_some_and(|s| s.victim == MobRef::Player(me.id)) {
            keep.push(show_shot(ov, c, k, true, slots));
        } else {
            keep.push(false);
            by_distance.push(distance(me, m.x, m.y) << 16 | i as i64);
        }
    }
    if by_distance.len() as i32 > ov.room(overheads::PROJECTILES, slots) {
        by_distance.sort_unstable();
    }
    for &d in by_distance.iter() {
        let i = (d & 0xFFFF) as usize;
        let c = casters[i];
        keep[i] = show_shot(ov, c, world.mob_index(c), false, slots);
    }
}

fn live_shot(ov: &Overheads, c: MobRef, k: i32) -> bool {
    match c {
        MobRef::Player(_) => ov.is_live_player(overheads::PROJECTILES, k),
        MobRef::Npc(_) => ov.is_live_npc(overheads::PROJECTILES, k),
    }
}

fn show_shot(ov: &mut Overheads, c: MobRef, k: i32, pinned: bool, slots: i32) -> bool {
    match c {
        MobRef::Player(_) => ov.show_player(overheads::PROJECTILES, k, pinned, slots),
        MobRef::Npc(n) => ov.show_npc(overheads::PROJECTILES, n, k, pinned, slots),
    }
}

/// [`cap_players`] of the NPCs' bars, a deliberate deviation (design §2, U254).
fn cap_npc_bars(
    world: &GameWorld,
    me: &Viewer,
    ov: &mut Overheads,
    list: &mut Vec<NpcId>,
    keep: &mut Vec<bool>,
    by_distance: &mut Vec<i64>,
    slots: i32,
) {
    keep.clear();
    by_distance.clear();
    for (i, &q) in list.iter().enumerate() {
        let n = world.npc(q);
        if ov.is_live_npc(overheads::BARS, n.index) || fights(world, me.id, MobRef::Npc(q)) {
            keep.push(ov.show_npc(overheads::BARS, q, n.index, true, slots));
        } else {
            keep.push(false);
            by_distance.push(distance(me, n.mob.x, n.mob.y) << 16 | i as i64);
        }
    }
    if by_distance.len() as i32 > ov.room(overheads::BARS, slots) {
        by_distance.sort_unstable();
    }
    for &d in by_distance.iter() {
        let i = (d & 0xFFFF) as usize;
        keep[i] = ov.show_npc(overheads::BARS, list[i], world.npc(list[i]).index, false, slots);
    }
    keep_marked(list, keep);
}

/// The players a view holds, for the tests of its order.
pub fn local_players(v: &PlayerView) -> &LocalPlayers {
    &v.players
}

/// What a view's client draws over its mobs, for the tests of its caps.
pub fn overheads(v: &PlayerView) -> &Overheads {
    &v.overheads
}

/// `v` emptied, its room kept, for borrows of another lifetime: an in-place collect of no elements reuses the buffer.
/// The `filter_map` is what changes the element's lifetime; a `filter` keeps it.
#[allow(clippy::unnecessary_filter_map)]
fn relend_shown<'b>(v: Vec<PlayerInView<'_>>) -> Vec<PlayerInView<'b>> {
    v.into_iter().filter_map(|_| None).collect()
}

#[allow(clippy::unnecessary_filter_map)]
fn relend_players<'b>(v: Vec<&dyn ViewPlayer>) -> Vec<&'b dyn ViewPlayer> {
    v.into_iter().filter_map(|_| None).collect()
}

#[allow(clippy::unnecessary_filter_map)]
fn relend_lines<'b>(v: Vec<Option<ViewLine<'_>>>) -> Vec<Option<ViewLine<'b>>> {
    v.into_iter().filter_map(|_| None).collect()
}

/// [`relend_shown`] of each of the updates' lists.
fn relend_updates<'b>(u: PlayerUpdates<'_>) -> PlayerUpdates<'b> {
    let mut projectiles = u.projectiles;
    projectiles.clear();
    PlayerUpdates {
        bubbles: relend_players(u.bubbles),
        chats: relend_players(u.chats),
        chat_lines: relend_lines(u.chat_lines),
        damages: relend_players(u.damages),
        projectiles,
        appearances: relend_players(u.appearances),
        first_appearances: relend_players(u.first_appearances),
        hp_updates: relend_players(u.hp_updates),
        deferred: relend_players(u.deferred),
    }
}

#[cfg(test)]
mod relend_tests {
    use super::*;

    #[test]
    fn a_relent_list_keeps_its_room() {
        let shown: Vec<PlayerInView<'static>> = Vec::with_capacity(64);
        let at = shown.as_ptr() as usize;
        let back = relend_shown(relend_shown(shown));
        assert_eq!((back.len(), back.capacity(), back.as_ptr() as usize), (0, 64, at));
        let mut u = PlayerUpdates::new();
        u.appearances.reserve(32);
        u.projectiles.reserve(8);
        let (a, p) = (u.appearances.as_ptr() as usize, u.projectiles.as_ptr() as usize);
        let u = relend_updates(u);
        assert_eq!((u.appearances.capacity(), u.appearances.as_ptr() as usize), (32, a));
        assert_eq!((u.projectiles.capacity(), u.projectiles.as_ptr() as usize), (8, p));
    }
}
