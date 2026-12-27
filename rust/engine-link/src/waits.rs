//! The hosted bots a realm waits to let in (docs/hosted-engine.md §12.5, docs/self-hosted-bots.md §3.3): each bot of
//! our engine whose seat went for what holds it rather than stops it ([`crate::hold`]), and each hosted-family channel
//! of a launcher link whose OPEN found its world full, waits here until a slot or a while lets it in. The order is
//! decided here, where the slots are, for both alike: a realm's hub and its bot transport share one [`Slots`].
//!
//! - **A full world** wakes its waiters as its slots free, one a slot, taken round its waiters' owners in turn and
//!   each owner's in the order they began to wait: an owner with many waiting takes no more of the slots than one
//!   with one, and none waits for ever while slots free. A hosted bot and any other client take a slot alike.
//! - **The online limit** wakes the earliest waiter of an owner as one of the owner's bots leaves, and each after a
//!   while besides, the owner's own clients being out of the hub's sight.
//! - **Anything else** (a time-out, a lost link, a restart, a refusal of the moment, the engine's own fault) tries
//!   again after a while, twice as long each time to a cap, each wait drawn between half of it and the whole.
//! - **An idle logout** waits not here but in its row (backbone's `hosted_desired`), which its realm's reader runs
//!   again once its back-off passes, through a reboot or a restart.
//!
//! At most [`WAKES_A_TICK`] waiters of a world wake a tick, so a world's bots coming back spread over its ticks. A woken
//! waiter whose answer does not come within [`WOKEN_TICKS`] is woken again. Ticks are each world's own.
//! A deliberate deviation (design §2, D-hosted-engine).

use crate::Hold;
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Who waits: a bot of our engine, by its number, or a held OPEN of a launcher link's hosted-family channel, by the
/// number its bot transport gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Waiter {
    Bot(i64),
    Open(u64),
}

impl Waiter {
    /// What draws its waits apart from the others'.
    fn seed(self) -> i64 {
        match self {
            Waiter::Bot(id) => id,
            Waiter::Open(n) => !(n as i64),
        }
    }

    pub fn is_bot(&self) -> bool {
        matches!(self, Waiter::Bot(_))
    }

    pub fn is_open(&self) -> bool {
        matches!(self, Waiter::Open(_))
    }
}

/// The most waiters of a world woken in one of its ticks.
pub const WAKES_A_TICK: usize = 8;
/// Ticks a woken bot's engine has to tell what became of it before it is woken again.
pub const WOKEN_TICKS: i32 = 100;
/// The first wait of a bot trying again, in ticks, and the longest.
pub const AGAIN_FIRST: i32 = 4;
pub const AGAIN_MOST: i32 = 192;
/// The wait of a bot held by its owner's online limit before it tries anyway, the first and the longest.
pub const LIMIT_FIRST: i32 = 48;
pub const LIMIT_MOST: i32 = 480;

#[derive(Clone, Debug)]
struct Waiting {
    world: i32,
    user: String,
    hold: Hold,
    /// When it began to wait, in the order of all: its place among its owner's.
    since: u64,
    /// Its tries since it began to wait.
    tries: u32,
    /// The tick it tries again at by itself; none for a full world's, which a slot wakes.
    due: Option<i32>,
    /// The tick it was woken, its engine's answer not come yet.
    woken: Option<i32>,
}

/// The waiters, by who they are.
#[derive(Default)]
pub struct Waits {
    bots: HashMap<Waiter, Waiting>,
    /// Each world's owners with a bot waiting for a slot, the next to take one first.
    turns: HashMap<i32, VecDeque<String>>,
    next: u64,
}

/// A wait of `base` ticks, twice as long each try to `most`, drawn between half of it and the whole by the bot and
/// the try.
fn after(id: Waiter, tries: u32, base: i32, most: i32) -> i32 {
    backoff(id.seed(), tries, base, most)
}

