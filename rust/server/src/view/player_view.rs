//! What a player's client has been told is around it.

use super::local_npcs::LocalNpcs;
use super::local_players::{self, LocalPlayers};
use super::local_set::LocalSet;
use super::overheads::Overheads;
use crate::fault::Fault;
use crate::model::{GameWorld, ItemId, NpcId, ObjectId, PlayerId};
use crate::net::engine_frames::Out;
use crate::protocol::client_profile::ClientProfile;
use std::rc::Rc;

/// What a player's client has been told is around it, upstream's local sets on `Player` (Player.java:123-130), in the
/// order each entity was added. The view holds each player and each ground item it knows ([`crate::model::arena`]),
/// from the add to the drop: [`PlayerView::reset`] and [`PlayerView::release`] let go of them all.
pub struct PlayerView {
    pub(super) players: LocalPlayers,
    pub(super) npcs: LocalNpcs,
    pub(super) objects: LocalSet<ObjectId>,
    pub(super) walls: LocalSet<ObjectId>,
    pub(super) items: LocalSet<ItemId>,
    /// The tiles to clear with SEND_REMOVE_WORLD_ENTITY, entities removed out of offset range, in order: x then y,
    /// one pair an entity.
    pub(super) to_clear: Vec<i32>,
    /// `midpointRegion`: the tile the view was last loaded around, or none.
    pub(super) midpoint: Option<[i32; 2]>,

    /// The appearances the last player update had no room for, a deliberate deviation (design §2, U101), which go
    /// first in the next: the viewer's own, and the players', in their order, with each one's index as its entry
    /// holds it.
    pub(super) own_appearance_deferred: bool,
    pub(super) deferred: Vec<(PlayerId, i32)>,

    /// What the scenery and boundaries were last brought up to date against: the viewer's 8-tile cell (-1 for
    /// never), its visible regions with how many objects each had had added then, and the removals from every region
    /// they and the cells in grid range touch. While the cell and the regions stand, a pass need only add the objects
    /// added since, and remove what was removed, if any was.
    pub(super) objects_cell: i32,
    pub(super) objects_regions: [i32; 4],
    pub(super) objects_added: [i64; 4],
    pub(super) objects_region_count: usize,
    pub(super) objects_removed: i64,
    /// The world's `Regions::object_removals` then.
    pub(super) object_removals: i64,

    /// What the ground items were last brought up to date against: the viewer's 8-tile cell (-1 for never), its
    /// visible regions with how many items each had had placed in it then, its iron man mode and client profile,
    /// whether it shared a party's loot, the game time of that pass, and the soonest an item it passed over turns
    /// visible as its owner's time runs out. While the cell, the mode and the profile stand and the viewer shares no
    /// loot then or now, only an item's removal takes a known one out; with the regions too, the add pass need only
    /// test the items placed since, and, once that time has come, the ones young enough to have turned visible since.
    pub(super) items_cell: i32,
    pub(super) items_regions: [i32; 4],
    pub(super) items_placed: [i64; 4],
    pub(super) items_region_count: usize,
    pub(super) items_iron_man: i32,
    /// `::setversion` gives the player a new profile, whose item ids may stop short of the old one's.
    pub(super) items_profile: Option<Rc<ClientProfile>>,
    pub(super) items_shared_loot: bool,
    pub(super) items_at: i64,
    pub(super) items_until: i64,
    /// The world's `Regions::item_removals` then.
    pub(super) item_removals: i64,

    /// Whether the last pass of each list held back what its client has no room for: such a view knows only the
    /// nearest, and its next pass chooses again from everything in range, a deliberate deviation (design §2, U257).
    pub(super) items_held: bool,
    pub(super) objects_held: bool,
    pub(super) walls_held: bool,

    /// The players' and the NPCs' indices whose chat its updates carried since [`PlayerView::seen`] last read them,
    /// when kept.
    pub(super) heard_players: Vec<i32>,
    pub(super) heard_npcs: Vec<i32>,

    /// What its client draws over the mobs in its lists, and the chat lines waiting for room.
    /// Deliberate deviations (design §2, U254, U255, U256).
    pub(super) overheads: Overheads,
}

/// The lists of [`PlayerView::seen`].
const LISTS: i32 = 7;

/// The most entries a record of [`PlayerView::check`] holds: a record's length is a u16.
const CHECK_ENTRIES: usize = 4096;

