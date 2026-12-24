//! A bot link on pipes the tests feed and read: its send queue, how its end is told, DATA crossing a CLOSED, two
//! worlds on one link, and its zstd. A deliberate deviation (design §2, D-bot-transport).

mod common;

use common::*;
use fastrsc_bot_transport::family::Family;
use fastrsc_bot_transport::wire::{self, In, Out};
use fastrsc_bot_transport::{BotChannel, BotLink, BotTransport, Carrier, Pipe, State, World};
use fastrsc_net::conn::MAX_QUEUED;
use fastrsc_net::event::{Connection, NetEvent, Sink};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zstd::stream::raw::{Decoder, InBuffer, Operation, OutBuffer};

fn no_sink() -> Sink {
    Arc::new(|_| {})
}

fn zero() -> Box<dyn Fn() -> u32 + Send + Sync> {
    Box::new(|| 0)
}

/// A pipe with nothing to read, whose writes go nowhere.
struct Ended(Arc<AtomicBool>);

impl Pipe for Ended {
    fn read(&self, _buf: &mut [u8]) -> io::Result<usize> {
        Ok(0)
    }

    fn write(&self, _b: &[u8]) -> io::Result<()> {
        Ok(())
    }

    fn flush(&self) -> io::Result<()> {
        Ok(())
    }

    fn close(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// A link's send queue (docs/bot-transport.md §3.8), its writer never started so that what the world writes waits: a
/// channel past a socket's 4 MiB is dropped as lost and the link plays on; a link past
/// `bot_transport_queue_kib_per_player` a channel, never less than 4 MiB, is dropped with every channel.
mod queue {
    use super::*;

    const CHUNK: usize = 64 * 1024;

    struct Fixture {
        lines: Lines,
        transport: Arc<BotTransport>,
        world: Arc<World>,
        closed: Arc<AtomicBool>,
        link: Arc<BotLink>,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            self.transport.close();
        }
    }

    fn link(kib: i32) -> Fixture {
        let lines = Lines::default();
        let transport = BotTransport::new(settings(kib, true), "test");
        let world = transport.attach(TestHooks::new(1, &[], lines.add()), no_sink(), zero());
        let closed = Arc::new(AtomicBool::new(false));
        let link = BotLink::new(&transport, Box::new(Ended(closed.clone())), "127.0.0.1", false, false);
        Fixture { lines, transport, world, closed, link }
    }

    impl Fixture {
        /// `n` channels opened on the link and joined.
        fn open(&self, n: usize) -> Vec<Arc<BotChannel>> {
            (0..n).map(|i| open(&self.world, &self.link, i as u32, i as i32, &format!("bot{i}"))).collect()
        }

        fn closed(&self) -> bool {
            self.closed.load(Ordering::SeqCst)
        }

        /// The frames waiting on the link: each DATA frame's channel and length, or a control frame as minus one
        /// less its type, with a CLOSED's channel and reason.
        fn frames(&self) -> Vec<[i64; 3]> {
            frames(&self.link.pending_bytes(Some(&self.world)))
                .iter()
                .map(|f| {
                    if f.data() {
                        [i64::from(f.channel()), f.payload.len() as i64, 0]
                    } else if f.kind() == wire::CLOSED {
                        let channel = In::new(&f.payload).uv().unwrap() as i64;
                        [-1 - f.kind() as i64, channel, i64::from(*f.payload.last().unwrap())]
                    } else {
                        [-1 - f.kind() as i64, -1, -1]
                    }
                })
                .collect()
        }

        /// Until the pipe is closed and every one of `cs` detached, or 5 s.
        fn await_lost(&self, cs: &[Arc<BotChannel>]) {
            until(Duration::from_secs(5), || self.closed() && cs.iter().all(|c| c.state() == State::Detached));
        }
    }

    fn write(c: &BotChannel, bytes: u64) {
        let mut at = 0;
        while at < bytes {
            c.write(vec![0; CHUNK.min((bytes - at) as usize)]);
            at += CHUNK as u64;
        }
    }

    #[test]
    fn a_channel_past_four_mib_is_dropped_as_lost_and_the_link_plays_on() {
        let f = link(64);
        let l = &f.link;
        let cs = f.open(100);
        write(&cs[7], MAX_QUEUED);
        write(&cs[8], CHUNK as u64);
        assert!(l.has(7), "4 MiB is within a channel's bound");
        cs[7].write(vec![0; 1]);
        assert!(!l.has(7), "a byte past it drops the channel");
        assert_eq!(State::Detached, cs[7].state(), "as a lost one: its player held for a reattach");
        let told = format!("channel 7: {} bytes queued", MAX_QUEUED + 1);
        assert!(f.lines.all().iter().any(|x| x.contains(&told)), "{:?}", f.lines.all());
        let frames = f.frames();
        assert!(frames.iter().all(|x| x[0] != 7), "nothing it had waiting is written");
        assert_eq!(
            [-1 - wire::CLOSED as i64, 7, i64::from(wire::LINK_RULES)],
            *frames.last().unwrap(),
            "CLOSED, link rules"
        );
        assert!(frames.iter().any(|x| x[0] == 8), "the other channels' bytes stay");
        cs[7].write(vec![0; CHUNK]);
        write(&cs[9], CHUNK as u64);
        assert!(!f.closed());
        assert_eq!(99, l.channels());
        assert!(l.queue_peak() > MAX_QUEUED, "the peak holds what waited before the drop: {}", l.queue_peak());
    }

    #[test]
    fn a_link_past_its_channels_worth_is_dropped_with_every_channel() {
        let f = link(64);
        let cs = f.open(100);
        let bound = 100 * 64 * 1024u64;
        for c in &cs {
            write(c, bound / 100 - 64);
        }
        assert!(!f.closed(), "6.25 MiB over 100 channels, each 64 KiB, is within the link's bound");
        for c in &cs {
            c.write(vec![0; 64]);
        }
        f.await_lost(&cs);
        assert!(f.closed(), "past it the link goes");
        assert_eq!(0, f.link.channels());
        for c in &cs {
            assert_eq!(State::Detached, c.state(), "every channel as lost");
        }
        assert!(f.link.queue_peak() > bound);
    }

    #[test]
    fn a_link_of_few_channels_may_queue_four_mib() {
        let f = link(64);
        let cs = f.open(2);
        write(&cs[0], 2 << 20);
        write(&cs[1], (2 << 20) - CHUNK as u64);
        assert!(!f.closed(), "4 MiB less a chunk over two channels: the floor, past their 128 KiB");
        assert_eq!(2, f.link.channels());
        write(&cs[1], CHUNK as u64);
        f.await_lost(&cs);
        assert!(f.closed(), "past 4 MiB with the frames' heads, the link goes");
        assert_eq!(State::Detached, cs[0].state());
        assert_eq!(State::Detached, cs[1].state());
    }
}

/// How a bot link's end is told: one line naming its first cause, its lifetime, channels, bytes and last write; and a
/// writer that fails for any reason ends the link rather than leave it reading with nothing written.
mod end {
    use super::*;

