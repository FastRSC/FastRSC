//! The start, behind the splash (docs/launcher.md §6.5): the latest release taken; the tunnel started, which reads the
//! website, binds the realms' ports and signs in. Then the window, with all of it shown. What fails stays on the splash
//! with Retry: a launcher that cannot check its release goes no further, since an older one is never played. Then, the
//! window open, Play and Folder.

use crate::app::{self, App};
use crate::tunnel::{News, State, Tunnel};
use crate::{Shared, Theme, Tray, bar, ui};
use fastrsc_cli::site::SiteApi;
use fastrsc_cli::sync::Locked;
use slint::{ComponentHandle, Timer, TimerMode};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// The longest the start waits for the tunnel's first word from the website, which rides out a restart of it.
pub const START_WAIT: Duration = Duration::from_secs(90);
/// The longest the window waits for the splash's bar to catch up before it opens.
pub const SETTLE: Duration = Duration::from_millis(400);
/// A start in the tray that failed tries again after the first, then after twice as long each time, up to the most.
pub const RETRY_FIRST: Duration = Duration::from_secs(5);
pub const RETRY_MOST: Duration = Duration::from_secs(300);

/// The splash shown and the start begun.
pub fn begin(app: &Shared) {
    {
        let a = app.borrow();
        let s = a.splash.as_ref().expect("the splash");
        let weak = Rc::downgrade(app);
        s.on_retry(move || crate::guard(|| {
            let Some(app) = weak.upgrade() else { return };
            busy(&app.borrow());
            prepare(&app);
        }));
        s.window().on_close_requested(|| {
            app::end_now();
        });
        let from = std::env::var(crate::update::SPLASH).ok().filter(|f| !f.is_empty()).map(std::path::PathBuf::from);
        let went_on = from.as_deref().and_then(went_on_from);
        if let Some(w) = &went_on {
            let now = bar::now();
            a.splash_bar.borrow_mut().motion = bar::Motion::new(w.fill, w.since, now);
            s.set_line(w.line.clone().into());
            if let Some((x, y)) = w.at {
                s.window().set_position(slint::PhysicalPosition::new(x, y));
            }
            // A predecessor's splash that was seen goes on, `--hidden` or not.
            a.hidden.set(false);
        }
        if !a.hidden.get() {
            let _ = s.show();
            crate::window::icons(s.window());
        }
        match (&went_on, from) {
            // The predecessor's splash goes once this one has been drawn over it.
            (Some(_), Some(f)) => Timer::single_shot(Duration::from_millis(150), move || {
                let _ = std::fs::remove_file(&f);
            }),
            _ => a.splash_bar.borrow_mut().motion.wait_from(bar::now()),
        }
        app::wake(&a.splash_bar);
        if let Some(dir) = a.o.shots.clone() {
            let weak = Rc::downgrade(app);
            Timer::single_shot(Duration::from_millis(900), move || {
                if let Some(app) = weak.upgrade() {
                    if let Some(s) = &app.borrow().splash {
                        crate::shots::shot(s.window(), &dir, "splash");
                    }
                }
            });
        }
    }
    crate::move_offer::then(app, prepare);
}

/// Where a predecessor's splash was, what it said and its bar, which this one goes on from.
struct WentOn {
    at: Option<(i32, i32)>,
    line: String,
    fill: f64,
    since: i64,
}

fn went_on_from(file: &std::path::Path) -> Option<WentOn> {
    let p = fastrsc_cli::props::Props::load(&std::fs::read_to_string(file).ok()?).ok()?;
    let num = |k: &str| p.get(k).and_then(|v| v.parse::<i64>().ok());
    Some(WentOn {
        at: num("x").zip(num("y")).map(|(x, y)| (x as i32, y as i32)),
        line: p.get("line").unwrap_or(" ").to_string(),
        fill: p.get("fill").and_then(|v| v.parse().ok()).unwrap_or(0.0),
        since: num("waitingSince").unwrap_or_else(bar::now),
    })
}