/// A wait of `base` ticks, twice as long each try to `most`, drawn between half of it and the whole by `id` (what
/// draws one waiter's waits apart from the others') and the try: the hub's, and a self-hosted engine's own for its
/// bots ([`AGAIN_FIRST`] to [`AGAIN_MOST`], [`LIMIT_FIRST`] to [`LIMIT_MOST`]).
pub fn backoff(id: i64, tries: u32, base: i32, most: i32) -> i32 {
    let whole = base.saturating_mul(1 << tries.min(16)).min(most).max(1);
    let mut h = (id as u64 ^ u64::from(tries).rotate_left(32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= h >> 29;
    let half = whole / 2;
    half + (h % (whole - half + 1) as u64) as i32
}

impl Waits {
    /// `id` of `user` on world `world` waits for `hold`, told at the world's tick `tick`: one woken and held again
    /// tries once more, its place among its owner's kept. Whether it began to wait now.
    pub fn wait(&mut self, id: Waiter, world: i32, user: &str, hold: Hold, tick: i32) -> bool {
        let began = match self.bots.get_mut(&id) {
            Some(w) if w.world == world => {
                if w.woken.take().is_some() {
                    w.tries += 1;
                }
                w.hold = hold;
                false
            }
            _ => {
                self.next += 1;
                let w =
                    Waiting { world, user: user.to_string(), hold, since: self.next, tries: 0, due: None, woken: None };
                self.bots.insert(id, w);
                true
            }
        };
        let w = self.bots.get_mut(&id).expect("put above");
        w.due = match hold {
            Hold::Full => None,
            Hold::Limit => Some(tick + after(id, w.tries, LIMIT_FIRST, LIMIT_MOST)),
            Hold::Again | Hold::Idle => Some(tick + after(id, w.tries, AGAIN_FIRST, AGAIN_MOST)),
        };
        if hold == Hold::Full {
            let turns = self.turns.entry(world).or_default();
            if !turns.contains(&w.user) {
                turns.push_back(w.user.clone());
            }
        }
        began
    }

    /// `id` waits no more: it is in, stopped for good, or wanted no more. Whether it was waiting.
    pub fn done(&mut self, id: Waiter) -> bool {
        self.bots.remove(&id).is_some()
    }

    /// Whether `id` waits.
    pub fn waits(&self, id: Waiter) -> bool {
        self.bots.contains_key(&id)
    }

    /// What `id` waits for, and its tries; none for none.
    pub fn of(&self, id: Waiter) -> Option<(Hold, u32)> {
        self.bots.get(&id).map(|w| (w.hold, w.tries))
    }

    /// One of `user`'s bots left a world: the earliest of theirs held by their online limit, not woken yet, wakes at
    /// its world's next tick.
    pub fn left(&mut self, user: &str) {
        let first = self
            .bots
            .values_mut()
            .filter(|w| w.user == user && w.hold == Hold::Limit && w.woken.is_none())
            .min_by_key(|w| w.since);
        if let Some(w) = first {
            w.due = Some(i32::MIN);
        }
    }

    /// World `world` is gone: its waiters with it, run again as it comes back.
    pub fn world_gone(&mut self, world: i32) {
        self.bots.retain(|_, w| w.world != world);
        self.turns.remove(&world);
    }

    /// The waiters of world `world` to wake at its tick `tick`, `free` the slots a login may take there now: those
    /// whose wait is over, then a slot's worth of those waiting for one, at most [`WAKES_A_TICK`] in all.
    pub fn wake(&mut self, world: i32, tick: i32, free: i64) -> Vec<Waiter> {
        let mut out = Vec::new();
        let mut flying: i64 = 0;
        let mut due: Vec<(i32, u64, Waiter)> = Vec::new();
        for (&id, w) in self.bots.iter_mut().filter(|(_, w)| w.world == world) {
            if let Some(at) = w.woken {
                if tick.wrapping_sub(at) < WOKEN_TICKS {
                    flying += i64::from(w.hold == Hold::Full);
                    continue;
                }
                // Its engine said nothing: woken again, now, or with the next slot for one waiting for a slot.
                w.woken = None;
                if w.hold == Hold::Full {
                    let turns = self.turns.entry(world).or_default();
                    if !turns.contains(&w.user) {
                        turns.push_back(w.user.clone());
                    }
                } else {
                    w.due = Some(i32::MIN);
                }
            }
            if let Some(d) = w.due
                && d <= tick
            {
                due.push((d, w.since, id));
            }
        }
        due.sort_unstable();
        for (_, _, id) in due {
            if out.len() == WAKES_A_TICK {
                break;
            }
            let w = self.bots.get_mut(&id).expect("listed above");
            flying += i64::from(w.hold == Hold::Full);
            w.woken = Some(tick);
            out.push(id);
        }
        let mut slots = free - flying;
        while slots > 0 && out.len() < WAKES_A_TICK {
            let Some(turns) = self.turns.get_mut(&world) else { break };
            let Some(user) = turns.pop_front() else { break };
            let mut theirs: Vec<(u64, Waiter)> = self
                .bots
                .iter()
                .filter(|(_, w)| w.world == world && w.user == user && w.hold == Hold::Full && w.woken.is_none())
                .map(|(&id, w)| (w.since, id))
                .collect();
            if theirs.is_empty() {
                continue;
            }
            theirs.sort_unstable();
            let id = theirs[0].1;
            self.bots.get_mut(&id).expect("listed above").woken = Some(tick);
            out.push(id);
            slots -= 1;
            if theirs.len() > 1 {
                turns.push_back(user);
            }
        }
        out
    }
}

/// One realm's [`Waits`], shared by what lets its worlds' players in: the hub of our engine's links and the bot
/// transport's worlds, so both kinds of waiter are woken in one order where the slot is granted. Each world's waiters
/// are woken once a tick, by whichever of the two asks first at that tick's end, each taking its own kind.
#[derive(Default)]
pub struct Slots {
    inner: Mutex<Woken>,
}

#[derive(Default)]
struct Woken {
    waits: Waits,
    /// Each world's last tick woken, and those woken then that their own side has not taken yet.
    woken: HashMap<i32, (i32, Vec<Waiter>)>,
}

/// The waits, held.
pub struct Held<'a>(MutexGuard<'a, Woken>);

impl std::ops::Deref for Held<'_> {
    type Target = Waits;
    fn deref(&self) -> &Waits {
        &self.0.waits
    }
}

