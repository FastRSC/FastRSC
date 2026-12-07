//! A prototype of the launcher's window in Rust and Slint: the Java window's splash, sign-in screen and main window
//! (launcher/src/main/java/fastrsc/launcher/Window.java), its layout, theme and behaviour, on the native fastrsc-cli's
//! control port as the Java window runs it (docs/launcher-tunnel.md §10.2). Play installs and starts nothing.
//!
//! ```text
//! fastrsc-gui [--site <url>] [--release <url>] [--trust-key <key>] [--home <dir>] [--cli <fastrsc-cli>]
//!     [--shots <dir>] [--quit-after-shots]
//! ```

mod bar;
mod cli;
mod instance;

use fastrsc_cli::characters::{self, Characters};
use fastrsc_cli::places::Places;
use fastrsc_cli::props::Props;
use fastrsc_cli::release::Release;
use fastrsc_cli::site::SiteApi;
use fastrsc_cli::token::{self, MachineToken};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

slint::include_modules!();

const SITE: &str = "https://fastrsc.spud.best";
const RELEASE: &str = "https://github.com/FastRSC/FastRSC/releases/latest/download/";
const SIGNED_IN: &str = "Signed in.";
const CUSTOM: &str = "custom";

struct Options {
    site: String,
    release: String,
    trusted: Vec<Vec<u8>>,
    home: Option<PathBuf>,
    cli: Option<PathBuf>,
    shots: Option<PathBuf>,
    quit_after_shots: bool,
}

fn options() -> Result<Options, String> {
    use base64::Engine;
    let mut o = Options {
        site: SITE.into(),
        release: RELEASE.into(),
        trusted: fastrsc_cli::release::trusted_keys(),
        home: None,
        cli: None,
        shots: None,
        quit_after_shots: false,
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--quit-after-shots" {
            o.quit_after_shots = true;
            i += 1;
            continue;
        }
        let v = args.get(i + 1).cloned().ok_or_else(|| format!("{} takes a value", a))?;
        match a {
            "--site" => o.site = v,
            "--release" => o.release = if v.ends_with('/') { v } else { format!("{}/", v) },
            "--trust-key" => o
                .trusted
                .push(base64::engine::general_purpose::STANDARD.decode(&v).map_err(|e| format!("--trust-key: {}", e))?),
            "--home" => o.home = Some(PathBuf::from(v)),
            "--cli" => o.cli = Some(PathBuf::from(v)),
            "--shots" => o.shots = Some(PathBuf::from(v)),
            _ => return Err(format!("unknown option {}", a)),
        }
        i += 2;
    }
    Ok(o)
}

/// The native fastrsc-cli: the one named, else the one beside this program, else the tree's newest cargo build.
fn cli_program(given: Option<PathBuf>) -> Option<PathBuf> {
    let name = if cfg!(windows) { "fastrsc-cli.exe" } else { "fastrsc-cli" };
    if given.is_some() {
        return given;
    }
    let own = std::env::current_exe().ok()?;
    let beside = own.parent()?.join(name);
    if beside.is_file() {
        return Some(beside);
    }
    let mut up = own.parent();
    while let Some(d) = up {
        let target = d.join("launcher-rs/target");
        if target.is_dir() {
            let mut c: Vec<PathBuf> =
                ["release", "debug"].iter().map(|k| target.join(k).join(name)).filter(|p| p.is_file()).collect();
            c.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
            return c.into_iter().next();
        }
        up = d.parent();
    }
    None
}

/// The first of --ov-mono's faces this system has.
fn mono_family() -> String {
    const MONO: [&str; 7] =
        ["SF Mono", "Menlo", "Cascadia Mono", "Consolas", "Noto Sans Mono", "DejaVu Sans Mono", "Liberation Mono"];
    if cfg!(target_os = "macos") {
        return "Menlo".into();
    }
    if cfg!(windows) {
        let fonts = PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts");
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

fn open(target: String) {
    std::thread::spawn(move || {
        let r = if cfg!(target_os = "macos") {
            std::process::Command::new("open").arg(&target).status()
        } else if cfg!(windows) {
            std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &target]).status()
        } else {
            std::process::Command::new("xdg-open").arg(&target).status()
        };
        let _ = r;
    });
}

