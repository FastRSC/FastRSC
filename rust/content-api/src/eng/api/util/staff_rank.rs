//! `StaffRank` (util/StaffRank.java): the staff plugins' tests over the deployment's staff rules, switches and
//! staff index.

use crate::api::event::rsc::handler::game_event_handler::GameEventHandler;
use crate::api::event::rsc::immediate_event::{ImmediateEvent, ImmediateEventHooks};
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::handles;
use crate::eng::{engine, world};
use crate::ext::fastrsc::server::staff::sanction_reach::SanctionReachKind;
use crate::ext::fastrsc::server::staff::staff_rules::StaffRulesCapability;
use crate::fault::{Fault, Result};
use crate::handle::Obj;
use crate::lang::{Arr, List, Set};
use fastrsc_java::string as jstr;
use fastrsc_server::model::PlayerId;
use fastrsc_server::persist::character_store::{Flag, Sanctions as Sanctions_};
use fastrsc_server::persist::{Completion, StoreError};
use fastrsc_server::protocol::names::username_to_hash;
use fastrsc_server::staff::sanction_reach::Kind;
use fastrsc_server::staff::{Capability, sanction_reach, staff_audit, staff_commands};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

fn capability(c: StaffRulesCapability) -> Capability {
    Capability::VALUES[c.ordinal() as usize]
}

/// `StaffRank.protects` (StaffRank.java:23-26): whether `username`'s stored character is staff of `staff`'s rank or
/// above, other than `staff`'s own; false for a name with no character in the realm. The test is made on the
/// target's stored group wherever the target is, a deliberate deviation (design §2, U165).
pub fn protects(cx: &Cx, staff: Player, username: Option<&str>) -> Result<bool> {
    let p = handles::player_id(staff)?;
    let username = username.ok_or_else(Fault::null)?;
    Ok(world(cx, |w| {
        let staff = w.player(p);
        w.staff_index
            .lower_equals(username)
            .is_some_and(|e| e.id != staff.database_id() && sanction_reach::protects(staff.group_id, e.group_id))
    }))
}

/// `StaffRank.seesIps` (StaffRank.java:333-335): the staff rules' one threshold for addresses and private messages,
/// a deliberate deviation (design §2, D-staff-ips).
pub fn sees_ips(cx: &Cx, staff: Player) -> Result<bool> {
    let p = handles::player_id(staff)?;
    Ok(world(cx, |w| w.staff_rules.allows(w.player(p).group_id, Capability::SeePrivate)))
}

/// `StaffRank.reaches` (StaffRank.java:345-348): the rank test of the staff plugin `plugin`'s branch for `command`
/// (`upstream`, the plugin's own), a deliberate deviation (design §2, D-staff-rules-in-game).
pub fn reaches(
    cx: &Cx,
    staff: Player,
    plugin: &str,
    command: &str,
    args: Arr<Option<String>>,
    upstream: bool,
) -> Result<bool> {
    let p = handles::player_id(staff)?;
    let plugin = format!("{}{plugin}", staff_commands::PLUGINS);
    let command = jstr::to_lower_case(command);
    let words = args.len() as usize;
    Ok(world(cx, |w| staff_commands::reaches(&w.staff_rules, &plugin, &command, words, w.player(p).group_id, upstream)))
}

/// `StaffRank.userFlagCommand` (StaffRank.java:355-360): the command that changes the user flag named `key` in
/// place of `::setcache` and `::deletecache`, a deliberate deviation (design §2, D-user-flags).
pub fn user_flag_command(_cx: &Cx, key: Option<&str>) -> Result<Option<String>> {
    let key = key.ok_or_else(Fault::null)?;
    if key == Flag::MapHidden.key() {
        return Ok(Some("::mapoptout".to_string()));
    }
    Ok(Flag::NAMES.contains(&key).then(|| "::mute".to_string()))
}

/// `StaffRank.holds` (StaffRank.java:363-365), a deliberate deviation (design §2, D-staff-rules-in-game).
pub fn holds(cx: &Cx, staff: Player, c: StaffRulesCapability) -> Result<bool> {
    let p = handles::player_id(staff)?;
    Ok(world(cx, |w| w.staff_rules.allows(w.player(p).group_id, capability(c))))
}