impl std::ops::DerefMut for Held<'_> {
    fn deref_mut(&mut self) -> &mut Waits {
        &mut self.0.waits
    }
}

impl Slots {
    pub fn lock(&self) -> Held<'_> {
        Held(self.inner.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// World `world`'s tick `tick` ended, `free` the slots a login may take there: the waiters of `kind` woken then.
    /// The first to ask at a tick wakes the world's waiters ([`Waits::wake`]); each side takes its own.
    pub fn woken(&self, world: i32, tick: i32, free: i64, kind: fn(&Waiter) -> bool) -> Vec<Waiter> {
        let mut g = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let Woken { waits, woken } = &mut *g;
        let at = woken.entry(world).or_insert((tick.wrapping_sub(1), Vec::new()));
        if at.0 != tick {
            *at = (tick, waits.wake(world, tick, free));
        }
        let (mine, rest): (Vec<Waiter>, Vec<Waiter>) = at.1.drain(..).partition(kind);
        at.1 = rest;
        mine
    }

    /// World `world` is gone: its waiters with it.
    pub fn world_gone(&self, world: i32) {
        let mut g = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        g.waits.world_gone(world);
        g.woken.remove(&world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(id: i64) -> Waiter {
        Waiter::Bot(id)
    }

    fn bots(ids: &[Waiter]) -> Vec<i64> {
        ids.iter()
            .map(|w| match w {
                Waiter::Bot(id) => *id,
                Waiter::Open(n) => -(*n as i64),
            })
            .collect()
    }

    /// The owners of the waiters woken, in order.
    fn owners(ids: &[Waiter]) -> String {
        bots(ids).iter().map(|id| if id.abs() < 100 { 'a' } else { 'b' }).collect()
    }

    #[test]
    fn a_full_worlds_slots_go_round_its_waiters_owners_in_turn_each_owners_in_the_order_they_waited() {
        let mut w = Waits::default();
        for id in 1..=6 {
            w.wait(b(id), 1, "a", Hold::Full, 0);
        }
        w.wait(b(101), 1, "b", Hold::Full, 0);
        w.wait(b(102), 1, "b", Hold::Full, 0);
        assert!(w.wake(1, 1, 0).is_empty(), "no slot, none woken");
        let mut order = Vec::new();
        for tick in 2..20 {
            // One slot frees a tick; each woken bot gets in at once.
            let woken = w.wake(1, tick, 1);
            for &id in &woken {
                w.done(id);
            }
            order.extend(woken);
        }
        assert_eq!(owners(&order), "ababaaaa", "round the owners, the one with many no more often: {order:?}");
        assert_eq!(bots(&order[..4]), [1, 101, 2, 102], "each owner's in the order they began to wait");
    }

    #[test]
    fn a_woken_bot_refused_again_keeps_its_place_and_no_owner_waits_for_ever() {
        let mut w = Waits::default();
        w.wait(b(1), 1, "a", Hold::Full, 0);
        w.wait(b(2), 1, "a", Hold::Full, 0);
        w.wait(b(101), 1, "b", Hold::Full, 0);
        assert_eq!(w.wake(1, 1, 1), [b(1)]);
        assert!(w.wake(1, 2, 1).is_empty(), "its slot counted as taken while its login goes");
        // A person took the slot first: refused again, it waits on, first of its owner's.
        assert!(!w.wait(b(1), 1, "a", Hold::Full, 3), "the same wait");
        assert_eq!(w.of(b(1)), Some((Hold::Full, 1)));
        assert_eq!(w.wake(1, 4, 1), [b(101)], "the other owner's turn");
        w.done(b(101));
        assert_eq!(w.wake(1, 5, 1), [b(1)], "then its own again, before its owner's later one");
        w.done(b(1));
        assert_eq!(w.wake(1, 6, 1), [b(2)]);
    }

    #[test]
    fn slots_wake_at_most_so_many_a_tick_and_a_woken_bot_its_engine_forgot_is_woken_again() {
        let mut w = Waits::default();
        for id in 1..=20 {
            w.wait(b(id), 1, &format!("u{id}"), Hold::Full, 0);
        }
        assert_eq!(w.wake(1, 1, 1000).len(), WAKES_A_TICK, "spread over ticks");
        assert_eq!(w.wake(1, 2, 1000).len(), WAKES_A_TICK);
        assert_eq!(w.wake(1, 3, 1000).len(), 4);
        assert!(w.wake(1, 4, 1000).is_empty(), "all woken, their logins going");
        assert_eq!(w.wake(1, 1 + WOKEN_TICKS, 1000).len(), WAKES_A_TICK, "unanswered: woken again");
    }

    #[test]
    fn a_bot_trying_again_waits_longer_each_try_to_a_cap_drawn_apart_from_the_others() {
        let mut w = Waits::default();
        assert!(w.wait(b(7), 1, "a", Hold::Again, 0), "began to wait");
        let mut tick = 0;
        let mut waits = Vec::new();
        for _ in 0..12 {
            let at = (tick..tick + 1000).find(|&t| !w.wake(1, t, 0).is_empty()).expect("woken in time");
            waits.push(at - tick);
            tick = at + 1;
            w.wait(b(7), 1, "a", Hold::Again, tick);
        }
        assert!(waits[0] >= AGAIN_FIRST / 2 && waits[0] <= AGAIN_FIRST + 1, "{waits:?}");
        assert!(waits.iter().all(|&t| t <= AGAIN_MOST + 1), "capped: {waits:?}");
        assert!(waits[11] >= AGAIN_MOST / 2, "longer each try: {waits:?}");
        let starts: std::collections::HashSet<i32> =
            (1..50).map(|id| after(b(id), 3, AGAIN_FIRST, AGAIN_MOST)).collect();
        assert!(starts.len() > 10, "bots woken apart, not on one tick: {starts:?}");
    }

    #[test]
    fn one_of_an_owners_bots_leaving_wakes_the_earliest_held_by_their_limit() {
        let mut w = Waits::default();
        w.wait(b(1), 1, "a", Hold::Limit, 0);
        w.wait(b(2), 2, "a", Hold::Limit, 0);
        w.wait(b(101), 1, "b", Hold::Limit, 0);
        assert!(w.wake(1, 1, 0).is_empty() && w.wake(2, 1, 0).is_empty(), "not before a while");
        w.left("a");
        assert_eq!(w.wake(1, 2, 0), [b(1)], "its owner's earliest");
        assert!(w.wake(2, 2, 0).is_empty(), "one left, one woken");
        let net = (3..2000).find(|&t| w.wake(2, t, 0) == [b(2)]).expect("tried in a while anyway");
        assert!(net <= LIMIT_FIRST + 3, "{net}");
    }

    #[test]
    fn a_world_gone_takes_its_waiters_with_it() {
        let mut w = Waits::default();
        w.wait(b(1), 1, "a", Hold::Again, 0);
        w.wait(b(2), 2, "a", Hold::Full, 0);
        w.world_gone(2);
        assert!(w.waits(b(1)) && !w.waits(b(2)));
        assert!(w.wake(2, 10, 100).is_empty());
    }

    #[test]
    fn a_full_worlds_bots_and_held_opens_wait_in_one_order_round_their_owners() {
        let slots = Slots::default();
        {
            let mut w = slots.lock();
            // Owner a: three of our engine's bots; owner b: three held OPENs of a launcher link; owner c: one of each.
            for id in 1..=3 {
                w.wait(b(id), 1, "a", Hold::Full, 0);
            }
            for n in 101..=103 {
                w.wait(Waiter::Open(n), 1, "b", Hold::Full, 0);
            }
            w.wait(Waiter::Open(50), 1, "c", Hold::Full, 0);
            w.wait(b(51), 1, "c", Hold::Full, 0);
        }
        let mut order = Vec::new();
        for tick in 1..20 {
            // The transport's world asks first at its flush point, the hub at its tick's end: one wake between them.
            let opens = slots.woken(1, tick, 1, Waiter::is_open);
            let bots = slots.woken(1, tick, 1, Waiter::is_bot);
            assert!(opens.len() + bots.len() <= 1, "one slot, one woken: {opens:?} {bots:?}");
            assert!(slots.woken(1, tick, 1, Waiter::is_open).is_empty(), "woken once a tick");
            for id in opens.iter().chain(&bots) {
                slots.lock().done(*id);
            }
            order.extend(opens.into_iter().chain(bots));
        }
        assert_eq!(
            order,
            [b(1), Waiter::Open(101), Waiter::Open(50), b(2), Waiter::Open(102), b(51), b(3), Waiter::Open(103)],
            "round the owners whatever carries their bots, each owner's in the order they began to wait"
        );
    }

    #[test]
    fn a_woken_open_its_side_never_took_is_woken_again() {
        let slots = Slots::default();
        slots.lock().wait(Waiter::Open(1), 1, "a", Hold::Full, 0);
        assert!(slots.woken(1, 1, 1, Waiter::is_bot).is_empty(), "the hub has none of its own");
        assert_eq!(slots.woken(1, 1 + WOKEN_TICKS, 1, Waiter::is_open), [Waiter::Open(1)]);
        slots.world_gone(1);
        assert!(!slots.lock().waits(Waiter::Open(1)));
    }
}
