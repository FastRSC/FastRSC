//! The launcher with no window (docs/launcher-tunnel.md §10, the launcher's `Headless`): `tunnel` updates, signs in by
//! the device codes it prints, prints what a client connects with once the realms' ports are bound, and holds the ports
//! and the links until it is stopped; the rest do what the window's controls do, on the same files. Standard output
//! carries what it says, standard error what went wrong.

use crate::characters::{self, Characters, WriteError};
use crate::client_configs;
use crate::control::{self, Control};
use crate::folder_files;
use crate::jstr;
use crate::package::{self, Package};
use crate::places::{self, Places};
use crate::props::Props;
use crate::release;
use crate::running;
use crate::site::{Realm, SiteApi, SiteError};
use crate::store::{Machine, MachineStore};
use crate::token::MachineToken;
use crate::tunnel::{self, Fix, Tunnel};
use crate::updater;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const COMMANDS: [&str; 7] = ["tunnel", "token", "characters", "world", "ports", "connection", "version"];

pub const USAGE: &str = "usage: fastrsc-cli tunnel [--no-update] | token [--regenerate] | characters | world <character> <realm> <n|default> | ports [<realm> <port>] | connection <realm> [<character>] | version";

/// The first wait after a sign-in that failed other than by its code lapsing or being refused; the longest.
pub const FIRST_WAIT_MS: u64 = 2_000;
pub const MAX_WAIT_MS: u64 = 60_000;

fn out(s: &str) {
    crate::say(s);
}

fn err(s: &str) {
    crate::warn(s);
}

pub struct Headless {
    pub api: Arc<SiteApi>,
    pub places: Places,
    pub trusted: Vec<Vec<u8>>,
    pub token: Arc<MachineToken>,
    pub label: String,
    pub version: String,
    pub bind: IpAddr,
    /// The command line, as a newer program is started with it.
    pub args: Vec<String>,
}

/// A command's failure: the status it ends with after saying why.
pub type Status = i32;

fn usage() -> Status {
    err(USAGE);
    2
}

impl Headless {
    /// `command` with its `words`: the exit status.
    pub async fn run(&self, command: &str, words: &[String]) -> Status {
        let flags: &[&str] = match command {
            "tunnel" => &["--no-update", "--control"],
            "token" => &["--regenerate"],
            _ => &[],
        };
        for w in words {
            if w.starts_with("--") && !flags.contains(&w.as_str()) {
                err(&format!("unknown option {}", w));
                return usage();
            }
        }
        let r = match command {
            "tunnel" => {
                if words.iter().any(|w| w == "--control")
                    && words.iter().all(|w| w == "--control" || w == "--no-update")
                {
                    crate::control::run(self).await
                } else if words.iter().all(|w| w == "--no-update") {
                    self.tunnel(words.is_empty()).await
                } else {
                    Ok(usage())
                }
            }
            "token" => self.token_command(words),
            "characters" => self.characters(words),
            "world" => self.world(words),
            "ports" => self.ports(words).await,
            "connection" => self.connection(words).await,
            _ => Ok(usage()),
        };
        match r {
            Ok(s) => s,
            Err(m) => {
                err(&m);
                1
            }
        }
    }

    fn token_command(&self, words: &[String]) -> Result<Status, String> {
        if words == ["--regenerate"] {
            let t = self.token.regenerate()?;
            client_configs::token_everywhere(
                updater::cached(&self.places, &self.trusted).as_ref(),
                &self.places.folders,
                &t,
            )?;
            out(&t);
            return Ok(0);
        }
        if !words.is_empty() {
            return Ok(usage());
        }
        out(&self.token.token());
        Ok(0)
    }

    fn characters(&self, words: &[String]) -> Result<Status, String> {
        if !words.is_empty() {
            return Ok(usage());
        }
        let c = Characters::new(&self.places.folders);
        for realm in c.realms()? {
            for name in c.names(&realm)? {
                let world = c.read(&name, &realm)?;
                out(&format!("{}  {}{}", realm, name, world.map(|w| format!("  world={}", w)).unwrap_or_default()));
            }
        }
        Ok(0)
    }

