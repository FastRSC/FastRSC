//! Upstream's system update: the shutdown and restart countdowns (Server.java:981-1049), `closeProcess` over every
//! world of this process (Server.java:169-194) and the daily shutdown (Server.java:900-920, DailyShutdownEvent.java,
//! DailyEvent.java). A countdown that ends marks the world shutting down; the host that ticks it live stops it then,
//! as upstream's main thread does at its next poll (Server.java:231-241, :320-329), and starts it again for a
//! restart. A host stepping the world in lockstep stops nothing, as the reference's embedded boot has no such thread.

use crate::GameServer;
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::model::{GameWorld, PlayerId};
use crate::player::items;
use crate::protocol::outbound;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

/// The status a process exits with once its worlds have stopped for the daily shutdown, which its host is to start
/// again: upstream leaves that to a cron (uranium.conf:71), the systemd unit restarts this status.
pub const DAILY_REBOOT_STATUS: i32 = 3;

/// Work for a world's game thread, between its ticks.
pub type Work = Box<dyn FnOnce(&mut GameServer) + Send>;

/// Every world's countdown in a process, as upstream's `serversList` is every server of its process, and the last
/// panic in a player's turn one of its worlds played on past ([`crate::game_server::PlayerPanics`]).
#[derive(Default)]
pub struct Process {
    worlds: Mutex<Vec<Arc<Shared>>>,
    daily_reboot: AtomicBool,
    caught: Mutex<Option<std::time::Instant>>,
}

impl Process {
    /// Whether a world may play on past a panic in a player's turn, caught `now`: not where one of the process's
    /// worlds did within `window` before it, which is a stop. One let through starts the window again.
    pub fn catch_panic(&self, now: std::time::Instant, window: std::time::Duration) -> bool {
        let mut last = self.caught.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if last.is_some_and(|at| now.saturating_duration_since(at) < window) {
            return false;
        }
        *last = Some(now);
        true
    }

    /// The status a process whose worlds have all stopped exits with: 0, or [`DAILY_REBOOT_STATUS`] after the daily
    /// shutdown.
    pub fn exit_status(&self) -> i32 {
        if self.daily_reboot.load(Ordering::SeqCst) { DAILY_REBOOT_STATUS } else { 0 }
    }

    fn worlds(&self) -> Vec<Arc<Shared>> {
        self.worlds.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }
}

