//! One plugin invocation, upstream's `PluginTask` (event/rsc/PluginTask.java), as a future the engine polls once a
//! tick in its owner's event slot. Content waits only in [`pause`].
//!
//! The countdown is `GameTickEvent`'s as `PluginTickEvent` drives it: the event runs every tick (delay 0,
//! PluginTickEvent.java:20), and each run counts the task down once and resumes it at zero or below
//! (GameTickEvent.java:42-53, PluginTask.java:68-81). A pause of `n` therefore resumes `max(n, 1)` ticks later, in the
//! same phase of the tick: `pause(0)` waits one tick, as `pause(1)` does.
//!
//! Stopping a script drops its future, which is never polled again.

use crate::cx::{Cx, WorldContent};
use crate::fault::{Fault, Result, Throwable};
use crate::lang::ScriptFuture;
use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

/// The countdown a script and its pauses share.
#[derive(Default)]
pub struct ScriptState {
    delay_ticks: Cell<i64>,
    ticks_before_run: Cell<i64>,
    /// Whether the script's future is being polled now: a pause anywhere else is refused.
    running: Cell<bool>,
}

/// A script's future under a poll: [`ScriptState::running`] until the poll returns or unwinds.
struct Polled<'a>(&'a ScriptState);

impl<'a> Polled<'a> {
    fn start(state: &'a ScriptState) -> Polled<'a> {
        state.running.set(true);
        Polled(state)
    }
}

impl Drop for Polled<'_> {
    fn drop(&mut self) {
        self.0.running.set(false);
    }
}

/// `PluginTask.pause`: gives the tick back for `ticks` ticks (PluginTask.java:89-100).
pub fn pause(cx: &Cx, ticks: i32) -> Pause {
    Pause { state: cx.script_state().cloned(), detached: cx.is_detached(), ticks, waited: false }
}

/// The wait of one [`pause`].
pub struct Pause {
    state: Option<Rc<ScriptState>>,
    detached: bool,
    ticks: i32,
    waited: bool,
}

impl Future for Pause {
    type Output = Result<()>;

    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<()>> {
        if self.waited {
            return Poll::Ready(Ok(()));
        }
        match &self.state {
            Some(state) if state.running.get() => {
                state.delay_ticks.set(self.ticks as i64);
                state.ticks_before_run.set(self.ticks as i64);
            }
            // `script.pause` with no script (Detached.NO_SCRIPT) is a call on null.
            None if self.detached => return Poll::Ready(Err(Fault::null())),
            _ => {
                return Poll::Ready(Err(Fault::with(
                    Throwable::IllegalStateException,
                    "paused from outside its own script",
                )));
            }
        }
        self.waited = true;
        Poll::Pending
    }
}

/// Gives the tick back as a wait already asked for left it: for what polls, inside the script's own run, a future
/// whose [`pause`] set the countdown.
pub(crate) fn carry_on_waiting() -> impl Future<Output = ()> {
    struct Once(bool);
    impl Future for Once {
        type Output = ();

        fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
            if self.0 {
                return Poll::Ready(());
            }
            self.0 = true;
            Poll::Pending
        }
    }
    Once(false)
}

/// What starting and ending a script does to its context: upstream's `ScriptContext.startScript` and `endScript`
/// (PluginTask.java:102-124), the engine's to do.
pub trait ScriptHooks {
    /// As the body starts, on its first run.
    fn start(&mut self, _cx: &Cx) {}
    /// Once, however the script ends: finished, failed or stopped.
    fn end(&mut self, _cx: &Cx) {}
    /// After [`ScriptHooks::end`], with how it ended: `finished` for a body that returned or ended as a plugin
    /// ends, `failure` the fault it ended on, neither for one stopped (`Script.whenEnded`).
    fn ended(&mut self, _cx: &Cx, _finished: bool, _failure: Option<&Fault>) {}
}

/// Hooks that do nothing.
pub struct NoHooks;

impl ScriptHooks for NoHooks {}

pub struct Script {
    name: String,
    cx: Cx,
    state: Rc<ScriptState>,
    body: Option<ScriptFuture<'static, ()>>,
    hooks: Box<dyn ScriptHooks>,
    started: bool,
    ended: bool,
    finished: bool,
    failure: Option<Fault>,
    /// The objects the script and what it started made, which go once none of them runs: after the body.
    region: Rc<crate::regions::Region>,
}

