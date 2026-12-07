//! The launcher's window (docs/launcher.md, docs/launcher-tunnel.md §3.1, its layout the user's), in Rust and Slint: the
//! splash, the sign-in screen, the realms' characters with their worlds, the client and Play, the account menu with the
//! settings, Restart to update, and a tray icon. The tunnel, the sign-in and the website's poll are launcher-rs's, run in
//! this process on a thread of their own (`tunnel`), whose state the window shows. Work that waits (the release,
//! installs, an attached tunnel's control port) runs on one worker thread (`work`); the window is changed on Slint's
//! (`ui`).

pub mod app;
pub mod bar;
pub mod clients;
pub mod instance;
pub mod open;
pub mod options;
pub mod package_update;
pub mod shots;
pub mod start;
pub mod tunnel;
pub mod update;
pub mod watch;
pub mod window;


slint::include_modules!();

use fastrsc_cli::sync::Locked;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};

pub type Shared = Rc<RefCell<app::App>>;

thread_local! {
    static APP: RefCell<Option<Shared>> = const { RefCell::new(None) };
}

/// The window's state, on Slint's thread.
pub fn set_app(app: Option<Shared>) {
    APP.with(|a| *a.borrow_mut() = app);
}

pub fn with_app(f: impl FnOnce(&Shared)) {
    let app = APP.with(|a| a.borrow().clone());
    if let Some(app) = app {
        f(&app);
    }
}

/// `f` called, a panic in it written to the log rather than ending the program: a panic in one of the window's
/// callbacks, or in a job of the worker's, ends that call alone, and the window, the worker and the tunnel in this process
/// go on.
pub fn guard<R: Default>(f: impl FnOnce() -> R) -> R {
    fastrsc_cli::sync::call(f, |m| fastrsc_cli::warn(&format!("The launcher failed: {}", m))).unwrap_or_default()
}

/// `f` run on Slint's thread with the window's state, from any thread.
pub fn ui(f: impl FnOnce(&Shared) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || guard(|| with_app(f)));
}

type Job = Box<dyn FnOnce() + Send>;
static WORK: Mutex<Option<mpsc::Sender<Job>>> = Mutex::new(None);

/// `job` run on the worker thread, after every job given before it.
pub fn work(job: impl FnOnce() + Send + 'static) {
    let mut w = WORK.locked();
    let tx = w.get_or_insert_with(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("launcher-work".into())
            .spawn(move || {
                for j in rx {
                    guard(j);
                }
            })
            .expect("a thread");
        tx
    });
    let _ = tx.send(Box::new(job));
}

static TUNNEL: Mutex<Option<Arc<tunnel::Tunnel>>> = Mutex::new(None);

/// The tunnel, once the start has started it.
pub fn tunnel() -> Option<Arc<tunnel::Tunnel>> {
    TUNNEL.locked().clone()
}

pub fn set_tunnel(t: Arc<tunnel::Tunnel>) {
    *TUNNEL.locked() = Some(t);
}

/// The programs an update renamed aside on Windows (`<name>.<version>.old`, `package_update::swap_folder`) deleted: at the
/// start, and again once the launcher this one took over from (`predecessor`) has ended, its program then in use by
/// nothing; at most a minute on.
fn delete_old_programs(predecessor: u32) {
    let Ok(program) = fastrsc_cli::updater::own_program() else { return };
    let cli = program.with_file_name(if cfg!(windows) { "fastrsc-cli.exe" } else { "fastrsc-cli" });
    let delete = move || {
        fastrsc_cli::updater::delete_old(&program);
        fastrsc_cli::updater::delete_old(&cli);
    };
    delete();
    if predecessor == 0 {
        return;
    }
    std::thread::Builder::new()
        .name("old programs".into())
        .spawn(move || {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
            while fastrsc_cli::running::pid_alive(predecessor) && std::time::Instant::now() < end {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            // Windows lets a program's file go a moment after its process has ended.
            std::thread::sleep(std::time::Duration::from_millis(500));
            delete();
        })
        .expect("a thread");
}

/// The window's program: the options read, a second start sent to the first, the splash shown and the start begun.
pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--version"] {
        fastrsc_cli::say(&format!("FastRSC {}", fastrsc_cli::VERSION));
        return;
    }
    let o = match options::parse(&args) {
        Ok(o) => o,
        Err(m) => {
            fastrsc_cli::warn(&m);
            std::process::exit(2);
        }
    };
    let places = fastrsc_cli::places::Places::current(o.home.as_deref());
    let predecessor = instance::predecessor();
    if instance::shown_elsewhere(&places, predecessor) {
        return;
    }
    let token = match fastrsc_cli::token::MachineToken::load(&fastrsc_cli::token::file(
        std::env::var(fastrsc_cli::token::ENV).ok(),
        &places.folders,
    )) {
        Ok(t) => Arc::new(t),
        Err(m) => {
            fastrsc_cli::warn(&format!("The machine token cannot be read or written: {}", m));
            std::process::exit(1);
        }
    };
    let app = app::App::new(o, places.clone(), token);
    // Once Slint is set up, which making the windows does; before any shows.
    slint::set_xdg_app_id(window::APP_ID).ok();
    set_app(Some(app.clone()));
    app::wire(&app);
    if !instance::hold(&places, predecessor, || ui(|app| app::reopen(app))) {
        return;
    }
    delete_old_programs(predecessor);
    start::begin(&app);
    slint::run_event_loop_until_quit().expect("the event loop");
    app::end();
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_panic_in_a_callback_or_a_job_ends_it_alone() {
        assert_eq!(super::guard(|| -> i32 { panic!("a callback's panic") }), 0);
        assert_eq!(super::guard(|| 7), 7);
        super::work(|| panic!("a job's panic"));
        let (tx, rx) = std::sync::mpsc::channel();
        super::work(move || tx.send(1).unwrap());
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(10)), Ok(1), "the worker went on");
    }
}
