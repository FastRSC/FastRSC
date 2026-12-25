//! live-map's stream tests, translated: `PartsTest`, `StreamClientTest`, `StreamAuthScopeTest`, `TopicHubTest`.

mod common;

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use common::{Latch, Viewer, json};
use fastrsc_java::map::HashMap;
use fastrsc_live_map::obj::{Include, Obj, RecordBuilder};
use fastrsc_live_map::stream::parts::Parts;
use fastrsc_live_map::stream::topic_hub::{Access, ReadError, Records};
use fastrsc_live_map::stream::{Message, StreamRegistry, TopicException, TopicHub, TopicQuery};

fn row(name: &str, n: i32) -> Obj {
    Obj::record("Row", vec![("name", Obj::str(name)), ("n", Obj::Int(n))])
}

fn rows(kv: &[(&str, i32)]) -> Records {
    kv.iter().map(|(k, n)| (k.to_string(), row(k, *n))).collect()
}

fn args(kv: &[(&str, &str)]) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for (k, v) in kv {
        m.put(k.to_string(), v.to_string());
    }
    m
}

mod parts_test {
    use super::*;

    fn line(id: i32, what: &str) -> Obj {
        Obj::record("Line", vec![("id", Obj::Int(id)), ("what", Obj::str(what))])
    }

    fn id(l: &Obj) -> String {
        l.component("id").unwrap().string_value()
    }

    #[test]
    fn split_fields_become_one_record_per_element() {
        let inner = Obj::record("Inner", vec![("bot", Obj::str("bob")), ("lines", Obj::List(vec![line(9, "z")]))]);
        let o = RecordBuilder::new("Outer", Include::NonNull)
            .field("name", "x")
            .field("gone", Obj::Null)
            .field("lines", Obj::List(vec![line(1, "a"), line(2, "b")]))
            .field("counts", Obj::map(vec![("k", Obj::Int(3))]))
            .field("inner", inner)
            .build();
        let parts = Parts::of(&o).list("lines", id).map("counts").nest("inner").list("inner.lines", id).to_map();
        let want: Records = vec![
            ("name".into(), Obj::str("x")),
            ("lines[]".into(), Obj::Int(0)),
            ("lines[]/1".into(), line(1, "a")),
            ("lines[]/2".into(), line(2, "b")),
            ("counts{}".into(), Obj::Int(0)),
            ("counts/k".into(), Obj::Int(3)),
            ("inner.".into(), Obj::Int(0)),
            ("inner.bot".into(), Obj::str("bob")),
            ("inner.lines[]".into(), Obj::Int(0)),
            ("inner.lines[]/9".into(), line(9, "z")),
        ];
        assert_eq!(want, parts, "a null field of a NON_NULL record is left out, as Jackson leaves it out");
    }

    #[test]
    fn nulls_stay_where_jackson_writes_them() {
        let parts = Parts::of(&Obj::record("Plain", vec![("name", Obj::str("p")), ("nothing", Obj::Null)])).to_map();
        assert_eq!(vec![("name".to_string(), Obj::str("p")), ("nothing".to_string(), Obj::Null)], parts);
    }

    #[test]
    fn repeated_keys_are_kept_apart() {
        let bag = Obj::record("Bag", vec![("lines", Obj::List(vec![line(1, "a"), line(1, "b")]))]);
        let parts = Parts::of(&bag).list("lines", id).to_map();
        let get = |k: &str| parts.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        assert_eq!(Some(line(1, "a")), get("lines[]/1"));
        assert_eq!(Some(line(1, "b")), get("lines[]/1~2"));
    }
}

mod stream_client_test {
    use super::*;
    use fastrsc_live_map::stream::{CloseStatus, Session, StreamClient};
    use std::io;
    use std::sync::mpsc::{Receiver, Sender, channel};

    /// A socket whose sends wait for `go`, recording what was sent and how it was closed, on which thread.
    struct Socket {
        sending: Arc<Latch>,
        go: Arc<Latch>,
        sent: Arc<Mutex<Vec<String>>>,
        closes: Mutex<Sender<String>>,
        closed: Mutex<bool>,
    }

    impl Session for Socket {
        fn id(&self) -> String {
            "s".into()
        }

        fn is_open(&self) -> bool {
            !*self.closed.lock().unwrap()
        }

