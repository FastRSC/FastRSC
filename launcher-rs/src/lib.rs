//! fastrsc's headless launcher, `fastrsc-cli` (docs/launcher-tunnel.md §10): the Java CLI's commands, files and wire,
//! natively.

pub mod app_move;
pub mod botlink;
pub mod characters;
pub mod client_configs;
pub mod control;
pub mod files;
pub mod folder_files;
pub mod headless;
pub mod http;
pub mod json;
pub mod jstr;
pub mod lab;
pub mod label;
pub mod login_item;
pub mod notices;
pub mod package;
pub mod places;
pub mod platform;
pub mod props;
pub mod release;
pub mod running;
pub mod signals;
pub mod signin;
pub mod site;
pub mod store;
pub mod sync;
pub mod tls;
pub mod token;
pub mod tunnel;
pub mod updater;
pub mod zip;

/// The game's protocol before a login, the crate the server's port shares (`rust/prelogin`).
pub use fastrsc_prelogin as prelogin;

/// The line separator Java's `BufferedWriter.newLine` writes.
#[cfg(windows)]
pub const EOL: &str = "\r\n";
#[cfg(not(windows))]
pub const EOL: &str = "\n";

/// This build's version: a release's dotted numbers, or `source`.
pub const VERSION: &str = match option_env!("FASTRSC_LAUNCHER_VERSION") {
    Some(v) => v,
    None => "source",
};

/// What `fastrsc-cli --version` prints: `fastrsc-cli <version>`.
pub fn version_line() -> String {
    format!("fastrsc-cli {}", VERSION)
}

type Tee = Box<dyn Fn(&str, bool) + Send + Sync>;
static COPY: std::sync::OnceLock<Tee> = std::sync::OnceLock::new();

/// From now on each line `say` and `warn` write also given to `copy`, with whether it is an error: the window's log. Set
/// once; later calls change nothing.
pub fn copy_output(copy: impl Fn(&str, bool) + Send + Sync + 'static) {
    let _ = COPY.set(Box::new(copy));
}

/// `System.out.println`: a line and the system's line separator.
pub fn say(line: &str) {
    use std::io::Write;
    if let Some(c) = COPY.get() {
        c(line, false);
    }
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(line.as_bytes());
    let _ = o.write_all(EOL.as_bytes());
    let _ = o.flush();
}

/// `System.err.println`.
pub fn warn(line: &str) {
    use std::io::Write;
    if let Some(c) = COPY.get() {
        c(line, true);
    }
    let mut o = std::io::stderr().lock();
    let _ = o.write_all(line.as_bytes());
    let _ = o.write_all(EOL.as_bytes());
}
