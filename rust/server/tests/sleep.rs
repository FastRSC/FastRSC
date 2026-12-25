//! Sleep against the Java server's own classes: tests/vectors/SleepVectors.java ran each script on
//! `fastrsc.server.player.Sleep`, `Captcha`, `UnpaintedSleepWords`, `SleepImage`, `SleepwordList`,
//! `SleepwordSettings` and the strategies, with players built directly, and wrote what happened; the same script
//! runs here, and every line is compared: the draws of a sleep word and of each strategy's picture, the authentic
//! client's run-length image both ways, an operator's word list and settings as read, the prerendered words' names,
//! and sleeps step by step, each with the bytes every player was sent, the players as they then stand, the generic
//! log's rows and the streams drawn.
//!
//! A picture the Java's AWT paints is `painted` on both sides of the scripts; its bytes are held to the Java's apart,
//! by tests/vectors/SleepPaintVectors.java's pictures.

mod support;

use fastrsc_java::random::{Lcg, Random};
use fastrsc_prelogin::isaac::Isaac;
use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_server::Fault;
use fastrsc_server::login::world_entry;
use fastrsc_server::model::player::{CacheValue, Player};
use fastrsc_server::model::{GameWorld, PlayerId};
use fastrsc_server::player::captcha::{self, Captcha, Drawing, Painter, Picture, Prerendered, Queue, Reader};
use fastrsc_server::player::packets::{Cx, Packets, Seams};
use fastrsc_server::player::sleep::{self, Sleep};
use fastrsc_server::player::sleep_painter::AwtPainter;
use fastrsc_server::player::sleep_words::SleepWords;
use fastrsc_server::player::sleepword_settings::SleepwordSettings;
use fastrsc_server::player::sleepword_strategy::{self, Drawn, Strategy};
use fastrsc_server::player::unpainted_sleep_words::UnpaintedSleepWords;
use fastrsc_server::player::{sleep_draws, sleep_image, sleepword_list};
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::rng::Streams;
use fastrsc_world::config::ConfSettings;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use support::Out;

const PLAYERS: usize = 8;

fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect()
}

fn text(s: &str) -> String {
    String::from_utf8(unhex(s)).expect("a script's text")
}

fn hex_text(s: &str) -> String {
    if s.is_empty() { "-".to_string() } else { hex(s.as_bytes()) }
}

fn fnv(bytes: impl Iterator<Item = u8>) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:x}")
}

fn ints(v: &[i32]) -> String {
    v.iter().map(i32::to_string).collect::<Vec<_>>().join(",")
}

fn thrown(e: &Fault) -> String {
    if e.exception == "fastrsc.server.Unreachable" {
        format!("threw {}: {}", e.exception, e.message.as_deref().unwrap_or("null"))
    } else {
        format!("threw {}", e.exception)
    }
}

fn message(e: &Fault) -> String {
    format!("threw {}", e.message.as_deref().unwrap_or("null"))
}

fn pairs(a: &[&str], hexed: bool) -> BTreeMap<String, String> {
    a.iter()
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap();
            (key.to_string(), if hexed { text(value) } else { value.to_string() })
        })
        .collect()
}

/// The pixels of an image of the script's: `mode` picks how `r` fills it.
fn white(r: &mut Lcg, mode: i32) -> Vec<bool> {
    let (width, n) = (sleep_image::WIDTH, sleep_image::WIDTH * sleep_image::HEIGHT);
    let mut w = vec![false; n];
    match mode {
        0 => w.iter_mut().for_each(|p| *p = r.next_boolean()),
        1 => {
            let mut colour = r.next_boolean();
            let mut i = 0;
            while i < n {
                let run = 1 + r.next_int_bound(60);
                for _ in 0..run {
                    if i < n {
                        w[i] = colour;
                        i += 1;
                    }
                }
                colour = !colour;
            }
        }
        2 => w.iter_mut().for_each(|p| *p = r.next_int_bound(40) == 0),
        3 => {
            for i in 0..n {
                w[i] = if i < width { r.next_int_bound(8) == 0 } else { w[i - width] ^ (r.next_int_bound(50) == 0) };
            }
        }
        4 => {}
        5 => w.fill(true),
        _ => {
            for (i, p) in w.iter_mut().enumerate() {
                *p = if i % width == width - 1 { r.next_boolean() } else { r.next_int_bound(6) == 0 };
            }
        }
    }
    w
}

fn argb(r: &mut Lcg, mode: i32) -> i32 {
    match mode {
        0 => {
            if r.next_boolean() {
                -1
            } else {
                0xFF00_0000u32 as i32
            }
        }
        1 => r.next_int(),
        2 => -5000 + r.next_int_bound(21) - 10,
        _ => (r.next_int_bound(256) << 24) | 0xFF_FFFF,
    }
}