fn cap(k: &str) -> String {
    let mut c = k.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn grouped(n: i32) -> String {
    let s = n.abs().to_string();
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

fn png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(rgba).map_err(|e| e.to_string())
}

/// `window`'s own rendering written to `<shots>/<name>.png`.
fn shot(window: &slint::Window, dir: &Path, name: &str) {
    match window.take_snapshot() {
        Ok(b) => {
            let _ = std::fs::create_dir_all(dir);
            let f = dir.join(format!("{}.png", name));
            match png(&f, b.width(), b.height(), b.as_bytes()) {
                Ok(()) => eprintln!("shot {}", f.display()),
                Err(m) => eprintln!("shot {}: {}", name, m),
            }
        }
        Err(e) => eprintln!("shot {}: {}", name, e),
    }
}

/// A bar's motion and the timer that draws it while anything moves.
struct Drawn {
    motion: bar::Motion,
    timer: Timer,
}

struct App {
    main: MainWindow,
    splash: Option<SplashWindow>,
    splash_bar: Option<Rc<RefCell<Drawn>>>,
    settings_window: Option<SettingsWindow>,
    confirm: Option<ConfirmWindow>,
    o: Rc<Options>,
    places: Places,
    characters: Characters,
    token: Arc<MachineToken>,
    settings: Props,
    tunnel: Option<Arc<cli::Tunnel>>,
    state: cli::State,
    applied: Option<cli::State>,
    release: Option<Release>,
    client_realms: Vec<(String, Vec<String>)>,
    offered: Vec<(String, String)>,
    realm: Option<String>,
    names: Vec<String>,
    worlds: Vec<String>,
    online: Vec<Option<i32>>,
    selected: Vec<bool>,
    lead: i32,
    anchor: i32,
    first_row_stands_in: bool,
    choices: Vec<Choice>,
    search: String,
    status: String,
    cli_failure: Option<String>,
    bar: Rc<RefCell<Drawn>>,
    started: Instant,
    shown_main: bool,
    shots_taken: Vec<&'static str>,
    failed_start: i64,
    tray: Option<Tray>,
    instance_file: Option<PathBuf>,
}

type Shared = Rc<RefCell<App>>;

impl App {
    fn say(&mut self, text: &str) {
        self.status = text.into();
        self.main.set_status(text.into());
        self.main.set_status_danger(false);
    }

    fn fail(&mut self, text: &str) {
        self.status = text.into();
        self.main.set_status(text.into());
        self.main.set_status_danger(true);
    }

    fn clear(&mut self, text: Option<&str>) {
        if let Some(t) = text {
            if self.status == t {
                self.say(" ");
            }
        }
    }

    fn save_settings(&self) {
        let f = self.places.settings_file();
        let _ = std::fs::create_dir_all(&self.places.config);
        let text = self.settings.store(
            "fastrsc launcher: the last choices and the realms' ports",
            &fastrsc_cli::props::java_date_now(),
            fastrsc_cli::EOL,
        );
        let _ = fastrsc_cli::files::replace(&f, text.as_bytes(), ".settings", false);
    }

    fn keep(&mut self, key: &str, value: &str) {
        if self.settings.get(key) != Some(value) {
            self.settings.set(key, value);
            self.save_settings();
        }
    }

    /// The tunnel's state shown: its sign-in, the website's failures, the directory.
    fn apply(&mut self, s: cli::State) {
        let was = self.applied.clone().unwrap_or_else(cli::State::none);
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
            self.main.set_code_shown(false);
        }
        if s.site_failure.is_some() && s.site_failure != was.site_failure {
            self.fail(s.site_failure.as_deref().unwrap_or(""));
        } else if s.site_failure.is_none() {
            self.clear(was.site_failure.as_deref());
        }
        self.show_directory();
        self.show_tray();
    }

    fn show_tray(&self) {
        let Some(t) = &self.tray else { return };
        let s = &self.state;
        t.set_account_line(
            if s.signed_in {
                format!("Signed in as {}", s.directory.me.as_ref().map(|m| m.user.as_str()).unwrap_or("you"))
            } else {
                "Signed out".into()
            }
            .into(),
        );
        t.set_ports_line(if s.ports.is_empty() {
            "No ports".into()
        } else {
            s.ports.iter().map(|(k, p)| format!("{} {}", cap(k), p)).collect::<Vec<_>>().join(" · ").into()
        });
    }

    fn show_directory(&mut self) {
        let d = self.state.directory.clone();
        self.main.set_signed_in(self.state.signed_in);
        if self.state.signed_in {
            self.main.set_account(d.me.as_ref().map(|m| m.user.clone()).unwrap_or_else(|| "Signed in".into()).into());
        }
        let keys = cli::realm_keys(&d);
        if !keys.is_empty() && !self.realm.as_ref().is_some_and(|r| keys.contains(r)) {
            let kept = self.settings.get("realm").map(str::to_lowercase);
            self.realm = Some(kept.filter(|k| keys.contains(k)).unwrap_or_else(|| keys[0].clone()));
        }
        let labels: Vec<SharedString> = keys.iter().map(|k| cap(k).into()).collect();
        self.main.set_realms(model(labels));
        self.main.set_realm(
            self.realm.as_ref().and_then(|r| keys.iter().position(|k| k == r)).map(|i| i as i32).unwrap_or(-1),
        );
        self.show_clients();
        self.show_rows();
    }

    /// The release's clients the realm takes, then Custom.
    fn show_clients(&mut self) {
        let authentic =
            self.state.directory.realms.iter().any(|r| Some(r.key.to_lowercase()) == self.realm && r.authentic);
        let mut offered = Vec::new();
        if let Some(r) = &self.release {
            for c in &r.clients {
                let realms = self.client_realms.iter().find(|x| x.0 == c.id).map(|x| x.1.clone()).unwrap_or_default();
                if realms.is_empty() || authentic && realms.iter().any(|x| x == "authentic") {
                    offered.push((c.id.clone(), c.name.clone()));
                }
            }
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

    fn show_custom(&mut self) {
        let i = self.main.get_client_current();
        let on = self.offered.get(i as usize).is_some_and(|c| c.0 == CUSTOM);
        self.main.set_custom(on);
        if on {
            let port = self.realm.as_ref().map(|r| self.state.port(r)).unwrap_or(0);
            let keys = fastrsc_cli::tunnel::launcher_keys();
            let modulus = keys.modulus.to_string();
            let short = |v: &str, max: usize| -> String {
                if v.chars().count() <= max {
                    v.to_string()
                } else {
                    let c: Vec<char> = v.chars().collect();
                    let h = max / 2 - 1;
                    c[..h].iter().collect::<String>() + "…" + &c[c.len() - h..].iter().collect::<String>()
                }
            };
            let lead = if self.lead >= 0 {
                self.names.get(self.lead as usize).cloned().unwrap_or_default()
            } else {
                String::new()
            };
            let d = vec![
                ("Host", "127.0.0.1".to_string(), false),
                ("Port", if port == 0 { "—".into() } else { port.to_string() }, false),
                ("Username", lead, false),
                ("Password", self.token.token(), true),
                ("RSA exponent", keys.exponent.to_string(), false),
                ("RSA modulus", short(&modulus, 22), false),
            ];
            self.main.set_details(model(
                d.into_iter().map(|(n, v, s)| Detail { name: n.into(), shown: v.into(), secret: s }).collect(),
            ));
        }
    }

    fn detail(&self, i: i32) -> String {
        match i {
            0 => "127.0.0.1".into(),
            1 => self.realm.as_ref().map(|r| self.state.port(r).to_string()).unwrap_or_default(),
            2 => self.names.get(self.lead.max(0) as usize).cloned().unwrap_or_default(),
            3 => self.token.token(),
            4 => fastrsc_cli::tunnel::launcher_keys().exponent.to_string(),
            _ => fastrsc_cli::tunnel::launcher_keys().modulus.to_string(),
        }
    }

    /// The table's rows: the realm's characters whose name holds the search, any case; the selection kept by name.
    fn show_rows(&mut self) {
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
        self.choices = match &self.realm {
            Some(r) => {
                let mut out = Vec::new();
                let def = d.default_world(r);
                out.push(Choice {
                    value: characters::DEFAULT.into(),
                    shown: format!("Default ({})", def.map(|w| w.world.to_string()).unwrap_or_else(|| "—".into()))
                        .into(),
                });
                for w in d.worlds(r) {
                    let pop = if !w.live {
                        "offline".into()
                    } else if w.full {
                        "Full".into()
                    } else {
                        grouped(w.players)
                    };
                    out.push(Choice {
                        value: w.world.to_string().into(),
                        shown: format!("{}    {}", w.world, pop).into(),
                    });
                }
                out
            }
            None => Vec::new(),
        };
        let was = self.main.get_world_choices();
        let was_value = {
            let i = self.main.get_world_current();
            use slint::Model;
            was.row_data(i.max(0) as usize).map(|c| c.value.to_string())
        };
        self.main.set_world_choices(model(self.choices.clone()));
        let keep = was_value.and_then(|v| self.choices.iter().position(|c| c.value == v)).unwrap_or(0);
        self.main.set_world_current(keep as i32);
        self.push_rows();
        self.show_custom();
    }

    fn shown_world(&self, w: &str) -> String {
        self.choices.iter().find(|c| c.value == w).map(|c| c.shown.to_string()).unwrap_or_else(|| w.to_string())
    }

    fn push_rows(&mut self) {
        let rows: Vec<Row> = (0..self.names.len())
            .map(|i| Row {
                name: self.names[i].clone().into(),
                world: self.shown_world(&self.worlds[i]).into(),
                online: self.online[i].map(|w| format!("world {}", w)).unwrap_or_else(|| "—".into()).into(),
                offline: self.online[i].is_none(),
                selected: self.selected[i],
            })
            .collect();
        self.main.set_rows(model(rows));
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

    fn press(&mut self, i: i32, toggle: bool, extend: bool) {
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
        self.lead = i;
        self.selection_changed();
    }

    /// `world` written to each of `rows`' files; the ones that failed said.
    fn set_worlds(&mut self, rows: &[usize], value: &str) {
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

    fn chosen_world(&self) -> Option<String> {
        self.choices.get(self.main.get_world_current().max(0) as usize).map(|c| c.value.to_string())
    }
}

fn wake(d: &Rc<RefCell<Drawn>>, set: Rc<dyn Fn(BarState)>) {
    if d.borrow().timer.running() {
        return;
    }
    let weak = Rc::downgrade(d);
    let draw = move || -> bool {
        let Some(d) = weak.upgrade() else { return true };
        let mut d = d.borrow_mut();
        let now = bar::now();
        let shown = d.motion.shown(now);
        let moving = d.motion.moving(now);
        let fill = d.motion.fill(now) as f32;
        let pass = d.motion.pass(now) as f32;
        set(BarState { shown, moving, fill, pass });
        d.motion.still(now)
    };
    if draw() {
        return;
    }
    let weak = Rc::downgrade(d);
    d.borrow().timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        if draw() {
            if let Some(d) = weak.upgrade() {
                d.borrow().timer.stop();
            }
        }
    });
}

fn main_bar(app: &Shared) -> Rc<dyn Fn(BarState)> {
    let w = app.borrow().main.as_weak();
    Rc::new(move |b| {
        if let Some(m) = w.upgrade() {
            m.set_bar(b);
        }
    })
}

fn main() {
    let o = match options() {
        Ok(o) => Rc::new(o),
        Err(m) => {
            eprintln!("{}", m);
            std::process::exit(2);
        }
    };
    let started = Instant::now();
    let places = Places::current(o.home.as_deref());
    let listening = match instance::claim(&places.data) {
        instance::Start::Shown => std::process::exit(0),
        instance::Start::First(l) => l,
    };
    let token = match MachineToken::load(&token::file(std::env::var(token::ENV).ok(), &places.folders)) {
        Ok(t) => Arc::new(t),
        Err(m) => {
            eprintln!("The machine token cannot be read or written: {}", m);
            std::process::exit(1);
        }
    };
    let settings = fastrsc_cli::headless::settings(&places);
    let main = MainWindow::new().expect("the window");
    let splash = SplashWindow::new().expect("the splash");
    let link = o.site.trim_end_matches('/').to_string() + "/link";
    main.set_link_text(link.split("://").nth(1).unwrap_or(&link).into());
    let splash_bar =
        Rc::new(RefCell::new(Drawn { motion: bar::Motion::new(0.0, bar::now(), bar::now()), timer: Timer::default() }));
    let app: Shared = Rc::new(RefCell::new(App {
        main: main.clone_strong(),
        splash: Some(splash.clone_strong()),
        splash_bar: Some(splash_bar.clone()),
        settings_window: None,
        confirm: None,
        o: o.clone(),
        characters: Characters::new(&places.folders),
        places,
        token,
        realm: settings.get("realm").map(str::to_lowercase),
        settings,
        tunnel: None,
        state: cli::State::none(),
        applied: None,
        release: None,
        client_realms: Vec::new(),
        offered: Vec::new(),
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
        bar: Rc::new(RefCell::new(Drawn { motion: bar::Motion::hidden(bar::now()), timer: Timer::default() })),
        started,
        shown_main: false,
        shots_taken: Vec::new(),
        failed_start: -1,
        tray: None,
        instance_file: None,
    }));
    wire(&app);
    app.borrow_mut().instance_file = Some(listening.path().to_path_buf());
    listening.serve(|| {
        let _ = slint::invoke_from_event_loop(|| {
            SHOW.with(|f| {
                if let Some(f) = f.borrow().as_ref() {
                    f();
                }
            })
        });
    });
    {
        let weak = Rc::downgrade(&app);
        SHOW.with(|f| {
            *f.borrow_mut() = Some(Box::new(move || {
                if let Some(app) = weak.upgrade() {
                    reopen(&app);
                }
            }))
        });
    }
    {
        let sw = splash.as_weak();
        let set: Rc<dyn Fn(BarState)> = Rc::new(move |b| {
            if let Some(s) = sw.upgrade() {
                s.set_bar(b);
            }
        });
        splash_bar.borrow_mut().motion.wait_from(bar::now());
        wake(&splash_bar, set);
    }
    {
        let weak = Rc::downgrade(&app);
        let sb = splash_bar.clone();
        let sw = splash.as_weak();
        splash.on_retry(move || {
            let Some(app) = weak.upgrade() else { return };
            if let Some(s) = sw.upgrade() {
                s.set_failed(false);
                s.set_line(" ".into());
                let sw2 = s.as_weak();
                sb.borrow_mut().motion.waiting(bar::now());
                wake(
                    &sb,
                    Rc::new(move |b| {
                        if let Some(s) = sw2.upgrade() {
                            s.set_bar(b);
                        }
                    }),
                );
            }
            if app.borrow().release.is_none() {
                prepare(&app);
            }
        });
    }
    splash.window().on_close_requested(|| {
        std::process::exit(0);
    });
    splash.show().expect("the splash shown");
    if let Some(dir) = o.shots.clone() {
        let weak = Rc::downgrade(&app);
        Timer::single_shot(Duration::from_millis(900), move || {
            // Only while it shows: a snapshot of a hidden window at a scale factor past 1 panics in Slint's
            // software renderer.
            if let Some(app) = weak.upgrade() {
                if let Some(s) = &app.borrow().splash {
                    shot(s.window(), &dir, "splash");
                }
            }
        });
    }
    prepare(&app);
    slint::run_event_loop_until_quit().expect("the event loop");
}

/// The start, behind the splash: the latest release taken, then the tunnel started and its first word awaited.
fn prepare(app: &Shared) {
    let (site, rel, trusted, places) = {
        let a = app.borrow();
        (a.o.site.clone(), a.o.release.clone(), a.o.trusted.clone(), a.places.clone())
    };
    let weak = app.borrow().main.as_weak();
    let app_rc = Rc::downgrade(app);
    let _ = weak;
    let (tx, rx) = std::sync::mpsc::channel::<(Result<Release, String>, String, Vec<(String, Vec<String>)>)>();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
        let api = SiteApi::new(&site, &rel, None);
        let r = rt.block_on(fastrsc_cli::updater::take(&api, &trusted, &places));
        let realms = std::fs::read_to_string(places.release_file())
            .ok()
            .and_then(|t| fastrsc_cli::json::object(&t).ok())
            .map(|o| {
                o.maps("clients")
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|c| Some((c.string("id").ok()?, c.strings("realms").unwrap_or_default())))
                    .collect()
            })
            .unwrap_or_default();
        let _ = tx.send((r, mono_family(), realms));
        slint::invoke_from_event_loop(move || {}).ok();
    });
    let poll = Rc::new(Timer::default());
    let p2 = poll.clone();
    poll.start(TimerMode::Repeated, Duration::from_millis(10), move || {
        let Ok((r, mono, realms)) = rx.try_recv() else { return };
        p2.stop();
        let Some(app) = app_rc.upgrade() else { return };
        let mut a = app.borrow_mut();
        a.main.global::<Theme>().set_mono(mono.into());
        match r {
            Err(m) => {
                if let Some(s) = &a.splash {
                    s.set_failed(true);
                    s.set_line(format!("No release of the launcher could be read: {}", m).into());
                }
            }
            Ok(r) => {
                a.release = Some(r);
                a.client_realms = realms;
                drop(a);
                start_tunnel(&app);
            }
        }
    });
    std::mem::forget(poll);
}