/// `StaffRank.item` (StaffRank.java:371-373): whether the deployment leaves the staff item's power on,
/// a deliberate deviation (design §2, D-staff-items).
pub fn item(cx: &Cx, staff: Player, item: &str) -> Result<bool> {
    handles::player_id(staff)?;
    engine(cx, |w| w.staff_switches.item_on(item))
}

/// `String.valueOf` of a row's word: the strings, numbers and constants the staff items' plugins hand over.
fn word(o: &Obj) -> Result<String> {
    Ok(match o {
        Obj::Null => "null".to_string(),
        Obj::Bool(b) => b.to_string(),
        Obj::Char(c) => c.to_string(),
        Obj::Int(n) => n.to_string(),
        Obj::Long(n) => n.to_string(),
        Obj::Str(s) => s.clone(),
        Obj::Enum(name, _) => name.to_string(),
        Obj::Double(_) | Obj::Handle(_) | Obj::Any(_) => {
            return Err(Fault::not_built("StaffRank.used of a double or an object"));
        }
    })
}

/// `StaffRank.used` (StaffRank.java:382-389): a staff item's power used, written as a staff row and posted as a
/// staff command is, a deliberate deviation (design §2, D-staff-audit).
pub fn used(cx: &Cx, staff: Player, item: &str, target: Option<Player>, what: &[Obj]) -> Result<()> {
    let p = handles::player_id(staff)?;
    let target = target.map(handles::player_id).transpose()?;
    let args = what.iter().map(word).collect::<Result<Vec<String>>>()?;
    world(cx, |w| {
        let name = target.map(|t| w.player(t).username.clone());
        staff_audit::used_on(w, p, &format!("item {item}"), name.as_deref(), &args);
    });
    Ok(())
}

/// A staff command's answer when the store cannot be read for a sanction's reach: the command changes nothing.
pub const UNREAD: &str = "The database is out of reach: nothing was changed.";

/// How long a reach's read is waited for before the command is refused, so its turn always ends and a stalled store
/// holds the world's queued sanction commands no longer (`StaffRank.READ_LIMIT`).
const READ_LIMIT_MS: i64 = 15_000;

/// A command's line for its staff member.
type Refuse = Rc<dyn Fn(&Cx, String) -> Result<()>>;
/// A command's answer.
type Then<T> = Rc<dyn Fn(&Cx, T) -> Result<()>>;
/// A command waiting for its turn.
type Start = Box<dyn FnOnce(&Cx) -> Result<()>>;

/// The world's sanction commands: whether one is in its turn, those issued since in the order issued, and the turn
/// whose command is running or finishing now, which a sanction check it makes is part of (`StaffRank.Queue`,
/// `RUNNING`).
#[derive(Default)]
pub(crate) struct Sanctions {
    current: Cell<bool>,
    waiting: RefCell<VecDeque<Start>>,
    running: RefCell<Option<Rc<Turn>>>,
}

/// One sanction command's turn: over once each of its checks has been answered or refused.
struct Turn {
    open: Cell<i32>,
}

fn queue(cx: &Cx) -> &Sanctions {
    &cx.content().sanctions
}

/// `StaffRank.outOfReach` (StaffRank.java:33-36): whether `p` may not change a stored sanction of `kind` ending
/// `stored` (-1 for good, 0 for none, else wall ms) to one ending `end` (-1 for good, 0 to lift): one they could not
/// give, below the kind's limits, is neither lifted nor shortened by them,
/// a deliberate deviation (design §2, D-sanction-reach).
fn out_of_reach(w: &fastrsc_server::model::GameWorld, p: PlayerId, kind: Kind, stored: i64, end: i64) -> bool {
    let now = w.wall_time();
    sanction_reach::refused(kind, w.player(p).group_id, stored, if end == 0 { now } else { end }, now)
}