/// The splash's place, line and bar written for the launcher started in this one's place to go on from: the file, in
/// the data folder's `launcher/`; None where it could not be written, or the splash was never seen.
pub(crate) fn hand_over(a: &App) -> Option<std::path::PathBuf> {
    if a.hidden.get() {
        return None;
    }
    let s = a.splash.as_ref()?;
    let dir = a.places.data.join("launcher");
    std::fs::create_dir_all(&dir).ok()?;
    let mut p = fastrsc_cli::props::Props::new();
    let at = s.window().position();
    p.set("x", &at.x.to_string());
    p.set("y", &at.y.to_string());
    p.set("line", &s.get_line());
    let now = bar::now();
    let mut d = a.splash_bar.borrow_mut();
    p.set("fill", &d.motion.fill(now).to_string());
    p.set("waitingSince", &now.to_string());
    let f = dir.join(format!(".splash-{}.properties", std::process::id()));
    let text = p.store("fastrsc launcher: the splash a successor goes on from", &fastrsc_cli::props::java_date_now(), "\n");
    std::fs::write(&f, text).ok()?;
    Some(f)
}

/// Working, with nothing to say: the line empty, Retry gone, the bar as it was, moving once the wait lasts.
fn busy(a: &App) {
    if let Some(s) = &a.splash {
        s.set_failed(false);
        s.set_warned(false);
        s.set_line(" ".into());
        a.splash_bar.borrow_mut().motion.waiting(bar::now());
        app::wake(&a.splash_bar);
    }
}

/// An install behind the splash: its line says what installs, and the bar measures it; once done the line is empty
/// again, the bar as it was.
fn splash_event(a: &App, e: crate::clients::Event) {
    use crate::clients::Event;
    let Some(s) = &a.splash else { return };
    let now = bar::now();
    match e {
        Event::Began(text) => {
            s.set_warned(false);
            s.set_line(text.into());
            a.splash_bar.borrow_mut().motion.task(now);
        }
        Event::At(f) => a.splash_bar.borrow_mut().motion.measured(f),
        Event::Ended => {
            s.set_line(" ".into());
            a.splash_bar.borrow_mut().motion.waiting(now);
        }
    }
    app::wake(&a.splash_bar);
}

/// What failed, on the splash in the error colour, with no Retry: the start goes on.
pub fn splash_warn(a: &App, line: &str) {
    if let Some(s) = &a.splash {
        s.set_warned(true);
        s.set_line(line.into());
    }
}

/// What failed, on the splash in the error colour, with Retry. A start in the tray shows nothing, and tries again by
/// itself (`retry_in`), until the window is asked for: then the splash shows what failed, as at any start.
pub fn splash_fail(a: &App, line: &str) {
    let Some(s) = &a.splash else { return };
    s.set_failed(true);
    s.set_line(line.into());
    if !a.hidden.get() {
        return;
    }
    let wait = a.retry_in.get();
    a.retry_in.set((wait * 2).min(RETRY_MOST));
    fastrsc_cli::warn(&format!("{} Trying again in {} s.", line, wait.as_secs()));
    Timer::single_shot(wait, || {
        crate::guard(|| {
            crate::with_app(|app| {
                if !app.borrow().hidden.get() {
                    return;
                }
                busy(&app.borrow());
                prepare(app);
            })
        })
    });
}