fn start_tunnel(app: &Shared) {
    let mut a = app.borrow_mut();
    if a.tunnel.is_none() {
        let Some(program) = cli_program(a.o.cli.clone()) else {
            if let Some(s) = &a.splash {
                s.set_failed(true);
                s.set_line("fastrsc-cli could not be found: --cli names it".into());
            }
            return;
        };
        let mut options = vec!["--site".to_string(), a.o.site.clone()];
        if let Some(h) = &a.o.home {
            options.push("--home".into());
            options.push(h.to_string_lossy().into_owned());
        }
        let log = a.places.data.join("logs").join("fastrsc-cli.log");
        let t = cli::Tunnel::new(program, options, log);
        let weak = Rc::downgrade(app);
        let _ = weak;
        let main_weak = a.main.as_weak();
        t.start(move |news| {
            let main_weak = main_weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let _ = main_weak;
                NEWS.with(|n| {
                    if let Some(f) = n.borrow().as_ref() {
                        f(news);
                    }
                });
            });
        });
        a.tunnel = Some(t);
        let app2 = app.clone();
        NEWS.with(|n| *n.borrow_mut() = Some(Box::new(move |news| on_news(&app2, news))));
    }
}

thread_local! {
    static SHOW: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    static NEWS: RefCell<Option<Box<dyn Fn(cli::News)>>> = const { RefCell::new(None) };
}