/// `StaffRank.inTurn` (StaffRank.java:189-207): `command` as a sanction command in its turn: the world's sanction
/// commands take their turns one at a time in the order issued; a check a command makes in its own turn is part of
/// that turn and never waits. A deliberate deviation (design §2, D-sanction-reach).
fn in_turn<T: 'static>(
    cx: &Cx,
    staff: Player,
    refuse: Refuse,
    then: Then<T>,
    command: impl FnOnce(&Cx, Refuse, Then<T>) -> Result<()> + 'static,
) -> Result<()> {
    // What it hands the engine for later holds content's callbacks, and what they hold.
    crate::regions::escaped();
    let running = queue(cx).running.borrow().clone();
    if let Some(t) = running {
        return within(cx, staff, t, refuse, then, command);
    }
    let start: Start = Box::new(move |cx: &Cx| {
        let t = Rc::new(Turn { open: Cell::new(0) });
        queue(cx).current.set(true);
        within(cx, staff, t, refuse, then, command)
    });
    if !queue(cx).current.get() {
        start(cx)
    } else {
        queue(cx).waiting.borrow_mut().push_back(start);
        Ok(())
    }
}

/// `StaffRank.inQueue` (StaffRank.java:213-218): `command`, a sanction command needing no reach check, in its turn,
/// a deliberate deviation (design §2, D-sanction-reach).
pub fn in_queue(cx: &Cx, staff: Player, command: impl Fn(&Cx) -> Result<()> + 'static) -> Result<()> {
    in_turn::<()>(cx, staff, Rc::new(|_, _| Ok(())), Rc::new(|_, ()| Ok(())), move |cx, _refused, answered| {
        command(cx)?;
        answered(cx, ())
    })
}

/// Runs `f` as part of turn `t`, the turn running before put back after it.
fn as_part<R>(cx: &Cx, t: &Rc<Turn>, f: impl FnOnce() -> R) -> R {
    struct Back<'a>(&'a Sanctions, Option<Rc<Turn>>);
    impl Drop for Back<'_> {
        fn drop(&mut self) {
            *self.0.running.borrow_mut() = self.1.take();
        }
    }
    let _back = Back(queue(cx), queue(cx).running.replace(Some(t.clone())));
    f()
}

/// `StaffRank.within` (StaffRank.java:221-270): one check of turn `t`, open until it has run `refuse` or `then`, or
/// thrown.
fn within<T: 'static>(
    cx: &Cx,
    staff: Player,
    t: Rc<Turn>,
    refuse: Refuse,
    then: Then<T>,
    command: impl FnOnce(&Cx, Refuse, Then<T>) -> Result<()>,
) -> Result<()> {
    t.open.set(t.open.get() + 1);
    let closed = Rc::new(Cell::new(false));
    let close: Close = {
        let (closed, t) = (closed.clone(), t.clone());
        Rc::new(move |cx: &Cx| {
            if closed.get() {
                return Ok(());
            }
            closed.set(true);
            t.open.set(t.open.get() - 1);
            if t.open.get() == 0 { next(cx, staff) } else { Ok(()) }
        })
    };
    let refused: Refuse = {
        let (closed, t, close) = (closed.clone(), t.clone(), close.clone());
        Rc::new(move |cx: &Cx, line: String| {
            if closed.get() {
                return Ok(());
            }
            let r = {
                let _unwinding = Unwinding { cx, closed: &closed, t: &t };
                as_part(cx, &t, || refuse(cx, line))
            };
            // `finally`: the turn's close runs whatever `refuse` threw, and what it throws comes first.
            close(cx)?;
            r
        })
    };
    let answered: Then<T> = {
        let (closed, t, close) = (closed.clone(), t.clone(), close.clone());
        Rc::new(move |cx: &Cx, v: T| {
            if closed.get() {
                return Ok(());
            }
            let r = {
                let _unwinding = Unwinding { cx, closed: &closed, t: &t };
                as_part(cx, &t, || then(cx, v))
            };
            close(cx)?;
            r
        })
    };
    let _unwinding = Unwinding { cx, closed: &closed, t: &t };
    as_part(cx, &t, || {
        let r = command(cx, refused, answered);
        if r.is_err() {
            close(cx)?;
        }
        r
    })
}

/// A check of a turn under way, closed as a panic unwinds out of it as `close` closes it, but with no waiting command
/// started: the next command to start runs them after its own turn.
struct Unwinding<'a> {
    cx: &'a Cx,
    closed: &'a Cell<bool>,
    t: &'a Turn,
}

