//! The window's state and what it shows: the tunnel's state applied, the realms' tabs, the
//! characters' table and its selection, the worlds, the clients and Custom's details, the status line and its bar, the
//! account menu, the settings, Set all's question, Restart to update, and the tray.

use crate::bar;
use crate::tunnel::State;
use crate::{
    BarState, Choice, ConfirmWindow, Detail, MainWindow, PortRow, Row, SettingsWindow, Shared, SplashWindow, Theme, Tray,
};
use fastrsc_cli::characters::{self, Characters};
use fastrsc_cli::places::Places;
use fastrsc_cli::props::Props;
use fastrsc_cli::release::Release;
use fastrsc_cli::sync::Locked;
use fastrsc_cli::token::MachineToken;
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const SIGNED_IN: &str = "Signed in.";
/// The Client list's last entry: a client of the user's own, which the launcher does not start.
pub const CUSTOM: &str = "custom";
/// How long a Copy button says Copied.
pub const COPIED: Duration = Duration::from_millis(1000);

/// A bar's motion and the timer that draws it while anything moves.
pub struct Drawn {
    pub motion: bar::Motion,
    pub timer: Timer,
    pub set: Rc<dyn Fn(BarState)>,
}

/// `d` drawn each frame until it is still.
pub fn wake(d: &Rc<RefCell<Drawn>>) {
    if d.borrow().timer.running() {
        return;
    }
    let draw = |d: &Rc<RefCell<Drawn>>| -> bool {
        let mut d = d.borrow_mut();
        let now = bar::now();
        let b = BarState {
            shown: d.motion.shown(now),
            moving: d.motion.moving(now),
            fill: d.motion.fill(now) as f32,
            pass: d.motion.pass(now) as f32,
        };
        (d.set)(b);
        d.motion.still(now)
    };
    if draw(d) {
        return;
    }
    let weak = Rc::downgrade(d);
    d.borrow().timer.start(TimerMode::Repeated, Duration::from_millis(16), move || crate::guard(|| {
        if let Some(d) = weak.upgrade() {
            if draw(&d) {
                d.borrow().timer.stop();
            }
        }
    }));
}

pub struct App {
    pub main: MainWindow,
    pub splash: Option<SplashWindow>,
    pub splash_bar: Rc<RefCell<Drawn>>,
    pub settings_window: Option<SettingsWindow>,
    pub confirm: Option<ConfirmWindow>,
    pub o: Rc<crate::options::Options>,
    pub places: Places,
    pub characters: Characters,
    pub token: Arc<MachineToken>,
    pub settings: Props,
    /// The state the window shows now; None before the first.
    pub applied: Option<State>,
    pub state: State,
    pub release: Option<Release>,
    /// What the status line said before an install began, said again once it ends.
    pub before: Option<String>,
    /// The Client list: each client's id and name, Custom last.
    pub offered: Vec<(String, String)>,
    pub realm: Option<String>,
    pub names: Vec<String>,
    pub worlds: Vec<String>,
    pub online: Vec<Option<i32>>,
    pub selected: Vec<bool>,
    /// The row whose details show and which Play starts; -1 for none.
    pub lead: i32,
    pub anchor: i32,
    /// The first row is selected only for want of the remembered character (the search hides it, or it is gone): the
    /// remembered one is selected again once it shows.
    pub first_row_stands_in: bool,
    pub choices: Vec<Choice>,
    pub search: String,
    pub status: String,
    /// What the status line says of the tunnel's last end; None while it runs.
    pub cli_failure: Option<String>,
    /// Restart to update is under way.
    pub restarting: bool,
    pub bar: Rc<RefCell<Drawn>>,
    pub started: Instant,
    /// The main window is ready: shown, or in the tray.
    pub shown_main: bool,
    /// Started in the tray (`--hidden`, or macOS's login item), and not shown since: the splash and the window stay
    /// unseen.
    pub hidden: Cell<bool>,
    /// How long a start in the tray that failed waits before it tries again.
    pub retry_in: Cell<Duration>,
    pub login: crate::login::Item,
    pub shots_taken: Vec<&'static str>,
    /// The start's last state whose website read failed: a Retry waits for a later one.
    pub failed_start: i64,
    pub tray: Option<Tray>,
    /// The realms whose characters' folders are watched.
    pub watched: Arc<Mutex<Vec<String>>>,
    pub timers: Vec<Timer>,
    /// The bot engine running on this machine, and its bots; None while none answers.
    pub engine: Option<(fastrsc_cli::running::Running, crate::bots::Listing)>,
    /// The launcher is starting the engine, or restarting it.
    pub engine_starting: bool,
    /// The scripts the picker offers.
    pub scripts: Vec<String>,
    /// The character and its bot's script the picker was last set for.
    pub script_for: Option<(String, Option<String>)>,
}