    type Write = Box<dyn Fn(&[u8]) + Send + Sync>;

    /// A pipe whose reads wait for its close, then end; its writes go to `write`.
    struct Waiting {
        closed: Arc<Flag>,
        write: Write,
    }

    impl Pipe for Waiting {
        fn read(&self, _buf: &mut [u8]) -> io::Result<usize> {
            self.closed.wait_for_ever();
            Ok(0)
        }

        fn write(&self, b: &[u8]) -> io::Result<()> {
            (self.write)(b);
            Ok(())
        }

        fn flush(&self) -> io::Result<()> {
            Ok(())
        }

        fn close(&self) {
            self.closed.set();
        }
    }

    struct Fixture {
        lines: Lines,
        transport: Arc<BotTransport>,
        world: Arc<World>,
        closed: Arc<Flag>,
        link: Arc<BotLink>,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            self.transport.close();
        }
    }

    fn link(write: impl Fn(&[u8]) + Send + Sync + 'static) -> Fixture {
        let lines = Lines::default();
        let transport = BotTransport::new(settings(64, true), "test");
        let world = transport.attach(TestHooks::new(1, &[], lines.add()), no_sink(), zero());
        let closed = Arc::new(Flag::default());
        let pipe = Waiting { closed: closed.clone(), write: Box::new(write) };
        let link = BotLink::new(&transport, Box::new(pipe), "127.0.0.1", false, false);
        Fixture { lines, transport, world, closed, link }
    }

    impl Fixture {
        fn end_line(&self) -> String {
            let mut found = None;
            until(Duration::from_secs(5), || {
                found = self.lines.all().into_iter().find(|l| l.contains(" ended after "));
                found.is_some()
            });
            found.unwrap_or_else(|| panic!("no end line in 5 s: {:?}", self.lines.all()))
        }
    }