impl Drop for Unwinding<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() && !self.closed.get() {
            self.closed.set(true);
            self.t.open.set(self.t.open.get() - 1);
            if self.t.open.get() == 0 {
                queue(self.cx).current.set(false);
            }
        }
    }
}

/// `StaffRank.next` (StaffRank.java:273-286): the queue's turn over; the next command waiting started as an event,
/// the queue held for it meanwhile.
fn next(cx: &Cx, staff: Player) -> Result<()> {
    let Some(start) = queue(cx).waiting.borrow_mut().pop_front() else {
        queue(cx).current.set(false);
        return Ok(());
    };
    queue(cx).current.set(true);
    later(cx, staff, "Sanction turn", "fastrsc.content.api.util.StaffRank$1", start)
}

/// An `ImmediateEvent` of `java_class` running `run` (StaffRank.java:280-285, :311-316), added to the world's events.
fn later(cx: &Cx, staff: Player, descriptor: &str, java_class: &'static str, run: Start) -> Result<()> {
    // What it hands the engine for later holds content's callbacks, and what they hold.
    crate::regions::escaped();
    struct Hooks {
        java_class: &'static str,
        run: RefCell<Option<Start>>,
    }
    impl ImmediateEventHooks for Hooks {
        fn java_class(&self) -> &'static str {
            self.java_class
        }
        fn action(&self, cx: &Cx, _this: ImmediateEvent) -> Result<()> {
            match self.run.borrow_mut().take() {
                Some(run) => run(cx),
                None => Ok(()),
            }
        }
    }
    let world = crate::eng::api::model::entity::player::player::player_get_world(cx, staff)?;
    let event = crate::eng::api::event::rsc::immediate_event::immediate_event_new_with(
        cx,
        world,
        descriptor,
        Rc::new(Hooks { java_class, run: RefCell::new(Some(run)) }),
    )?;
    let handler = GameEventHandler(handles::make(handles::Tag::GameEventHandler, 0));
    crate::eng::api::event::rsc::handler::game_event_handler::game_event_handler_add(cx, handler, Some(event.into()))
        .map(|_| ())
}

/// `StaffRank.read` (StaffRank.java:295-319): a reach's read of the store, which the tick does not wait for live
/// ([`fastrsc_server::sql_lane::read`]): `then` with its value, or a store that fails `refuse`d with [`UNREAD`], the
/// command failing closed. Waited for where the game thread waits for its work, each run there and then; live, each
/// runs as an event at the next tick. A deliberate deviation (design §2, D-sanction-reach).
fn read<T: Send + 'static>(
    cx: &Cx,
    staff: Player,
    f: Completion<T>,
    what: &str,
    refuse: Refuse,
    then: Then<T>,
) -> Result<()> {
    // What it hands the engine for later holds content's callbacks, and what they hold.
    crate::regions::escaped();
    let waited = world(cx, |w| w.sql.waits() || w.sql.on_work()) || f.is_done();
    if waited {
        let got = f.join();
        if let Err(e @ StoreError::Unreachable(_)) = got {
            return Err(fastrsc_server::Fault::from(e).into());
        }
        return match got {
            Ok(v) => then(cx, v),
            Err(e) => {
                world(cx, |w| w.log_line(&format!("could not read {what}: {e}")));
                refuse(cx, UNREAD.to_string())
            }
        };
    }
    let content = cx.content().clone();
    let answer: fastrsc_server::sql_lane::Then<T> = Box::new(move |w, got| {
        let cx = Cx::new(content);
        cx.lend(w, || {
            let rest: Start = match got {
                Ok(v) => Box::new(move |cx: &Cx| then(cx, v)),
                Err(_) => Box::new(move |cx: &Cx| refuse(cx, UNREAD.to_string())),
            };
            later(&cx, staff, "Sanction reach", "fastrsc.content.api.util.StaffRank$2", rest)
        })
        .map_err(|f| f.to_engine())
    });
    engine(cx, |w| fastrsc_server::sql_lane::read_within(w, f, what, Some(READ_LIMIT_MS), answer))
}