fn prepare(app: &Shared) {
    let (o, places, failed, token, hidden) = {
        let a = app.borrow();
        (a.o.clone(), a.places.clone(), a.failed_start, a.token.clone(), a.hidden.get())
    };
    let site = o.site.clone();
    let rel = o.release.clone();
    let trusted = o.trusted.clone();
    let client_java = o.client_java.clone();
    // An update's launcher starts unseen as this one did, or seen once this one has been.
    let mut args = crate::options::shown_args(&o.args);
    if hidden {
        args.push(fastrsc_cli::login_item::HIDDEN.into());
    }
    crate::work(move || {
        let api = SiteApi::new(&site, &rel, None);
        let taken = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())
            .and_then(|rt| rt.block_on(fastrsc_cli::updater::take(&api, &trusted, &places)));
        let r = match taken {
            Ok(r) => r,
            Err(m) => {
                ui(move |app| splash_fail(&app.borrow(), &format!("No release of the launcher could be read: {}", m)));
                return;
            }
        };
        if fastrsc_cli::updater::source_build(fastrsc_cli::VERSION) {
            fastrsc_cli::say(&fastrsc_cli::updater::source_build_line(&r));
        }
        let splash_events = |e: crate::clients::Event| ui(move |app| splash_event(&app.borrow(), e));
        let mut deferred = false;
        if let Some(newer) = fastrsc_cli::updater::newer(&r, fastrsc_cli::VERSION) {
            let program = match fastrsc_cli::updater::own_program() {
                Ok(p) => p,
                Err(m) => {
                    ui(move |app| splash_fail(&app.borrow(), &format!("The launcher {} could not be installed: {}", newer, m)));
                    return;
                }
            };
            let handed = std::sync::Mutex::new(None::<std::path::PathBuf>);
            let env = || {
                let (tx, rx) = std::sync::mpsc::channel();
                ui(move |app| {
                    let _ = tx.send(hand_over(&app.borrow()));
                });
                let f = rx.recv().ok().flatten();
                *handed.locked() = f.clone();
                f.map(|f| vec![(crate::update::SPLASH.to_string(), f.to_string_lossy().into_owned())]).unwrap_or_default()
            };
            match crate::package_update::update(&api, &r, &newer, &places, &program, &args, &env, &splash_events) {
                Ok(crate::package_update::Updated::HandedOver) => {
                    crate::package_update::await_taken(handed.locked().as_deref());
                    ui(|_| app::end_now());
                    return;
                }
                Ok(crate::package_update::Updated::Installed) => {
                    ui(|_| app::end_now());
                    return;
                }
                Ok(crate::package_update::Updated::Skipped(m)) => {
                    fastrsc_cli::warn(&m);
                    ui(move |app| splash_warn(&app.borrow(), &m));
                }
                Ok(crate::package_update::Updated::Deferred) => {
                    fastrsc_cli::warn(&format!("FastRSC {} is out: Restart to update once the window is opened.", newer));
                    deferred = true;
                }
                Err(m) => {
                    ui(move |app| splash_fail(&app.borrow(), &m));
                    return;
                }
            }
        }
        let cx = crate::clients::Context { site: &api, places: &places, client_java: client_java.as_deref() };
        if let Err(m) = crate::clients::install_runtimes(&cx, &r, &splash_events) {
            ui(move |app| splash_fail(&app.borrow(), &m));
            return;
        }
        let mono = app::mono_family();
        let tunnel = match crate::tunnel() {
            Some(t) => t,
            None => {
                let headless = fastrsc_cli::headless::Headless {
                    api: Arc::new(SiteApi::new(&site, &rel, Some(fastrsc_cli::label::current(false)))),
                    places: places.clone(),
                    trusted: trusted.clone(),
                    token: token.clone(),
                    label: fastrsc_cli::label::current(false),
                    version: fastrsc_cli::VERSION.to_string(),
                    bind: std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
                    args: Vec::new(),
                };
                let log = places.data.join("logs").join("tunnel.log");
                let t = Tunnel::new(headless, log, |news| ui(move |app| heard(app, news)));
                crate::set_tunnel(t.clone());
                t.start();
                t
            }
        };
        let release = r.clone();
        ui(move |app| {
            let mut a = app.borrow_mut();
            a.release = Some(release);
            a.main.global::<Theme>().set_mono(mono.into());
        });
        let Some(s) = tunnel.await_start(failed, START_WAIT) else {
            let why = tunnel.last_error();
            ui(move |app| {
                splash_fail(
                    &app.borrow(),
                    &format!("The tunnel did not start{}", why.map(|w| format!(": {}", w)).unwrap_or(".".into())),
                )
            });
            return;
        };
        if !s.started() {
            ui(move |app| {
                let mut a = app.borrow_mut();
                a.failed_start = s.version;
                splash_fail(&a, s.site_failure.as_deref().unwrap_or(""));
            });
            return;
        }
        ui(move |app| {
            if deferred {
                app.borrow().main.set_update_shown(true);
            }
            settle_then_show(app, s);
        });
    });
}