impl Script {
    /// `name` is the plugin event's name, `<class simple name>.on<Trigger>` (PluginHandler.java:252); `body` makes
    /// the plugin's `on*` call from the script's context.
    pub fn new(
        name: impl Into<String>,
        content: Rc<WorldContent>,
        hooks: Box<dyn ScriptHooks>,
        body: impl FnOnce(Cx) -> ScriptFuture<'static, ()>,
    ) -> Script {
        Script::with_context(name, content, None, hooks, body)
    }

    /// [`Script::new`] of a plugin's task, which `context` is the script context of.
    pub fn with_context(
        name: impl Into<String>,
        content: Rc<WorldContent>,
        context: Option<Rc<crate::eng::context::ScriptContext>>,
        hooks: Box<dyn ScriptHooks>,
        body: impl FnOnce(Cx) -> ScriptFuture<'static, ()>,
    ) -> Script {
        let state = Rc::new(ScriptState::default());
        let cx = Cx::of_script(content, state.clone(), context);
        let region = crate::regions::adopt();
        let body = {
            let _in = crate::regions::enter(&region);
            Some(body(cx.clone()))
        };
        Script {
            name: name.into(),
            cx,
            state,
            body,
            hooks,
            started: false,
            ended: false,
            finished: false,
            failure: None,
            region,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The script's context: the engine lends its world to it around [`Script::tick`].
    pub fn cx(&self) -> &Cx {
        &self.cx
    }

    /// One run of the plugin's event: count down, and resume when due. True once the plugin has finished, on the
    /// tick it finished (reference PluginTickEvent.java:55-62).
    pub fn tick(&mut self) -> bool {
        if self.ended {
            return true;
        }
        let _in = crate::regions::enter(&self.region);
        let left = self.state.ticks_before_run.get() - 1;
        self.state.ticks_before_run.set(left);
        if left <= 0 {
            self.state.ticks_before_run.set(self.state.delay_ticks.get());
            if !self.started {
                self.started = true;
                self.hooks.start(&self.cx);
            }
            let Some(body) = self.body.as_mut() else { return true };
            let polled = {
                let _running = Polled::start(&self.state);
                // A recursion that spends the stack is the plugin's `StackOverflowError`, caught as any other it
                // throws (Script.java:108): its frames unwind, and the plugin is over.
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    body.as_mut().poll(&mut Context::from_waker(Waker::noop()))
                }))
                .unwrap_or_else(|panic| match panic.downcast::<fastrsc_server::stack::Exhausted>() {
                    Ok(_) => Poll::Ready(Err(Fault::new(Throwable::StackOverflowError))),
                    Err(other) => std::panic::resume_unwind(other),
                })
            };
            if let Poll::Ready(r) = polled {
                match r {
                    // An ended plugin returns from its action as a finished one does (PluginHandler.java:256-275).
                    Ok(()) => self.finished = true,
                    Err(f) if f.kind == Throwable::ScriptEnd => self.finished = true,
                    // Logged, and the plugin is over (PluginHandler.java:256-275, PluginTask.java:53-64).
                    Err(f) => self.failure = Some(f),
                }
                self.end();
            }
        }
        self.ended
    }

    /// True once the plugin has run at all: `PluginTask.isInitialized` (PluginTask.java:141).
    pub fn started(&self) -> bool {
        self.started
    }

    pub fn ended(&self) -> bool {
        self.ended
    }

    /// Whether the body returned or ended as a plugin ends, rather than being stopped or failing.
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// The fault the plugin ended on, which upstream logs.
    pub fn failure(&self) -> Option<&Fault> {
        self.failure.as_ref()
    }

    /// `PluginTask.stop`: never resumed again, its context ended (PluginTask.java:111-124).
    pub fn stop(&mut self) {
        let _in = crate::regions::enter(&self.region);
        self.end();
    }

    fn end(&mut self) {
        if !self.ended {
            self.ended = true;
            self.body = None;
            self.hooks.end(&self.cx);
            self.hooks.ended(&self.cx, self.finished, self.failure.as_ref());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Log {
        tick: Cell<i32>,
        lines: RefCell<Vec<String>>,
    }

    impl Log {
        fn note(&self, what: &str) {
            self.lines.borrow_mut().push(format!("{}:{what}", self.tick.get()));
        }

        fn lines(&self) -> Vec<String> {
            self.lines.borrow().clone()
        }
    }

    fn script<F>(body: impl FnOnce(Cx, Rc<Log>) -> F + 'static, log: &Rc<Log>) -> Script
    where
        F: Future<Output = Result<()>> + 'static,
    {
        let log = log.clone();
        Script::new("Test.onTest", Rc::default(), Box::new(NoHooks), move |cx| Box::pin(body(cx, log)))
    }

    /// Runs the script's event once per tick, as the player's event pass does, until it ends.
    fn run(s: &mut Script, log: &Log, ticks: i32) {
        log.tick.set(0);
        while log.tick.get() < ticks && !s.ended() {
            s.tick();
            log.tick.set(log.tick.get() + 1);
        }
    }

    #[test]
    fn a_pause_of_n_resumes_n_ticks_later_and_zero_waits_one_tick() {
        let log = Rc::new(Log::default());
        let mut s = script(
            |cx, log| async move {
                log.note("start");
                pause(&cx, 3).await?;
                log.note("after 3");
                pause(&cx, 0).await?;
                log.note("after 0");
                pause(&cx, 1).await?;
                log.note("after 1");
                pause(&cx, -2).await?;
                log.note("after -2");
                Ok(())
            },
            &log,
        );
        run(&mut s, &log, 20);
        assert_eq!(log.lines(), ["0:start", "3:after 3", "4:after 0", "5:after 1", "6:after -2"]);
    }

    #[test]
    fn a_plugin_that_never_waits_ends_on_the_tick_it_ran() {
        let log = Rc::new(Log::default());
        let mut s = script(
            |_, log| async move {
                log.note("ran");
                Ok(())
            },
            &log,
        );
        assert!(s.tick());
        assert!(s.ended());
        assert!(s.finished());
        assert_eq!(log.lines(), ["0:ran"]);
    }

    #[test]
    fn a_stopped_script_is_never_resumed() {
        let log = Rc::new(Log::default());
        let mut s = script(
            |cx, log| async move {
                log.note("start");
                pause(&cx, 1).await?;
                log.note("resumed");
                Ok(())
            },
            &log,
        );
        s.tick();
        s.stop();
        for _ in 0..5 {
            assert!(s.tick());
        }
        assert!(!s.finished());
        assert_eq!(log.lines(), ["0:start"]);
    }

    #[test]
    fn an_end_stops_the_plugin_where_it_is() {
        let log = Rc::new(Log::default());
        let mut s = script(
            |_, log| async move {
                log.note("start");
                Err(Fault::with(Throwable::ScriptEnd, "Plugin Ended"))
            },
            &log,
        );
        assert!(s.tick());
        assert_eq!(log.lines(), ["0:start"]);
        assert_eq!(s.failure(), None);
        assert!(s.finished());
    }

    /// A plugin that throws is over on the tick it threw, its fault kept for the log (PluginHandler.java:254-272,
    /// PluginTask.java:52-63, :111-124).
    #[test]
    fn a_plugin_that_throws_is_over_on_the_tick_it_threw() {
        let log = Rc::new(Log::default());
        let mut s = script(
            |_, log| async move {
                log.note("start");
                Err(Fault::new(Throwable::StackOverflowError))
            },
            &log,
        );
        assert!(s.tick());
        assert!(s.ended());
        assert_eq!(s.failure().map(|f| f.kind), Some(Throwable::StackOverflowError));
        assert_eq!(log.lines(), ["0:start"]);
    }

    /// A poll frame's size of the longest plugin methods, unoptimized.
    const FRAME: usize = 400 << 10;

    /// A plugin method that calls itself `depth` deep: each level a poll frame of [`FRAME`] bytes and a facade call.
    async fn nest(cx: Cx, depth: u32) -> Result<()> {
        {
            let pad = [0u8; FRAME];
            std::hint::black_box(&pad);
        }
        cx.with_world::<(), _>(|()| ());
        if depth > 0 {
            Box::pin(nest(cx.clone(), depth - 1)).await?;
        }
        Ok(())
    }

    /// Runs `nest(depth)` as a script on a thread of `size` bytes of stack with `reserve` kept free, then a second
    /// script on the same thread: each one's failure.
    fn nested(size: usize, reserve: usize, depth: u32) -> (Option<Throwable>, Option<Throwable>) {
        std::thread::Builder::new()
            .stack_size(size)
            .spawn(move || {
                fastrsc_server::stack::sized(size, reserve);
                let log = Rc::new(Log::default());
                let run = |depth| {
                    let mut s = script(move |cx, _| nest(cx, depth), &log);
                    let cx = s.cx().clone();
                    assert!(cx.lend(&mut (), || s.tick()));
                    s.failure().map(|f| f.kind)
                };
                (run(depth), run(1))
            })
            .expect("a thread")
            .join()
            .expect("the thread's stack held")
    }

    /// The game thread's stack takes the stock content's deepest recursion, seven polls of the longest methods
    /// nested, which Java's game thread takes as seven frames.
    #[test]
    fn the_game_threads_stack_takes_a_plugin_method_nested_seven_deep() {
        use fastrsc_server::stack::{GAME_RESERVE, GAME_STACK};
        assert_eq!(nested(GAME_STACK, GAME_RESERVE, 7), (None, None));
    }

    /// A plugin whose recursion never ends is over with a `StackOverflowError` before the stack's end, its frames
    /// unwound (Script.java:108): the thread runs the next script.
    #[test]
    fn a_recursion_without_end_is_the_plugins_stack_overflow_error() {
        assert_eq!(nested(32 << 20, 8 << 20, u32::MAX), (Some(Throwable::StackOverflowError), None));
    }

    /// The plugin's event runs its script once a tick and is done on the tick the script ends.
    #[test]
    fn a_script_is_done_on_the_tick_it_ends() {
        let log = Rc::new(Log::default());
        let mut s = script(
            |cx, log| async move {
                log.note("start");
                pause(&cx, 1).await?;
                log.note("resumed");
                Ok(())
            },
            &log,
        );
        log.tick.set(0);
        assert!(!s.tick());
        log.tick.set(1);
        assert!(s.tick());
        assert_eq!(log.lines(), ["0:start", "1:resumed"]);
    }

    /// A pause with no script is a call on null, as `script.pause` on `Detached.NO_SCRIPT` is.
    #[test]
    fn a_pause_with_no_script_is_a_null_dereference() {
        let cx = Cx::new(Rc::default());
        let r = crate::lang::detached(pause(&cx, 2));
        assert_eq!(r.map_err(|f| f.kind), Err(Throwable::NullPointerException));
    }

    /// A script's context reaches the world only while the engine lends it, and gives it back after each call.
    #[test]
    fn the_world_is_lent_for_one_poll() {
        let log = Rc::new(Log::default());
        let mut s = script(
            |cx, log| async move {
                cx.with_world(|w: &mut Vec<i32>| w.push(1));
                pause(&cx, 1).await?;
                cx.with_world(|w: &mut Vec<i32>| w.push(2));
                log.note("done");
                Ok(())
            },
            &log,
        );
        let mut world: Vec<i32> = Vec::new();
        let cx = s.cx().clone();
        assert!(!cx.lend(&mut world, || s.tick()));
        assert_eq!(world, [1]);
        assert!(cx.lend(&mut world, || s.tick()));
        assert_eq!(world, [1, 2]);
    }

    /// Hooks run as the body starts and once at its end.
    #[test]
    fn hooks_start_and_end_the_context_once() {
        struct Count(Rc<Log>);
        impl ScriptHooks for Count {
            fn start(&mut self, _: &Cx) {
                self.0.note("hook start");
            }
            fn end(&mut self, _: &Cx) {
                self.0.note("hook end");
            }
        }
        let log = Rc::new(Log::default());
        let inner = log.clone();
        let mut s = Script::new("Test.onTest", Rc::default(), Box::new(Count(log.clone())), move |cx| {
            Box::pin(async move {
                inner.note("body");
                pause(&cx, 1).await
            })
        });
        s.tick();
        s.stop();
        s.stop();
        assert_eq!(log.lines(), ["0:hook start", "0:body", "0:hook end"]);
    }

    /// A panic out of a poll leaves the script's state as the poll's end does: a pause from anywhere else is still
    /// refused.
    #[test]
    fn a_poll_that_panics_leaves_the_script_not_running() {
        let log = Rc::new(Log::default());
        let mut s = script(|_, _| async move { panic!("a bug") }, &log);
        let state = s.state.clone();
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.tick())).is_err());
        assert!(!state.running.get(), "the poll's flag is let go as the panic unwinds");
    }

    /// An `Rng.scope` a panic leaves open is closed as the panic unwinds out of the lend it was opened in; one open
    /// across a lend that returns stays open, as the translated `try` closes it itself.
    #[test]
    fn a_panic_closes_the_rng_scopes_its_lend_left_open() {
        let content: Rc<WorldContent> = Rc::default();
        let cx = Cx::new(content.clone());
        let mut streams = fastrsc_server::rng::Streams::seeded(1);
        let (outer, inner) = (streams.stream("outer", 1), streams.stream("inner", 1));
        content.scoped.set(Some(outer));
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            cx.lend(&mut (), || {
                content.scoped.set(Some(inner));
                panic!("a bug")
            })
        }));
        assert!(unwound.is_err());
        assert_eq!(content.scoped.get(), Some(outer), "the scope the lend found");
        cx.lend(&mut (), || content.scoped.set(Some(inner)));
        assert_eq!(content.scoped.get(), Some(inner), "a lend that returns leaves its scope as it is");
    }
}