fn lower(name: &str) -> String {
    jstr::to_lower_case(name)
}

/// A mute's end: -1 for good, 0 for none, else wall ms.
fn end(v: Option<i64>) -> i64 {
    v.unwrap_or(0)
}

/// `StaffRank.muteHere` (StaffRank.java:84-98): the later of `name`'s regular and global mute as the world holds it
/// now: in play for a player online here, else the later of `stored` and the world's staff index.
fn mute_here(w: &fastrsc_server::model::GameWorld, name: &str, stored: Option<&Sanctions_>) -> i64 {
    if let Some(p) = w.first_online_by_index(username_to_hash(name)) {
        let flags = &w.player(p).flags;
        return sanction_reach::later(end(flags.mute_expires), end(flags.global_mute));
    }
    let mut mute = 0;
    if let Some(s) = stored {
        mute = sanction_reach::later(s.mute_expires, s.global_mute);
    }
    if let Some(e) = w.staff_index.lower_equals(name) {
        mute = sanction_reach::later(mute, sanction_reach::later(end(e.mute_expires), end(e.global_mute)));
    }
    mute
}

/// `StaffRank.mutesOutOfReach` (StaffRank.java:50-78): `then` with those of `usernames` whose mute `staff` may not
/// change to one ending `end`, by the name lowered: none for staff at or above the limits. A player not online here is
/// read in the store as well, and the command takes its turn.
pub fn mutes_out_of_reach(
    cx: &Cx,
    staff: Player,
    usernames: List<String>,
    end_ms: i64,
    refuse: impl Fn(&Cx, String) -> Result<()> + 'static,
    then: impl Fn(&Cx, Set<String>) -> Result<()> + 'static,
) -> Result<()> {
    let p = handles::player_id(staff)?;
    let names = usernames.to_vec();
    in_turn(cx, staff, Rc::new(refuse), Rc::new(then), move |cx, refused, answer| {
        if world(cx, |w| sanction_reach::spares(Kind::Mute, w.player(p).group_id)) {
            return answer(cx, Set::hash());
        }
        let not_here: Vec<String> = world(cx, |w| {
            names.iter().filter(|n| w.first_online_by_index(username_to_hash(n)).is_none()).cloned().collect()
        });
        let rest: Then<HashMap<String, Sanctions_>> = Rc::new(move |cx: &Cx, read: HashMap<String, Sanctions_>| {
            let out = Set::hash();
            let refused: Vec<String> = world(cx, |w| {
                names
                    .iter()
                    .filter(|n| out_of_reach(w, p, Kind::Mute, mute_here(w, n, read.get(&lower(n))), end_ms))
                    .map(|n| lower(n))
                    .collect()
            });
            for n in refused {
                out.add(n);
            }
            answer(cx, out)
        });
        if not_here.is_empty() {
            return rest(cx, HashMap::new());
        }
        let f = engine(cx, |w| Ok(w.sql.store()?.sanctions(not_here)))?;
        read(cx, staff, f, "the mutes a staff command reaches", refused, rest)
    })
}

/// `StaffRank.bansOutOfReach` (StaffRank.java:110-130): `then` with those of `usernames` whose ban `staff` may not
/// change to one ending `end`, by the name lowered, each the later of the store's and the staff index's, read and
/// taking its turn as [`mutes_out_of_reach`]'s.
pub(crate) fn bans_out_of_reach(
    cx: &Cx,
    staff: Player,
    usernames: Vec<String>,
    end_ms: i64,
    refuse: Refuse,
    then: Then<HashSet<String>>,
) -> Result<()> {
    let p = handles::player_id(staff)?;
    in_turn(cx, staff, refuse, then, move |cx, refused, answer| {
        if world(cx, |w| sanction_reach::spares(Kind::Ban, w.player(p).group_id)) || usernames.is_empty() {
            return answer(cx, HashSet::new());
        }
        let f = engine(cx, |w| Ok(w.sql.store()?.sanctions(usernames.clone())))?;
        let rest: Then<HashMap<String, Sanctions_>> = Rc::new(move |cx: &Cx, read: HashMap<String, Sanctions_>| {
            let out = world(cx, |w| {
                let mut out = HashSet::new();
                for name in &usernames {
                    let s = read.get(&lower(name));
                    let e = w.staff_index.lower_equals(name);
                    let banned = sanction_reach::later(s.map_or(0, |s| s.banned), e.map_or(0, |e| e.banned));
                    if out_of_reach(w, p, Kind::Ban, banned, end_ms) {
                        out.insert(lower(name));
                    }
                }
                out
            });
            answer(cx, out)
        });
        read(cx, staff, f, "the bans a staff command reaches", refused, rest)
    })
}

