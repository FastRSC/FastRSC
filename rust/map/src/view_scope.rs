//! What one audience of the map is sent of a world (`ViewScope.java` and its implementations, `PublicScope.java`,
//! `OwnerScope.java`, `OwnChatScope.java`, `StaffScope.java`): each row as that audience sees it, which chat lines it
//! hears, which teleport bubbles it sees, what of the ticks' times it is sent, and how the world is listed to it.
//! Java's interface and its five classes are one closed enum here.

use crate::chat_line::{self, ChatLine};
use crate::feed_world::{self, FeedWorld};
use crate::json::Value;
use crate::row::{self, Row};
use crate::world_wire::{Bubble, Memory, TickTime};
use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// A scope. Java compares `EVERYTHING`, `NOTHING`, `PUBLIC` and an `OwnerScope` by identity, a `StaffScope` and an
/// `OwnChatScope` (records) by value: so here.
#[derive(Clone, Debug)]
pub enum ViewScope {
    /// A staff member's: everything.
    Everything,
    /// Nothing at all, not even the worlds.
    Nothing,
    /// The public map's, for a viewer who has not logged in.
    Public,
    Owner(Arc<OwnerScope>),
    Staff(StaffScope),
    OwnChat(Arc<OwnChatScope>),
}

impl PartialEq for ViewScope {
    fn eq(&self, o: &ViewScope) -> bool {
        match (self, o) {
            (ViewScope::Everything, ViewScope::Everything)
            | (ViewScope::Nothing, ViewScope::Nothing)
            | (ViewScope::Public, ViewScope::Public) => true,
            (ViewScope::Owner(a), ViewScope::Owner(b)) => Arc::ptr_eq(a, b),
            (ViewScope::Staff(a), ViewScope::Staff(b)) => a == b,
            (ViewScope::OwnChat(a), ViewScope::OwnChat(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for ViewScope {}

impl Hash for ViewScope {
    fn hash<H: Hasher>(&self, h: &mut H) {
        std::mem::discriminant(self).hash(h);
        match self {
            ViewScope::Owner(a) => (Arc::as_ptr(a) as usize).hash(h),
            ViewScope::Staff(s) => s.hash(h),
            ViewScope::OwnChat(c) => c.hash(h),
            _ => {}
        }
    }
}

/// `PublicScope.HIDING_FLAGS`: in the wilderness, opted out, invisible staff. A row with any of them is not sent.
pub const HIDING_FLAGS: i64 = 1 | 2 | 4;

/// `PublicScope.BAR_STEPS`: the steps of the hits bar the game's client draws over a player's head: 30 px wide, the
/// first `hits * 30 / max` of them green (mudclient.java:6803, 2800-2802 at 273e630b6).
pub const BAR_STEPS: i64 = 30;

/// `OwnerScope.MOB_VIEW`: how far a player sees players and NPCs, in tiles (Mob.java:367-372, Point.java:210-217,
/// default.conf:103 at 273e630b6).
pub const MOB_VIEW: i32 = 15;

/// `StaffScope.OWNER`: the most senior group, which no invisible staff member is hidden from.
pub const OWNER: i64 = 0;

/// `PublicScope.SENT`: the columns each class is sent; every other column is null.
fn sent_columns(cls: &str) -> Option<&'static [usize]> {
    use row::*;
    Some(match cls {
        "players" => {
            &[KEY, ID, X, Z, DIR, IN_COMBAT, HP, LOOK, SKULLED, DMG, DMG_TICK, MSG, MSG_TICK, BUBBLE, BUBBLE_TICK, WORN]
        }
        "npcs" => &[KEY, ID, X, Z, NAME, DIR, IN_COMBAT, HP, MAX_HP, COMBAT, DMG, DMG_TICK, MSG, MSG_TICK],
        "ground" => &[KEY, ID, X, Z, AMOUNT, NOTED],
        "objects" | "walls" => &[KEY, ID, X, Z, NAME, DIR],
        _ => return None,
    })
}

/// `PublicScope.shown`: `row` as the public is sent a row of `cls` wherever it stands: its public columns, a player's
/// hits as the bar's steps, a line over its head only when said for it; none for a class the public is sent nothing
/// of, and for a ground item not every player sees.
pub fn public_shown(cls: &str, row: &Row) -> Option<Row> {
    let sent = sent_columns(cls)?;
    if cls == "ground" && !seen_by_all(row) {
        return None;
    }
    let mut out = Row::new(row::WIDTH);
    for &col in sent {
        out.copy_at(row, col);
    }
    if !said(row) {
        out.clear(row::MSG);
        out.clear(row::MSG_TICK);
    }
    if cls == "players" {
        match bar_step(row.long(row::HP), row.long(row::MAX_HP)) {
            None => out.clear(row::HP),
            Some(bar) => out.set_num(row::HP, bar),
        }
    }
    Some(out)
}

/// `PublicScope.barStep`: `hits` of `max` as the bar shows them, 0 to [`BAR_STEPS`]; none when either is not known.
pub fn bar_step(hits: Option<i64>, max: Option<i64>) -> Option<i64> {
    let (h, m) = (hits?, max?);
    if m <= 0 {
        return None;
    }
    Some((h.wrapping_mul(BAR_STEPS) / m).clamp(0, BAR_STEPS))
}

/// `PublicScope.barOnly`: whether a row holds its hits as the bar's steps: its hits without its max hits.
pub fn bar_only(row: &Row) -> bool {
    row.has(row::HP) && !row.has(row::MAX_HP)
}

/// `PublicScope.said`: whether the row's line over its head was said for it and names no player.
pub fn said(row: &Row) -> bool {
    flags(row) & (feed_world::DIALOGUE | feed_world::NAMED) == feed_world::DIALOGUE
}

/// `PublicScope.seenByAll`: whether a ground item's row says every player sees it.
pub fn seen_by_all(row: &Row) -> bool {
    flags(row) & feed_world::PUBLIC_ITEM != 0
}

/// `PublicScope.hidden`: whether a row is not sent: flagged, in the hidden area, or without a place to check.
pub fn hidden(row: &Row) -> bool {
    if !placed(row) {
        return true;
    }
    flags(row) & HIDING_FLAGS != 0 || hidden_tile(row.num(row::X), row.num(row::Z))
}

/// `PublicScope.placed`: whether a row stands on a tile of the map: its place two whole numbers, each 0 or more.
pub fn placed(row: &Row) -> bool {
    match (row.long(row::X), row.long(row::Z)) {
        (Some(x), Some(z)) => x >= 0 && x == x as i32 as i64 && z >= 0 && z == z as i32 as i64,
        _ => false,
    }
}

/// `PublicScope.withheld`: whether a row's flags hide it from the public wherever it stands.
pub fn withheld(row: &Row) -> bool {
    flags(row) & (feed_world::OPTED_OUT | feed_world::HIDDEN_STAFF) != 0
}

/// `PublicScope.invisible`: whether a row is a player gone invisible.
pub fn invisible(row: &Row) -> bool {
    flags(row) & feed_world::HIDDEN_STAFF != 0
}

fn flags(row: &Row) -> i64 {
    row.num_or(row::FLAGS, 0)
}

/// `PublicScope.hiddenTile`: whether the tile is one the public is sent nothing on.
pub fn hidden_tile(x: i64, z: i64) -> bool {
    x < 0 || x != x as i32 as i64 || z < 0 || z != z as i32 as i64 || hidden_area(x as i32, z as i32)
}

/// `HiddenArea.hidden` (game-data): the wilderness's ground and its edges drawn hidden on every floor
/// (`HiddenArea.DRAWN`, x 47 to 336, floor rows 95 to 430), and the wilderness itself (`Wilderness.contains`).
pub fn hidden_area(x: i32, z: i32) -> bool {
    const FLOOR_HEIGHT: i32 = 944;
    let row = z.rem_euclid(FLOOR_HEIGHT);
    let drawn = (47..=336).contains(&x) && (95..=430).contains(&row);
    drawn || (x < 336 && 2203i32.wrapping_sub(z.wrapping_add(1776i32.wrapping_sub(944i32.wrapping_mul(z / 944)))) > 0)
}

/// `OwnerScope`: a logged-in session's that is not staff's. Its rows are the public's, whose frames it shares; its chat
/// the lines that reach one of its characters; the details of its own characters alone. Characters are owned by name,
/// folded as [`chat_line::name`] folds one.
#[derive(Debug)]
pub struct OwnerScope {
    owned: BTreeSet<String>,
}

impl OwnerScope {
    pub fn new<S: AsRef<str>>(characters: impl IntoIterator<Item = S>) -> OwnerScope {
        OwnerScope { owned: characters.into_iter().map(|c| chat_line::name(c.as_ref())).collect() }
    }

    /// The characters' names as [`chat_line::name`] folds them, in order.
    pub fn names(&self) -> &BTreeSet<String> {
        &self.owned
    }

    pub fn owns(&self, name: Option<&str>) -> bool {
        name.is_some_and(|s| self.owned.contains(&chat_line::name(s)))
    }

    /// Whether the player of a `players` row of the feed's is one of the characters owned.
    pub fn owns_row(&self, row: &Row) -> bool {
        row.len() > row::NAME && self.owns(row.str(row::NAME))
    }
}

/// `OwnChatScope`: `rows`' scope in all but its chat, a staff member's whose own characters are `own`.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct OwnChatScope {
    pub rows: ViewScope,
    pub own: BTreeSet<String>,
}

/// `StaffScope`: what a staff member of `group` is sent: everything but what the group's reads keep from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StaffScope {
    pub group: i64,
    pub chat: bool,
    pub pms: bool,
    pub details: bool,
}

impl StaffScope {
    /// `StaffScope.of`: [`ViewScope::Everything`] itself when nothing is kept from it.
    pub fn of(group: i64, chat: bool, pms: bool, details: bool) -> ViewScope {
        if group <= OWNER && chat && pms && details {
            ViewScope::Everything
        } else {
            ViewScope::Staff(StaffScope { group, chat, pms, details })
        }
    }

    /// Whether the player of a `players` row is invisible staff the group may not see; a row that names no group is
    /// taken for the most senior's.
    pub fn hides(&self, row: &Row) -> bool {
        if row.num_or(row::FLAGS, 0) & feed_world::HIDDEN_STAFF == 0 {
            return false;
        }
        row.long(row::AMOUNT).unwrap_or(OWNER) < self.group
    }
}

fn reaches(line: &ChatLine, own: &BTreeSet<String>) -> bool {
    line.reaches(&|n| own.contains(n))
}

impl ViewScope {
    /// `ViewScope.staff`: `rows`' audience's scope for a staff member whose own characters are `own`.
    pub fn staff<S: AsRef<str>>(rows: ViewScope, own: impl IntoIterator<Item = S>) -> ViewScope {
        let own = own.into_iter().map(|n| chat_line::name(n.as_ref())).collect();
        ViewScope::OwnChat(Arc::new(OwnChatScope { rows, own }))
    }

    /// `row(cls, row)`: the row as the audience is sent it; none when it is not sent at all.
    pub fn row(&self, cls: &str, row: &Arc<Row>) -> Option<Arc<Row>> {
        match self {
            ViewScope::Everything => {
                if cls != "ground" || seen_by_all(row) {
                    return Some(row.clone());
                }
                let mut out = (**row).clone();
                if out.len() <= row::FLAGS {
                    out.resize(row::FLAGS + 1);
                }
                let f = out.long(row::FLAGS).unwrap_or(0);
                out.set_num(row::FLAGS, f | feed_world::PRIVATE_ITEM);
                Some(Arc::new(out))
            }
            ViewScope::Nothing => None,
            ViewScope::Public | ViewScope::Owner(_) => {
                if hidden(row) {
                    None
                } else {
                    public_shown(cls, row).map(Arc::new)
                }
            }
            ViewScope::OwnChat(c) => c.rows.row(cls, row),
            ViewScope::Staff(s) => {
                if cls == "players" && s.hides(row) {
                    return None;
                }
                let out = ViewScope::Everything.row(cls, row)?;
                if !s.chat && out.has(row::MSG) && !said(row) {
                    // A typed line over a head is a public line of the chat.
                    let mut o = (*out).clone();
                    o.clear(row::MSG);
                    if row::MSG_TICK < o.len() {
                        o.clear(row::MSG_TICK);
                    }
                    return Some(Arc::new(o));
                }
                Some(out)
            }
        }
    }

    /// `hears(line, sender)`: whether the audience hears `line`; `sender` its sender's row, none when the world has none.
    #[allow(clippy::only_used_in_recursion)] // Java's signature: an audience by rows hears by the sender's.
    pub fn hears(&self, line: &ChatLine, sender: Option<&Row>) -> bool {
        match self {
            ViewScope::Everything => true,
            ViewScope::Nothing | ViewScope::Public => false,
            ViewScope::Owner(o) => reaches(line, &o.owned),
            ViewScope::OwnChat(c) => reaches(line, &c.own) || c.rows.hears(line, sender),
            ViewScope::Staff(s) => {
                if &*line.kind == "private" {
                    return s.pms;
                }
                if !s.chat {
                    return false;
                }
                &*line.kind != "public" || line.invisible_group < 0 || line.invisible_group >= s.group
            }
        }
    }

    /// `distant(line)`: whether a line the audience hears is marked as reaching none of its own characters.
    pub fn distant(&self, line: &ChatLine) -> bool {
        match self {
            ViewScope::OwnChat(c) => !reaches(line, &c.own),
            _ => false,
        }
    }

    /// `rows()`: the scope whose audience this one's viewers share frames with.
    pub fn rows(&self) -> &ViewScope {
        match self {
            ViewScope::OwnChat(c) => &c.rows,
            _ => self,
        }
    }

    /// `bubble(records)`: one teleport bubble as the audience is sent it, of its records (one tile and kind, at least
    /// one); none when it is not sent.
    pub fn bubble(&self, records: &[Bubble]) -> Option<Bubble> {
        match self {
            ViewScope::Everything => {
                let first = &records[0];
                let flags = records.iter().fold(0, |f, b| f | b.flags);
                Some(Bubble { flags, ..*first })
            }
            ViewScope::Nothing => None,
            ViewScope::Public | ViewScope::Owner(_) => {
                for b in records {
                    if b.flags & HIDING_FLAGS != 0 || hidden_tile(b.x, b.z) || hidden_tile(b.about_x, b.about_z) {
                        return None;
                    }
                }
                let b = &records[0];
                Some(Bubble { x: b.x, z: b.z, kind: b.kind, flags: 0, about_x: b.x, about_z: b.z })
            }
            ViewScope::OwnChat(c) => c.rows.bubble(records),
            ViewScope::Staff(s) => {
                if s.group <= OWNER {
                    return ViewScope::Everything.bubble(records);
                }
                let seen: Vec<Bubble> =
                    records.iter().filter(|b| b.flags & feed_world::HIDDEN_STAFF == 0).cloned().collect();
                if seen.is_empty() { None } else { ViewScope::Everything.bubble(&seen) }
            }
        }
    }

    /// `ticks(ticks)`: the live ticks timed as the audience is sent them.
    pub fn ticks(&self, ticks: &[TickTime]) -> Vec<TickTime> {
        let unpeopled = || ticks.iter().map(|t| TickTime { players: -1, ..*t }).collect();
        match self {
            ViewScope::Everything => ticks.to_vec(),
            ViewScope::Nothing | ViewScope::Owner(_) => Vec::new(),
            ViewScope::Public => unpeopled(),
            ViewScope::OwnChat(c) => c.rows.ticks(ticks),
            ViewScope::Staff(s) => {
                if s.group <= OWNER {
                    ticks.to_vec()
                } else {
                    unpeopled()
                }
            }
        }
    }

    /// `memory(memory)`: the memory read as the audience is sent it.
    pub fn memory(&self, memory: &[Memory]) -> Vec<Memory> {
        match self {
            ViewScope::Everything | ViewScope::Public | ViewScope::Staff(_) => memory.to_vec(),
            ViewScope::Nothing | ViewScope::Owner(_) => Vec::new(),
            ViewScope::OwnChat(c) => c.rows.memory(memory),
        }
    }

    /// `listing(world)`: the world's entry in the audience's world picker; none when it is not shown the world.
    pub fn listing(&self, world: &FeedWorld) -> Option<Value> {
        let name = || Value::str(world.name().map_or_else(|| world.number().to_string(), str::to_string));
        match self {
            ViewScope::Everything => {
                let mut o = vec![
                    ("world".to_string(), Value::Int(i64::from(world.number()))),
                    ("name".to_string(), name()),
                    ("live".to_string(), Value::Bool(world.live())),
                    ("tick".to_string(), Value::Int(world.tick())),
                ];
                for cls in feed_world::CLASSES {
                    o.push((cls.to_string(), Value::Int(world.count(cls) as i64)));
                }
                Some(Value::Object(o))
            }
            ViewScope::Nothing => None,
            ViewScope::Public | ViewScope::Owner(_) => Some(Value::Object(vec![
                ("world".to_string(), Value::Int(i64::from(world.number()))),
                ("name".to_string(), name()),
                ("live".to_string(), Value::Bool(world.live())),
                ("players".to_string(), Value::Int(world.count_where("players", |r| !invisible(r)) as i64)),
                // World-wide totals, the wilderness's included: a count places nothing.
                ("npcs".to_string(), Value::Int(world.count("npcs") as i64)),
                ("ground".to_string(), Value::Int(world.count("ground") as i64)),
            ])),
            ViewScope::OwnChat(c) => c.rows.listing(world),
            ViewScope::Staff(s) => {
                let Some(Value::Object(mut o)) = ViewScope::Everything.listing(world) else { unreachable!() };
                let players = world.count_where("players", |r| !s.hides(r)) as i64;
                if let Some(slot) = o.iter_mut().find(|(k, _)| k == "players") {
                    slot.1 = Value::Int(players);
                }
                Some(Value::Object(o))
            }
        }
    }

    /// `ownIds(cls)`: whether the audience is sent the class's rows under ids of its own.
    pub fn own_ids(&self, cls: &str) -> bool {
        match self {
            ViewScope::Public | ViewScope::Owner(_) => cls == "players",
            ViewScope::OwnChat(c) => c.rows.own_ids(cls),
            _ => false,
        }
    }

    /// `details(row)`: whether the audience is sent what the player of `row` holds.
    pub fn details(&self, row: &Row) -> bool {
        match self {
            ViewScope::Everything => true,
            ViewScope::Nothing | ViewScope::Public => false,
            ViewScope::Owner(o) => o.owns_row(row),
            ViewScope::OwnChat(c) => c.rows.details(row),
            ViewScope::Staff(s) => s.details && !s.hides(row),
        }
    }

    /// Whether this is a [`StaffScope`].
    pub fn is_staff(&self) -> bool {
        matches!(self, ViewScope::Staff(_))
    }
}