    /// `line` from `from` on, its first run of digits taken out.
    fn after_seconds<'a>(line: &'a str, from: &str) -> &'a str {
        let rest = line.strip_prefix(from).unwrap_or_else(|| panic!("{line}"));
        let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        assert!(rest.len() < line.len() - from.len(), "{line}");
        rest
    }

    #[test]
    fn a_writer_that_panics_ends_the_link_and_the_end_line_says_so() {
        let f = link(|_| panic!("a broken encoder"));
        f.link.start();
        f.link.control(None, wire::PING, Out::with_capacity(10).uv(1));
        f.link.flush_point(&f.world);
        assert!(f.closed.wait(Duration::from_secs(5)), "the link closed");
        let line = f.end_line();
        let rest = after_seconds(&line, &format!("bot link {} from 127.0.0.1 ended after ", f.link.id));
        assert!(rest.starts_with(" s: the writer failed: a broken encoder;"), "{line}");
        let told = f.lines.all().iter().filter(|x| x.contains(" ended after ")).count();
        assert_eq!(1, told, "told once");
    }

    #[test]
    fn a_link_killed_names_its_cause_its_channels_and_what_it_wrote() {
        let written = Arc::new(AtomicU64::new(0));
        let w = written.clone();
        let f = link(move |b| {
            w.fetch_add(b.len() as u64, Ordering::SeqCst);
        });
        let l = &f.link;
        l.start();
        l.control(None, wire::PING, Out::with_capacity(10).uv(1));
        l.flush_point(&f.world);
        until(Duration::from_secs(5), || l.stats(0).bytes_out != 0);
        let stats = l.stats(0);
        assert_eq!(written.load(Ordering::SeqCst), stats.bytes_out);
        assert_eq!(0, stats.writing_nanos, "no write under way");
        l.kill_for("nothing read in 45 s");
        l.kill_for("a second cause, not told");
        let line = f.end_line();
        let rest = after_seconds(&line, &format!("bot link {} from 127.0.0.1 ended after ", l.id));
        let rest = after_seconds(rest, " s: nothing read in 45 s; 0 channels, 0 KiB out, 0 KiB in, last write ");
        assert_eq!(" ms ago", rest, "{line}");
    }

    /// A reply queued for a world's batch just before the link fails, as an OPEN's refusal is just before the session
    /// check it asks for, is written before the ERROR, which is the link's last frame; what is queued after the fail
    /// is not.
    #[test]
    fn what_was_queued_before_a_fail_is_written_before_its_error() {
        let out = Arc::new(Mutex::new(Vec::new()));
        let o = out.clone();
        let f = link(move |b| o.lock().unwrap().extend_from_slice(b));
        let l = &f.link;
        l.start();
        l.opened(Some(&f.world), 7, wire::NOT_YOURS, 3, 0);
        l.fail(wire::SESSION_REJECTED, "the session token no longer opens anything");
        l.opened(Some(&f.world), 8, wire::NOT_YOURS, 3, 0);
        assert!(f.closed.wait(Duration::from_secs(5)), "the link closed");
        let written = out.lock().unwrap().clone();
        let mut told = Vec::new();
        for f in frames(&written) {
            if f.data() || f.kind() == wire::BATCH {
                continue;
            }
            let mut p = In::new(&f.payload);
            told.push(match f.kind() {
                wire::OPENED => format!("OPENED {} {}", p.uv_int(i32::MAX).unwrap(), p.u8().unwrap()),
                wire::ERROR => format!("ERROR {}", p.uv_int(i32::MAX).unwrap()),
                other => format!("type {other}"),
            });
        }
        assert_eq!(vec![format!("OPENED 7 {}", wire::NOT_YOURS), format!("ERROR {}", wire::SESSION_REJECTED)], told);
    }
}

/// DATA a client sent before it read the server's CLOSED of its channel, or before a reattach took the channel to
/// another link or id, is dropped as crossing it, whenever the link's reader looked the channel up: before the close,
/// or while it takes the channel out of the link. Only DATA on a channel that is still the one named and not open
/// ends the link.
mod crossing {
    use super::*;

    type Done = Box<dyn FnOnce(bool) + Send>;

