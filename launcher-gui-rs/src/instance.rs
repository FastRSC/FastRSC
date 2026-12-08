//! One window a data folder (docs/launcher-tunnel.md §10.3), on launcher-rs's `running`: a second start asks the window
//! running there to show itself and ends; else this window serves its port and claims the folder, now or, while another
//! holds it, once that one ends. A launcher started in another's place (an update, Restart to update) names that one's
//! pid in `FASTRSC_LAUNCHER_SUCCEEDS`: its window is not shown, but waited for.

use fastrsc_cli::places::Places;
use fastrsc_cli::running::{self, Claim};
use fastrsc_cli::sync::Locked;
use std::sync::Mutex;
use std::time::Duration;

static CLAIM: Mutex<Option<Claim>> = Mutex::new(None);

/// The pid of the launcher this one was started in the place of; 0 for none.
pub fn predecessor() -> u32 {
    std::env::var(crate::update::SUCCEEDS).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

/// Whether a window runs in `places`' data folder, not `predecessor`'s.
pub fn elsewhere(places: &Places, predecessor: u32) -> bool {
    running::find(places, running::WINDOW).is_some_and(|r| r.pid != predecessor)
}

/// Whether the window running in `places`' data folder, not `predecessor`'s, was asked to show itself: this start is
/// to end.
pub fn shown_elsewhere(places: &Places, predecessor: u32) -> bool {
    elsewhere(places, predecessor) && running::show_window(places)
}

/// This window's port served, `show` called (on the port's thread) for each later start, and the folder claimed for it;
/// false when another window started at the same moment claimed it first and was shown instead, or left as it is by a
/// start in the tray (`hidden`): this start is to end.
pub fn hold(places: &Places, predecessor: u32, hidden: bool, show: impl Fn() + Send + 'static) -> bool {
    let secret = running::secret();
    let Ok(listener) = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)) else { return true };
    let Ok(port) = listener.local_addr().map(|a| a.port()) else { return true };
    running::serve_window(listener, secret.clone(), show);
    if keep(places, port, &secret) {
        return true;
    }
    if predecessor == 0 {
        for _ in 0..30 {
            let ended = if hidden { elsewhere(places, 0) } else { running::show_window(places) };
            if ended {
                return false;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let places = places.clone();
    std::thread::Builder::new()
        .name("window claim".into())
        .spawn(move || {
            while !keep(&places, port, &secret) {
                std::thread::sleep(Duration::from_millis(250));
            }
        })
        .expect("a thread");
    true
}

fn keep(places: &Places, port: u16, secret: &str) -> bool {
    match running::claim(places, running::WINDOW, port, secret) {
        Ok(c) => {
            *CLAIM.locked() = Some(c);
            true
        }
        Err(_) => false,
    }
}

/// The folder let go, the record removed: before the process ends, which runs no destructor.
pub fn release() {
    CLAIM.locked().take();
}
