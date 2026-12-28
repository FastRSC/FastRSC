//! The Bots panel in the window: the engine's state, the selected character's bot with the script picker (the engine's
//! examples, then the folder's scripts), Copy to my scripts for an example, Run or Stop, Restart bots, Open bots page,
//! Edit scripts and Folder, and the scripts folder's sync as the engine says it. Work that waits (an install, the engine's start, its control
//! port) runs on the worker; the window is changed on Slint's thread.

use super::{Control, Engine, Listing};
use crate::app::App;
use crate::{Choice, Shared, ui};
use fastrsc_cli::places::Places;
use fastrsc_cli::release::Release;
use fastrsc_cli::running::{self, Running};
use fastrsc_cli::site::SiteApi;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::PathBuf;

/// The setting that keeps the script last picked.
pub const SCRIPT: &str = "bots.script";

impl App {
    /// The character the panel is for: the selected one; and its realm.
    fn bot_character(&self) -> Option<(String, String)> {
        let name = if self.lead >= 0 { self.names.get(self.lead as usize).cloned() } else { None };
        Some((name?, self.realm.clone()?))
    }

    /// The Bots panel, with Bots the client: the engine's state, Restart bots where it is offered, the scripts with the
    /// selected character's bot's own picked (else the one last picked, else the folder's first), Copy to my scripts
    /// for an example, the bot's line and button, and the sync's line. The scripts folder is made on its first showing.
    pub fn show_bots(&mut self) {
        let on = self.client().is_some_and(|c| c.0 == super::ID);
        self.main.set_bots(on);
        if !on {
            return;
        }
        let folder = super::lab(&self.places);
        if let Err(m) = super::make_lab(&folder) {
            self.fail(&format!("The scripts folder could not be made: {}", m));
        }
        let scripts = super::choices(&folder);
        let picked = self.scripts.get(self.main.get_script_current().max(0) as usize).cloned();
        if scripts != self.scripts {
            self.scripts = scripts;
            let choices: Vec<Choice> =
                self.scripts.iter().map(|s| Choice { value: s.into(), shown: super::shown_script(s).into() }).collect();
            self.main.set_scripts(ModelRc::new(VecModel::from(choices)));
        }
        let listing = self.engine.as_ref().map(|e| &e.1);
        let who = self.bot_character();
        let bot = who.as_ref().and_then(|(c, r)| listing.and_then(|l| l.bot(c, r))).cloned();
        let for_bot = (who.map(|w| w.0).unwrap_or_default(), bot.as_ref().map(|b| b.script.clone()));
        let kept = self.settings.get(SCRIPT).map(str::to_string);
        let want = if self.script_for.as_ref() != Some(&for_bot) {
            self.script_for = Some(for_bot.clone());
            for_bot.1.or(picked).or(kept)
        } else {
            picked.or(kept)
        };
        let first = self.scripts.iter().position(|s| !super::is_example(s)).unwrap_or(0);
        let at = want.and_then(|w| self.scripts.iter().position(|s| *s == w)).unwrap_or(first);
        self.main.set_script_current(at as i32);
        self.main.set_copy_shown(self.scripts.get(at).is_some_and(|s| super::is_example(s)));
        let e = Engine::of(listing, self.engine_starting, super::release_version(self.release.as_ref()).as_deref());
        self.main.set_engine_line(e.line().into());
        self.main.set_restart_shown(e.restart());
        self.main.set_bot_line(super::bot_line(bot.as_ref()).into());
        self.main.set_bot_running(super::stoppable(bot.as_ref()));
        let sync = listing.and_then(|l| l.sync.as_ref()).map(super::ScriptSync::line).unwrap_or_default();
        self.main.set_sync_line(sync.into());
    }

    /// The engine's bots as the watch, or a call, last heard them; None while no engine answers.
    pub fn engine_heard(&mut self, engine: Option<(Running, Listing)>) {
        self.engine = engine;
        self.show_bots();
    }

    fn engine_starting(&mut self, starting: bool) {
        self.engine_starting = starting;
        self.show_bots();
    }
}