        fn send(&self, message: &Message) -> io::Result<()> {
            self.sending.count_down();
            self.go.wait();
            if let Message::Text(t) = message {
                self.sent.lock().unwrap().push(t.to_string());
            }
            Ok(())
        }

        fn close(&self, status: &CloseStatus) -> io::Result<()> {
            *self.closed.lock().unwrap() = true;
            let thread = std::thread::current().name().unwrap_or("").to_string();
            let _ = self.closes.lock().unwrap().send(format!("{} {thread}", status.code));
            Ok(())
        }
    }

    struct Fixture {
        sending: Arc<Latch>,
        go: Arc<Latch>,
        sent: Arc<Mutex<Vec<String>>>,
        closes: Receiver<String>,
        client: Arc<StreamClient>,
    }

    fn fixture() -> Fixture {
        let (tx, closes) = channel();
        let (sending, go, sent) = (Latch::new(), Latch::new(), Arc::new(Mutex::new(Vec::new())));
        let socket = Socket {
            sending: Arc::clone(&sending),
            go: Arc::clone(&go),
            sent: Arc::clone(&sent),
            closes: Mutex::new(tx),
            closed: Mutex::new(false),
        };
        let client = StreamClient::new(Arc::new(socket), false, "peer");
        Fixture { sending, go, sent, closes, client }
    }

    #[test]
    fn a_close_goes_out_after_the_frame_being_sent_never_cutting_it_short_nor_waiting_for_it() {
        let s = fixture();
        assert!(s.client.offer(Message::text("in flight")));
        assert!(s.sending.wait_ms(5000));

        s.client.close_with(CloseStatus::SERVICE_RESTARTED);
        assert!(!s.client.is_open());
        assert!(!s.client.offer(Message::text("after the close")), "nothing is taken once closed");
        assert!(s.closes.recv_timeout(Duration::from_millis(100)).is_err(), "not closed under the frame being sent");

        s.go.count_down();
        let close = s.closes.recv_timeout(Duration::from_secs(5)).expect("closed once the frame is out");
        assert_eq!("1012 map-stream-s", close, "with its status, by the sender");
        assert_eq!(vec!["in flight".to_string()], *s.sent.lock().unwrap());
        assert!(s.closes.recv_timeout(Duration::from_millis(100)).is_err(), "closed once");
    }

    #[test]
    fn frames_queued_behind_a_close_are_dropped() {
        let s = fixture();
        s.client.offer(Message::text("first"));
        assert!(s.sending.wait_ms(5000));
        s.client.offer(Message::text("queued"));
        s.client.close_with(CloseStatus::POLICY_VIOLATION);
        s.go.count_down();
        assert_eq!("1008 map-stream-s", s.closes.recv_timeout(Duration::from_secs(5)).unwrap());
        assert_eq!(vec!["first".to_string()], *s.sent.lock().unwrap());
    }
}

mod stream_auth_scope_test {
    use super::*;

    fn accounts(name: &str, more: Vec<(&str, Obj)>) -> Obj {
        let mut m = vec![("name", Obj::str(name))];
        m.extend(more);
        Obj::List(vec![Obj::map(m)])
    }

    #[test]
    fn an_authed_broadcast_reaches_authed_viewers_only() {
        let registry = StreamRegistry::new();
        let anon = Viewer::new(false);
        let authed = Viewer::new(true);
        registry.register(&anon.client);
        registry.register(&authed.client);

        registry
            .broadcast_authed("accounts", &accounts("SomePlayer", vec![("x", Obj::Int(220)), ("z", Obj::Int(450))]));

        let frame = authed.sent.recv_timeout(Duration::from_secs(5)).expect("the authed viewer is the audience");
        assert!(frame.contains("SomePlayer"), "expected the name in {frame}");
        assert!(anon.poll().is_none(), "an anonymous viewer is not sent an authed broadcast");
    }

    #[test]
    fn an_all_anonymous_audience_is_skipped_entirely() {
        let registry = StreamRegistry::new();
        let anon = Viewer::new(false);
        registry.register(&anon.client);
        registry.broadcast_authed("accounts", &accounts("SomePlayer", vec![]));
        assert!(anon.poll().is_none());
    }