fn prerendered(list: &[Rc<Prerendered>]) -> String {
    let words: Vec<String> = list
        .iter()
        .map(|w| {
            format!(
                "{}|{}|{}|{}|{}",
                hex_text(&w.filename),
                hex_text(&w.correct_word),
                w.know_the_correct_word,
                w.png.as_ref().map_or("null".to_string(), |b| hex(b)),
                fnv(w.rle.iter().copied())
            )
        })
        .collect();
    words.join(" ")
}

/// A file of the script's is no image.
struct NoImage;

impl Reader for NoImage {
    fn read(&self, _file: &[u8]) -> Result<Option<Picture>, Fault> {
        Ok(None)
    }
}

/// A painted picture's bytes, which the scripts do not compare: none.
struct Painted;

impl Painter for Painted {
    fn paint(&self, _drawn: &Drawn, _custom: bool) -> Result<Vec<u8>, Fault> {
        Ok(Vec::new())
    }
}

/// A queue as content's view of a player holds one, its tellings written as lines.
struct TestQueue {
    k: usize,
    queued: RefCell<Option<Rc<Prerendered>>>,
    out: Out,
}

impl Queue for TestQueue {
    fn queued(&self) -> Option<Rc<Prerendered>> {
        self.queued.borrow().clone()
    }

    fn clear_queued(&self) {
        self.out.borrow_mut().push(format!("cleared {}", self.k));
        *self.queued.borrow_mut() = None;
    }

    fn tell_queuer(&self, _world: &mut GameWorld, line: &str) -> Result<(), Fault> {
        self.out.borrow_mut().push(format!("queuer {} {line}", self.k));
        Ok(())
    }

    fn tell_queuer_quest(&self, _world: &mut GameWorld, line: &str) -> Result<(), Fault> {
        self.out.borrow_mut().push(format!("queuerquest {} {line}", self.k));
        Ok(())
    }
}

/// The server's side of a packet: the generic log's rows written as lines.
struct Logged(Out);

impl world_entry::Seams for Logged {}

impl Seams for Logged {
    fn as_entry(&mut self) -> &mut dyn world_entry::Seams {
        self
    }

    fn generic_logged(&mut self, world: &mut GameWorld, p: PlayerId, line: &str) -> Result<(), Fault> {
        self.0.borrow_mut().push(format!("gamelog GENERIC_LOGS {} {line}", world.player(p).database_id()));
        Ok(())
    }
}

struct Run {
    data_root: PathBuf,
    world: GameWorld,
    packets: Packets,
    sleep: Option<Rc<Sleep>>,
    captcha: bool,
    settings: SleepwordSettings,
    players: [Option<PlayerId>; PLAYERS],
    written: [Option<String>; PLAYERS],
    queues: [Option<Rc<TestQueue>>; PLAYERS],
    out: Out,
}

impl Run {
    fn push(&self, line: String) {
        self.out.borrow_mut().push(line);
    }

    fn p(&self, s: &str) -> PlayerId {
        self.players[s.parse::<usize>().unwrap()].expect("a player made")
    }

    fn words(&self) -> &dyn SleepWords {
        self.sleep.as_ref().expect("the script's sleep").captcha()
    }

    fn stream(&mut self, owner: &str) -> fastrsc_server::rng::StreamId {
        self.world.streams.stream("sleepword", owner.parse().unwrap())
    }

    fn rng_lines(&mut self) {
        for r in self.world.streams.drawn(true) {
            self.push(format!("rng {} {} {}", r.purpose, r.owner, r.counter));
        }
    }

    fn player_line(&self, p: PlayerId) -> String {
        let q = self.world.player(p);
        let attribute = |key: &str| q.mob.attributes.get(&key.to_string());
        let sent = attribute("sleepword_sent_tick")
            .and_then(|v| v.downcast_ref::<i64>())
            .map_or("-".to_string(), i64::to_string);
        let waiting =
            match attribute("sleepword_waiting").and_then(|v| v.downcast_ref::<fastrsc_server::event::EventId>()) {
                None => "-",
                Some(&e) if self.world.events.running(e) => "run",
                Some(_) => "stopped",
            };
        let cached = |key: &str| match q.cache.get(key) {
            None | Some(CacheValue::Null) => "null".to_string(),
            Some(CacheValue::Int(i)) => i.to_string(),
            Some(CacheValue::Long(l)) => l.to_string(),
            Some(CacheValue::Bool(b)) => b.to_string(),
            Some(CacheValue::Str(s) | CacheValue::Other(s)) => s.clone(),
        };
        let mut line = format!(
            "sleeping={} fat={}/{} word={} idx={} tries={} sent={sent} waiting={waiting} tutorial={} freezexp={} ev=",
            q.sleeping,
            q.fatigue,
            q.sleep_state_fatigue,
            q.sleepword.as_deref().map_or("~".to_string(), hex_text),
            q.prerendered_sleepword_index,
            q.incorrect_sleep_tries,
            cached("tutorial"),
            cached("freezexp"),
        );
        for e in self.world.events.player_events(p) {
            let event = self.world.events.get(e).expect("listed");
            line.push_str(&format!("{}{};", event.name(), if event.running() { '+' } else { '-' }));
        }
        line
    }