    struct Fixture {
        events: Arc<Mutex<Vec<NetEvent>>>,
        reattaches: Arc<Mutex<Vec<Done>>>,
        transport: Arc<BotTransport>,
        world: Arc<World>,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            self.transport.close();
        }
    }

    fn fixture() -> Fixture {
        let events = Arc::new(Mutex::new(Vec::new()));
        let reattaches: Arc<Mutex<Vec<Done>>> = Arc::new(Mutex::new(Vec::new()));
        let transport = BotTransport::new(settings(64, true), "test");
        let asked = reattaches.clone();
        let hooks = Arc::new(TestHooks {
            number: 1,
            config: Vec::new(),
            log: Box::new(|_| {}),
            reattach: Box::new(move |_, done| asked.lock().unwrap().push(done)),
        });
        let seen = events.clone();
        let world = transport.attach(hooks, Arc::new(move |e| seen.lock().unwrap().push(e)), zero());
        Fixture { events, reattaches, transport, world }
    }

    impl Fixture {
        fn link(&self) -> Arc<BotLink> {
            let closed = Arc::new(AtomicBool::new(false));
            BotLink::new(&self.transport, Box::new(Ended(closed)), "127.0.0.1", false, false)
        }

        /// A channel opened on `l` as `id`, answered OK and joined.
        fn open(&self, l: &Arc<BotLink>, id: i32) -> Arc<BotChannel> {
            open(&self.world, l, id as u32, id, "bot")
        }

        fn reads(&self) -> usize {
            self.events.lock().unwrap().iter().filter(|e| matches!(e, NetEvent::Read(..))).count()
        }
    }

    /// A link run by its own reader and writer: its reader reads what the test feeds, its writer waits for ever on
    /// its first write, so all else stays pending; and the removal of channel `paused` from its table, once the
    /// channel is out, waits until the test has had the reader read.
    struct Wired {
        pipe: Arc<FakePipe>,
        removed: Arc<Flag>,
        go: Arc<Flag>,
        link: Arc<BotLink>,
    }

    /// A fed pipe whose writes wait for its close.
    struct Stalled {
        pipe: Piped,
        closed: Arc<Flag>,
    }

    impl Pipe for Stalled {
        fn read(&self, buf: &mut [u8]) -> io::Result<usize> {
            self.pipe.read(buf)
        }

        fn write(&self, _b: &[u8]) -> io::Result<()> {
            self.closed.wait_for_ever();
            Ok(())
        }

        fn flush(&self) -> io::Result<()> {
            Ok(())
        }

        fn close(&self) {
            self.closed.set();
            self.pipe.close();
        }
    }

    impl Wired {
        fn new(f: &Fixture, paused: i32) -> Wired {
            let pipe = FakePipe::new();
            let (removed, go) = (Arc::new(Flag::default()), Arc::new(Flag::default()));
            let (told, wait) = (removed.clone(), go.clone());
            let link = BotLink::with_removed(
                &f.transport,
                Box::new(Stalled { pipe: Piped(pipe.clone()), closed: Arc::new(Flag::default()) }),
                "127.0.0.1",
                false,
                false,
                Some(Box::new(move |channel| {
                    if channel == paused && !told.is_set() {
                        told.set();
                        wait.wait(Duration::from_secs(10));
                    }
                })),
            );
            link.start();
            // The reader's first look finds nothing: its count, taken here, would otherwise answer the read below
            // early.
            assert!(pipe.await_idle(Duration::from_secs(5)), "the reader waits for its first bytes");
            let w = Wired { pipe, removed, go, link };
            w.read(hello("test/1", SESSION, 0, 0));
            assert!(w.link.welcomed(), "welcomed");
            w
        }

        /// Hands `b` to the reader; true once it has read it all and asks for more.
        fn read(&self, b: Vec<u8>) -> bool {
            self.pipe.drain_idle();
            self.pipe.to_read.add(b);
            self.pipe.await_idle(Duration::from_secs(5))
        }

        /// The ERROR frames waiting to be written: the link's own failures.
        fn errors(&self) -> Vec<String> {
            frames(&self.link.pending_bytes(None))
                .iter()
                .filter(|f| !f.data() && f.kind() == wire::ERROR)
                .map(|f| {
                    let mut p = In::new(&f.payload);
                    format!("{} {}", p.uv().unwrap(), p.str(1024).unwrap())
                })
                .collect()
        }
    }

    impl Drop for Wired {
        fn drop(&mut self) {
            self.go.set();
            self.link.kill();
        }
    }

    #[test]
    fn data_on_an_open_channel_is_read() {
        let f = fixture();
        let a = f.link();
        let c = f.open(&a, 3);
        assert!(c.received(a.as_ref(), 3, &[0, 1, 67]));
        assert_eq!(1, f.reads());
    }

    #[test]
    fn data_crossing_a_reattach_to_another_link_is_dropped_on_the_old_one() {
        let f = fixture();
        let a = f.link();
        let b = f.link();
        let c = f.open(&a, 3);
        let to: Arc<dyn Carrier> = b.clone();
        assert!(c.try_reattach(&to, 7, &[0; 32], Family::Custom));
        assert!(!a.has(3), "gone from the old link");
        assert!(
            c.received(a.as_ref(), 3, &[0, 1, 67]),
            "the old link's reader looked it up first: dropped, not an error"
        );
        assert_eq!(0, f.reads());
        assert!(!c.received(b.as_ref(), 7, &[0, 1, 67]), "on the new id before its OPENED: not open");
        let done = f.reattaches.lock().unwrap().remove(0);
        done(true);
        assert!(c.received(a.as_ref(), 3, &[0, 1, 67]), "the old link's, once the reattach is done: dropped");
        assert_eq!(0, f.reads());
        assert!(c.received(b.as_ref(), 7, &[0, 1, 67]));
        assert_eq!(1, f.reads());
    }

    #[test]
    fn data_crossing_a_server_close_is_dropped() {
        let f = fixture();
        let a = f.link();
        let c = f.open(&a, 3);
        c.close();
        assert!(!a.has(3));
        assert!(c.received(a.as_ref(), 3, &[0, 1, 67]), "looked up before the close: dropped");
        assert_eq!(0, f.reads());
    }

    #[test]
    fn data_the_reader_finds_no_channel_for_while_a_server_close_takes_it_out_is_dropped() {
        let f = fixture();
        let w = Wired::new(&f, 3);
        let c = f.open(&w.link, 3);
        let closer = std::thread::spawn(move || c.close());
        assert!(w.removed.wait(Duration::from_secs(5)), "the close took the channel out");
        let read = w.read(data(3, &[0, 1, 67]));
        w.go.set();
        assert!(read, "the reader read the DATA");
        closer.join().unwrap();
        assert_eq!(Vec::<String>::new(), w.errors(), "the link plays on");
        assert_eq!(0, f.reads());
        assert!(w.read(data(3, &[0, 1, 67])), "and after the close");
        assert_eq!(Vec::<String>::new(), w.errors());
    }

    #[test]
    fn data_the_reader_finds_no_channel_for_while_the_queue_bound_drops_it_is_dropped() {
        let f = fixture();
        let w = Wired::new(&f, 3);
        let cs: Vec<Arc<BotChannel>> = (0..100).map(|i| f.open(&w.link, i)).collect();
        let (third, removed) = (cs[3].clone(), w.removed.clone());
        let writer = std::thread::spawn(move || {
            // Until the bound drops it, whatever the writer took before it stalled.
            for _ in 0..160 {
                if removed.is_set() {
                    break;
                }
                third.write(vec![0; 64 * 1024]);
            }
        });
        assert!(w.removed.wait(Duration::from_secs(10)), "past 4 MiB the channel is dropped");
        let read = w.read(data(3, &[0, 1, 67]));
        w.go.set();
        assert!(read, "the reader read the DATA");
        writer.join().unwrap();
        assert_eq!(Vec::<String>::new(), w.errors(), "the link plays on");
        assert_eq!(State::Detached, cs[3].state());
    }

    #[test]
    fn data_before_the_login_is_answered_is_not_open() {
        let f = fixture();
        let a = f.link();
        let c = BotChannel::new(&f.world, 5, a.clone(), 5, "bot", vec![0; 32], 10010);
        a.put(5, &c);
        assert!(!c.received(a.as_ref(), 5, &[0, 1, 67]));
    }
}