/// What a worker needs of the window for the engine.
struct Job {
    site: String,
    rel: String,
    places: Places,
    home: Option<PathBuf>,
    release: Option<Release>,
}

impl Job {
    fn of(a: &App) -> Job {
        Job {
            site: a.o.site.clone(),
            rel: a.o.release.clone(),
            places: a.places.clone(),
            home: a.o.home.clone(),
            release: a.release.clone(),
        }
    }

    /// The release's engine and walker installed.
    fn install(&self) -> Result<super::Installed, String> {
        let release = self.release.as_ref().ok_or("No release of the clients.")?;
        let api = SiteApi::new(&self.site, &self.rel, None);
        let cx = crate::clients::Context { site: &api, places: &self.places, client_java: None };
        super::install(&cx, release, &events)
    }

    /// `installed` started on the scripts folder, the panel saying `Starting…` meanwhile.
    fn start(&self, installed: &super::Installed) -> Result<Running, String> {
        let folder = super::lab(&self.places);
        super::make_lab(&folder).map_err(|m| format!("The scripts folder could not be made: {}", m))?;
        ui(|app| app.borrow_mut().engine_starting(true));
        let r = super::start(
            &self.places,
            &super::command(installed, &self.site, &folder, self.home.as_deref()),
            &super::log(&self.places),
            super::START_WAIT,
        );
        let heard = r.as_ref().ok().and_then(|r| Control::from(r).list().ok().map(|l| (r.clone(), l)));
        ui(move |app| {
            let mut a = app.borrow_mut();
            a.engine_starting = false;
            if heard.is_some() {
                a.engine = heard;
            }
            a.show_bots();
        });
        r
    }

    /// The engine running, or started where none is.
    fn engine(&self) -> Result<Running, String> {
        match running::find(&self.places, running::ENGINE) {
            Some(r) => Ok(r),
            None => self.start(&self.install()?),
        }
    }
}

fn events(e: crate::clients::Event) {
    ui(move |app| app.borrow_mut().install_event(e));
}

/// `work` on the worker with the engine, Run and Stop off meanwhile; its bots heard after, or what failed said.
fn with_engine(app: &Shared, work: impl FnOnce(&Control) -> Result<(), String> + Send + 'static) {
    let job = {
        let a = app.borrow();
        a.main.set_bots_enabled(false);
        Job::of(&a)
    };
    crate::work(move || {
        let r = job.engine().and_then(|e| {
            let c = Control::from(&e);
            work(&c)?;
            Ok((e, c.list()?))
        });
        ui(move |app| {
            let mut a = app.borrow_mut();
            a.main.set_bots_enabled(true);
            match r {
                Ok(heard) => a.engine_heard(Some(heard)),
                Err(m) => a.fail(&m),
            }
        });
    });
}

/// Run: the selected character's bot run on its world (the launcher's choice for `default`) with the picked script; the
/// engine started first where none runs.
pub fn run(app: &Shared) {
    let mut a = app.borrow_mut();
    let script = a.scripts.get(a.main.get_script_current().max(0) as usize).cloned();
    let world = if a.lead >= 0 { a.worlds.get(a.lead as usize).cloned() } else { None };
    let refusal = match (a.state.signed_in, a.bot_character(), &script) {
        (false, _, _) => Some("Sign in first.".to_string()),
        (_, None, _) => Some("Pick a character.".to_string()),
        (_, _, None) => Some(format!("No scripts in {}.", super::lab(&a.places).display())),
        _ => None,
    };
    if let Some(m) = refusal {
        a.say(&m);
        return;
    }
    let (Some((character, realm)), Some(script)) = (a.bot_character(), script) else { return };
    let world = match world.as_deref() {
        Some(fastrsc_cli::characters::DEFAULT) | None => {
            a.state.directory.default_world(&realm).map(|w| w.world as i64)
        }
        Some(w) => w.parse().ok(),
    };
    let Some(world) = world else {
        a.say(&format!("{} has no world up.", crate::app::cap(&realm)));
        return;
    };
    drop(a);
    with_engine(app, move |c| c.run(&character, &realm, world, &script));
}