    #[test]
    fn ordinary_broadcasts_still_reach_everyone() {
        let registry = StreamRegistry::new();
        let anon = Viewer::new(false);
        let authed = Viewer::new(true);
        registry.register(&anon.client);
        registry.register(&authed.client);
        registry.broadcast("npcRespawns", &Obj::List(vec![]));
        assert!(anon.next_event("npcRespawns").is_array());
        assert!(authed.next_event("npcRespawns").is_array());
    }

    #[test]
    fn an_envelope_carries_its_event_and_data() {
        let registry = StreamRegistry::new();
        let anon = Viewer::new(false);
        registry.register(&anon.client);
        anon.client.offer(registry.envelope("accounts", &Obj::List(vec![])));
        let frame = json(&anon.sent.recv_timeout(Duration::from_secs(5)).unwrap());
        assert_eq!("accounts", frame.path("e").as_string().unwrap());
        assert!(frame.path("d").is_array() && frame.path("d").size() == 0, "expected an empty list, got {:?}", frame);
    }
}

mod topic_hub_test {
    use super::*;

    struct Hub(Arc<TopicHub>);

    impl Drop for Hub {
        fn drop(&mut self) {
            self.0.stop();
        }
    }

    fn hub() -> Hub {
        let hub = TopicHub::new();
        hub.start();
        Hub(hub)
    }

    type Cell = Arc<Mutex<Option<Records>>>;

    fn cell(r: Records) -> Cell {
        Arc::new(Mutex::new(Some(r)))
    }

    fn source(c: &Cell) -> impl Fn(&TopicQuery) -> Result<Records, ReadError> + use<> {
        let c = Arc::clone(c);
        move |_| Ok(c.lock().unwrap().clone().unwrap())
    }

    fn echo(q: &TopicQuery, name: &str) -> Result<Records, ReadError> {
        Ok(vec![("k".into(), row(q.require(name)?, 0))])
    }