/// One link serving two worlds of a JVM (docs/launcher-tunnel.md §6, docs/bot-transport.md §12.2): WELCOME names the
/// realm and both worlds; each world's frames wait in a batch of its own, written at that world's flush point, so a
/// batch crosses characters but never worlds, though both worlds' game threads write into the link at once.
mod worlds {
    use super::*;

    struct Fixture {
        transport: Arc<BotTransport>,
        pipe: Arc<FakePipe>,
        link: Arc<BotLink>,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            self.transport.close();
        }
    }

    fn fixture() -> Fixture {
        let transport = BotTransport::new(settings(64, true), "kimchi");
        let pipe = FakePipe::new();
        let link = BotLink::new(&transport, Box::new(Piped(pipe.clone())), "127.0.0.1", true, false);
        Fixture { transport, pipe, link }
    }

    impl Fixture {
        fn attach(&self, number: i32) -> Arc<World> {
            self.transport.attach(TestHooks::new(number, &[0, 3, 19], |_| {}), no_sink(), zero())
        }

        fn poll(&self, within: Duration) -> Option<Vec<u8>> {
            self.pipe.writes.poll_within(within)
        }

        /// Each batch written from now until `n` have come: the channels of its DATA frames, and their bytes.
        fn batches(&self, n: usize) -> Vec<BTreeMap<i32, usize>> {
            let mut out = Vec::new();
            while out.len() < n {
                let w = self
                    .poll(Duration::from_secs(10))
                    .unwrap_or_else(|| panic!("a write in time, {} of {n}", out.len()));
                let mut batch = BTreeMap::new();
                for f in frames(&w) {
                    if f.data() {
                        *batch.entry(f.channel()).or_insert(0) += f.payload.len();
                    } else if f.kind() == wire::BATCH {
                        out.push(std::mem::take(&mut batch));
                    }
                }
            }
            out
        }
    }

    fn open(w: &Arc<World>, l: &Arc<BotLink>, id: i32) -> Arc<BotChannel> {
        super::open(w, l, id as u32, id, &format!("bot{id}"))
    }

    #[test]
    fn a_link_names_both_worlds_and_flushes_each_at_its_own_flush_point() {
        let f = fixture();
        let one = f.attach(1);
        let two = f.attach(2);
        f.link.start();
        f.pipe.to_read.add(hello("test/1", SESSION, 0, 0));
        let first = frames(&f.poll(Duration::from_secs(10)).unwrap());
        let mut w = In::new(&first[0].payload);
        assert_eq!(wire::WELCOME, first[0].kind());
        assert_eq!(u64::from(wire::PROTOCOL), w.uv().unwrap());
        assert_eq!(0, w.uv().unwrap(), "no zstd asked, none granted");
        assert_eq!("kimchi", w.str(64).unwrap(), "the realm");
        assert_eq!(2, w.uv().unwrap(), "two worlds");
        assert_eq!(1, w.uv().unwrap());
        assert_eq!(2, w.uv().unwrap());
        let a = open(&one, &f.link, 1);
        let b = open(&two, &f.link, 2);
        f.batches(2);
        one.tick_started();
        two.tick_started();
        a.write(vec![0; 100]);
        b.write(vec![0; 200]);
        assert!(f.poll(Duration::from_millis(100)).is_none(), "nothing goes while both worlds tick");
        one.flush_point();
        assert_eq!(
            vec![BTreeMap::from([(1, 100)])],
            f.batches(1),
            "world 1's flush point sends world 1's frames alone"
        );
        assert!(f.poll(Duration::from_millis(100)).is_none(), "world 2's wait for its own");
        b.write(vec![0; 50]);
        two.flush_point();
        assert_eq!(vec![BTreeMap::from([(2, 250)])], f.batches(1));
    }

    #[test]
    fn a_client_batch_that_asks_is_answered_at_once_with_its_number_while_its_world_ticks() {
        let f = fixture();
        let one = f.attach(1);
        f.link.start();
        f.pipe.to_read.add(hello("test/1", SESSION, 0, 0));
        f.poll(Duration::from_secs(10));
        let a = open(&one, &f.link, 1);
        f.batches(1);
        one.tick_started();
        a.write(vec![0; 100]);
        f.pipe.to_read.add(control(wire::BATCH, Out::with_capacity(10).uv(299)));
        assert!(f.poll(Duration::from_millis(200)).is_none(), "a batch that does not ask is not answered");
        let sent = Instant::now();
        f.pipe.to_read.add(control(wire::BATCH, Out::with_capacity(10).uv(300).uv(wire::ACK_WANTED)));
        let w = f.poll(Duration::from_secs(10)).expect("an answer");
        let ms = sent.elapsed().as_millis();
        let got = frames(&w);
        assert_eq!(
            vec![Some(wire::ACK), Some(wire::BATCH)],
            kinds(&got),
            "the ACK alone in the link's own batch, the world's frames waiting for its flush point"
        );
        assert_eq!(300, In::new(&got[0].payload).uv().unwrap(), "the client's batch number");
        assert!(ms < 1000, "at once, not at the world's flush point: {ms} ms");
        one.flush_point();
        assert_eq!(vec![BTreeMap::from([(1, 100)])], f.batches(1));
    }

    #[test]
    fn two_worlds_writing_at_once_never_share_a_batch() {
        let f = fixture();
        let one = f.attach(1);
        let two = f.attach(2);
        let l = &f.link;
        l.start();
        f.pipe.to_read.add(hello("test/1", SESSION, 0, 0));
        assert!(f.poll(Duration::from_secs(10)).is_some());
        let of_one = vec![open(&one, l, 0), open(&one, l, 1)];
        let of_two = vec![open(&two, l, 2), open(&two, l, 3)];
        f.batches(2);
        let ticks = 200;
        let games: Vec<_> = [(one.clone(), of_one), (two.clone(), of_two)]
            .into_iter()
            .map(|(world, cs)| {
                std::thread::spawn(move || {
                    for t in 0..ticks {
                        world.tick_started();
                        for c in &cs {
                            c.write(vec![0; 10 + t % 7]);
                        }
                        world.flush_point();
                    }
                })
            })
            .collect();
        for g in games {
            g.join().unwrap();
        }
        let expected: usize = (0..ticks).map(|t| 10 + t % 7).sum();
        let want = BTreeMap::from([(0, expected), (1, expected), (2, expected), (3, expected)]);
        let mut total = BTreeMap::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        while total != want && Instant::now() < deadline {
            let Some(w) = f.poll(Duration::from_secs(1)) else { continue };
            let mut worlds = BTreeSet::new();
            for x in frames(&w) {
                if x.data() {
                    worlds.insert(if x.channel() < 2 { 1 } else { 2 });
                    *total.entry(x.channel()).or_insert(0) += x.payload.len();
                }
            }
            assert!(worlds.len() <= 1, "a batch of one world's channels: {worlds:?}");
        }
        assert_eq!(want, total, "every byte written, once");
        assert_eq!(Vec::<u8>::new(), l.pending_bytes(Some(&one)));
    }
}