/// What the tunnel says, on the window's thread.
fn heard(app: &Shared, news: News) {
    match news {
        News::State(s) => {
            let shown = app.borrow().shown_main;
            if shown {
                app.borrow_mut().apply(s);
                shots(app);
            } else {
                app.borrow_mut().state = s;
            }
        }
        News::Ended(why) => {
            let mut a = app.borrow_mut();
            let m = format!("The tunnel stopped ({}); starting it again…", why);
            a.fail(&m);
            a.cli_failure = Some(m);
        }
    }
}

/// The window opened once the splash's bar has caught up, at most `SETTLE` on.
fn settle_then_show(app: &Shared, s: State) {
    let t = Rc::new(Timer::default());
    let t2 = t.clone();
    let weak = Rc::downgrade(app);
    let begun = std::time::Instant::now();
    let s = std::cell::RefCell::new(Some(s));
    t.start(TimerMode::Repeated, Duration::from_millis(16), move || crate::guard(|| {
        let Some(app) = weak.upgrade() else { return };
        let still = app.borrow().splash_bar.borrow_mut().motion.still(bar::now());
        if still || begun.elapsed() >= SETTLE {
            t2.stop();
            if let Some(s) = s.borrow_mut().take() {
                show_main(&app, s);
            }
        }
    }));
}

/// The splash closed and the window shown: the state applied, what the start has to say on its status line, the tray,
/// the look for a later release begun, the bot engine and the characters' files watched.
pub fn show_main(app: &Shared, s: State) {
    let note = s.port_failure.clone();
    {
        let mut a = app.borrow_mut();
        a.shown_main = true;
        if let Some(sp) = a.splash.take() {
            let _ = sp.hide();
        }
        a.splash_bar.borrow().timer.stop();
    }
    {
        let weak = Rc::downgrade(app);
        app.borrow().main.window().on_close_requested(move || crate::guard(|| {
            let Some(app) = weak.upgrade() else { return slint::CloseRequestResponse::HideWindow };
            if app.borrow().tray.is_some() && crate::window::tray_host() {
                return slint::CloseRequestResponse::HideWindow;
            }
            app::quit(&app);
            slint::CloseRequestResponse::HideWindow
        }));
    }
    tray(app);
    {
        let mut a = app.borrow_mut();
        a.apply(s);
        if let Some(n) = note {
            a.fail(&n);
        }
        // A start in the tray stays unseen, a tray or none: a start of the user's own shows the window.
        if a.hidden.get() {
            fastrsc_cli::warn(&format!("running unseen {} ms after start", a.started.elapsed().as_millis()));
        } else {
            let _ = a.main.show();
            crate::window::icons(a.main.window());
            fastrsc_cli::warn(&format!("window shown {} ms after start", a.started.elapsed().as_millis()));
        }
    }
    release_checks(app);
    crate::bots::watch(app.borrow().places.clone(), |engine| ui(move |app| app.borrow_mut().engine_heard(engine)));
    let (characters, watched) = {
        let a = app.borrow();
        (fastrsc_cli::characters::Characters::new(&a.places.folders), a.watched.clone())
    };
    crate::watch::watch(characters, watched, || ui(|app| app.borrow_mut().show_directory()));
    shots(app);
}