fn on_news(app: &Shared, news: cli::News) {
    match news {
        cli::News::State(s) => {
            let shown = app.borrow().shown_main;
            if shown {
                app.borrow_mut().apply(s);
                shots(app);
                return;
            }
            app.borrow_mut().state = s.clone();
            let failed = app.borrow().failed_start;
            if s.started() {
                show_main(app, s);
            } else if !s.read && s.site_failure.is_some() && s.version > failed {
                let mut a = app.borrow_mut();
                a.failed_start = s.version;
                if let Some(sp) = &a.splash {
                    sp.set_failed(true);
                    sp.set_line(s.site_failure.clone().unwrap_or_default().into());
                }
            }
        }
        cli::News::Ended(why) => {
            let mut a = app.borrow_mut();
            let m = format!("The tunnel stopped ({}); starting it again…", why);
            a.fail(&m);
            a.cli_failure = Some(m);
        }
    }
}

fn show_main(app: &Shared, s: cli::State) {
    let mut a = app.borrow_mut();
    a.shown_main = true;
    let note = if s.port_failures.is_empty() {
        None
    } else {
        Some(s.port_failures.iter().map(|p| p.1.clone()).collect::<Vec<_>>().join("; "))
    };
    if let Some(sp) = a.splash.take() {
        let _ = sp.hide();
    }
    if let Some(b) = a.splash_bar.take() {
        b.borrow().timer.stop();
    }
    {
        let weak = Rc::downgrade(app);
        a.main.window().on_close_requested(move || {
            let Some(app) = weak.upgrade() else { return slint::CloseRequestResponse::HideWindow };
            if app.borrow().tray.is_some() && tray_host() {
                return slint::CloseRequestResponse::HideWindow;
            }
            quit(&app);
            slint::CloseRequestResponse::HideWindow
        });
    }
    match Tray::new() {
        Ok(t) => {
            let weak = Rc::downgrade(app);
            t.on_show_window(move || {
                if let Some(app) = weak.upgrade() {
                    reopen(&app);
                }
            });
            let weak = Rc::downgrade(app);
            t.on_quit(move || {
                if let Some(app) = weak.upgrade() {
                    quit(&app);
                }
            });
            let _ = t.show();
            a.tray = Some(t);
        }
        Err(e) => eprintln!("no tray: {}", e),
    }
    a.apply(s);
    if let Some(n) = note {
        a.fail(&n);
    }
    a.show_tray();
    let _ = a.main.show();
    eprintln!("window shown {} ms after start", a.started.elapsed().as_millis());
    drop(a);
    shots(app);
}