    fn world(&self, words: &[String]) -> Result<Status, String> {
        if words.len() != 3 {
            return Ok(usage());
        }
        let world = jstr::lower_root(&words[2]);
        if world != characters::DEFAULT && !characters::number(&world) {
            err(&format!("a world is a number or default: {}", words[2]));
            return Ok(2);
        }
        let realm = jstr::lower_root(&words[1]);
        let c = Characters::new(&self.places.folders);
        match c.write(&words[0], &realm, &world) {
            Ok(()) => {}
            Err(WriteError::Io(m)) => return Err(m),
            Err(WriteError::Argument(m)) => {
                err(&format!("Exception in thread \"main\" java.lang.IllegalArgumentException: {}", m));
                return Ok(1);
            }
        }
        out(&format!("{}  {}  world={}", places::realm_folder(&realm), words[0], world));
        Ok(0)
    }

    /// The window's Custom: what a client of the user's own logs in to `realm`'s port with.
    async fn connection(&self, words: &[String]) -> Result<Status, String> {
        if words.is_empty() || words.len() > 2 {
            return Ok(usage());
        }
        let realm = jstr::lower_root(&words[0]);
        let settings = self.settings();
        let port: Option<i64> = match self.api.realms().await {
            Ok(realms) => ports(&settings, &realms).into_iter().find(|p| p.0 == realm).map(|p| p.1 as i64),
            Err(_) => match settings.get(&format!("port.{}", realm)) {
                None => None,
                Some(v) => match crate::release::parse_long(jstr::strip(v)) {
                    Some(n) if n >= i32::MIN as i64 && n <= i32::MAX as i64 => Some(n),
                    _ => {
                        err(&format!(
                            "Exception in thread \"main\" java.lang.NumberFormatException: For input string: \"{}\"",
                            jstr::strip(v)
                        ));
                        return Ok(1);
                    }
                },
            },
        };
        let Some(port) = port else {
            err(&format!("no realm {}", realm));
            return Ok(2);
        };
        let rsa = tunnel::launcher_keys();
        out(&format!("host {}", folder_files::HOST));
        out(&format!("port {}", port));
        if words.len() == 2 {
            out(&format!("username {}", words[1]));
        }
        out(&format!("password {}", self.token.token()));
        out(&format!("rsa-exponent {}", rsa.exponent));
        out(&format!("rsa-modulus {}", rsa.modulus));
        Ok(0)
    }

    async fn ports(&self, words: &[String]) -> Result<Status, String> {
        let mut settings = self.settings();
        if words.len() == 2 {
            let realm = jstr::lower_root(&words[0]);
            let v = &words[1];
            let ok = !v.is_empty() && v.len() <= 5 && v.bytes().all(|b| b.is_ascii_digit()) && {
                let n: u32 = v.parse().unwrap_or(0);
                (1..=65535).contains(&n)
            };
            if !ok {
                err(&format!("a port is a number from 1 to 65535: {}", v));
                return Ok(2);
            }
            settings.set(&format!("port.{}", realm), v);
            let f = self.places.settings_file();
            std::fs::create_dir_all(&self.places.config).map_err(|e| crate::files::message(&e, &self.places.config))?;
            let text = settings.store(
                "fastrsc launcher: the last choices and the realms' ports",
                &crate::props::java_date_now(),
                crate::EOL,
            );
            std::fs::write(&f, text).map_err(|e| crate::files::message(&e, &f))?;
            out(&format!("{} {} (from the next start)", realm, v));
            return Ok(0);
        }
        if !words.is_empty() {
            return Ok(usage());
        }
        let realms = match self.api.realms().await {
            Ok(r) => r,
            Err(e) => {
                err(&format!("The website cannot be reached ({}): the ports set here alone", e));
                Vec::new()
            }
        };
        let mut list: Vec<(String, i64)> = ports(&settings, &realms).into_iter().map(|(k, v)| (k, v as i64)).collect();
        let _ = &list;
        for k in string_property_names(&settings) {
            if let Some(realm) = k.strip_prefix("port.") {
                if !list.iter().any(|p| p.0 == realm) {
                    let v = jstr::strip(settings.get(&k).unwrap_or(""));
                    match v.parse::<i32>() {
                        Ok(n) => list.push((realm.to_string(), n as i64)),
                        Err(_) => {
                            err(&format!(
                                "Exception in thread \"main\" java.lang.NumberFormatException: For input string: \"{}\"",
                                v
                            ));
                            return Ok(1);
                        }
                    }
                }
            }
        }
        for (realm, port) in list {
            out(&format!("{} {}", realm, port));
        }
        Ok(0)
    }

    fn settings(&self) -> Props {
        settings(&self.places)
    }