fn tray(app: &Shared) {
    match Tray::new() {
        Ok(t) => {
            let weak = Rc::downgrade(app);
            t.on_show_window(move || crate::guard(|| {
                if let Some(app) = weak.upgrade() {
                    app::reopen(&app);
                }
            }));
            let weak = Rc::downgrade(app);
            t.on_quit(move || crate::guard(|| {
                if let Some(app) = weak.upgrade() {
                    app::quit(&app);
                }
            }));
            let _ = t.show();
            app.borrow_mut().tray = Some(t);
        }
        Err(e) => fastrsc_cli::warn(&format!("no tray: {}", e)),
    }
}

/// A later release looked for every `update::check_every()`, and inside the Flatpak a newer commit as Flatpak's portal
/// says: Restart to update shown when there is one. The window never restarts by itself.
fn release_checks(app: &Shared) {
    #[cfg(target_os = "linux")]
    if fastrsc_cli::package::of(&crate::login::own()) == fastrsc_cli::package::Package::Flatpak {
        crate::flatpak::watch(|| ui(|app| app.borrow().main.set_update_shown(true)));
    }
    let t = Timer::default();
    let weak = Rc::downgrade(app);
    t.start(TimerMode::Repeated, crate::update::check_every(), move || crate::guard(|| {
        let Some(app) = weak.upgrade() else { return };
        let (o, places, shown) = {
            let a = app.borrow();
            (a.o.clone(), a.places.clone(), a.release.clone())
        };
        let (site, rel, trusted) = (o.site.clone(), o.release.clone(), o.trusted.clone());
        crate::work(move || {
            let api = SiteApi::new(&site, &rel, None);
            if let Ok(latest) = crate::update::fetch(&api, &trusted, &places) {
                if crate::update::offers_restart(shown.as_ref(), Some(&latest)) {
                    ui(|app| app.borrow().main.set_update_shown(true));
                }
            }
        });
    }));
    app.borrow_mut().timers.push(t);
}

/// In `--shots`, each screen written once it has settled: the sign-in screen with its code, the characters, then the
/// settings over them.
pub fn shots(app: &Shared) {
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
        crate::shots::shot(app.borrow().main.window(), &dir, name);
        if name != "main" {
            return;
        }
        app::settings_window(&app);
        let weak = Rc::downgrade(&app);
        Timer::single_shot(Duration::from_millis(600), move || {
            let Some(app) = weak.upgrade() else { return };
            if let Some(w) = &app.borrow().settings_window {
                crate::shots::shot(w.window(), &dir, "settings");
            }
            if app.borrow().o.quit_after_shots {
                app::quit(&app);
            }
        });
    });
}

/// The release's client of `id`.
fn client_of(a: &App, id: &str) -> Option<fastrsc_cli::release::Client> {
    a.release.as_ref()?.clients.iter().find(|c| c.id == id).cloned()
}

/// What a worker needs of the window for Play and Folder.
struct Work {
    o: Rc<crate::options::Options>,
    places: fastrsc_cli::places::Places,
    token: String,
    token_file: std::path::PathBuf,
    directory: std::sync::Arc<fastrsc_cli::tunnel::directory::Directory>,
    release: Option<fastrsc_cli::release::Release>,
}

impl Work {
    fn of(a: &App) -> Work {
        Work {
            o: a.o.clone(),
            places: a.places.clone(),
            token: a.token.token(),
            token_file: a.token.file().to_path_buf(),
            directory: a.state.directory.clone(),
            release: a.release.clone(),
        }
    }
}

/// The parts of `Work` that cross to the worker.
struct Sent {
    site: String,
    rel: String,
    client_java: Option<std::path::PathBuf>,
    places: fastrsc_cli::places::Places,
    token: String,
    token_file: std::path::PathBuf,
    directory: std::sync::Arc<fastrsc_cli::tunnel::directory::Directory>,
    release: Option<fastrsc_cli::release::Release>,
}

impl From<Work> for Sent {
    fn from(w: Work) -> Sent {
        Sent {
            site: w.o.site.clone(),
            rel: w.o.release.clone(),
            client_java: w.o.client_java.clone(),
            places: w.places,
            token: w.token,
            token_file: w.token_file,
            directory: w.directory,
            release: w.release,
        }
    }
}