/// In `--shots`, each screen written once it has settled: the sign-in screen with its code, the characters, and the
/// characters during Play's install.
fn shots(app: &Shared) {
    let a = app.borrow();
    let Some(dir) = a.o.shots.clone() else { return };
    let name: &'static str = if !a.state.signed_in && a.state.code.is_some() {
        "signin"
    } else if a.state.signed_in && !a.names.is_empty() {
        "main"
    } else {
        return;
    };
    if a.shots_taken.contains(&name) {
        return;
    }
    drop(a);
    app.borrow_mut().shots_taken.push(name);
    let weak = Rc::downgrade(app);
    Timer::single_shot(Duration::from_millis(700), move || {
        let Some(app) = weak.upgrade() else { return };
        shot(app.borrow().main.window(), &dir, name);
        if name == "main" {
            play(&app);
            let weak = Rc::downgrade(&app);
            let dir = dir.clone();
            Timer::single_shot(Duration::from_millis(600), move || {
                let Some(app) = weak.upgrade() else { return };
                shot(app.borrow().main.window(), &dir, "main-play");
                if app.borrow().o.quit_after_shots {
                    quit(&app);
                }
            });
        }
    });
}

/// Play, stubbed: the install's bar measured from empty to full over a second and a half, then the line Play says.
fn play(app: &Shared) {
    let (client, name) = {
        let a = app.borrow();
        let c = a.offered.get(a.main.get_client_current().max(0) as usize).cloned();
        let n = if a.lead >= 0 { a.names.get(a.lead as usize).cloned() } else { None };
        (c, n)
    };
    let Some((id, client)) = client else { return };
    if id == CUSTOM {
        return;
    }
    let Some(name) = name else {
        app.borrow_mut().say("Pick a character.");
        return;
    };
    let set = main_bar(app);
    {
        let mut a = app.borrow_mut();
        a.main.set_play_enabled(false);
        a.say(&format!("Installing {}…", client));
        a.bar.borrow_mut().motion.task(bar::now());
    }
    let d = app.borrow().bar.clone();
    wake(&d, set.clone());
    let begun = Instant::now();
    let tick = Rc::new(Timer::default());
    let t2 = tick.clone();
    let weak = Rc::downgrade(app);
    tick.start(TimerMode::Repeated, Duration::from_millis(100), move || {
        let Some(app) = weak.upgrade() else { return };
        let f = begun.elapsed().as_secs_f64() / 1.5;
        let d = app.borrow().bar.clone();
        d.borrow_mut().motion.measured(f.min(1.0));
        wake(&d, set.clone());
        if f >= 1.0 {
            t2.stop();
            d.borrow_mut().motion.idle(bar::now());
            wake(&d, set.clone());
            let mut a = app.borrow_mut();
            a.say(&format!("{}: {}.", client, name));
            a.main.set_play_enabled(true);
        }
    });
    std::mem::forget(tick);
}