pub fn cap(k: &str) -> String {
    let mut c = k.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// `n` with its thousands grouped by commas, as Java's `%,d` in the root locale.
pub fn grouped(n: i64) -> String {
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{}", out) } else { out }
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// The first of --ov-mono's faces this system has.
pub fn mono_family() -> String {
    const MONO: [&str; 7] =
        ["SF Mono", "Menlo", "Cascadia Mono", "Consolas", "Noto Sans Mono", "DejaVu Sans Mono", "Liberation Mono"];
    if cfg!(target_os = "macos") {
        return "Menlo".into();
    }
    if cfg!(windows) {
        let fonts =
            std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts");
        return if fonts.join("CascadiaMono.ttf").is_file() { "Cascadia Mono" } else { "Consolas" }.into();
    }
    let listed = std::process::Command::new("fc-list")
        .args([":", "family"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let families: Vec<&str> = listed.lines().flat_map(|l| l.split(',')).map(str::trim).collect();
    MONO.iter().find(|m| families.iter().any(|f| f.eq_ignore_ascii_case(m))).unwrap_or(&"DejaVu Sans Mono").to_string()
}

/// The choices of `realm`: `Default (n)`, n the world it picks now, then each world, its population.
pub fn choices(d: &fastrsc_cli::tunnel::directory::Directory, realm: &str) -> Vec<Choice> {
    let mut out = Vec::new();
    let def = d.default_world(realm);
    out.push(Choice {
        value: characters::DEFAULT.into(),
        shown: format!("Default ({})", def.map(|w| w.world.to_string()).unwrap_or_else(|| "—".into())).into(),
    });
    for w in d.worlds(realm) {
        let pop = if !w.live {
            "offline".into()
        } else if w.full {
            "Full".into()
        } else {
            grouped(w.players as i64)
        };
        out.push(Choice { value: w.world.to_string().into(), shown: format!("{}    {}", w.world, pop).into() });
    }
    out
}

/// Set all's question: how many characters, and the world as the list names it.
pub fn set_all_question(count: usize, c: &Choice) -> String {
    let world = if c.value == characters::DEFAULT { c.shown.to_string() } else { format!("World {}", c.value) };
    let who = if count == 1 { "the 1 character".to_string() } else { format!("all {} characters", grouped(count as i64)) };
    format!("Set the world of {} shown to {}?", who, world)
}

/// A value shown in full, or, past `max` characters, its ends.
pub fn shortened(v: &str, max: usize) -> String {
    let c: Vec<char> = v.chars().collect();
    if c.len() <= max {
        return v.to_string();
    }
    let h = max / 2 - 1;
    c[..h].iter().collect::<String>() + "…" + &c[c.len() - h..].iter().collect::<String>()
}

/// Whether `v` is a port the settings take: a number from 1 to 65535, of at most 5 digits.
pub fn port_ok(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 5
        && v.chars().all(|c| c.is_ascii_digit())
        && (1..=65535).contains(&v.parse::<u32>().unwrap_or(0))
}

impl App {
    pub fn new(o: crate::options::Options, places: Places, token: Arc<MachineToken>) -> Shared {
        let settings = fastrsc_cli::headless::settings(&places);
        let main = MainWindow::new().expect("the window");
        let splash = SplashWindow::new().expect("the splash");
        let link = o.site.trim_end_matches('/').to_string() + "/link";
        main.set_link_text(link.split("://").nth(1).unwrap_or(&link).into());
        let mw = main.as_weak();
        let bar = Rc::new(RefCell::new(Drawn {
            motion: bar::Motion::hidden(bar::now()),
            timer: Timer::default(),
            set: Rc::new(move |b| {
                if let Some(m) = mw.upgrade() {
                    m.set_bar(b);
                }
            }),
        }));
        let sw = splash.as_weak();
        let splash_bar = Rc::new(RefCell::new(Drawn {
            motion: bar::Motion::new(0.0, bar::now(), bar::now()),
            timer: Timer::default(),
            set: Rc::new(move |b| {
                if let Some(s) = sw.upgrade() {
                    s.set_bar(b);
                }
            }),
        }));
        let realm = settings.get("realm").map(str::to_lowercase);
        let hidden = o.hidden;
        Rc::new(RefCell::new(App {
            main,
            splash: Some(splash),
            splash_bar,
            settings_window: None,
            confirm: None,
            o: Rc::new(o),
            characters: Characters::new(&places.folders),
            places,
            token,
            settings,
            applied: None,
            state: State::none(),
            release: None,
            before: None,
            offered: Vec::new(),
            realm,
            names: Vec::new(),
            worlds: Vec::new(),
            online: Vec::new(),
            selected: Vec::new(),
            lead: -1,
            anchor: -1,
            first_row_stands_in: true,
            choices: Vec::new(),
            search: String::new(),
            status: " ".into(),
            cli_failure: None,
            restarting: false,
            bar,
            started: Instant::now(),
            shown_main: false,
            hidden: Cell::new(hidden),
            retry_in: Cell::new(crate::start::RETRY_FIRST),
            login: crate::login::Item::current(),
            shots_taken: Vec::new(),
            failed_start: -1,
            tray: None,
            watched: Arc::new(Mutex::new(Vec::new())),
            timers: Vec::new(),
            engine: None,
            engine_starting: false,
            scripts: Vec::new(),
            script_for: None,
        }))
    }

    pub fn say(&mut self, text: &str) {
        self.status = text.into();
        self.main.set_status(text.into());
        self.main.set_status_danger(false);
    }

    /// `say`, of something that went wrong: in the site's error colour.
    pub fn fail(&mut self, text: &str) {
        self.status = text.into();
        self.main.set_status(text.into());
        self.main.set_status_danger(true);
    }

    /// The status line emptied if it says `text`.
    pub fn clear(&mut self, text: Option<&str>) {
        if let Some(t) = text {
            if self.status == t {
                self.say(" ");
            }
        }
    }

    pub fn save_settings(&self) {
        let f = self.places.settings_file();
        let _ = std::fs::create_dir_all(&self.places.config);
        let text = self.settings.store(
            "fastrsc launcher: the last choices and the realms' ports",
            &fastrsc_cli::props::java_date_now(),
            fastrsc_cli::EOL,
        );
        let _ = fastrsc_cli::files::replace(&f, text.as_bytes(), ".settings", false);
    }

    pub fn keep(&mut self, key: &str, value: &str) {
        if self.settings.get(key) != Some(value) {
            self.settings.set(key, value);
            self.save_settings();
        }
    }

    pub fn attached(&self) -> bool {
        crate::tunnel().is_some_and(|t| t.attached())
    }

    /// The tunnel's state shown: its sign-in (the code, or what failed), the website's failures said until it is read
    /// again, Restart to update while no game is connected, and the directory.
    pub fn apply(&mut self, s: State) {
        let was = self.applied.clone().unwrap_or_else(State::none);
        let first = self.applied.is_none();
        self.applied = Some(s.clone());
        self.state = s.clone();
        if let Some(f) = self.cli_failure.take() {
            self.clear(Some(&f));
        }
        if !s.signed_in {
            if s.code.is_some() && s.code != was.code {
                self.main.set_code(s.code.clone().unwrap_or_default().into());
                self.main.set_code_shown(true);
                self.clear(was.sign_in_failure.as_deref());
            }
            if s.sign_in_failure.is_some() && s.sign_in_failure != was.sign_in_failure {
                if s.code.is_none() {
                    self.main.set_code_shown(false);
                }
                self.fail(s.sign_in_failure.as_deref().unwrap_or(""));
            }
        }
        if s.signed_in && !was.signed_in && !first {
            self.say(SIGNED_IN);
        } else if !s.signed_in && was.signed_in {
            self.clear(Some(SIGNED_IN));
            self.main.set_code_shown(s.code.is_some());
        }
        if s.site_failure.is_some() && s.site_failure != was.site_failure {
            self.fail(s.site_failure.as_deref().unwrap_or(""));
        } else if s.site_failure.is_none() {
            self.clear(was.site_failure.as_deref());
        }
        if !self.restarting {
            let attached = self.attached();
            self.main.set_update_enabled(attached || s.games == 0);
        }
        *self.watched.locked() = s.realm_keys();
        self.show_directory();
    }

    /// The realms' tabs, the realm's characters and the clients, from the website's last word and the files.
    pub fn show_directory(&mut self) {
        let d = self.state.directory.clone();
        self.main.set_signed_in(self.state.signed_in);
        if self.state.signed_in {
            self.main.set_account(d.me.as_ref().map(|m| m.user.clone()).unwrap_or_else(|| "Signed in".into()).into());
        }
        let keys = self.state.realm_keys();
        if !keys.is_empty() && !self.realm.as_ref().is_some_and(|r| keys.contains(r)) {
            let kept = self.settings.get("realm").map(str::to_lowercase);
            self.realm = Some(kept.filter(|k| keys.contains(k)).unwrap_or_else(|| keys[0].clone()));
        }
        let labels: Vec<SharedString> = keys.iter().map(|k| cap(k).into()).collect();
        if self.main.get_realms().iter().collect::<Vec<_>>() != labels {
            self.main.set_realms(model(labels));
        }
        self.main.set_realm(
            self.realm.as_ref().and_then(|r| keys.iter().position(|k| k == r)).map(|i| i as i32).unwrap_or(-1),
        );
        self.show_clients();
        self.show_rows();
    }

    /// The manifest's clients the realm takes: one whose realms are none, every realm; one that names `authentic`, a
    /// realm whose worlds take the authentic clients. Then Bots, where the release has the bot engine for this system,
    /// and Custom.
    pub fn show_clients(&mut self) {
        let authentic =
            self.state.directory.realms.iter().any(|r| Some(r.key.to_lowercase()) == self.realm && r.authentic);
        let mut offered = Vec::new();
        if let Some(r) = &self.release {
            for c in &r.clients {
                if c.realms.is_empty() || authentic && c.realms.iter().any(|x| x == "authentic") {
                    offered.push((c.id.clone(), c.name.clone()));
                }
            }
        }
        if crate::bots::offered(self.release.as_ref(), &self.places.os, &self.places.arch) {
            offered.push((crate::bots::ID.into(), "Bots".into()));
        }
        offered.push((CUSTOM.into(), "Custom".into()));
        if offered != self.offered {
            self.offered = offered;
            let choices: Vec<Choice> =
                self.offered.iter().map(|(id, n)| Choice { value: id.into(), shown: n.into() }).collect();
            self.main.set_clients(model(choices));
        }
        let kept = self.realm.as_ref().and_then(|r| self.settings.get(&format!("client.{}", r)).map(str::to_string));
        let i = kept.and_then(|k| self.offered.iter().position(|c| c.0.eq_ignore_ascii_case(&k))).unwrap_or(0);
        self.main.set_client_current(i as i32);
        self.show_custom();
    }

    pub fn client(&self) -> Option<(String, String)> {
        self.offered.get(self.main.get_client_current().max(0) as usize).cloned()
    }

    /// Custom's details, with Custom the client: the realm's port, the selected character, the token, the launcher's
    /// key. Play starts nothing then, and Folder opens `~/FastRSC`.
    pub fn show_custom(&mut self) {
        let on = self.client().is_some_and(|c| c.0 == CUSTOM);
        self.main.set_custom(on);
        if on {
            let rows: Vec<Detail> = (0..6)
                .map(|i| {
                    let (name, max) = DETAILS[i];
                    let full = self.detail(i as i32);
                    let shown = if i == 1 && full == "0" { "—".to_string() } else { shortened(&full, max) };
                    let cols = match i {
                        0 | 4 => shown.chars().count(),
                        1 => 5,
                        2 => NAME_MAX,
                        3 => fastrsc_cli::token::LENGTH,
                        _ => max - 1,
                    };
                    Detail {
                        name: name.into(),
                        masked: "•".repeat(cols).into(),
                        shown: shown.into(),
                        secret: i == 3,
                        cols: cols as i32,
                    }
                })
                .collect();
            self.main.set_details(model(rows));
        }
        self.show_bots();
    }

    /// Custom's value `i` whole, as Copy copies it.
    pub fn detail(&self, i: i32) -> String {
        let keys = fastrsc_cli::tunnel::launcher_keys();
        match i {
            0 => "127.0.0.1".into(),
            1 => self.realm.as_ref().map(|r| self.state.port(r).to_string()).unwrap_or_else(|| "0".into()),
            2 => if self.lead >= 0 { self.names.get(self.lead as usize).cloned().unwrap_or_default() } else { String::new() },
            3 => self.token.token(),
            4 => keys.exponent.to_string(),
            _ => keys.modulus.to_string(),
        }
    }

    /// The table's rows: the realm's characters whose name holds the search, any case; the selection kept by name.
    pub fn show_rows(&mut self) {
        let d = self.state.directory.clone();
        let chosen = !self.first_row_stands_in && self.lead >= 0;
        let lead_name = if chosen {
            self.names.get(self.lead as usize).cloned()
        } else {
            self.settings.get("character").map(str::to_string)
        };
        let picked: Vec<String> = if chosen {
            self.names.iter().zip(&self.selected).filter(|(_, s)| **s).map(|(n, _)| n.clone()).collect()
        } else {
            Vec::new()
        };
        let q = self.search.trim().to_lowercase();
        self.names.clear();
        self.worlds.clear();
        self.online.clear();
        if let Some(r) = self.realm.clone() {
            for n in d.character_names(Some(&r)) {
                if !n.to_lowercase().contains(&q) {
                    continue;
                }
                self.worlds.push(self.characters.world(&n, &r).unwrap_or_else(|_| characters::DEFAULT.into()));
                self.online.push(d.online(&n, &r));
                self.names.push(n);
            }
        }
        self.selected = self.names.iter().map(|n| picked.iter().any(|p| p.eq_ignore_ascii_case(n))).collect();
        let at = lead_name.and_then(|l| self.names.iter().position(|n| n.eq_ignore_ascii_case(&l)));
        self.lead = -1;
        if let Some(a) = at {
            self.selected[a] = true;
            self.lead = a as i32;
            self.first_row_stands_in = false;
        } else if let Some(a) = self.selected.iter().position(|s| *s) {
            self.lead = a as i32;
            self.first_row_stands_in = false;
        } else if !self.names.is_empty() {
            self.selected[0] = true;
            self.lead = 0;
            self.first_row_stands_in = true;
        }
        self.anchor = self.lead;
        self.choices = self.realm.as_ref().map(|r| choices(&d, r)).unwrap_or_default();
        let was = self.main.get_world_choices();
        let was_value = was.row_data(self.main.get_world_current().max(0) as usize).map(|c| c.value.to_string());
        if was.iter().collect::<Vec<_>>() != self.choices {
            self.main.set_world_choices(model(self.choices.clone()));
        }
        let keep = was_value.and_then(|v| self.choices.iter().position(|c| c.value == v)).unwrap_or(0);
        self.main.set_world_current(keep as i32);
        self.push_rows();
        self.show_custom();
    }

    fn shown_world(&self, w: &str) -> String {
        self.choices.iter().find(|c| c.value == w).map(|c| c.shown.to_string()).unwrap_or_else(|| w.to_string())
    }

    pub fn push_rows(&mut self) {
        let rows: Vec<Row> = (0..self.names.len())
            .map(|i| Row {
                name: self.names[i].clone().into(),
                world: self.shown_world(&self.worlds[i]).into(),
                online: self.online[i].map(|w| format!("world {}", w)).unwrap_or_else(|| "—".into()).into(),
                offline: self.online[i].is_none(),
                selected: self.selected[i],
            })
            .collect();
        let was = self.main.get_rows();
        if was.row_count() != rows.len() || was.iter().zip(&rows).any(|(a, b)| &a != b) {
            self.main.set_rows(model(rows));
        }
        self.main.set_lead(self.lead);
    }

    fn selection_changed(&mut self) {
        self.first_row_stands_in = false;
        if self.lead >= 0 {
            if let Some(n) = self.names.get(self.lead as usize).cloned() {
                self.keep("character", &n);
            }
        }
        self.push_rows();
        self.show_custom();
    }

    /// A row pressed: alone, with Ctrl (`toggle`) added or taken away, with Shift (`extend`) the rows from the anchor.
    pub fn press(&mut self, i: i32, toggle: bool, extend: bool) {
        let n = self.names.len() as i32;
        if i < 0 || i >= n {
            return;
        }
        if extend && self.anchor >= 0 {
            let (a, b) = (self.anchor.min(i), self.anchor.max(i));
            if !toggle {
                self.selected.iter_mut().for_each(|s| *s = false);
            }
            for k in a..=b {
                self.selected[k as usize] = true;
            }
        } else if toggle {
            self.selected[i as usize] = !self.selected[i as usize];
            self.anchor = i;
        } else {
            self.selected.iter_mut().for_each(|s| *s = false);
            self.selected[i as usize] = true;
            self.anchor = i;
        }
        self.lead = if self.selected[i as usize] { i } else { self.selected.iter().position(|s| *s).map(|p| p as i32).unwrap_or(-1) };
        self.selection_changed();
    }

    pub fn select_all(&mut self) {
        self.selected.iter_mut().for_each(|s| *s = true);
        if self.lead < 0 && !self.names.is_empty() {
            self.lead = 0;
        }
        self.selection_changed();
    }

    /// The selected characters' names, one a line, in the table's order.
    pub fn selected_names(&self) -> String {
        self.names.iter().zip(&self.selected).filter(|(_, s)| **s).map(|(n, _)| n.as_str()).collect::<Vec<_>>().join("\n")
    }

    /// `world` written to each of `rows`' files, every one tried; the ones that failed said.
    pub fn set_worlds(&mut self, rows: &[usize], value: &str) {
        let Some(r) = self.realm.clone() else { return };
        let mut failed = Vec::new();
        for &i in rows {
            if let Some(n) = self.names.get(i).cloned() {
                self.worlds[i] = value.into();
                if let Err(e) = self.characters.write(&n, &r, value) {
                    failed.push(format!("{}'s world could not be written: {}", n, e));
                }
            }
        }
        if !failed.is_empty() {
            self.fail(&failed.join("; "));
        }
        self.push_rows();
    }

    /// An install's progress on the status line and its bar: the line says what installs while it does, then what it
    /// said before; the bar measures it and goes idle.
    pub fn install_event(&mut self, e: crate::clients::Event) {
        use crate::clients::Event;
        let now = bar::now();
        match e {
            Event::Began(text) => {
                self.before = Some(self.status.clone());
                self.say(&text);
                self.bar.borrow_mut().motion.task(now);
            }
            Event::At(f) => self.bar.borrow_mut().motion.measured(f),
            Event::Ended => {
                self.bar.borrow_mut().motion.idle(now);
                if let Some(b) = self.before.take() {
                    let danger = self.main.get_status_danger();
                    self.status = b.clone();
                    self.main.set_status(b.into());
                    self.main.set_status_danger(danger);
                }
            }
        }
        wake(&self.bar);
    }

    pub fn chosen_world(&self) -> Option<Choice> {
        self.choices.get(self.main.get_world_current().max(0) as usize).cloned()
    }

    pub fn selected_rows(&self) -> Vec<usize> {
        self.selected.iter().enumerate().filter(|(_, s)| **s).map(|(i, _)| i).collect()
    }
}

/// The longest character name a client logs in with.
pub const NAME_MAX: usize = 12;

/// Custom's details, two to a row, and the longest each shows whole.
pub const DETAILS: [(&str, usize); 6] =
    [("Host", 40), ("Port", 40), ("Username", 40), ("Password", 40), ("RSA exponent", 40), ("RSA modulus", 22)];

/// The window's callbacks wired to the state.
pub fn wire(app: &Shared) {
    let main = app.borrow().main.clone_strong();
    let w = Rc::downgrade(app);
    let with = Rc::new(move |f: &dyn Fn(&Shared)| {
        if let Some(a) = w.upgrade() {
            f(&a);
        }
    });
    macro_rules! on {
        ($set:ident, |$app:ident $(, $arg:ident)*| $body:expr) => {{
            let with = with.clone();
            main.$set(move |$($arg),*| crate::guard(|| with(&|$app: &Shared| $body)));
        }};
    }
    on!(on_realm_chosen, |app, i| {
        let mut a = app.borrow_mut();
        let keys = a.state.realm_keys();
        if let Some(k) = keys.get(i as usize).cloned() {
            a.realm = Some(k.clone());
            a.keep("realm", &k);
            a.show_directory();
        }
    });
    on!(on_search_edited, |app, t| {
        let mut a = app.borrow_mut();
        a.search = t.to_string();
        a.show_directory();
    });
    on!(on_row_pressed, |app, i, toggle, extend| app.borrow_mut().press(i, toggle, extend));
    on!(on_row_moved, |app, delta, extend| {
        let mut a = app.borrow_mut();
        let n = a.names.len() as i32;
        if n > 0 {
            let to = (a.lead.max(0) + delta).clamp(0, n - 1);
            a.press(to, false, extend);
        }
    });
    on!(on_select_all_rows, |app| app.borrow_mut().select_all());
    {
        let w = Rc::downgrade(app);
        main.on_names(move || crate::guard(|| w.upgrade().map(|a| a.borrow().selected_names().into()).unwrap_or_default()));
    }
    {
        let w = Rc::downgrade(app);
        main.on_detail(move |i| crate::guard(|| w.upgrade().map(|a| a.borrow().detail(i).into()).unwrap_or_default()));
    }
    on!(on_world_chosen, |app, row, choice| {
        let mut a = app.borrow_mut();
        if let Some(c) = a.choices.get(choice as usize).map(|c| c.value.to_string()) {
            a.set_worlds(&[row as usize], &c);
        }
    });
    on!(on_set_selected, |app| {
        let mut a = app.borrow_mut();
        let rows = a.selected_rows();
        if let Some(v) = a.chosen_world() {
            a.set_worlds(&rows, &v.value);
        }
    });
    on!(on_set_all, |app| confirm_set_all(app));
    on!(on_play, |app| crate::start::play(app));
    on!(on_folder, |app| crate::start::folder(app));
    on!(on_client_chosen, |app, i| {
        let mut a = app.borrow_mut();
        if let (Some(r), Some(c)) = (a.realm.clone(), a.offered.get(i as usize).cloned()) {
            a.keep(&format!("client.{}", r), &c.0);
        }
        a.show_custom();
    });
    on!(on_toggle_reveal, |app| {
        let a = app.borrow();
        a.main.set_reveal(!a.main.get_reveal());
    });
    on!(on_open_link, |app| {
        let link = app.borrow().o.site.trim_end_matches('/').to_string() + "/link";
        let said = format!("Open {} in your browser.", link);
        crate::open::open_later(link, move || crate::ui(move |app| app.borrow_mut().say(&said)));
    });
    on!(on_sign_out, |app| {
        let at_work = app.borrow().engine.as_ref().map(|e| e.1.at_work()).unwrap_or(0);
        match crate::bots::sign_out_question(at_work) {
            Some(q) => confirm(app, "Sign out", &q, "Sign out", sign_out),
            None => sign_out(app),
        }
    });
    crate::bots::panel::wire(app);
    on!(on_settings, |app| settings_window(app));
    on!(on_restart_to_update, |app| restart_to_update(app));
}

/// Signed out: the session ended on the website and forgotten; the next code follows in the tunnel's state.
fn sign_out(_app: &Shared) {
    crate::work(|| {
        let Some(t) = crate::tunnel() else { return };
        let r = t.sign_out();
        crate::ui(move |app| match r {
            Ok(()) => app.borrow_mut().say(" "),
            Err(e) => app.borrow_mut().fail(&format!("Not signed out: {}", e)),
        });
    })
}

/// A question asked in a dialog of its own, `caption` its title and `yes` its button; `then` once it is answered yes.
/// Cancel is the default, and Esc says no.
pub fn confirm(app: &Shared, caption: &str, question: &str, yes: &str, then: fn(&Shared)) {
    if let Some(old) = app.borrow_mut().confirm.take() {
        let _ = old.hide();
    }
    let w = ConfirmWindow::new().expect("the dialog");
    w.set_question(question.into());
    w.set_caption(caption.into());
    w.set_yes(yes.into());
    let weak = Rc::downgrade(app);
    let ww = w.as_weak();
    w.on_answer(move |answer| crate::guard(|| {
        if let Some(d) = ww.upgrade() {
            let _ = d.hide();
        }
        let Some(app) = weak.upgrade() else { return };
        app.borrow_mut().confirm = None;
        if answer {
            then(&app);
        }
    }));
    let _ = w.show();
    crate::window::centre_on(w.window(), app.borrow().main.window());
    app.borrow_mut().confirm = Some(w);
}

/// Set all, once its question is answered yes.
pub fn confirm_set_all(app: &Shared) {
    let (count, c) = {
        let a = app.borrow();
        let Some(c) = a.chosen_world() else { return };
        (a.names.len(), c)
    };
    confirm(app, "Set all", &set_all_question(count, &c), "Set all", |app| {
        let mut a = app.borrow_mut();
        let rows: Vec<usize> = (0..a.names.len()).collect();
        if let Some(v) = a.chosen_world() {
            a.set_worlds(&rows, &v.value);
        }
    });
}

/// Start at login as the system has it now, shown: the box, or Turn on and Turn off where the system cannot say; and
/// `note` under it.
fn show_start_at_login(a: &App, w: &SettingsWindow, note: (String, bool)) {
    use crate::login::State;
    let state = a.login.state(&crate::login::own());
    w.set_login_buttons(state == State::Unknown);
    w.set_start_at_login(state == State::On);
    let (note, failed) = match (state, note) {
        (State::Approval, (n, false)) if n.is_empty() => (crate::login::APPROVE.to_string(), false),
        (_, n) => n,
    };
    w.set_login_note_link(note == crate::login::APPROVE);
    w.set_login_note(note.into());
    w.set_login_note_failed(failed);
}

/// Start at login set to `wanted`, which `r` is what came of.
fn start_at_login_set(app: &Shared, w: &slint::Weak<SettingsWindow>, wanted: bool, r: Result<bool, String>) {
    let a = app.borrow();
    let Some(w) = w.upgrade() else { return };
    let now = a.login.state(&crate::login::own());
    show_start_at_login(&a, &w, crate::login::outcome(wanted, &r, now));
}

/// The settings: the machine token with Copy and Regenerate, each realm's port, Start at login, the launcher's version
/// and Licences.
pub fn settings_window(app: &Shared) {
    if let Some(w) = &app.borrow().settings_window {
        if w.window().is_visible() {
            crate::window::raise(w.window());
            return;
        }
    }
    let w = SettingsWindow::new().expect("the settings");
    {
        let a = app.borrow();
        w.global::<Theme>().set_mono(a.main.global::<Theme>().get_mono());
        w.set_token(a.token.token().into());
        w.set_version(fastrsc_cli::VERSION.into());
        let ports = fastrsc_cli::headless::ports(&a.settings, &a.state.directory.realms);
        w.set_ports(model(
            ports
                .into_iter()
                .map(|(k, p)| PortRow { label: format!("{} port", cap(&k)).into(), port: p.to_string().into() })
                .collect(),
        ));
        show_start_at_login(&a, &w, (String::new(), false));
    }
    w.on_open_login_items(|| crate::login::mac::open_login_items());
    let weak = Rc::downgrade(app);
    w.on_licences(move || crate::guard(|| {
        let Some(app) = weak.upgrade() else { return };
        licences(&app.borrow().places.data);
    }));
    let weak = Rc::downgrade(app);
    let ww = w.as_weak();
    w.on_start_at_login_toggled(move |on| crate::guard(|| {
        let Some(app) = weak.upgrade() else { return };
        if let Some(w) = ww.upgrade() {
            w.set_login_note("".into());
            w.set_login_note_link(false);
        }
        let item = app.borrow().login.clone();
        if !item.asks() {
            start_at_login_set(&app, &ww, on, item.set(&crate::login::own(), on));
            return;
        }
        let ww = ww.clone();
        std::thread::Builder::new()
            .name("start at login".into())
            .spawn(move || {
                let r = item.set(&crate::login::own(), on);
                crate::ui(move |app| start_at_login_set(app, &ww, on, r));
            })
            .expect("a thread");
    }));
    let weak = Rc::downgrade(app);
    let ww = w.as_weak();
    w.on_regenerate(move || crate::guard(|| {
        let Some(app) = weak.upgrade() else { return };
        let (token, release, folders) = {
            let a = app.borrow();
            (a.token.clone(), a.release.clone(), a.places.folders.clone())
        };
        let ww = ww.clone();
        crate::work(move || {
            let r = token
                .regenerate()
                .and_then(|t| fastrsc_cli::client_configs::token_everywhere(release.as_ref(), &folders, &t).map(|_| t));
            crate::ui(move |app| match r {
                Ok(t) => {
                    if let Some(w) = ww.upgrade() {
                        w.set_token(t.into());
                    }
                    app.borrow_mut().say("A new machine token.");
                }
                Err(m) => app.borrow_mut().fail(&format!("The machine token could not be written: {}", m)),
            });
        });
    }));
    let weak = Rc::downgrade(app);
    let ww = w.as_weak();
    w.on_save(move |rows| crate::guard(|| {
        let Some(app) = weak.upgrade() else { return };
        let keys: Vec<String> = {
            let a = app.borrow();
            fastrsc_cli::tunnel::default_ports(&a.state.directory.realms).into_iter().map(|(k, _)| k).collect()
        };
        for (i, k) in keys.iter().enumerate() {
            let v = rows.row_data(i).map(|r| r.port.trim().to_string()).unwrap_or_default();
            if !port_ok(&v) {
                app.borrow_mut().fail(&format!("{}'s port is a number from 1 to 65535.", cap(k)));
                return;
            }
            app.borrow_mut().settings.set(&format!("port.{}", k), &v);
        }
        if let Some(w) = ww.upgrade() {
            let _ = w.hide();
        }
        app.borrow().save_settings();
        crate::work(|| {
            let Some(t) = crate::tunnel() else { return };
            let r = t.rebind();
            crate::ui(move |app| match r {
                Ok(s) => {
                    if let Some(f) = s.port_failure {
                        app.borrow_mut().fail(&f);
                    }
                }
                Err(e) => app.borrow_mut().fail(&format!("The ports could not be bound: {}", e)),
            });
        });
    }));
    let _ = w.show();
    crate::window::centre_on(w.window(), app.borrow().main.window());
    crate::window::icons(w.window());
    app.borrow_mut().settings_window = Some(w);
}

/// The window's third-party notices written to the data folder's THIRD-PARTY.txt and opened there, off the window's
/// thread; the status line says where when nothing opens it.
fn licences(data: &std::path::Path) {
    let file = data.join("THIRD-PARTY.txt");
    crate::work(move || {
        let text = fastrsc_cli::notices::text(crate::NOTICES);
        let written = std::fs::create_dir_all(file.parent().expect("a folder"))
            .and_then(|_| std::fs::write(&file, text))
            .map_err(|e| fastrsc_cli::files::message(&e, &file));
        match written {
            Ok(()) => {
                let said = format!("Open {} to read the licences.", file.display());
                crate::open::open_later(file.to_string_lossy().into_owned(), move || {
                    crate::ui(move |app| app.borrow_mut().say(&said))
                });
            }
            Err(m) => crate::ui(move |app| app.borrow_mut().fail(&format!("The licences could not be written: {}", m))),
        }
    });
}

/// This launcher started again, its ports let go first so the new one binds them, and this one ended; its start
/// installs the update. Pressed only while no game is connected through it, as its end cuts each. A tunnel attached to
/// runs on, the new window attaching to it, and updates itself at its own next start.
pub fn restart_to_update(app: &Shared) {
    {
        let mut a = app.borrow_mut();
        a.main.set_update_enabled(false);
        if !a.attached() && a.state.games > 0 {
            return;
        }
        a.restarting = true;
    }
    let args = crate::options::shown_args(&app.borrow().o.args);
    crate::work(move || {
        let t = crate::tunnel();
        if let Some(t) = &t {
            t.stop();
        }
        if crate::update::relaunch(&args) {
            crate::ui(|_| end_now());
            return;
        }
        if let Some(t) = &t {
            t.resume();
        }
        crate::ui(|app| {
            let mut a = app.borrow_mut();
            a.fail("The launcher could not be started again.");
            a.restarting = false;
            a.main.set_update_enabled(true);
        });
    });
}

/// The window shown again and brought forward: from the tray, or a later start; the splash, if the start is still on
/// it.
pub fn reopen(app: &Shared) {
    let a = app.borrow();
    let w = match &a.splash {
        Some(s) => Some(s.window()),
        None if a.shown_main => Some(a.main.window()),
        None => None,
    };
    if let Some(w) = w {
        a.hidden.set(false);
        crate::window::raise(w);
        crate::window::icons(w);
    }
    if let Some(d) = a.confirm.as_ref().filter(|d| d.window().is_visible()) {
        crate::window::raise(d.window());
    }
}

/// A start found to be at login (macOS's login item): unseen from now, as one with `--hidden`; the move into
/// Applications, if offered, not now.
pub fn unseen(app: &Shared) {
    let offer = {
        let a = app.borrow();
        if a.hidden.replace(true) {
            return;
        }
        if let Some(s) = &a.splash {
            let _ = s.hide();
        }
        a.confirm.as_ref().map(|d| d.clone_strong())
    };
    if let Some(d) = offer {
        d.invoke_answer(false);
    }
}

/// Every client let go, the tunnel stopped (one attached to runs on), and the window's event loop ended.
pub fn quit(app: &Shared) {
    {
        let a = app.borrow();
        let _ = a.main.hide();
        if let Some(w) = &a.settings_window {
            let _ = w.hide();
        }
    }
    let _ = slint::quit_event_loop();
}

/// What ends with the window: its tunnel, its claim on the data folder.
pub fn end() {
    if let Some(t) = crate::tunnel() {
        t.stop();
    }
    crate::instance::release();
}

/// The launcher ended now, its claim let go; its tunnel already stopped.
pub fn end_now() -> ! {
    crate::instance::release();
    std::process::exit(0);
}