    fn dump(&mut self) {
        for k in 0..PLAYERS {
            let Some(p) = self.players[k] else { continue };
            let taken = self.world.player_mut(p).out.take();
            if !taken.is_empty() {
                self.push(format!("out {k} {}", hex(&taken)));
            }
            let line = self.player_line(p);
            if self.written[k].as_ref() != Some(&line) {
                self.push(format!("p {k} {line}"));
                self.written[k] = Some(line);
            }
        }
        self.rng_lines();
    }

    fn act(&mut self, r: Result<(), Fault>) {
        if let Err(e) = r {
            self.push(thrown(&e));
        }
        self.dump();
    }

    fn files(names: &[&str]) -> Vec<(String, Option<Vec<u8>>)> {
        names
            .iter()
            .map(|n| {
                let name = text(n);
                let bytes = format!("PNG:{name}").into_bytes();
                (name, Some(bytes))
            })
            .collect()
    }

    /// The script's sleep words; a refusal's message.
    fn sleep_words(&mut self, a: &[&str]) -> Result<Box<dyn SleepWords>, String> {
        if a[1] == "unpainted" {
            self.settings = SleepwordSettings::read(&ConfSettings::empty().r#override(&pairs(&a[2..], true)))
                .map_err(|e| e.message)?;
            self.captcha = false;
            let words = UnpaintedSleepWords::load(&self.world, &self.data_root, self.settings.clone());
            return Ok(Box::new(words.map_err(|e| e.message)?));
        }
        let (pre, special) = (a[2].parse::<usize>().unwrap(), a[3].parse::<usize>().unwrap());
        let at = 4 + pre + special;
        self.settings = SleepwordSettings::read(&ConfSettings::empty().r#override(&pairs(&a[at..], true)))
            .map_err(|e| e.message)?;
        self.captcha = true;
        let server = self.data_root.join("conf").join("server");
        let words = if self.settings.words.is_some() {
            sleepword_list::read("the script's", b"Alpha\nbravo\nCHARLIE\ndelta\n").map_err(|e| e.message)?
        } else {
            sleep_draws::read_words(&server.join("words.list")).expect("the word list")
        };
        let fonts = vec![true; sleep_draws::font_names(&server.join("fonts")).map_or(0, |n| n.len())];
        let game = &self.world.config.game;
        let load = |on: bool, names: &[&str], markers: &[&str]| {
            if on {
                captcha::load_prerendered(Self::files(names), markers, &NoImage).expect("the script's names load")
            } else {
                Vec::new()
            }
        };
        let prerendered = load(game.load_prerendered_sleepwords, &a[4..4 + pre], MARKERS[0]);
        let special = load(game.load_special_prerendered_sleepwords, &a[4 + pre..at], MARKERS[1]);
        let captcha = Captcha::new(words, fonts, prerendered, special, self.settings.clone(), Box::new(Painted));
        Ok(Box::new(captcha.expect("the settings' strategies")))
    }

    fn exec(&mut self, a: &[&str]) {
        match a[0] {
            "seed" => self.world.streams.seed(a[1].parse().unwrap()),
            "rng" => self.rng_lines(),
            "index" => {
                let rng = self.stream(a[1]);
                let mut line = "=".to_string();
                for _ in 0..int(a[3]) {
                    let index = sleep_draws::word_index(&mut self.world.streams, rng, a[2].parse().unwrap());
                    line.push_str(&format!(" {}", index.expect("a draw")));
                }
                self.push(line);
            }
            "draw" => {
                let rng = self.stream(a[1]);
                let line = match sleep_draws::draw(&text(a[2]), &mut self.world.streams, rng, int(a[3])) {
                    Ok(d) => format!("= {}|{}|{}|{}", ints(&d.colour), ints(&d.font), ints(&d.baseline), ints(&d.gap)),
                    Err(e) => thrown(&e),
                };
                self.push(line);
            }
            "sizes" => {
                let sizes = sleep_draws::font_sizes(&mut self.world.streams, a[1].parse().unwrap()).expect("the sizes");
                self.push(format!("= {}", ints(&sizes)));
            }
            "letter" => {
                let rng = self.stream(a[2]);
                let strategy = sleepword_strategy::of(a[1], a[4].parse().unwrap()).expect("a strategy's name");
                let Strategy::Lettering(lettering) = &strategy else { panic!("{} draws no letters", a[1]) };
                let d = lettering.draw(&text(a[3]), &mut self.world.streams, rng).expect("the draws");
                let letters: String = d
                    .letters
                    .iter()
                    .map(|l| format!("{}/{}/{}/{}/{}/{}/{};", l.font, l.size, l.bold, l.slant, l.lift, l.turn, l.gap))
                    .collect();
                self.push(format!(
                    "= {} {} {} {} {letters} {} {} {} [{}] [{}] [{}]",
                    strategy.name(),
                    strategy.monochrome(),
                    hex_text(&d.word),
                    d.left,
                    d.wave,
                    d.period,
                    d.phase,
                    ints(&d.lines),
                    ints(&d.specks),
                    ints(&d.holes)
                ));
            }
            "encode" => {
                let w = white(&mut Lcg::new(a[1].parse().unwrap()), int(a[2]));
                let data = sleep_image::encode(&w).expect("an image's size");
                let length = sleep_image::length(&data).expect("an encoded image");
                let same = sleep_image::decode(&data).expect("an encoded image") == w;
                self.push(format!("= {} {length} {same}", hex(&data)));
            }
            "decode" => {
                let data = unhex(a[1]);
                let length = sleep_image::length(&data).map_or_else(|e| message(&e), |n| n.to_string());
                let pixels =
                    sleep_image::decode(&data).map_or_else(|e| message(&e), |w| fnv(w.iter().map(|&p| u8::from(p))));
                self.push(format!("= {length} | {pixels}"));
            }
            "rle" => {
                let (width, height) = (a[1].parse::<usize>().unwrap(), a[2].parse::<usize>().unwrap());
                if width == 0 {
                    self.push(format!("= {}", hex(&captcha::run_length(None).expect("the blank image"))));
                    return;
                }
                let mut r = Lcg::new(a[3].parse().unwrap());
                let argb = (0..width * height).map(|_| argb(&mut r, int(a[4]))).collect();
                let mut picture = Picture { width, height, argb };
                let pixels =
                    sleep_image::pixels(&picture).map_or_else(|e| message(&e), |w| fnv(w.iter().map(|&p| u8::from(p))));
                let direct = captcha::run_length(Some(&mut picture)).expect("a picture no larger than 260 by 45");
                self.push(format!("= {} {pixels}", hex(&direct)));
            }
            "list" => {
                let line = match sleepword_list::read("FILE", &unhex(a[1])) {
                    Ok(words) => format!("= {}", words.join(",")),
                    Err(e) => format!("threw {}", e.message),
                };
                self.push(line);
            }
            "settings" => {
                let optional = |v: &Option<String>| v.as_deref().map_or("~".to_string(), hex_text);
                let line = match SleepwordSettings::read(&ConfSettings::empty().r#override(&pairs(&a[1..], true))) {
                    Ok(s) => format!(
                        "= {} {} {} {} {} {} {} {}",
                        s.custom_strategy.as_deref().unwrap_or("~"),
                        s.authentic_strategy.as_deref().unwrap_or("~"),
                        optional(&s.words),
                        s.check_generated,
                        optional(&s.cache),
                        s.cache_variants,
                        s.cache_files,
                        s.interval_ticks
                    ),
                    Err(e) => format!("threw {}", e.message),
                };
                self.push(line);
            }
            "names" => {
                let markers = &MARKERS[a[1].parse::<usize>().unwrap()];
                let line = match captcha::load_prerendered(Self::files(&a[2..]), markers, &NoImage) {
                    Ok(list) => {
                        let list: Vec<Rc<Prerendered>> = list.into_iter().map(Rc::new).collect();
                        format!("= {}", prerendered(&list))
                    }
                    Err(e) => thrown(&e),
                };
                self.push(line);
            }
            "sleep" => match self.sleep_words(a) {
                Ok(words) => {
                    let sleep = Rc::new(Sleep::new(&self.settings, words));
                    self.world.sleep = Some(sleep.clone());
                    self.sleep = Some(sleep);
                    let words = self.words();
                    self.push(format!(
                        "= {} {} {} {} / {}",
                        words.using_prerendered(),
                        words.using_special(),
                        words.checks_generated(),
                        prerendered(words.prerendered_list()),
                        prerendered(words.special())
                    ));
                }
                Err(refusal) => self.push(format!("threw {refusal}")),
            },
            "player" => {
                let k: usize = a[1].parse().unwrap();
                let mut q = Player::new(format!("p{k}"), 500 + k as i64, 18, 14);
                q.index = k as i32;
                q.membership.admitted().expect("a loaded player");
                q.logged_in = true;
                q.group_id = int(a[3]);
                let profile = ClientProfile::of(int(a[2]), LoginLimits::NONE, false).expect("a client's version");
                let family = profile.family;
                q.profile = Rc::new(profile);
                match codecs::framing(family) {
                    Framing::Custom => {}
                    Framing::Isaac => q.out.authentic(Isaac::new(&[k as i32 + 1, 2, 3, 4]), family),
                    framing => q.out.plain(framing, codecs::generator(family, Some(self.world.image.clone()))),
                }
                let w = &mut self.world;
                let p = w.make_player(q);
                w.hold_player(p);
                w.roster.put(&mut w.players, p, k).expect("a free slot");
                self.players[k] = Some(p);
            }
            "fatigue" => self.world.player_mut(self.p(a[1])).fatigue = int(a[2]),
            "tries" => self.world.player_mut(self.p(a[1])).incorrect_sleep_tries = int(a[2]),
            "tutorial" => {
                self.world.player_mut(self.p(a[1])).cache.put("tutorial", CacheValue::Int(int(a[2])));
            }
            "removed" => self.world.player_mut(self.p(a[1])).mob.removed = a[2] == "1",
            "queue" => {
                let k: usize = a[1].parse().unwrap();
                let queued = match a[2] {
                    "none" => None,
                    "empty" => Some(None),
                    "s" => Some(Some(self.words().special()[a[3].parse::<usize>().unwrap()].clone())),
                    _ => Some(Some(self.words().prerendered_list()[a[3].parse::<usize>().unwrap()].clone())),
                };
                let queue =
                    queued.map(|queued| Rc::new(TestQueue { k, queued: RefCell::new(queued), out: self.out.clone() }));
                self.queues[k] = queue.clone();
                let sleep = self.sleep.as_ref().expect("the script's sleep");
                sleep.set_queue(self.p(a[1]), queue.map(|q| q as Rc<dyn Queue>));
            }
            "gen" => {
                let k: usize = a[1].parse().unwrap();
                let p = self.p(a[1]);
                let sleep = self.sleep.clone().expect("the script's sleep");
                let words = sleep.captcha();
                let queued = self.queues[k].as_ref().is_some_and(|q| q.queued.borrow().is_some());
                let from_file = words.using_prerendered() || (queued && words.using_special());
                let custom = self.world.player(p).profile.custom_sleep_captcha;
                let painted = self.captcha && !from_file && (custom || self.settings.authentic_strategy.is_some());
                let line = match words.generate(&mut self.world, p) {
                    Ok(_) if painted => "= painted".to_string(),
                    Ok(bytes) => format!("= {}", hex(&bytes)),
                    // The cache's pictures are painted, and kept on disk, in the Java: its draw is made by then.
                    Err(e)
                        if painted && e.message.as_deref().is_some_and(|m| m.starts_with("SleepwordCache.serve")) =>
                    {
                        "= painted".to_string()
                    }
                    Err(e) => thrown(&e),
                };
                self.push(line);
                self.dump();
            }
            "enter" => {
                let p = self.p(a[1]);
                let r = sleep::enter_sleep(&mut self.world, p);
                self.act(r);
            }
            "bed" => {
                let p = self.p(a[1]);
                let r = sleep::start_sleep_event(&mut self.world, p, a[2] == "1");
                self.act(r);
            }
            "resend" => {
                let p = self.p(a[1]);
                let r = sleep::resend(&mut self.world, p);
                self.act(r);
            }
            "word" => {
                let mut seams = Logged(self.out.clone());
                let mut cx = Cx { packets: &self.packets, seams: &mut seams };
                let p = self.p(a[1]);
                let r = sleep::sleep_word(&mut self.world, p, &text(a[2]), &mut cx);
                self.act(r);
            }
            "right" => {
                // The answer the world takes for the word the player has, as the script's mode writes it.
                let k: usize = a[1].parse().unwrap();
                let p = self.p(a[1]);
                let q = self.world.player(p);
                let queued = self.queues[k].as_ref().and_then(|q| q.queued.borrow().clone());
                let w = match queued {
                    Some(word) => word.correct_word.clone(),
                    None if self.words().using_prerendered() => {
                        let word = self.words().prerendered(q.prerendered_sleepword_index).expect("a drawn index");
                        word.correct_word.clone()
                    }
                    None => q.sleepword.clone().unwrap_or("asleep".to_string()),
                };
                let answer = match int(a[2]) {
                    0 => w,
                    1 => w.to_ascii_uppercase(),
                    2 => format!("  {w} \t"),
                    _ => format!("{w}x"),
                };
                let mut seams = Logged(self.out.clone());
                let mut cx = Cx { packets: &self.packets, seams: &mut seams };
                let r = sleep::sleep_word(&mut self.world, p, &answer, &mut cx);
                self.act(r);
            }
            "wake" => {
                let p = self.p(a[1]);
                let r = sleep::wake_up(&mut self.world, p, a[2] == "1", a[3] == "1");
                self.act(r);
            }
            "logout" => {
                let p = self.p(a[1]);
                let r = sleep::alert_queued_sleepword_cancelled_by_logout(&mut self.world, p);
                self.act(r);
            }
            "tick" => {
                for _ in 0..int(a[1]) {
                    for p in self.players.into_iter().flatten() {
                        self.world.run_player_events(p).expect("the events run");
                    }
                    self.world.events.cleanup();
                    self.world.advance_tick();
                    self.push(format!("tick {}", self.world.tick()));
                    self.dump();
                }
            }
            other => panic!("no operation {other}"),
        }
    }
}

const MARKERS: [&[&str]; 2] = [&["!INCORRECT!", "!SUDDENLY-AWOKE!"], &["!ACCEPTANY!"]];

fn build(a: &[&str], out: &Out) -> Option<Run> {
    let data_root = support::common::data_root()?;
    let loaded = fastrsc_server::boot::load(&data_root, a[1], &pairs(&a[2..], false)).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let mut world = GameWorld::new(
        loaded.config,
        loaded.image,
        Streams::seeded(support::SEED),
        support::CLOCK_ORIGIN,
        duration_tick,
    );
    support::log_to(&mut world, out);
    Some(Run {
        packets: Packets::of(Arc::new(RsaKeys::load(&data_root).expect("the data root's login pair"))),
        data_root,
        world,
        sleep: None,
        captcha: false,
        settings: SleepwordSettings::upstream(),
        players: [None; PLAYERS],
        written: [const { None }; PLAYERS],
        queues: [const { None }; PLAYERS],
        out: out.clone(),
    })
}

fn read(name: &str) -> String {
    let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/sleep")).join(name);
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text
}

fn replay(name: &str, least: usize) {
    let script = read(&format!("{name}.script.gz"));
    let expected = read(&format!("{name}.txt.gz"));
    let out: Out = Rc::new(RefCell::new(Vec::new()));
    let mut run: Option<Run> = None;
    for line in script.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        out.borrow_mut().push(format!("> {line}"));
        let a: Vec<&str> = line.split(' ').collect();
        if a[0] == "world" {
            let Some(built) = build(&a, &out) else { return };
            run = Some(built);
        } else {
            run.as_mut().expect("a world before its operations").exec(&a);
        }
    }
    let lines = out.borrow();
    support::same(name, &expected, &lines);
    println!("{name}: {} lines held to the Java server's", lines.len());
    assert!(lines.len() >= least, "{name}: {} lines, fewer than the {least} its script is meant to give", lines.len());
}

#[test]
fn the_draws_and_the_images_are_the_java_ones() {
    replay("sleep-pure", 10_000);
}

#[test]
fn sleeps_go_as_the_java_sleeps_unpainted() {
    replay("sleep-unpainted", 10_000);
}

#[test]
fn sleeps_go_as_the_java_sleeps_with_prerendered_and_queued_words() {
    replay("sleep-prerendered", 10_000);
}

#[test]
fn generated_words_are_drawn_as_the_java_ones() {
    replay("sleep-generated", 2_000);
}

/// The Java-made files of `tests/vectors/sleep-pictures` and what the Java reads of each
/// (`SleepPictureVectors.java`): the name, the size, the pixels' CRC-32, the two run-length images.
fn pictures() -> Vec<(String, Vec<u8>, [String; 3])> {
    let vectors = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("vectors");
    let text = std::fs::read_to_string(vectors.join("sleep-pictures.txt")).expect("the pictures' vector");
    let lines: Vec<&str> = text.lines().collect();
    lines
        .chunks(3)
        .map(|l| {
            let name = l[0].split(' ').next().unwrap().to_string();
            let file = std::fs::read(vectors.join("sleep-pictures").join(format!("{name}.png"))).expect("the picture");
            (name, file, [l[0].to_string(), l[1].to_string(), l[2].to_string()])
        })
        .collect()
}

#[test]
fn pictures_read_as_the_jdk_reads_them() {
    use fastrsc_server::player::png::PngReader;
    let pictures = pictures();
    assert_eq!(9, pictures.len());
    for (name, file, java) in pictures {
        let mut picture = PngReader.read(&file).expect("a kind that is read").expect("a picture");
        let mut crc = flate2::Crc::new();
        for pixel in &picture.argb {
            crc.update(&pixel.to_be_bytes());
        }
        assert_eq!(java[0], format!("{name} {} {} {:x}", picture.width, picture.height, crc.sum()));
        assert_eq!(java[2], format!("kept {}", hex(&sleep_image::run_length(&picture).unwrap())), "{name}");
        assert_eq!(
            java[1],
            format!("prerendered {}", hex(&captcha::run_length(Some(&mut picture)).unwrap())),
            "{name}"
        );
    }
    assert_eq!(Ok(None), PngReader.read(b"no picture"));
    assert_eq!(Ok(None), PngReader.read(&[137, 80, 78, 71, 13, 10, 26, 10, 0, 0]));
    assert!(PngReader.read(b"GIF89a").is_err());
}

#[test]
fn a_kept_word_is_sent_from_disk_and_none_is_painted() {
    use fastrsc_server::player::png::PngReader;
    use fastrsc_server::player::sleepword_cache::SleepwordCache;
    use fastrsc_server::player::sleepword_strategies::LetteringDrawing;
    let pictures = pictures();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sleepword-cache");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("plain")).unwrap();
    std::fs::create_dir_all(dir.join(".partial")).unwrap();
    for (k, picture) in pictures.iter().enumerate().take(2) {
        std::fs::write(dir.join("plain").join(format!("sleep_abc_{k}.png")), &picture.1).unwrap();
    }
    std::fs::write(dir.join("plain").join("sleep_abd_0.png"), &pictures[0].1).unwrap();
    std::fs::write(dir.join("plain").join("sleep_abd_7.png"), &pictures[0].1).unwrap();
    std::fs::write(dir.join("plain").join("other.txt"), b"").unwrap();
    let (cache, found) = SleepwordCache::open(&dir, 2, 100, Box::new(PngReader)).unwrap();
    assert_eq!(
        format!("sleepword cache {}: 3 pictures of 5 files, up to 2 a word and 100 files", dir.display()),
        found
    );
    assert!(cache.full("plain", "abc"));
    assert!(!cache.full("plain", "abd"));
    assert!(!cache.full("noisy", "abc"));
    let drawn = Drawn::Lettering(LetteringDrawing {
        word: "ABC".to_string(),
        left: 0,
        letters: Vec::new(),
        wave: 0,
        period: 1,
        phase: 0,
        lines: Vec::new(),
        specks: Vec::new(),
        holes: Vec::new(),
    });
    let serve = |word: &str, custom: bool| {
        let mut streams = Streams::seeded(1);
        let rng = streams.stream("sleepword", 5);
        let sent = cache.serve("plain", word, &drawn, &mut streams, rng, custom, &Painted).map(|b| b.join());
        (sent, streams.next_int_below(rng, 1000).unwrap())
    };
    let (custom, after) = serve("abc", true);
    let custom = custom.unwrap();
    let k = pictures.iter().position(|p| p.1 == custom).expect("one of the word's files");
    assert!(k < 2);
    let (authentic, after_authentic) = serve("abc", false);
    assert_eq!(pictures[k].2[2], format!("kept {}", hex(&authentic.unwrap())));
    // The variant's draw is made for a word that is not kept too.
    let (unkept, after_unkept) = serve("abd", true);
    assert!(unkept.is_err());
    assert_eq!((after, after), (after_authentic, after_unkept));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_world_boots_unless_a_word_would_be_painted_as_this_server_does_not() {
    let out = Out::default();
    let Some(world) = support::world("rsccabbage.conf", &out) else {
        return;
    };
    let data_root = support::common::data_root().unwrap();
    let upstream = SleepwordSettings::upstream();
    let mut log = |_: String| {};
    assert!(captcha::sleep_words(&world, &data_root, &upstream, &mut log).is_ok());
    let plain = SleepwordSettings { custom_strategy: Some("plain".to_string()), ..SleepwordSettings::upstream() };
    let refused = captcha::sleep_words(&world, &data_root, &plain, &mut log).err().expect("a refusal");
    assert!(refused.message.starts_with("this server paints no plain sleep word's picture"), "{}", refused.message);
    // A data root whose fonts are not all the one the glyphs were baked from.
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sleep-fonts");
    let _ = std::fs::remove_dir_all(&root);
    let fonts = root.join("conf").join("server").join("fonts");
    std::fs::create_dir_all(&fonts).unwrap();
    let font = std::fs::read(data_root.join("conf/server/fonts/runescape_uf.ttf")).unwrap();
    std::fs::write(fonts.join("runescape_uf.ttf"), &font).unwrap();
    assert!(captcha::sleep_words(&world, &root, &upstream, &mut log).is_ok());
    let mut other = font.clone();
    other[100] ^= 1;
    std::fs::write(fonts.join("second.ttf"), &other).unwrap();
    let refused = captcha::sleep_words(&world, &root, &upstream, &mut log).err().expect("a refusal");
    assert!(
        refused.message.contains("second.ttf: this server paints sleep words in the RuneScape UF font alone"),
        "{}",
        refused.message
    );
    std::fs::remove_dir_all(&root).unwrap();
}

/// `SleepPaintVectors.paint`'s draws of `word` from `r`, both fonts at `size` where there is one, painted: the custom
/// client's PNG and an authentic client's run-length image.
fn paint(painter: &AwtPainter, word: &str, r: &mut Lcg, size: Option<i32>) -> (Vec<u8>, Vec<u8>) {
    let sizes = [25 + r.next_int_bound(11), 25 + r.next_int_bound(11)];
    let sizes = size.map_or(sizes, |s| [s, s]);
    let mut drawing =
        Drawing { word: word.to_string(), colour: Vec::new(), font: Vec::new(), baseline: Vec::new(), gap: Vec::new() };
    for _ in word.encode_utf16() {
        drawing.colour.push(r.next_int_bound(7));
        drawing.font.push(r.next_int_bound(2));
        drawing.baseline.push(25 + r.next_int_bound(11));
        drawing.gap.push(5 + r.next_int_bound(6));
    }
    let drawn = Drawn::Colourful { sizes: Rc::new(sizes.to_vec()), drawing };
    (painter.paint(&drawn, true).unwrap(), painter.paint(&drawn, false).unwrap())
}

fn crc(b: &[u8]) -> String {
    format!("{:08x}", fastrsc_java::zip::crc32(0, b))
}

#[test]
fn a_generated_words_picture_is_painted_as_the_java_paints_it() {
    let painter = AwtPainter::new();
    let text = read("sleep-paint.txt.gz");
    let (mut words, mut pictures) = (Vec::new(), 0);
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "word" => {
                let index: i64 = f[1].parse().unwrap();
                words.push(f[2].to_string());
                let (png, rle): (Vec<&str>, Vec<&str>) = (f[3].split(',').collect(), f[4].split(',').collect());
                for seed in 1..=3i64 {
                    let (p, r) = paint(&painter, f[2], &mut Lcg::new(seed * 1_000_003 + index), None);
                    let k = seed as usize - 1;
                    assert_eq!((crc(&p).as_str(), crc(&r).as_str()), (png[k], rle[k]), "{} seed {seed}", f[2]);
                    pictures += 2;
                }
            }
            "glyphs" => {
                let text = text_of(&unhex(f[2]));
                let (p, r) = paint(&painter, &text, &mut Lcg::new(1), Some(int(f[1])));
                assert_eq!((crc(&p).as_str(), crc(&r).as_str()), (f[3], f[4]), "{text:?} at {}", f[1]);
                pictures += 2;
            }
            "full" => {
                let index: usize = f[1].parse().unwrap();
                let (p, r) = paint(&painter, &words[index], &mut Lcg::new(1_000_003 + index as i64), None);
                assert_eq!((hex(&p), hex(&r)), (f[3].to_string(), f[4].to_string()), "{}", words[index]);
            }
            other => panic!("a line of kind {other}"),
        }
    }
    assert_eq!(words.len(), 6562);
    assert_eq!(words[2159], "excepting");
    assert_eq!(pictures, 6562 * 3 * 2 + 11 * 12 * 2);
}