impl Default for PlayerView {
    fn default() -> PlayerView {
        PlayerView {
            players: LocalPlayers::new(),
            npcs: LocalNpcs::new(),
            objects: LocalSet::new(),
            walls: LocalSet::new(),
            items: LocalSet::new(),
            to_clear: Vec::new(),
            midpoint: None,
            own_appearance_deferred: false,
            deferred: Vec::new(),
            objects_cell: -1,
            objects_regions: [0; 4],
            objects_added: [0; 4],
            objects_region_count: 0,
            objects_removed: 0,
            object_removals: 0,
            items_cell: -1,
            items_regions: [0; 4],
            items_placed: [0; 4],
            items_region_count: 0,
            items_iron_man: 0,
            items_profile: None,
            items_shared_loot: false,
            items_at: 0,
            items_until: 0,
            item_removals: 0,
            items_held: false,
            objects_held: false,
            walls_held: false,
            heard_players: Vec::new(),
            heard_npcs: Vec::new(),
            overheads: Overheads::default(),
        }
    }
}

impl PlayerView {
    /// Boxed: the update lends each player's view out and back, two pointers swapped rather than the whole view.
    pub fn new() -> Box<PlayerView> {
        Box::default()
    }

    pub(super) fn clear(&mut self, x: i32, y: i32) {
        self.to_clear.push(x);
        self.to_clear.push(y);
    }

    /// None left to clear; a buffer a crowd of entities grew goes back.
    pub(super) fn cleared(&mut self) {
        if self.to_clear.capacity() > 256 {
            self.to_clear = Vec::new();
        }
        self.to_clear.clear();
    }

    /// `p`, whose entry's index is `k`, waits for the next player update.
    pub(super) fn defer(&mut self, p: PlayerId, k: i32) {
        debug_assert!(self.deferred.len() < local_players::CAPACITY);
        self.deferred.push((p, k));
    }

    pub fn sees_npc(&self, n: NpcId) -> bool {
        self.npcs.contains(n)
    }

    pub fn sees_item(&self, g: ItemId) -> bool {
        self.items.contains(g)
    }

    pub fn npcs(&self) -> impl Iterator<Item = NpcId> + '_ {
        self.npcs.iter()
    }

    pub fn players(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.players.iter()
    }

    /// None heard since: the viewer was given no view this tick.
    pub fn heard_read(&mut self) {
        self.heard_players.clear();
        self.heard_npcs.clear();
    }

    /// Entries `from` on of list `list` of [`PlayerView::seen`], at most `most`, into `o`; their count.
    fn list(&self, world: &GameWorld, list: i32, from: usize, most: usize, o: &mut Out) -> Result<usize, Fault> {
        let mut n = 0;
        match list {
            0 => {
                let mut i = from;
                while i < self.players.size() && n < most {
                    let p = self.players.get(i).ok_or_else(Fault::null_pointer)?;
                    o.u16(world.player(p).index);
                    i += 1;
                    n += 1;
                }
            }
            1 => {
                let mut i = from;
                while i < self.npcs.size() && n < most {
                    let id = self.npcs.get(i).ok_or_else(Fault::null_pointer)?;
                    o.u16(world.npc(id).index);
                    i += 1;
                    n += 1;
                }
            }
            2 => {
                // A set's places hold none for an entry removed since it was last compacted.
                let mut e = 0;
                for i in 0..self.items.size() {
                    if n >= most {
                        break;
                    }
                    let Some(id) = self.items.get(i) else { continue };
                    e += 1;
                    if e - 1 < from {
                        continue;
                    }
                    let g = world.ground.get(id);
                    o.u16(g.x).u16(g.y).u16(g.id);
                    n += 1;
                }
            }
            3 | 4 => {
                let l = if list == 3 { &self.objects } else { &self.walls };
                let mut e = 0;
                for i in 0..l.size() {
                    if n >= most {
                        break;
                    }
                    let Some(id) = l.get(i) else { continue };
                    e += 1;
                    if e - 1 < from {
                        continue;
                    }
                    let w = world.scenery_changes.get(id);
                    o.u16(w.x()).u16(w.y()).u16(w.id()).u8(w.direction());
                    n += 1;
                }
            }
            5 => {
                for &index in self.heard_players.iter().skip(from).take(most) {
                    o.u16(index);
                    n += 1;
                }
            }
            _ => {
                for &index in self.heard_npcs.iter().skip(from).take(most) {
                    o.u16(index);
                    n += 1;
                }
            }
        }
        Ok(n)
    }

    /// What it holds, into `o` for the hosted engine's checks, each list a u16 count first: the players' and the
    /// NPCs' server indices, in its order; the ground items' tiles and ids; the scenery's and the boundaries' tiles,
    /// ids and directions; and the players and the NPCs whose chat its updates carried since the last call, in their
    /// order, which it forgets.
    pub fn seen(&mut self, world: &GameWorld, o: &mut Out) -> Result<(), Fault> {
        for k in 0..LISTS {
            let at = o.size();
            o.u16(0);
            let n = self.list(world, k, 0, usize::MAX, o)?;
            o.put_u16(at, n as i32);
        }
        self.heard_read();
        Ok(())
    }

    /// [`PlayerView::seen`] as a hosted seat's records of `kind` (`hosted_generator::VIEW_CHECK`): each `u16` length,
    /// the kind, `u8 list, u16 count` and the entries, a list over as many records as it takes.
    pub fn check(&mut self, world: &GameWorld, o: &mut Out, kind: i32) -> Result<(), Fault> {
        for k in 0..LISTS {
            let mut from = 0;
            loop {
                let at = o.size();
                o.u16(0).u8(kind).u8(k).u16(0);
                let n = self.list(world, k, from, CHECK_ENTRIES, o)?;
                o.put_u16(at, (o.size() - at) as i32);
                o.put_u16(at + 4, n as i32);
                from += n;
                if n != CHECK_ENTRIES {
                    break;
                }
            }
        }
        self.heard_read();
        Ok(())
    }
}