    #[test]
    fn a_subscriber_gets_every_record_then_only_what_changed() {
        let h = hub();
        let rows_now = cell(rows(&[("a", 1), ("b", 2), ("c", 3)]));
        h.0.polled("t", Access::Anyone, 50, source(&rows_now));
        let v = Viewer::new(false);
        h.0.subscribe(&v.client, 7, "t", &args(&[]));

        let full = v.next();
        assert_eq!(7, full.path("id").as_int().unwrap());
        assert_eq!(
            json(r#"[["a",{"name":"a","n":1}],["b",{"name":"b","n":2}],["c",{"name":"c","n":3}]]"#),
            *full.path("f")
        );

        *rows_now.lock().unwrap() = Some(rows(&[("a", 1), ("b", 20), ("c", 3)]));
        let delta = v.next();
        assert_eq!(json(r#"[["b",{"name":"b","n":20}]]"#), *delta.path("u"));
        assert!(delta.get("r").is_none());
        assert!(delta.get("o").is_none(), "an unchanged order is not resent");

        *rows_now.lock().unwrap() = Some(rows(&[("a", 1), ("c", 3), ("d", 4)]));
        let delta = v.next();
        assert_eq!(json(r#"[["d",{"name":"d","n":4}]]"#), *delta.path("u"));
        assert_eq!(json(r#"["b"]"#), *delta.path("r"));
        assert!(delta.get("o").is_none(), "a key appended at the end is where the viewer puts it anyway");

        assert!(v.poll().is_none(), "nothing changed, nothing sent");
    }

    #[test]
    fn a_touch_reads_the_subscriptions_it_picks_again_at_once() {
        let h = hub();
        let rows_now = cell(rows(&[("a", 1)]));
        h.0.polled_with("t", Access::Anyone, 3_600_000, &["user"], source(&rows_now));
        let alice = Viewer::new(false);
        let bob = Viewer::new(false);
        h.0.subscribe(&alice.client, 1, "t", &args(&[("user", "alice")]));
        h.0.subscribe(&bob.client, 1, "t", &args(&[("user", "bob")]));
        alice.next();
        bob.next();

        *rows_now.lock().unwrap() = Some(rows(&[("a", 2)]));
        h.0.touch("t", |q| q.arg("user") == Some("alice"));
        assert_eq!(json(r#"[["a",{"name":"a","n":2}]]"#), *alice.next().path("u"));
        assert!(bob.poll().is_none(), "a subscription the touch did not pick waits for its own read");
    }

    #[test]
    fn a_reorder_is_sent_as_the_full_key_order() {
        let h = hub();
        let rows_now = cell(rows(&[("a", 1), ("b", 2)]));
        h.0.polled("t", Access::Anyone, 50, source(&rows_now));
        let v = Viewer::new(false);
        h.0.subscribe(&v.client, 1, "t", &args(&[]));
        v.next();

        *rows_now.lock().unwrap() = Some(rows(&[("c", 3), ("a", 1), ("b", 2)]));
        let delta = v.next();
        assert_eq!(json(r#"[["c",{"name":"c","n":3}]]"#), *delta.path("u"));
        assert_eq!(json(r#"["c","a","b"]"#), *delta.path("o"));
    }

    #[test]
    fn a_key_appended_to_one_list_of_a_layout_sends_no_order() {
        let h = hub();
        let rows_now = cell(rows(&[("solves[]/1", 1), ("goals[]/a", 1)]));
        h.0.polled("t", Access::Anyone, 50, source(&rows_now));
        let v = Viewer::new(false);
        h.0.subscribe(&v.client, 1, "t", &args(&[]));
        v.next();

        *rows_now.lock().unwrap() = Some(rows(&[("solves[]/1", 1), ("solves[]/2", 2), ("goals[]/a", 1)]));
        let delta = v.next();
        assert!(delta.get("o").is_none(), "the new solve follows the old ones, which is where the viewer puts it");

        *rows_now.lock().unwrap() = Some(rows(&[("solves[]/2", 2), ("solves[]/1", 1), ("goals[]/a", 1)]));
        assert_eq!(
            json(r#"["solves[]/2","solves[]/1","goals[]/a"]"#),
            *v.next().path("o"),
            "a reorder within a list is sent"
        );
    }

    #[test]
    fn a_failed_read_reports_the_reason_and_a_recovery_clears_it() {
        let h = hub();
        let rows_now = cell(rows(&[("a", 1)]));
        let c = Arc::clone(&rows_now);
        h.0.polled("t", Access::Anyone, 50, move |_| match c.lock().unwrap().clone() {
            None => Err(TopicException::new(503, Some("busy")).into()),
            Some(r) => Ok(r),
        });
        let v = Viewer::new(false);
        h.0.subscribe(&v.client, 1, "t", &args(&[]));
        v.next();

        *rows_now.lock().unwrap() = None;
        let err = v.next();
        assert_eq!(503, err.path("err").as_int().unwrap());
        assert_eq!("busy", err.path("msg").as_string().unwrap());
        assert!(v.poll().is_none(), "the same failure is reported once");

        *rows_now.lock().unwrap() = Some(rows(&[("a", 1)]));
        let back = v.next();
        assert_eq!(0, back.path("u").size(), "a recovery with nothing changed still clears the error: {back:?}");
    }

    #[test]
    fn an_authed_topic_refuses_an_anonymous_viewer() {
        let h = hub();
        h.0.polled("secret", Access::Authed, 50, |_| Ok(rows(&[("a", 1)])));
        let anon = Viewer::new(false);
        h.0.subscribe(&anon.client, 1, "secret", &args(&[]));
        assert_eq!(401, anon.next().path("err").as_int().unwrap());

        let unknown = Viewer::new(true);
        h.0.subscribe(&unknown.client, 2, "nope", &args(&[]));
        assert_eq!(404, unknown.next().path("err").as_int().unwrap());
    }

    #[test]
    fn arguments_and_auth_reach_the_source() {
        let h = hub();
        h.0.polled_with("echo", Access::Anyone, 50, &["who"], |q| {
            Ok(vec![("k".into(), row(q.require("who")?, if q.authed { 1 } else { 0 }))])
        });
        let v = Viewer::new(true);
        h.0.subscribe(&v.client, 1, "echo", &args(&[("who", "zed")]));
        assert_eq!(json(r#"[["k",{"name":"zed","n":1}]]"#), *v.next().path("f"));

        let missing = Viewer::new(true);
        h.0.subscribe(&missing.client, 1, "echo", &args(&[]));
        assert_eq!(400, missing.next().path("err").as_int().unwrap());

        let junk = Viewer::new(false);
        h.0.subscribe(&junk.client, 1, "echo", &args(&[("who", "zed"), ("x", "1")]));
        let refused = junk.next();
        assert_eq!(400, refused.path("err").as_int().unwrap(), "an argument the topic does not declare is refused");
        assert_eq!("echo takes no argument x", refused.path("msg").as_string().unwrap());
    }

    #[test]
    fn a_live_topic_is_read_once_and_then_fed_by_its_store() {
        let h = hub();
        let reads = Arc::new(AtomicI32::new(0));
        let r = Arc::clone(&reads);
        let feed = h.0.live(
            "live",
            Access::Anyone,
            &[],
            move |_| {
                r.fetch_add(1, Ordering::SeqCst);
                Ok(rows(&[("a", 1), ("b", 2)]))
            },
            |_, key| !key.starts_with("hidden"),
        );
        let v = Viewer::new(false);
        h.0.subscribe(&v.client, 3, "live", &args(&[]));
        assert_eq!(2, v.next().path("f").size());

        feed.put("a", row("a", 10));
        feed.put("hidden-x", row("x", 1));
        feed.remove("b");
        feed.put("c", row("c", 3));
        let delta = v.next();
        assert_eq!(json(r#"[["a",{"name":"a","n":10}],["c",{"name":"c","n":3}]]"#), *delta.path("u"));
        assert_eq!(json(r#"["b"]"#), *delta.path("r"));

        feed.put("a", row("a", 10));
        assert!(v.poll().is_none(), "a write of the same record sends nothing");
        assert_eq!(1, reads.load(Ordering::SeqCst), "a live topic is not read again");
    }

    #[test]
    fn a_later_subscriber_shares_the_read_and_starts_from_the_current_records() {
        let h = hub();
        let reads = Arc::new(AtomicI32::new(0));
        let rows_now = cell(rows(&[("a", 1)]));
        let (r, c) = (Arc::clone(&reads), Arc::clone(&rows_now));
        h.0.polled("t", Access::Anyone, 10_000, move |_| {
            r.fetch_add(1, Ordering::SeqCst);
            Ok(c.lock().unwrap().clone().unwrap())
        });
        let first = Viewer::new(false);
        h.0.subscribe(&first.client, 1, "t", &args(&[]));
        first.next();

        let second = Viewer::new(false);
        h.0.subscribe(&second.client, 9, "t", &args(&[]));
        let full = second.next();
        assert_eq!(9, full.path("id").as_int().unwrap());
        assert_eq!(1, full.path("f").size());
        assert_eq!(1, reads.load(Ordering::SeqCst), "the second viewer is served from the first one's read");

        *rows_now.lock().unwrap() = Some(rows(&[("a", 2)]));
        h.0.touch_all();
        first.next();
        second.next();
    }

    #[test]
    fn an_unsubscribed_viewer_hears_nothing_more() {
        let h = hub();
        let rows_now = cell(rows(&[("a", 1)]));
        h.0.polled("t", Access::Anyone, 50, source(&rows_now));
        let v = Viewer::new(false);
        h.0.subscribe(&v.client, 1, "t", &args(&[]));
        v.next();
        h.0.unsubscribe(&v.client, 1);
        *rows_now.lock().unwrap() = Some(rows(&[("a", 2)]));
        assert!(v.poll().is_none());
    }

    #[test]
    fn a_viewer_that_stops_reading_is_dropped_without_holding_up_the_others() {
        let h = hub();
        let rows_now = cell(rows(&[("a", 0)]));
        h.0.polled("t", Access::Anyone, 10, source(&rows_now));
        let never = Latch::new();
        let stuck = Viewer::at(false, Some(Arc::clone(&never)), "peer");
        let healthy = Viewer::new(false);
        h.0.subscribe(&stuck.client, 1, "t", &args(&[]));
        h.0.subscribe(&healthy.client, 1, "t", &args(&[]));
        healthy.next();

        let big: Arc<str> = "x".repeat(64 * 1024).into();
        let start = Instant::now();
        let mut i = 0;
        while i < 2000 && stuck.client.is_open() {
            stuck.client.offer(Message::Text(Arc::clone(&big)));
            i += 1;
        }
        assert!(start.elapsed() < Duration::from_secs(2), "offering to a stuck viewer never waits");
        assert!(stuck.closed.wait_ms(5000), "the stuck viewer's socket is closed");

        *rows_now.lock().unwrap() = Some(rows(&[("a", 1)]));
        assert_eq!(json(r#"[["a",{"name":"a","n":1}]]"#), *healthy.next().path("u"));
        never.count_down();
    }

    #[test]
    fn a_viewer_holds_at_most_thirty_two_subscriptions() {
        let h = hub();
        h.0.polled_with("echo", Access::Anyone, 10_000, &["n"], |q| echo(q, "n"));
        let v = Viewer::new(true);
        for id in 1..=32 {
            h.0.subscribe(&v.client, id, "echo", &args(&[("n", &id.to_string())]));
            assert!(v.next().get("f").is_some());
        }
        h.0.subscribe(&v.client, 33, "echo", &args(&[("n", "33")]));
        let refused = v.next();
        assert_eq!(33, refused.path("id").as_int().unwrap());
        assert_eq!(429, refused.path("err").as_int().unwrap());

        h.0.unsubscribe(&v.client, 1);
        h.0.subscribe(&v.client, 33, "echo", &args(&[("n", "33")]));
        assert!(v.next().get("f").is_some(), "a released subscription frees its slot");
    }

    #[test]
    fn one_address_holds_at_most_sixty_four_anonymous_subscriptions() {
        let h = hub();
        h.0.polled_with("echo", Access::Anyone, 10_000, &["n"], |q| echo(q, "n"));
        let first = Viewer::at(false, None, "1.2.3.4");
        let second = Viewer::at(false, None, "1.2.3.4");
        for id in 1..=32 {
            h.0.subscribe(&first.client, id, "echo", &args(&[("n", &format!("a{id}"))]));
            h.0.subscribe(&second.client, id, "echo", &args(&[("n", &format!("b{id}"))]));
            first.next();
            second.next();
        }
        let third = Viewer::at(false, None, "1.2.3.4");
        h.0.subscribe(&third.client, 1, "echo", &args(&[("n", "c")]));
        assert_eq!(429, third.next().path("err").as_int().unwrap());

        let elsewhere = Viewer::at(false, None, "5.6.7.8");
        h.0.subscribe(&elsewhere.client, 1, "echo", &args(&[("n", "c")]));
        assert!(elsewhere.next().get("f").is_some(), "another address is not held to the first one's count");
        let authed = Viewer::at(true, None, "1.2.3.4");
        h.0.subscribe(&authed.client, 1, "echo", &args(&[("n", "c")]));
        assert!(authed.next().get("f").is_some(), "a logged-in viewer is not counted against its address");
    }

    #[test]
    fn an_anonymous_viewer_subscribes_at_a_pace() {
        let h = hub();
        h.0.polled_with("echo", Access::Anyone, 10_000, &["n"], |q| echo(q, "n"));
        let v = Viewer::new(false);
        for i in 1..=32 {
            h.0.subscribe(&v.client, 1, "echo", &args(&[("n", &i.to_string())]));
        }
        h.0.subscribe(&v.client, 1, "echo", &args(&[("n", "33")]));
        let refused = v.next_where(|d| d.has("err"));
        assert_eq!(429, refused.path("err").as_int().unwrap());
        assert_eq!("subscribing too fast", refused.path("msg").as_string().unwrap());

        std::thread::sleep(Duration::from_millis(600));
        h.0.subscribe(&v.client, 2, "echo", &args(&[("n", "34")]));
        assert!(v.next_where(|d| d.path("id").as_int().unwrap() == 2).get("f").is_some(), "the burst refills");
    }

    fn slow_hub(anonymous_only: bool, go: &Arc<Latch>, running: &Arc<AtomicI32>, most: &Arc<AtomicI32>) -> Hub {
        let h = hub();
        let (go, running, most) = (Arc::clone(go), Arc::clone(running), Arc::clone(most));
        h.0.polled_with("slow", Access::Anyone, 10_000, &["n"], move |q| {
            if !anonymous_only || !q.authed {
                most.fetch_max(running.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                go.wait();
                running.fetch_add(-1, Ordering::SeqCst);
            }
            echo(q, "n")
        });
        h
    }

    #[test]
    fn anonymous_reads_leave_a_slot_for_logged_in_viewers() {
        let (go, running, most) = (Latch::new(), Arc::new(AtomicI32::new(0)), Arc::new(AtomicI32::new(0)));
        let h = slow_hub(true, &go, &running, &most);
        let anon = Viewer::new(false);
        for id in 1..=6 {
            h.0.subscribe(&anon.client, id, "slow", &args(&[("n", &id.to_string())]));
        }
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(3, most.load(Ordering::SeqCst), "anonymous viewers never hold every read slot");
        let authed = Viewer::new(true);
        h.0.subscribe(&authed.client, 1, "slow", &args(&[("n", "1")]));
        assert!(authed.next().get("f").is_some(), "a logged-in viewer is read while anonymous reads are stuck");
        go.count_down();
    }

    #[test]
    fn a_source_that_throws_an_error_is_read_again() {
        let h = hub();
        let reads = Arc::new(AtomicI32::new(0));
        let r = Arc::clone(&reads);
        h.0.polled("t", Access::Anyone, 50, move |_| {
            if r.fetch_add(1, Ordering::SeqCst) == 0 {
                return Err(ReadError::Error("StackOverflowError".into()));
            }
            Ok(rows(&[("a", 1)]))
        });
        let v = Viewer::new(false);
        h.0.subscribe(&v.client, 1, "t", &args(&[]));
        assert_eq!(500, v.next().path("err").as_int().unwrap());
        assert!(v.next().get("f").is_some(), "the state is not left reading");
    }

    #[test]
    fn at_most_four_reads_run_at_once() {
        let (go, running, most) = (Latch::new(), Arc::new(AtomicI32::new(0)), Arc::new(AtomicI32::new(0)));
        let h = slow_hub(false, &go, &running, &most);
        let v = Viewer::new(true);
        for id in 1..=12 {
            h.0.subscribe(&v.client, id, "slow", &args(&[("n", &id.to_string())]));
        }
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(4, most.load(Ordering::SeqCst), "twelve topics due at once are read four at a time");
        go.count_down();
        for _ in 1..=12 {
            assert!(v.next().get("f").is_some(), "every topic is read in the end");
        }
    }

    #[test]
    fn a_frame_too_large_to_send_is_refused_without_dropping_the_viewer() {
        let h = hub();
        let rows_now = cell(rows(&[("a", 1)]));
        h.0.polled("t", Access::Anyone, 50, source(&rows_now));
        let v = Viewer::new(false);
        h.0.subscribe(&v.client, 1, "t", &args(&[]));
        v.next();

        let huge = "x".repeat(17 << 20);
        *rows_now.lock().unwrap() = Some(vec![("a".into(), row(&huge, 1))]);
        let refused = v.next();
        assert_eq!(413, refused.path("err").as_int().unwrap());
        assert!(v.client.is_open(), "the viewer keeps its socket and its other topics");

        *rows_now.lock().unwrap() = Some(rows(&[("a", 2)]));
        let back = v.next();
        assert_eq!(json(r#"[["a",{"name":"a","n":2}]]"#), *back.path("f"), "the next read that fits is sent whole");
    }

    #[test]
    fn a_seed_goes_out_ahead_of_the_frames_held_back_while_it_was_built() {
        let v = Viewer::new(false);
        v.client.hold();
        v.client.offer(Message::text("later"));
        assert!(v.poll_ms(200).is_none(), "a held frame waits");
        v.client.release(vec![Message::text("seed")]);
        assert_eq!(Some("seed".to_string()), v.poll_ms(5000));
        assert_eq!(Some("later".to_string()), v.poll_ms(5000));
    }

    #[test]
    fn a_history_window_is_one_the_ui_offers() {
        let q = |kv: &[(&str, &str)]| TopicQuery::new(kv.iter().map(|(k, v)| (k.to_string(), v.to_string())), false);
        assert_eq!(Ok(3_600_000), q(&[("lastMs", "3600000")]).history_window());
        assert_eq!(Ok(604_800_000), q(&[]).history_window(), "a week when it is missing");
        let e = q(&[("lastMs", "3600001")]).history_window().unwrap_err();
        assert_eq!(400, e.status);
    }
}