fn text_of(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

/// Content's world, which writes each player taken back.
struct TakenBack(Rc<RefCell<Vec<PlayerId>>>);

impl fastrsc_server::content::Content for TakenBack {
    fn dispatch(&self, _world: &mut GameWorld, _trigger: &fastrsc_server::content::Trigger<'_>) -> Result<bool, Fault> {
        Ok(false)
    }

    fn taken_back(&self, player: PlayerId) {
        self.0.borrow_mut().push(player);
    }
}

/// A player's queue goes with the player: the tick's end that takes the player back forgets it, and names the
/// player to the content and to the server.
#[test]
fn a_players_queue_goes_with_the_player() {
    let out = Out::default();
    let Some(mut world) = support::world("uranium.conf", &out) else { return };
    let settings = SleepwordSettings::read(&ConfSettings::empty()).expect("the default settings");
    let words = UnpaintedSleepWords::new(vec!["alpha".to_string()], 1, settings.clone()).expect("the words");
    let sleep = Rc::new(Sleep::new(&settings, Box::new(words)));
    world.sleep = Some(sleep.clone());
    let taken = Rc::new(RefCell::new(Vec::new()));
    world.content = Rc::new(TakenBack(taken.clone()));
    let kept = world.make_player(Player::new("kept".to_string(), 1000, 18, 14));
    let gone = world.make_player(Player::new("gone".to_string(), 1001, 18, 14));
    for p in [kept, gone] {
        world.hold_player(p);
        let queue = TestQueue { k: 0, queued: RefCell::new(None), out: out.clone() };
        sleep.set_queue(p, Some(Rc::new(queue)));
    }
    world.release_player(gone);
    world.sweep();
    assert!(sleep.queue(kept).is_some());
    assert!(sleep.queue(gone).is_none());
    assert_eq!(*taken.borrow(), vec![gone]);
    assert_eq!(world.taken_back, vec![gone]);
}