impl GameWorld {
    /// The holds of `view`'s players and ground items let go, the view left knowing nothing: for a player that has
    /// left the world, whose view nothing reads again.
    pub fn release_view(&mut self, view: &mut PlayerView) {
        let old = std::mem::take(view);
        for p in old.players.iter() {
            self.release_player(p);
        }
        for g in old.items.iter() {
            self.ground.release(g);
        }
    }

    /// `PlayerView.reset`: the client knows nothing around it, as a player that has just joined: every entity in
    /// range goes as new at the next update, the region with them, and the player's own appearance. A bot channel's
    /// reattach (docs/bot-transport.md §3.10), a deliberate deviation (design §2, D-bot-reattach).
    pub fn reset_view(&mut self, p: PlayerId) {
        let mut view = std::mem::take(&mut self.player_mut(p).view);
        self.reset_view_of(&mut view);
        self.player_mut(p).view = view;
    }

    /// [`GameWorld::reset_view`] of `view`, one no player holds as its own: an attached session's (D-attach).
    pub fn reset_view_of(&mut self, view: &mut PlayerView) {
        view.npcs = LocalNpcs::new();
        view.midpoint = None;
        view.overheads = Overheads::default();
        self.keep_npcs_only(view);
    }

    /// `PlayerView.keepNpcsOnly` of `p`'s view: all but its NPCs and its zone forgotten, the view of a player a hosted
    /// seat plays from now on, whose view moves as a seat's (docs/hosted-engine.md §4).
    /// A deliberate deviation (design §2, D-attach).
    pub fn keep_npcs_only_view(&mut self, p: PlayerId) {
        let mut view = std::mem::take(&mut self.player_mut(p).view);
        self.keep_npcs_only(&mut view);
        self.player_mut(p).view = view;
    }

    /// `PlayerView.keepNpcsOnly`: `view` holds its NPCs, its zone and what it heard alone, its own appearance to come;
    /// the holds of its players and ground items let go.
    pub fn keep_npcs_only(&mut self, view: &mut PlayerView) {
        let kept = PlayerView {
            npcs: std::mem::take(&mut view.npcs),
            midpoint: view.midpoint,
            own_appearance_deferred: true,
            heard_players: std::mem::take(&mut view.heard_players),
            heard_npcs: std::mem::take(&mut view.heard_npcs),
            overheads: std::mem::take(&mut view.overheads),
            ..PlayerView::default()
        };
        let mut old = std::mem::replace(view, kept);
        self.release_view(&mut old);
    }

    /// [`PlayerView::seen`] of `p`'s view.
    pub fn view_seen(&mut self, p: PlayerId, o: &mut Out) -> Result<(), Fault> {
        let mut view = std::mem::take(&mut self.player_mut(p).view);
        let seen = view.seen(self, o);
        self.player_mut(p).view = view;
        seen
    }

    /// [`PlayerView::check`] of `p`'s view.
    pub fn view_check(&mut self, p: PlayerId, o: &mut Out, kind: i32) -> Result<(), Fault> {
        let mut view = std::mem::take(&mut self.player_mut(p).view);
        let checked = view.check(self, o, kind);
        self.player_mut(p).view = view;
        checked
    }
}
