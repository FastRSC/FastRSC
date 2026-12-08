//! The offer to move the app into Applications (docs/launcher.md §6.9), on macOS: at the start, over the splash, when the
//! app runs from anywhere but `/Applications` or `~/Applications` (Downloads, its disk image, App Translocation's copy of
//! either), where its updates cannot swap it. Move copies it there (launcher-rs's `app_move`), starts the copy in this
//! one's place, the splash going on, and lets the original go; Not now goes on with the start. A start given options (a
//! test's, a developer's) and one started in another's place are not asked. What fails is said on the splash, and the
//! start goes on. Start at login moves with the app (`login::Item::leaving`, §6.10).

use crate::{ConfirmWindow, Shared, app, start, ui};
use fastrsc_cli::app_move::{self, Moved};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub const QUESTION: &str = "Move FastRSC to Applications?";
pub const MOVE: &str = "Move";
pub const NOT_NOW: &str = "Not now";

/// The program of the app to offer the move, when this start is asked.
fn offered(a: &app::App) -> Option<PathBuf> {
    if !cfg!(target_os = "macos") || !a.o.args.is_empty() || crate::instance::predecessor() != 0 {
        return None;
    }
    let program = fastrsc_cli::updater::own_program().ok()?;
    let bundle = fastrsc_cli::package::app_of(&program)?;
    let place = app_move::place(&bundle, &fastrsc_cli::platform::home_dir());
    (place != app_move::Place::Applications).then_some(program)
}

/// `go`, the rest of the start, run now; or, when this start is offered the move, once it is answered.
pub fn then(app: &Shared, go: fn(&Shared)) {
    let program = offered(&app.borrow());
    match program {
        Some(p) => ask(app, p, go),
        None => go(app),
    }
}

/// The question over the splash for the app of `program`: Move, or Not now (the default; Esc and the dialog closed too),
/// which goes on with `go`.
pub fn ask(app: &Shared, program: PathBuf, go: fn(&Shared)) {
    let w = ConfirmWindow::new().expect("the dialog");
    w.set_caption("FastRSC".into());
    w.set_question(QUESTION.into());
    w.set_yes(MOVE.into());
    w.set_no(NOT_NOW.into());
    let weak = Rc::downgrade(app);
    let answered = Rc::new(move |yes: bool| {
        crate::guard(|| {
            let Some(app) = weak.upgrade() else { return };
            let Some(d) = app.borrow_mut().confirm.take() else { return };
            let _ = d.hide();
            if yes { move_app(program.clone(), go) } else { go(&app) }
        })
    });
    let a = answered.clone();
    w.on_answer(move |yes| a(yes));
    w.window().on_close_requested(move || {
        answered(false);
        slint::CloseRequestResponse::HideWindow
    });
    let _ = w.show();
    {
        let a = app.borrow();
        if let Some(s) = &a.splash {
            crate::window::centre_on(w.window(), s.window());
        }
    }
    app.borrow_mut().confirm = Some(w);
}

/// The app of `program` moved into Applications on the worker, and the copy started in this one's place; or what failed
/// said on the splash, and `go`.
fn move_app(program: PathBuf, go: fn(&Shared)) {
    crate::work(move || {
        let failed = |m: String| {
            ui(move |app| {
                start::splash_warn(&app.borrow(), &format!("FastRSC could not be moved to Applications: {}", m));
                go(app);
            })
        };
        let Some(bundle) = fastrsc_cli::package::app_of(&program) else {
            failed("it is not an app".into());
            return;
        };
        match app_move::move_into_applications(&bundle) {
            Err(m) => failed(m),
            Ok(Moved::Forward) => ui(|_| app::end_now()),
            Ok(Moved::Copied { app: to, leftover }) => {
                let inside = program.strip_prefix(&bundle).unwrap_or(Path::new("Contents/MacOS/FastRSC"));
                let (tx, rx) = std::sync::mpsc::channel();
                ui(move |app| {
                    let _ = tx.send(start::hand_over(&app.borrow()));
                });
                let splash = rx.recv().ok().flatten();
                let mut env: Vec<(String, String)> = splash
                    .iter()
                    .map(|f| (crate::update::SPLASH.to_string(), f.to_string_lossy().into_owned()))
                    .collect();
                let login = crate::login::Item::current();
                let login_on = login.leaving(&program);
                if login_on {
                    env.push((crate::login::MOVED.into(), "1".into()));
                }
                match crate::package_update::start_in_place(&to.join(inside), &[], env) {
                    Ok(()) => {
                        crate::package_update::await_taken(splash.as_deref());
                        app_move::let_go(&leftover, std::process::id());
                        ui(|_| app::end_now());
                    }
                    Err(e) => {
                        if let Some(f) = &splash {
                            let _ = std::fs::remove_file(f);
                        }
                        if login_on && login == crate::login::Item::MainApp {
                            let _ = login.set(&program, true);
                        }
                        failed(format!("{} could not be started ({})", to.display(), e));
                    }
                }
            }
        }
    });
}