/// `StaffRank.ipOutOfReach` (StaffRank.java:137-151): `then` with whether `staff` may not change `host`'s IP ban or
/// IP mute to one ending `end`, as the store holds it and the world holds it as it is answered, read and taking its
/// turn as [`mutes_out_of_reach`]'s: false for staff at or above the limits.
pub fn ip_out_of_reach(
    cx: &Cx,
    staff: Player,
    kind: SanctionReachKind,
    host: Option<&str>,
    end_ms: i64,
    refuse: impl Fn(&Cx, String) -> Result<()> + 'static,
    then: impl Fn(&Cx, bool) -> Result<()> + 'static,
) -> Result<()> {
    let p = handles::player_id(staff)?;
    let kind = Kind::VALUES[kind.ordinal() as usize];
    let mute = kind == Kind::IpMute;
    let host = host.map(str::to_string);
    in_turn(cx, staff, Rc::new(refuse), Rc::new(then), move |cx, refused, answer| {
        if world(cx, |w| sanction_reach::spares(kind, w.player(p).group_id)) {
            return answer(cx, false);
        }
        let host = host.ok_or_else(Fault::null)?;
        let (done, f) = Completion::pair();
        engine(cx, |w| {
            let filter = w.packet_filter.clone().ok_or_else(fastrsc_server::Fault::null_pointer)?;
            filter.borrow_mut().held_for_reach(mute, &host, Box::new(move |held| done.complete(Ok(held))));
            Ok(())
        })?;
        let rest: Then<i64> = Rc::new(move |cx: &Cx, held: i64| {
            let refused = engine(cx, |w| {
                let filter = w.packet_filter.clone().ok_or_else(fastrsc_server::Fault::null_pointer)?;
                let mut filter = filter.borrow_mut();
                let now = if mute { filter.ip_mutes() } else { filter.ip_bans() }.get_or_default(&host, 0);
                Ok(out_of_reach(w, p, kind, sanction_reach::later(held, now), end_ms))
            })?;
            answer(cx, refused)
        });
        read(cx, staff, f, "the IP hold a staff command reaches", refused, rest)
    })
}

/// What closes a queued command's turn, once.
type Close = Rc<dyn Fn(&Cx) -> Result<()>>;

#[cfg(test)]
mod tests {
    use super::*;

    /// A sanction command whose check panics ends its turn, so the next command starts rather than waiting forever;
    /// the turn it ran in is let go.
    #[test]
    fn a_check_that_panics_ends_its_turn() {
        let cx = Cx::new(Rc::default());
        let t = Rc::new(Turn { open: Cell::new(1) });
        queue(&cx).current.set(true);
        let closed = Cell::new(false);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _unwinding = Unwinding { cx: &cx, closed: &closed, t: &t };
            as_part(&cx, &t, || -> () { panic!("a bug in the command") })
        }));
        assert!(unwound.is_err());
        assert!(closed.get() && t.open.get() == 0);
        assert!(!queue(&cx).current.get(), "the queue's turn is over");
        assert!(queue(&cx).running.borrow().is_none());
    }

    /// A check that returns leaves its turn open for its answer.
    #[test]
    fn a_check_that_returns_leaves_its_turn_open() {
        let cx = Cx::new(Rc::default());
        let t = Rc::new(Turn { open: Cell::new(1) });
        queue(&cx).current.set(true);
        let closed = Cell::new(false);
        {
            let _unwinding = Unwinding { cx: &cx, closed: &closed, t: &t };
            as_part(&cx, &t, || ());
        }
        assert!(!closed.get() && t.open.get() == 1 && queue(&cx).current.get());
    }
}