/// Stop: the selected character's bot stopped by its owner, logging out.
pub fn stop(app: &Shared) {
    let Some((character, _)) = app.borrow().bot_character() else { return };
    with_engine(app, move |c| c.stop(&character));
}

/// Restart bots: the release's engine installed, then the one running stopped (its bots let go, their players held for
/// the next), and the new one started, which runs again each bot its `bots.json` wants running.
pub fn restart(app: &Shared) {
    let job = {
        let a = app.borrow();
        a.main.set_restart_enabled(false);
        Job::of(&a)
    };
    crate::work(move || {
        let r = (|| {
            let installed = job.install()?;
            if let Some(old) = running::find(&job.places, running::ENGINE) {
                ui(|app| app.borrow_mut().engine_starting(true));
                super::stop(&old, super::STOP_WAIT)?;
            }
            job.start(&installed)
        })();
        ui(move |app| {
            let mut a = app.borrow_mut();
            a.main.set_restart_enabled(true);
            if let Err(m) = r {
                a.engine_starting = false;
                a.fail(&m);
                a.show_bots();
            }
        });
    });
}

/// A page of the engine's opened in the browser, the engine started first where none runs.
fn open_page(app: &Shared, page: fn(&Control) -> String) {
    let job = Job::of(&app.borrow());
    crate::work(move || match job.engine() {
        Ok(e) => {
            let url = page(&Control::from(&e));
            let shown = url.split('#').next().unwrap_or("").to_string();
            crate::open::open_later(url, move || {
                ui(move |app| app.borrow_mut().say(&format!("Open {} in your browser.", shown)))
            });
        }
        Err(m) => ui(move |app| app.borrow_mut().fail(&m)),
    });
}

/// Folder: the scripts folder, made where missing, opened.
pub fn folder(app: &Shared) {
    let folder = super::lab(&app.borrow().places);
    if let Err(m) = super::make_lab(&folder) {
        app.borrow_mut().fail(&format!("The scripts folder could not be made: {}", m));
        return;
    }
    let unopened = format!("Open {} in your file manager.", folder.display());
    crate::open::open_later(folder.to_string_lossy().into_owned(), move || {
        ui(move |app| app.borrow_mut().say(&unopened))
    });
}

/// Copy to my scripts: the picked example copied into the scripts folder where no file of its name is, and picked.
pub fn copy_example(app: &Shared) {
    let mut a = app.borrow_mut();
    let Some(entry) = a.scripts.get(a.main.get_script_current().max(0) as usize).cloned() else { return };
    let folder = super::lab(&a.places);
    match fastrsc_cli::lab::copy_example(&folder, &entry) {
        Ok(path) => {
            a.keep(SCRIPT, &path);
            a.show_bots();
            if let Some(i) = a.scripts.iter().position(|s| *s == path) {
                a.main.set_script_current(i as i32);
                a.main.set_copy_shown(false);
            }
            a.say(&format!("Copied {} into your scripts.", path));
        }
        Err(m) => a.say(&m),
    }
}

/// The panel's callbacks wired to the state.
pub fn wire(app: &Shared) {
    let main = app.borrow().main.clone_strong();
    macro_rules! on {
        ($set:ident, |$app:ident $(, $arg:ident)*| $body:expr) => {{
            let w = std::rc::Rc::downgrade(app);
            main.$set(move |$($arg),*| crate::guard(|| {
                if let Some($app) = w.upgrade() {
                    $body
                }
            }));
        }};
    }
    on!(on_run_bot, |app| run(&app));
    on!(on_stop_bot, |app| stop(&app));
    on!(on_restart_bots, |app| restart(&app));
    on!(on_open_bots_page, |app| open_page(&app, Control::page));
    on!(on_edit_scripts, |app| open_page(&app, Control::lab_page));
    on!(on_copy_example, |app| copy_example(&app));
    on!(on_script_chosen, |app, i| {
        let mut a = app.borrow_mut();
        if let Some(s) = a.scripts.get(i as usize).cloned() {
            a.keep(SCRIPT, &s);
            a.main.set_copy_shown(super::is_example(&s));
        }
    });
}