fn wire(app: &Shared) {
    let main = app.borrow().main.clone_strong();
    let w = Rc::downgrade(app);
    let with = move |f: &dyn Fn(&Shared)| {
        if let Some(a) = w.upgrade() {
            f(&a);
        }
    };
    let with = Rc::new(with);
    {
        let with = with.clone();
        main.on_realm_chosen(move |i| {
            with(&|app| {
                let mut a = app.borrow_mut();
                let keys = cli::realm_keys(&a.state.directory);
                if let Some(k) = keys.get(i as usize).cloned() {
                    a.realm = Some(k.clone());
                    a.keep("realm", &k);
                    a.show_directory();
                }
            })
        });
    }
    {
        let with = with.clone();
        main.on_search_edited(move |t| {
            with(&|app| {
                let mut a = app.borrow_mut();
                a.search = t.to_string();
                a.show_rows();
            })
        });
    }
    {
        let with = with.clone();
        main.on_row_pressed(move |i, toggle, extend| with(&|app| app.borrow_mut().press(i, toggle, extend)));
    }
    {
        let with = with.clone();
        main.on_row_moved(move |delta, extend| {
            with(&|app| {
                let mut a = app.borrow_mut();
                let n = a.names.len() as i32;
                if n == 0 {
                    return;
                }
                let to = (a.lead + delta).clamp(0, n - 1);
                a.press(to, false, extend);
            })
        });
    }
    {
        let with = with.clone();
        main.on_select_all_rows(move || {
            with(&|app| {
                let mut a = app.borrow_mut();
                a.selected.iter_mut().for_each(|s| *s = true);
                a.selection_changed();
            })
        });
    }
    {
        let w = Rc::downgrade(app);
        main.on_names(move || {
            let Some(app) = w.upgrade() else { return SharedString::new() };
            let a = app.borrow();
            a.names
                .iter()
                .zip(&a.selected)
                .filter(|(_, s)| **s)
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>()
                .join("\n")
                .into()
        });
    }
    {
        let w = Rc::downgrade(app);
        main.on_detail(move |i| w.upgrade().map(|a| a.borrow().detail(i).into()).unwrap_or_default());
    }
    {
        let with = with.clone();
        main.on_world_chosen(move |row, choice| {
            with(&|app| {
                let mut a = app.borrow_mut();
                if let Some(c) = a.choices.get(choice as usize).map(|c| c.value.to_string()) {
                    a.set_worlds(&[row as usize], &c);
                }
            })
        });
    }
    {
        let with = with.clone();
        main.on_set_selected(move || {
            with(&|app| {
                let mut a = app.borrow_mut();
                let rows: Vec<usize> = a.selected.iter().enumerate().filter(|(_, s)| **s).map(|(i, _)| i).collect();
                if let Some(v) = a.chosen_world() {
                    a.set_worlds(&rows, &v);
                }
            })
        });
    }
    {
        let with = with.clone();
        main.on_set_all(move || with(&|app| confirm_set_all(app)));
    }
    {
        let with = with.clone();
        main.on_play(move || with(&|app| play(app)));
    }
    {
        let with = with.clone();
        main.on_folder(move || {
            with(&|app| {
                let a = app.borrow();
                let _ = std::fs::create_dir_all(&a.places.folders);
                open(a.places.folders.to_string_lossy().into_owned());
            })
        });
    }
    {
        let with = with.clone();
        main.on_client_chosen(move |i| {
            with(&|app| {
                let mut a = app.borrow_mut();
                if let (Some(r), Some(c)) = (a.realm.clone(), a.offered.get(i as usize).cloned()) {
                    a.keep(&format!("client.{}", r), &c.0);
                }
                a.show_custom();
            })
        });
    }
    {
        let with = with.clone();
        main.on_toggle_reveal(move || {
            with(&|app| {
                let a = app.borrow();
                a.main.set_reveal(!a.main.get_reveal());
            })
        });
    }
    {
        let with = with.clone();
        main.on_open_link(move || {
            with(&|app| {
                let a = app.borrow();
                open(a.o.site.trim_end_matches('/').to_string() + "/link");
            })
        });
    }
    {
        let with = with.clone();
        main.on_sign_out(move || {
            with(&|app| {
                let t = app.borrow().tunnel.clone();
                if let Some(t) = t {
                    std::thread::spawn(move || {
                        let r = t.sign_out();
                        let _ = slint::invoke_from_event_loop(move || {
                            NEWS_STATUS.with(|f| {
                                if let Some(f) = f.borrow().as_ref() {
                                    f(r.err().map(|e| format!("Not signed out: {}", e)));
                                }
                            })
                        });
                    });
                }
            })
        });
    }
    {
        let w = Rc::downgrade(app);
        NEWS_STATUS.with(|n| {
            *n.borrow_mut() = Some(Box::new(move |m: Option<String>| {
                if let Some(app) = w.upgrade() {
                    let mut a = app.borrow_mut();
                    match m {
                        Some(m) => a.fail(&m),
                        None => a.say(" "),
                    }
                }
            }))
        });
    }
    {
        let with = with.clone();
        main.on_settings(move || with(&|app| settings_window(app)));
    }
}