/// A link's zstd (docs/bot-transport.md §3.3, §7) on a link whose pipe the test feeds and reads: WELCOME uncompressed,
/// then one zstd stream flushed a batch at a time, its window the client's offer capped at 1 MiB; a remote HELLO
/// offering no zstd refused with ERROR 10 under `required`; loopback taken uncompressed; `off` granting none.
mod zstd_stream {
    use super::*;

    struct Fixture {
        transport: Arc<BotTransport>,
        world: Arc<World>,
        pipe: Arc<FakePipe>,
        link: Arc<BotLink>,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            self.transport.close();
        }
    }

    fn link(host: &str, required: bool) -> Fixture {
        let transport = BotTransport::new(settings(64, required), "test");
        let world = transport.attach(TestHooks::new(1, &[0, 3, 19], |_| {}), no_sink(), zero());
        let pipe = FakePipe::new();
        let link = BotLink::new(&transport, Box::new(Piped(pipe.clone())), host, true, true);
        link.start();
        Fixture { transport, world, pipe, link }
    }

    /// The length of the first frame of `b`, with its head.
    fn first_frame_length(b: &[u8]) -> usize {
        let mut input = b;
        assert!(wire::read(&mut input, wire::MAX_FRAME).unwrap().is_some());
        b.len() - input.len()
    }

    /// What `d` makes of `input`, all of it: a flushed stream decodes whole, with nothing held back.
    fn inflate(d: &mut Decoder<'static>, input: &[u8]) -> Vec<u8> {
        let mut src = InBuffer::around(input);
        let mut chunk = vec![0u8; 1 << 16];
        let mut out = Vec::new();
        loop {
            let mut dst = OutBuffer::around(&mut chunk[..]);
            d.run(&mut src, &mut dst).unwrap();
            let n = dst.pos();
            out.extend_from_slice(&chunk[..n]);
            if src.pos() == input.len() && n < chunk.len() {
                return out;
            }
        }
    }

    #[test]
    fn a_granted_link_sends_welcome_plain_then_one_stream_flushed_a_batch_at_a_time() {
        let f = link("203.0.113.7", true);
        f.pipe.to_read.add(hello("test/1", SESSION, wire::ZSTD, 23));
        let first = f.pipe.next_write();
        let welcome_ends = first_frame_length(&first);
        let welcome = &frames(&first[..welcome_ends])[0];
        assert_eq!(wire::WELCOME, welcome.kind());
        let mut w = In::new(&welcome.payload);
        assert_eq!(u64::from(wire::PROTOCOL), w.uv().unwrap());
        assert_eq!(wire::ZSTD, w.uv().unwrap(), "zstd granted");
        assert!(f.link.compressed());
        assert_eq!([0x28, 0xB5, 0x2F, 0xFD], first[welcome_ends..welcome_ends + 4], "a zstd frame follows WELCOME");
        assert_eq!(0, first[welcome_ends + 4] & 0x20, "not one segment: the window is named");
        assert_eq!(
            (wire::MAX_WINDOW_LOG - 10) << 3,
            first[welcome_ends + 5],
            "the window capped at 2^20, past the offered 2^23"
        );
        let mut d = Decoder::new().unwrap();
        let after_welcome = frames(&inflate(&mut d, &first[welcome_ends..]));
        assert_eq!(vec![Some(wire::BATCH)], kinds(&after_welcome), "the batch WELCOME went in");
        let c = BotChannel::new(&f.world, 0, f.link.clone(), 4, "bot", vec![0; 32], 10010);
        f.link.put(4, &c);
        f.link.open_sent();
        c.write(vec![0x40]);
        c.joined(true);
        assert_eq!(
            vec![Some(wire::OPENED), Some(wire::BATCH)],
            kinds(&frames(&inflate(&mut d, &f.pipe.next_write()))),
            "the login's answer, between ticks"
        );
        let view: Vec<u8> = (0..3000).map(|i| (i * 7 / 13) as u8).collect();
        let (mut raw, mut sent) = (0, 0);
        for _ in 0..20 {
            f.world.tick_started();
            c.write(view.clone());
            f.world.flush_point();
            let b = f.pipe.next_write();
            let fs = frames(&inflate(&mut d, &b));
            assert_eq!(2, fs.len(), "a DATA frame and BATCH, whole from this write alone");
            assert!(fs[0].data());
            assert_eq!(4, fs[0].channel());
            assert_eq!(view, fs[0].payload, "the channel's bytes as written");
            assert_eq!(wire::BATCH, fs[1].kind());
            raw += view.len() + 6;
            sent += b.len();
        }
        assert!(sent * 10 < raw, "a tick like the last costs little: {sent} bytes for {raw}");
    }

    #[test]
    fn a_remote_hello_without_zstd_is_refused() {
        let f = link("203.0.113.7", true);
        f.pipe.to_read.add(hello("test/1", SESSION, 0, 0));
        let fs = frames(&f.pipe.next_write());
        assert_eq!(vec![Some(wire::ERROR), Some(wire::BATCH)], kinds(&fs), "no WELCOME");
        let mut e = In::new(&fs[0].payload);
        assert_eq!(wire::COMPRESSION_REQUIRED, e.uv().unwrap());
        assert!(e.str(1024).unwrap().contains("zstd required"));
        assert!(!f.link.welcomed());
        assert!(until(Duration::from_secs(5), || f.pipe.is_closed()), "the link closed after its ERROR");
    }

    #[test]
    fn a_hello_of_the_name_alone_counts_as_offering_nothing() {
        let f = link("198.51.100.1", true);
        let mut o = Out::with_capacity(64).raw(&wire::PREAMBLE);
        o.frame(wire::control(wire::HELLO), &Out::with_capacity(48).str("old/1").str(SESSION));
        f.pipe.to_read.add(o.array().to_vec());
        let fs = frames(&f.pipe.next_write());
        assert_eq!(wire::COMPRESSION_REQUIRED, In::new(&fs[0].payload).uv().unwrap());
    }

    #[test]
    fn loopback_may_go_uncompressed_or_ask_for_zstd() {
        for host in ["127.0.0.1", "127.0.0.2", "0:0:0:0:0:0:0:1"] {
            let f = link(host, true);
            f.pipe.to_read.add(hello("test/1", SESSION, 0, 0));
            let fs = frames(&f.pipe.next_write());
            assert_eq!(vec![Some(wire::WELCOME), Some(wire::BATCH)], kinds(&fs), "{host}");
            let mut w = In::new(&fs[0].payload);
            w.uv().unwrap();
            assert_eq!(0, w.uv().unwrap(), "nothing granted to {host}");
            assert!(!f.link.compressed());
        }
        let f = link("127.0.0.1", true);
        f.pipe.to_read.add(hello("test/1", SESSION, wire::ZSTD, 16));
        let first = f.pipe.next_write();
        assert!(f.link.compressed(), "loopback offering zstd is granted it, as a load test may");
        let welcome_ends = first_frame_length(&first);
        assert_eq!((16 - 10) << 3, first[welcome_ends + 5], "the window the client offered, under the cap");
    }

    #[test]
    fn off_grants_none_and_takes_every_host_uncompressed() {
        let f = link("203.0.113.7", false);
        f.pipe.to_read.add(hello("test/1", SESSION, wire::ZSTD, 20));
        let fs = frames(&f.pipe.next_write());
        assert_eq!(vec![Some(wire::WELCOME), Some(wire::BATCH)], kinds(&fs));
        let mut w = In::new(&fs[0].payload);
        w.uv().unwrap();
        assert_eq!(0, w.uv().unwrap());
        assert!(!f.link.compressed());
    }

    #[test]
    fn a_window_below_zstds_least_is_a_protocol_error() {
        let f = link("203.0.113.7", true);
        f.pipe.to_read.add(hello("test/1", SESSION, wire::ZSTD, 9));
        let fs = frames(&f.pipe.next_write());
        assert_eq!(wire::PROTOCOL_ERROR, In::new(&fs[0].payload).uv().unwrap());
    }
}
