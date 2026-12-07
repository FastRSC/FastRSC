//! The start, behind the splash (docs/launcher.md §6.5): the latest release taken; the tunnel started, which reads the
//! website, binds the realms' ports and signs in. Then the window, with all of it shown. What fails stays on the splash
//! with Retry: a launcher that cannot check its release goes no further, since an older one is never played. Then, the
//! window open, Play and Folder.

use crate::app::{self, App};
use crate::tunnel::{News, State, Tunnel};
use crate::{Shared, Theme, Tray, bar, ui};
use fastrsc_cli::site::SiteApi;
use slint::{ComponentHandle, Timer, TimerMode};
use std::rc::Rc;
use std::time::Duration;

/// The longest the start waits for the tunnel's first word from the website, which rides out a restart of it.
pub const START_WAIT: Duration = Duration::from_secs(90);
/// The longest the window waits for the splash's bar to catch up before it opens.
pub const SETTLE: Duration = Duration::from_millis(400);

/// The splash shown and the start begun.
pub fn begin(app: &Shared) {
    {
        let a = app.borrow();
        let s = a.splash.as_ref().expect("the splash");
        let weak = Rc::downgrade(app);
        s.on_retry(move || {
            let Some(app) = weak.upgrade() else { return };
            busy(&app.borrow());
            prepare(&app);
        });
        s.window().on_close_requested(|| {
            app::end_now();
        });
        let _ = s.show();
        crate::window::icons(s.window());
        a.splash_bar.borrow_mut().motion.wait_from(bar::now());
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
    prepare(app);
}

/// Working, with nothing to say: the line empty, Retry gone, the bar as it was, moving once the wait lasts.
fn busy(a: &App) {
    if let Some(s) = &a.splash {
        s.set_failed(false);
        s.set_line(" ".into());
        a.splash_bar.borrow_mut().motion.waiting(bar::now());
        app::wake(&a.splash_bar);
    }
}

/// What failed, on the splash in the error colour, with Retry.
pub fn splash_fail(a: &App, line: &str) {
    if let Some(s) = &a.splash {
        s.set_failed(true);
        s.set_line(line.into());
    }
}

fn prepare(app: &Shared) {
    let (o, places, failed) = {
        let a = app.borrow();
        (a.o.clone(), a.places.clone(), a.failed_start)
    };
    let site = o.site.clone();
    let rel = o.release.clone();
    let trusted = o.trusted.clone();
    let cli = o.cli.clone();
    let home = o.home.clone();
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
            println!("{}", fastrsc_cli::updater::source_build_line(&r));
        }
        let realms = client_realms(&places);
        let mono = app::mono_family();
        let tunnel = match crate::tunnel() {
            Some(t) => t,
            None => {
                let Some(program) = crate::tunnel::program(cli) else {
                    ui(|app| splash_fail(&app.borrow(), "fastrsc-cli could not be found beside the launcher."));
                    return;
                };
                let mut options = vec!["--site".to_string(), site.clone()];
                if let Some(h) = &home {
                    options.push("--home".into());
                    options.push(fastrsc_cli::files::absolute(h).to_string_lossy().into_owned());
                }
                let log = places.data.join("logs").join("fastrsc-cli.log");
                let t = Tunnel::new(&program, options, places.clone(), log, |news| ui(move |app| heard(app, news)));
                crate::set_tunnel(t.clone());
                t.start();
                t
            }
        };
        let release = r.clone();
        ui(move |app| {
            let mut a = app.borrow_mut();
            a.release = Some(release);
            a.client_realms = realms;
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
        ui(move |app| settle_then_show(app, s));
    });
}

/// Each client's realms, by its id, from the manifest taken.
fn client_realms(places: &fastrsc_cli::places::Places) -> Vec<(String, Vec<String>)> {
    std::fs::read_to_string(places.release_file())
        .ok()
        .and_then(|t| fastrsc_cli::json::object(&t).ok())
        .map(|o| {
            o.maps("clients")
                .unwrap_or_default()
                .into_iter()
                .filter_map(|c| Some((c.string("id").ok()?, c.strings("realms").unwrap_or_default())))
                .collect()
        })
        .unwrap_or_default()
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
    t.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        let Some(app) = weak.upgrade() else { return };
        let still = app.borrow().splash_bar.borrow_mut().motion.still(bar::now());
        if still || begun.elapsed() >= SETTLE {
            t2.stop();
            if let Some(s) = s.borrow_mut().take() {
                show_main(&app, s);
            }
        }
    });
}

/// The splash closed and the window shown: the state applied, what the start has to say on its status line, the tray,
/// the look for a later release begun, the characters' files watched.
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
        app.borrow().main.window().on_close_requested(move || {
            let Some(app) = weak.upgrade() else { return slint::CloseRequestResponse::HideWindow };
            if app.borrow().tray.is_some() && crate::window::tray_host() {
                return slint::CloseRequestResponse::HideWindow;
            }
            app::quit(&app);
            slint::CloseRequestResponse::HideWindow
        });
    }
    tray(app);
    {
        let mut a = app.borrow_mut();
        a.apply(s);
        if let Some(n) = note {
            a.fail(&n);
        }
        let _ = a.main.show();
        crate::window::icons(a.main.window());
        eprintln!("window shown {} ms after start", a.started.elapsed().as_millis());
    }
    release_checks(app);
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
            t.on_show_window(move || {
                if let Some(app) = weak.upgrade() {
                    app::reopen(&app);
                }
            });
            let weak = Rc::downgrade(app);
            t.on_quit(move || {
                if let Some(app) = weak.upgrade() {
                    app::quit(&app);
                }
            });
            let _ = t.show();
            app.borrow_mut().tray = Some(t);
        }
        Err(e) => eprintln!("no tray: {}", e),
    }
}

/// A later release looked for every `update::check_every()`: Restart to update shown when there is one. The window
/// never restarts by itself.
fn release_checks(app: &Shared) {
    let t = Timer::default();
    let weak = Rc::downgrade(app);
    t.start(TimerMode::Repeated, crate::update::check_every(), move || {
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
    });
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

/// Play: the chosen client started as the selected character. Stage 2 ports the installs.
pub fn play(app: &Shared) {
    let mut a = app.borrow_mut();
    let Some((id, _)) = a.client() else { return };
    if id == app::CUSTOM {
        return;
    }
    if !a.state.signed_in {
        a.say("Sign in first.");
        return;
    }
    if a.release.is_none() {
        a.say("No release of the clients.");
        return;
    }
    if a.lead < 0 || a.realm.is_none() {
        a.say("Pick a character.");
        return;
    }
    let realm = a.realm.clone().unwrap_or_default();
    if a.state.port(&realm) == 0 {
        let m = format!("{} has no port: see Settings.", app::cap(&realm));
        a.fail(&m);
    }
}

/// Folder: the client's folder in the realm's, readied as Play readies it, opened; `~/FastRSC` for Custom or no realm.
pub fn folder(app: &Shared) {
    let a = app.borrow();
    let custom = a.client().is_none_or(|c| c.0 == app::CUSTOM);
    if custom || a.realm.is_none() {
        let folders = a.places.folders.clone();
        crate::work(move || {
            if let Err(e) = std::fs::create_dir_all(&folders) {
                let m = format!("{} could not be made: {}", folders.display(), e);
                ui(move |app| app.borrow_mut().fail(&m));
                return;
            }
            let said = format!("Open {} in your file manager.", folders.display());
            crate::open::open_later(folders.to_string_lossy().into_owned(), move || {
                ui(move |app| app.borrow_mut().say(&said))
            });
        });
    }
}