thread_local! {
    static NEWS_STATUS: RefCell<Option<Box<dyn Fn(Option<String>)>>> = const { RefCell::new(None) };
}

fn confirm_set_all(app: &Shared) {
    let (count, shown) = {
        let a = app.borrow();
        let i = a.main.get_world_current().max(0) as usize;
        let c = a.choices.get(i).cloned();
        let Some(c) = c else { return };
        let world = if c.value == characters::DEFAULT { c.shown.to_string() } else { format!("World {}", c.value) };
        (a.names.len(), world)
    };
    let who =
        if count == 1 { "the 1 character".to_string() } else { format!("all {} characters", grouped(count as i32)) };
    let w = ConfirmWindow::new().expect("the dialog");
    w.set_question(format!("Set the world of {} shown to {}?", who, shown).into());
    let weak = Rc::downgrade(app);
    let ww = w.as_weak();
    w.on_answer(move |yes| {
        if let Some(d) = ww.upgrade() {
            let _ = d.hide();
        }
        let Some(app) = weak.upgrade() else { return };
        let mut a = app.borrow_mut();
        if yes {
            let rows: Vec<usize> = (0..a.names.len()).collect();
            if let Some(v) = a.chosen_world() {
                a.set_worlds(&rows, &v);
            }
        }
        a.confirm = None;
    });
    let _ = w.show();
    app.borrow_mut().confirm = Some(w);
}