/// `quest` (Countdown.java:169-171): a quest message, type 3, as the engine writes it with no `@que@` of its own.
fn quest(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    items::send(world, p, outbound::ServerMessage { icon: 0, r#type: 3, message: text.to_string() })
}

/// `systemMessage` (`ActionSender.sendSystemMessage`, ActionSender.java:1224-1231): the line four times, in four
/// colours.
fn system_message(world: &mut GameWorld, p: PlayerId, message: &str) -> Result<(), Fault> {
    for colour in ["@red@", "@yel@", "@gre@", "@cya@"] {
        items::send(
            world,
            p,
            outbound::ServerMessage { icon: 0, r#type: 0, message: format!("{colour}SYSTEM MESSAGE: {message}") },
        )?;
    }
    Ok(())
}

/// `-1` for no countdown.
const NONE: i64 = i64::MIN;

/// What other threads read of a world's countdown.
pub struct Shared {
    /// `shutdownEvent`'s end in game ms, set once a countdown starts, and never cleared while the world runs.
    ended: AtomicI64,
    shutting_down: AtomicBool,
    restarting: AtomicBool,
    /// Runs work on this world's game thread between its ticks, for another world's `closeProcess`.
    on_game_thread: Box<dyn Fn(Work) + Send + Sync>,
}

impl Shared {
    fn counting(&self) -> bool {
        self.ended.load(Ordering::SeqCst) != NONE
    }

    /// `isShuttingDown`: the countdown has run out.
    pub fn shutting_down(&self) -> bool {
        self.shutting_down.load(Ordering::SeqCst)
    }

    /// `isRestarting`: the countdown that ran out was a restart's.
    pub fn restarting(&self) -> bool {
        self.restarting.load(Ordering::SeqCst)
    }
}

/// One world's countdown. Game thread, but [`Countdown::shared`].
#[derive(Clone)]
pub struct Countdown {
    process: Arc<Process>,
    shared: Arc<Shared>,
    /// Whether its messages reach the world's players: a host's countdown's do (`GameServer.byIndex`,
    /// GameServer.java:303); a world's own, before a host gives it one, has no players to tell
    /// (`List::of`, GameWorld.java:318).
    tells_players: bool,
}

impl Countdown {
    /// `on_game_thread` runs work on this world's game thread between its ticks.
    pub fn new(process: Arc<Process>, on_game_thread: Box<dyn Fn(Work) + Send + Sync>) -> Countdown {
        let shared = Arc::new(Shared {
            ended: AtomicI64::new(NONE),
            shutting_down: AtomicBool::new(false),
            restarting: AtomicBool::new(false),
            on_game_thread,
        });
        Countdown { process, shared, tells_players: true }
    }

    /// A world on its own, which no other world's `closeProcess` reaches.
    pub fn alone() -> Countdown {
        Countdown { tells_players: false, ..Countdown::new(Arc::default(), Box::new(|_| {})) }
    }

    /// Its messages reach the world's players from now on, as a server's do (GameServer.java:303).
    pub fn tell_players(&mut self) {
        self.tells_players = true;
    }

    pub fn shared(&self) -> Arc<Shared> {
        self.shared.clone()
    }

    pub fn process(&self) -> Arc<Process> {
        self.process.clone()
    }

    /// The world joins the process's list as it boots.
    pub fn register(&self) {
        let mut worlds = self.process.worlds.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !worlds.iter().any(|w| Arc::ptr_eq(w, &self.shared)) {
            worlds.push(self.shared.clone());
        }
    }

    /// The world leaves it as it stops.
    pub fn deregister(&self) {
        self.process
            .worlds
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|w| !Arc::ptr_eq(w, &self.shared));
    }

    /// `Server.shutdown` (Server.java:981-1010): false while a countdown is already under way.
    pub fn shutdown(&self, world: &mut GameWorld, seconds: i32) -> bool {
        self.start(world, seconds, false)
    }

    /// `Server.restart` (Server.java:1012-1042).
    pub fn restart(&self, world: &mut GameWorld, seconds: i32) -> bool {
        self.start(world, seconds, true)
    }

    fn start(&self, world: &mut GameWorld, seconds: i32, restart: bool) -> bool {
        if self.shared.counting() {
            return false;
        }
        world.log(if restart { "Server restart requested" } else { "Server shutdown requested" });
        let game_tick = world.config.game.game_tick;
        let iterations = seconds.wrapping_mul(1000) / game_tick;
        let ended = world.game_time() + i64::from(iterations) * i64::from(game_tick);
        self.shared.ended.store(ended, Ordering::SeqCst);
        let body = Event {
            shared: self.shared.clone(),
            tells_players: self.tells_players,
            iterations,
            restart,
            ended,
            ticks_elapsed: 0,
            iterations_elapsed: 0,
        };
        world.add_event(GameEvent::new(None, "Server shut down", Dedup::OnePerServer, 1, Box::new(body)));
        true
    }

    /// `getTimeUntilShutdown` (Server.java:1044-1049): -1 without a countdown, else the game ms left, at least 0.
    pub fn time_until_shutdown(&self, world: &GameWorld) -> i64 {
        match self.shared.ended.load(Ordering::SeqCst) {
            NONE => -1,
            ended => (ended - world.game_time()).max(0),
        }
    }

    pub fn shutting_down(&self) -> bool {
        self.shared.shutting_down()
    }

    pub fn restarting(&self) -> bool {
        self.shared.restarting()
    }

    /// `closeProcess` (Server.java:169-194): refused, false, while any world of this process counts down already;
    /// else every world's players are shown the message and its shutdown starts. This world's at once, another
    /// world's on its own game thread between its ticks.
    pub fn close_process(&self, world: &mut GameWorld, seconds: i32, message: Option<&str>) -> bool {
        let worlds = self.process.worlds();
        if worlds.iter().any(|w| w.counting()) {
            return false;
        }
        if !worlds.iter().any(|w| Arc::ptr_eq(w, &self.shared)) {
            self.close_here(world, seconds, message);
        }
        for w in worlds {
            if Arc::ptr_eq(&w, &self.shared) {
                self.close_here(world, seconds, message);
            } else {
                let message = message.map(str::to_string);
                (w.on_game_thread)(Box::new(move |server: &mut GameServer| {
                    let countdown = server.countdown.clone();
                    countdown.close_here(&mut server.world, seconds, message.as_deref());
                }));
            }
        }
        true
    }

    /// This world's part of `closeProcess` alone, as a stop of the process asks for it.
    pub fn shutdown_with_message(&self, world: &mut GameWorld, seconds: i32, message: Option<&str>) {
        self.close_here(world, seconds, message);
    }

    /// One world's part of `closeProcess`: a client with message boxes is shown the message in one, any other each
    /// part of it split at ": % %" as a quest message (Server.java:176-187).
    fn close_here(&self, world: &mut GameWorld, seconds: i32, message: Option<&str>) {
        if let Some(message) = message
            && self.tells_players
        {
            // String.split's pattern, a literal here: it cannot fail to compile.
            let parts = fastrsc_java::regex::split(message, ": % %", 0).unwrap_or_else(|_| vec![message]);
            for p in world.roster.by_index().to_vec() {
                // A player's outbox refuses nothing the world can be shown; a fault is a bug.
                let shown = if world.player(p).profile.message_box {
                    items::send(world, p, outbound::Box { big: false, message: message.to_string() })
                } else {
                    parts.iter().try_for_each(|part| quest(world, p, part))
                };
                if let Err(e) = shown {
                    world.log(&format!("closeProcess's message: {e:?}"));
                }
            }
        }
        world.log("Server shutdown requested by closeProcess");
        // Each caller has refused already while a countdown runs, as closeProcess does (Server.java:171-173, :190).
        let _ = self.shutdown(world, seconds);
    }

    /// `Server.dailyShutdownEvent` after each tick (Server.java:900-920): with `want_auto_server_shutdown`, a
    /// `DailyShutdownEvent` of one day at `restart_hour` whenever the store holds none.
    pub fn after_tick(&self, world: &mut GameWorld) {
        if !world.config.game.want_auto_server_shutdown {
            return;
        }
        if world.events.has_type::<Daily>() {
            return;
        }
        let hour = world.config.game.restart_hour;
        let now = world.wall_time() / 1000;
        if !(0..=24).contains(&hour) {
            world.log("DailyEvent is trying to create an hour offset that does not lie within a day.");
        }
        let timestamp = daily_stamp(now, hour);
        let delay = (1000.0 / f64::from(world.config.game.game_tick)).ceil() as i64;
        let body = Daily { countdown: self.clone(), life_time: 1, started: timestamp, timestamp };
        world.add_event(GameEvent::new(None, "Daily Shutdown Event", Dedup::AllowMultiple, delay, Box::new(body)));
    }
}

/// `DailyEvent`'s stamp (DailyEvent.java:25-44): `hour` o'clock (UTC, as `now % 86400` reads it) of today, or of
/// yesterday before that hour; `now` in seconds.
pub fn daily_stamp(now: i64, hour: i32) -> i64 {
    let current_hour = i64::from(((now % 86400) / 3600) as i16);
    let current_minute = i64::from(((now % 3600) / 60) as i16);
    let current_second = i64::from((now % 60) as i16);
    let hour = i64::from(hour);
    now - current_hour * 3600 - (24 - hour) * 3600 - current_minute * 60 - current_second
        + if current_hour > hour || (current_hour == hour && current_minute > 0) { 86400 } else { 0 }
}

/// `::update`'s message (Admins.java:891-920): the minutes and seconds, and the reason after ": % %", which
/// `closeProcess` shows on a line of its own.
pub fn update_message(seconds: i32, reason: Option<&str>) -> String {
    let minutes = seconds / 60;
    let remainder = seconds % 60;
    let mut s = String::from("The server will be shutting down for updates in ");
    if minutes > 0 {
        s.push_str(&format!("{minutes} minute{} ", if minutes > 1 { "s" } else { "" }));
    }
    if remainder > 0 {
        s.push_str(&format!("{remainder} second{}", if remainder > 1 { "s" } else { "" }));
    }
    if let Some(reason) = reason.filter(|r| !r.is_empty()) {
        s.push_str(": % % ");
        s.push_str(reason);
    }
    s
}

/// `StringUtil.formatTime` (StringUtil.java:278-292): "1:01", "4:03:59".
pub fn format_time(time: i32) -> String {
    let hrs = time / 3600;
    let mins = (time % 3600) / 60;
    let secs = time % 60;
    let mut ret = String::new();
    if hrs > 0 {
        ret.push_str(&format!("{hrs}:{}", if mins < 10 { "0" } else { "" }));
    }
    ret.push_str(&format!("{mins}:{}", if secs < 10 { "0" } else { "" }));
    ret.push_str(&secs.to_string());
    ret
}

/// The countdown, a `FinitePeriodicEvent` of one tick an iteration (FinitePeriodicEvent.java): it runs its
/// iterations and one more, each tick from the one after it was made. Every tenth tick each player is sent the time
/// left, a client with the system update timer (185 and above, and the custom client) as the packet, any other every
/// fiftieth tick as a system message ("System update in: " for a restart, "System update in " else, then
/// [`format_time`]). Its last run marks the world shutting down.
struct Event {
    shared: Arc<Shared>,
    tells_players: bool,
    iterations: i32,
    restart: bool,
    ended: i64,
    ticks_elapsed: i32,
    iterations_elapsed: i32,
}

impl Body for Event {
    /// Countdown.java:194-216.
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let secs = ((self.ended - world.game_time()).max(0) / 1000) as i32;
        if self.ticks_elapsed % 10 == 0 && self.tells_players {
            for p in world.roster.by_index().to_vec() {
                if world.player(p).profile.system_update_timer {
                    let ticks_left = self.iterations - self.ticks_elapsed;
                    items::send(world, p, outbound::SystemUpdate { seconds: secs, ticks_left })?;
                } else if self.ticks_elapsed % 50 == 0 {
                    let line = if self.restart { "System update in: " } else { "System update in " };
                    system_message(world, p, &format!("{line}{}", format_time(secs)))?;
                }
            }
        }
        if self.ticks_elapsed >= self.iterations {
            self.shared.shutting_down.store(true, Ordering::SeqCst);
            if self.restart {
                self.shared.restarting.store(true, Ordering::SeqCst);
            }
        }
        self.ticks_elapsed += 1;
        if self.iterations_elapsed == self.iterations {
            world.stop_event(id);
        }
        self.iterations_elapsed += 1;
        Ok(())
    }
}

/// `DailyShutdownEvent` over `DailyEvent` (DailyEvent.java:25-58): a `DelayedEvent` of a second, which runs its
/// action once the wall clock's seconds pass a day after its stamp.
struct Daily {
    countdown: Countdown,
    life_time: i64,
    started: i64,
    timestamp: i64,
}

impl Body for Daily {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        if world.wall_time() / 1000 - self.timestamp < 86400 {
            return Ok(());
        }
        self.timestamp += 86400;
        // DailyShutdownEvent.java:28-40: a minute's closeProcess titled "Daily Reboot". Its line to admins needs
        // DEBUG, which no key and no plugin sets (ServerConfiguration.java:22).
        world.log("Server shutdown (closeProcess) requested by DailyShutdownEvent");
        if self.countdown.close_process(world, 60, Some("Daily Reboot")) {
            self.countdown.process.daily_reboot.store(true, Ordering::SeqCst);
        }
        if self.life_time - (self.timestamp - self.started) / 86400 <= 0 {
            world.stop_event(id);
        }
        Ok(())
    }
}