    /// The release checked, a newer program run in this one's place, else the data folder claimed (a second tunnel is
    /// refused), signed in, the ports bound and what a client connects with printed, then the ports and the links held
    /// until the process is stopped. Its control port (`control`) serves a window that attaches.
    async fn tunnel(&self, update: bool) -> Result<Status, String> {
        if let Some(r) = running::find(&self.places, running::TUNNEL) {
            return Err(running::already(r.pid));
        }
        if let Some(status) = self.check_release(update).await {
            return Ok(status);
        }
        // Hooked before the sign-in, so a stop while it waits for one is as clean as a stop once the ports are open.
        crate::signals::hook();
        let (listener, port) = control::bind().await?;
        let c = Control::new(running::secret(), &self.places);
        let _claim = running::claim(&self.places, running::TUNNEL, port, &c.secret)?;
        let store = MachineStore::new(&self.places.machine_file());
        let session: Arc<Mutex<Option<Machine>>> = Arc::new(Mutex::new(None));
        let log: crate::botlink::link::Log = Arc::new(|l: &str| crate::say(l));
        let t = Tunnel::new(
            self.api.clone(),
            session.clone(),
            self.token.clone(),
            Characters::new(&self.places.folders),
            log.clone(),
            tunnel::link_options(log),
            self.bind,
        );
        control::serve(listener, c.clone(), t.clone());
        let opened = tokio::select! {
            r = self.open(&store, &session, &t, &c) => r,
            _ = c.stopped() => Ok(true),
        };
        match opened {
            Ok(true) => {}
            Ok(false) => {
                t.close().await;
                return Ok(1);
            }
            Err(m) => {
                t.close().await;
                return Err(m);
            }
        }
        loop {
            tokio::select! {
                _ = c.stopped() => break,
                _ = c.woken() => {}
                _ = tokio::time::sleep(Duration::from_secs(5)) => {}
            }
            if c.take_signout() {
                // Asked by a window attached: signed out, and a new code follows.
                let m = session.lock().expect("session").take();
                if let Some(m) = m {
                    let _ = self.api.sign_out(&m.token).await;
                }
                let _ = store.clear();
                t.signed_out().await;
                c.signed_in(false);
                c.read(&t);
                out("Signed out.");
                let news = self.news(&c);
                let m = tokio::select! {
                    m = self.sign_in(&store, &news) => m,
                    _ = c.stopped() => break,
                };
                *session.lock().expect("session") = Some(m);
                c.signed_in(true);
            }
            let refreshed = tokio::select! {
                r = t.refresh() => r,
                _ = c.stopped() => break,
            };
            match refreshed {
                Ok(()) => c.read(&t),
                Err(SiteError::Failed { status: 401, .. }) => {
                    err("Signed out by the website: run it again to sign in.");
                    let _ = store.clear();
                    t.close().await;
                    return Ok(1);
                }
                Err(e) => {
                    c.site_failed(&e);
                    match e {
                        SiteError::Failed { .. } => err(&e.to_string()),
                        _ => err(&format!("The website cannot be reached: {}", e)),
                    }
                }
            }
        }
        t.close().await;
        Ok(0)
    }

    /// What a sign-in tells, printed and in the control port's state.
    fn news<'a>(&'a self, c: &'a Control) -> impl Fn(SignInNews) + Send + Sync + 'a {
        move |n| match n {
            SignInNews::Code(code) => {
                out(&format!("Sign in: open {} and enter {}", self.api.at("/link"), code));
                c.code(code);
            }
            SignInNews::Failed(m) => {
                err(&format!("Not signed in: {}", m));
                c.sign_in_failed(&format!("Not signed in: {}", m));
            }
            SignInNews::Approved => out("Signed in."),
        }
    }