fn settings_window(app: &Shared) {
    let w = SettingsWindow::new().expect("the settings");
    {
        let a = app.borrow();
        w.global::<Theme>().set_mono(a.main.global::<Theme>().get_mono());
        w.set_token(a.token.token().into());
        let ports = fastrsc_cli::headless::ports(&a.settings, &a.state.directory.realms);
        w.set_ports(model(
            ports
                .into_iter()
                .map(|(k, p)| PortRow { label: format!("{} port", cap(&k)).into(), port: p.to_string().into() })
                .collect(),
        ));
    }
    let weak = Rc::downgrade(app);
    let ww = w.as_weak();
    w.on_regenerate(move || {
        let Some(app) = weak.upgrade() else { return };
        let a = app.borrow();
        match a.token.regenerate() {
            Ok(t) => {
                if let Some(w) = ww.upgrade() {
                    w.set_token(t.into());
                }
            }
            Err(m) => {
                if let Some(w) = ww.upgrade() {
                    w.set_error(format!("The machine token could not be written: {}", m).into());
                }
            }
        }
    });
    let weak = Rc::downgrade(app);
    let ww = w.as_weak();
    w.on_save(move |rows| {
        let Some(app) = weak.upgrade() else { return };
        use slint::Model;
        let keys: Vec<String> = {
            let a = app.borrow();
            fastrsc_cli::tunnel::default_ports(&a.state.directory.realms).into_iter().map(|(k, _)| k).collect()
        };
        for (i, k) in keys.iter().enumerate() {
            let v = rows.row_data(i).map(|r| r.port.trim().to_string()).unwrap_or_default();
            let ok = !v.is_empty()
                && v.len() <= 5
                && v.chars().all(|c| c.is_ascii_digit())
                && (1..=65535).contains(&v.parse::<u32>().unwrap_or(0));
            if !ok {
                if let Some(w) = ww.upgrade() {
                    w.set_error(format!("{}'s port is a number from 1 to 65535.", cap(k)).into());
                }
                return;
            }
            app.borrow_mut().settings.set(&format!("port.{}", k), &v);
        }
        app.borrow().save_settings();
        if let Some(w) = ww.upgrade() {
            let _ = w.hide();
        }
        let t = app.borrow().tunnel.clone();
        if let Some(t) = t {
            std::thread::spawn(move || {
                let r = t.rebind();
                let _ = slint::invoke_from_event_loop(move || {
                    NEWS_STATUS.with(|f| {
                        if let Some(f) = f.borrow().as_ref() {
                            match r {
                                Ok(s) if !s.port_failures.is_empty() => {
                                    f(Some(s.port_failures.iter().map(|p| p.1.clone()).collect::<Vec<_>>().join("; ")))
                                }
                                Ok(_) => {}
                                Err(e) => f(Some(format!("The ports could not be bound: {}", e))),
                            }
                        }
                    })
                });
            });
        }
    });
    let _ = w.show();
    app.borrow_mut().settings_window = Some(w);
}

/// The window shown again and brought forward: from the tray, or a later start.
fn reopen(app: &Shared) {
    let a = app.borrow();
    if let Some(s) = &a.splash {
        let _ = s.show();
        return;
    }
    if a.shown_main {
        let w = a.main.window();
        w.set_minimized(false);
        let _ = a.main.hide();
        let _ = a.main.show();
    }
}

/// Every client let go, the tunnel stopped, and the launcher ended.
fn quit(app: &Shared) {
    let (t, f) = {
        let a = app.borrow();
        (a.tunnel.clone(), a.instance_file.clone())
    };
    if let Some(t) = t {
        t.stop();
    }
    if let Some(f) = f {
        instance::release(&f);
    }
    let _ = slint::quit_event_loop();
}

/// Whether the desktop shows tray icons: a StatusNotifierItem host registered on Linux; always elsewhere.
#[cfg(target_os = "linux")]
fn tray_host() -> bool {
    let probe = || -> zbus::Result<bool> {
        let c = zbus::blocking::Connection::session()?;
        let p = zbus::blocking::Proxy::new(
            &c,
            "org.kde.StatusNotifierWatcher",
            "/StatusNotifierWatcher",
            "org.kde.StatusNotifierWatcher",
        )?;
        p.get_property::<bool>("IsStatusNotifierHostRegistered")
    };
    probe().unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
fn tray_host() -> bool {
    true
}