fn events(e: crate::clients::Event) {
    ui(move |app| app.borrow_mut().install_event(e));
}

/// Play: the chosen client installed and started as the selected character, in its folder of the realm's; Custom starts
/// nothing.
pub fn play(app: &Shared) {
    let mut a = app.borrow_mut();
    let Some((id, _)) = a.client() else { return };
    if id == app::CUSTOM {
        return;
    }
    let realm = a.realm.clone().unwrap_or_default();
    let port = a.state.port(&realm) as u16;
    let name = if a.lead >= 0 { a.names.get(a.lead as usize).cloned() } else { None };
    let client = client_of(&a, &id);
    if let Some(m) =
        crate::clients::refusal(a.state.signed_in, a.release.is_some(), name.is_some() && client.is_some(), &realm, port)
    {
        if m.ends_with("see Settings.") {
            a.fail(&m);
        } else {
            a.say(&m);
        }
        return;
    }
    let (Some(client), Some(name)) = (client, name) else { return };
    a.main.set_play_enabled(false);
    a.say(&crate::clients::starting(&client));
    let w: Sent = Work::of(&a).into();
    drop(a);
    crate::work(move || {
        let api = SiteApi::new(&w.site, &w.rel, None);
        let cx = crate::clients::Context { site: &api, places: &w.places, client_java: w.client_java.as_deref() };
        let login = crate::clients::Login { token: &w.token, token_file: &w.token_file, directory: &w.directory };
        let release = w.release.clone().expect("a release");
        let r = crate::clients::play(&cx, &release, &client, &realm, port, &name, &login, &events);
        ui(move |app| {
            let mut a = app.borrow_mut();
            a.main.set_play_enabled(true);
            match r {
                Ok(crate::clients::PlayOutcome::Started { said, .. }) => a.say(&said),
                Ok(crate::clients::PlayOutcome::ByHand { said, folder, unopened }) => {
                    a.say(&said);
                    crate::open::open_later(folder.to_string_lossy().into_owned(), move || {
                        ui(move |app| app.borrow_mut().say(&unopened))
                    });
                }
                Err(m) => a.fail(&m),
            }
        });
    });
}

/// Folder: the client's folder in the realm's, readied as Play readies it, opened; `~/FastRSC` for Custom or no realm;
/// the scripts folder for Bots.
pub fn folder(app: &Shared) {
    if app.borrow().client().is_some_and(|c| c.0 == crate::bots::ID) {
        crate::bots::panel::folder(app);
        return;
    }
    let a = app.borrow_mut();
    let client = a.client().filter(|c| c.0 != app::CUSTOM).and_then(|c| client_of(&a, &c.0));
    let realm = a.realm.clone();
    let port = realm.as_ref().map(|r| a.state.port(r) as u16).unwrap_or(0);
    let custom = client.is_none();
    if !custom {
        a.main.set_folder_enabled(false);
    }
    let w: Sent = Work::of(&a).into();
    drop(a);
    crate::work(move || {
        let api = SiteApi::new(&w.site, &w.rel, None);
        let cx = crate::clients::Context { site: &api, places: &w.places, client_java: w.client_java.as_deref() };
        let login = crate::clients::Login { token: &w.token, token_file: &w.token_file, directory: &w.directory };
        let r = crate::clients::open_folder(
            &cx,
            w.release.as_ref(),
            client.as_ref(),
            if client.is_some() { realm.as_deref() } else { None },
            port,
            &login,
            &events,
        );
        ui(move |app| {
            let mut a = app.borrow_mut();
            a.main.set_folder_enabled(true);
            match r {
                Ok(Some(o)) => {
                    if let Some(s) = &o.said {
                        a.say(s);
                    }
                    let unopened = o.unopened;
                    crate::open::open_later(o.folder.to_string_lossy().into_owned(), move || {
                        ui(move |app| app.borrow_mut().say(&unopened))
                    });
                }
                Ok(None) => {}
                Err(m) => a.fail(&m),
            }
        });
    });
}