    /// Signed in, the website read, the ports bound and what a client connects with printed: true; false when no port
    /// could be bound.
    async fn open(
        &self,
        store: &MachineStore,
        session: &Arc<Mutex<Option<Machine>>>,
        t: &Arc<Tunnel>,
        c: &Control,
    ) -> Result<bool, String> {
        *session.lock().expect("session") = store.load(&self.api.site)?;
        let signed_in = session.lock().expect("session").is_some();
        c.signed_in(signed_in);
        if !signed_in {
            // The website read first, for a window that attaches while the sign-in waits.
            match t.refresh().await {
                Ok(()) => c.read(t),
                Err(e) => c.site_failed(&e),
            }
        }
        loop {
            if session.lock().expect("session").is_none() {
                let m = self.sign_in(store, &self.news(c)).await;
                *session.lock().expect("session") = Some(m);
                c.signed_in(true);
            }
            match t.refresh().await {
                Ok(()) => {
                    c.read(t);
                    break;
                }
                Err(SiteError::Failed { status: 401, .. }) => {
                    out("Signed out by the website.");
                    store.clear()?;
                    *session.lock().expect("session") = None;
                    c.signed_in(false);
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        let wanted = ports(&self.settings(), &t.directory().realms);
        if let Some((_, p)) = wanted.iter().find(|w| !(0..=65535).contains(&w.1)) {
            err(&format!("Exception in thread \"main\" java.lang.IllegalArgumentException: port out of range:{}", p));
            return Ok(false);
        }
        let wanted: Vec<(String, u16)> = wanted.into_iter().map(|(k, p)| (k, p as u16)).collect();
        let failed = t.listen(&wanted);
        let said = tunnel::say_all(&failed, Fix::Cli);
        c.bound(t, failed);
        if t.ports().is_empty() {
            err(&said.unwrap_or_else(|| "No realm's port could be bound.".into()));
            return Ok(false);
        }
        if let Some(m) = said {
            out(&m);
        }
        self.connect_with(t);
        Ok(true)
    }

    /// Sign-ins one after another until one is approved: each code told with the page to enter it on, a lapsed or
    /// refused one replaced at once, a failure told and tried again.
    pub async fn sign_in(&self, store: &MachineStore, news: &(dyn Fn(SignInNews) + Send + Sync)) -> Machine {
        let mut wait = FIRST_WAIT_MS;
        loop {
            let mut shown = false;
            match self.sign_in_once(store, &mut shown, news).await {
                Ok(m) => {
                    news(SignInNews::Approved);
                    return m;
                }
                Err(SignInError::Lapsed | SignInError::Denied) => wait = FIRST_WAIT_MS,
                Err(SignInError::Failed(m)) => {
                    if shown {
                        wait = FIRST_WAIT_MS;
                    }
                    news(SignInNews::Failed(&m));
                    tokio::time::sleep(Duration::from_millis(wait)).await;
                    wait = std::cmp::min(MAX_WAIT_MS, wait * 2);
                }
            }
        }
    }

    async fn sign_in_once(
        &self,
        store: &MachineStore,
        shown: &mut bool,
        news: &(dyn Fn(SignInNews) + Send + Sync),
    ) -> Result<Machine, SignInError> {
        let d = self.api.device(&self.label).await.map_err(|e| SignInError::Failed(e.to_string()))?;
        *shown = true;
        news(SignInNews::Code(&d.user_code));
        let deadline =
            Instant::now() + std::cmp::min(Duration::from_secs(600), Duration::from_secs(d.expires_in.max(0) as u64));
        let mut interval = std::cmp::max(1, d.interval) as u64 * 1000;
        loop {
            tokio::time::sleep(Duration::from_millis(interval)).await;
            match self.api.poll(&d.device_code).await {
                Ok(m) => {
                    store.save(&m).map_err(SignInError::Failed)?;
                    return Ok(m);
                }
                Err(SiteError::Failed { code, status, message }) => match code.as_str() {
                    "authorization_pending" => {}
                    "slow_down" => interval += 5000,
                    "expired_token" => return Err(SignInError::Lapsed),
                    "access_denied" => return Err(SignInError::Denied),
                    _ => return Err(SignInError::Failed(SiteError::Failed { code, status, message }.to_string())),
                },
                Err(e) => return Err(SignInError::Failed(e.to_string())),
            }
            if Instant::now() > deadline {
                return Err(SignInError::Lapsed);
            }
        }
    }

    /// What a client connects with, once the ports are bound.
    fn connect_with(&self, t: &Tunnel) {
        let bound = t.ports();
        for r in &t.directory().realms {
            let key = jstr::lower_root(&r.key);
            if let Some(p) = bound.iter().find(|b| b.0 == key) {
                out(&format!("{:<14}127.0.0.1:{}", key, p.1));
            }
        }
        let rsa = tunnel::launcher_keys();
        out("username      the character's name");
        out(&format!("password      {}", self.token.token()));
        out(&format!("rsa-exponent  {}", rsa.exponent));
        out(&format!("rsa-modulus   {}", rsa.modulus));
        out(&format!("values        {}", self.places.folders.join(places::LAUNCHER_FILE).display()));
        out(&format!("readme        {}", self.places.folders.join(places::README_FILE).display()));
    }

    /// The latest release, checked and recorded; a newer program installed and run in this one's place before anything
    /// is bound: its exit status. A check, an install or a start that fails is said, and this one runs on: None.
    async fn check_release(&self, update: bool) -> Option<Status> {
        let r = match updater::take(&self.api, &self.trusted, &self.places).await {
            Ok(r) => r,
            Err(m) => {
                err(&format!("No release checked: {}", m));
                return None;
            }
        };
        if updater::source_build(&self.version) {
            out(&updater::source_build_line(&r));
            return None;
        }
        let Some(newer) = updater::newer(&r, &self.version) else {
            out(&format!("Launcher {}: the latest.", self.version));
            return None;
        };
        if !update {
            out(&format!("Launcher {} is out (this is {}).", newer, self.version));
            return None;
        }
        let program = match updater::own_program() {
            Ok(p) => p,
            Err(m) => {
                err(&format!("Launcher {} could not be installed: {}", newer, m));
                return None;
            }
        };
        let pkg = package::of(&program);
        if let Some(advice) = package::advice(&pkg) {
            out(&format!("Launcher {} is out (this is {}). {}", newer, self.version, advice));
            return None;
        }
        out(&format!("Launcher {} is out (this is {}): updating.", newer, self.version));
        let installed = if let Package::MacosApp(app) = &pkg {
            let os_arch = (crate::platform::os(), crate::platform::arch());
            let Some(a) = r.launcher.as_ref().and_then(|l| l.package_for(release::MACOS_APP, os_arch.0, os_arch.1))
            else {
                err(&format!("Launcher {} has no macOS app for {}-{}.", newer, os_arch.0, os_arch.1));
                return None;
            };
            package::update_app(&self.api, &a.artifact, app).await
        } else {
            let Some(a) = updater::native(&r) else {
                err(&format!(
                    "Launcher {} has no native fastrsc-cli for {}-{}.",
                    newer,
                    crate::platform::os(),
                    crate::platform::arch()
                ));
                return None;
            };
            updater::install(&self.api, &a, &program, &self.version).await
        };
        if let Err(m) = installed {
            err(&format!("Launcher {} could not be installed: {}", newer, m));
            return None;
        }
        match updater::run_successor(&program, &self.args, &self.version).await {
            Some(s) => Some(s),
            None => {
                err(&format!("Launcher {} could not be started.", newer));
                None
            }
        }
    }
}

/// What a sign-in has to tell, as it goes.
pub enum SignInNews<'a> {
    /// A code to enter on the website's `/link` page.
    Code(&'a str),
    /// A try that failed other than by its code lapsing or being refused, and is tried again.
    Failed(&'a str),
    Approved,
}

enum SignInError {
    Lapsed,
    Denied,
    Failed(String),
}

/// The window's settings, the realms' ports among them; none when they cannot be read.
pub fn settings(places: &Places) -> Props {
    let f = places.settings_file();
    if f.is_file() {
        if let Ok(text) = crate::files::read_string(&f) {
            if let Ok(p) = Props::load(&text) {
                return p;
            }
        }
    }
    Props::new()
}

/// Each realm's port: the settings' `port.<realm>`, else its default.
pub fn ports(settings: &Props, realms: &[Realm]) -> Vec<(String, i32)> {
    tunnel::default_ports(realms)
        .into_iter()
        .map(|(k, port)| {
            let v = settings
                .get(&format!("port.{}", k))
                .map(|v| jstr::strip(v).to_string())
                .unwrap_or_else(|| port.to_string());
            let p = match v.parse::<i32>() {
                Ok(n) => n,
                Err(_) => port as i32,
            };
            (k, p)
        })
        .collect()
}

/// `Properties.stringPropertyNames()`: a `HashMap`'s keys, in its order.
fn string_property_names(p: &Props) -> Vec<String> {
    let n = p.0.len();
    let mut cap = 16usize;
    while n as f64 > cap as f64 * 0.75 {
        cap *= 2;
    }
    let hash = |s: &str| -> i32 {
        let mut h: i32 = 0;
        for u in s.encode_utf16() {
            h = h.wrapping_mul(31).wrapping_add(u as i32);
        }
        h
    };
    let mut keys: Vec<(usize, u32, String)> =
        p.0.iter()
            .map(|(k, _)| {
                let h = hash(k) as u32;
                let spread = h ^ (h >> 16);
                ((spread as usize) & (cap - 1), spread & 0x7FFF_FFFF, k.clone())
            })
            .collect();
    keys.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    keys.into_iter().map(|k| k.2).collect()
}
