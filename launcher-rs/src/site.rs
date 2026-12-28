//! The website's routes the launcher calls (the launcher's `SiteApi`, docs/launcher.md §4.5). A call rides out a restart of
//! the website: one answered 502, 503 or 504, or whose connection failed, is sent again after 0.5 s, doubling to 4 s, for
//! up to 30 s in all. A call that is not safe to repeat is sent again only when its connection was never made.

use crate::http::{self, Url};
use crate::json::{self, Map, Value};
use crate::store::Machine;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const FIRST_PAUSE_MS: u64 = 500;
pub const LONGEST_PAUSE_MS: u64 = 4000;
pub const PATIENCE_MS: u64 = 30_000;

/// A route's refusal or a failure: the status and the website's code where it answered.
#[derive(Debug, Clone)]
pub enum SiteError {
    Failed { status: u16, code: String, message: String },
    Io(String),
}

impl SiteError {
    pub fn status(&self) -> Option<u16> {
        match self {
            SiteError::Failed { status, .. } => Some(*status),
            SiteError::Io(_) => None,
        }
    }
    pub fn code(&self) -> Option<&str> {
        match self {
            SiteError::Failed { code, .. } => Some(code),
            SiteError::Io(_) => None,
        }
    }
}

impl std::fmt::Display for SiteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SiteError::Failed { message, .. } | SiteError::Io(message) => f.write_str(message),
        }
    }
}

pub type R<T> = Result<T, SiteError>;

fn bad(e: String) -> SiteError {
    SiteError::Io(e)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Character {
    pub account: String,
    pub realm: String,
    pub combat_level: i32,
    pub total_level: i32,
    pub online: Option<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorldLink {
    pub world: i32,
    pub realm: String,
    pub link: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Me {
    /// The user's name as the website shows it, and their label.
    pub user: String,
    pub user_label: String,
    pub session_label: String,
    pub characters: Vec<Character>,
    pub worlds: Vec<WorldLink>,
}

impl Me {
    /// The link of world `world`'s JVM.
    pub fn link(&self, world: i32) -> Option<String> {
        self.worlds.iter().find(|w| w.world == world).map(|w| w.link.clone())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct World {
    pub world: i32,
    pub realm: String,
    pub name: String,
    pub live: bool,
    pub players: i32,
    pub full: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Realm {
    pub key: String,
    pub label: String,
    pub authentic: bool,
    /// Its worlds' tick, the conf's `game_tick`; None where the site does not say.
    pub tick_ms: Option<i64>,
}

/// One of the account's script files, as `/api/launcher/scripts` lists it (docs/hosted-engine.md §12.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptFile {
    pub path: String,
    pub version: i64,
    pub bytes: i64,
    /// The bot API version it is written for.
    pub api: i64,
}

/// One of the account's script files read whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptText {
    pub version: i64,
    pub text: String,
    pub api: i64,
}

fn script_file(f: &Map) -> Result<ScriptFile, String> {
    Ok(ScriptFile {
        path: f.string("path")?,
        version: f.number("version")?,
        bytes: f.number("bytes")?,
        api: f.number("api")?,
    })
}

/// `text` as a URL's query value: each byte but the unreserved ones as `%XX`.
fn query_value(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub struct Device {
    pub device_code: String,
    pub user_code: String,
    pub interval: i64,
    pub expires_in: i64,
}

pub struct SiteApi {
    pub site: String,
    /// The folder the release's manifest is read from, ending `/`.
    pub release: String,
    label: Option<String>,
    relabelled: AtomicBool,
}

/// `/api/site`'s realms.
pub fn parse_realms(o: &Map) -> Result<Vec<Realm>, String> {
    let mut out = Vec::new();
    for r in o.maps("realms")? {
        out.push(Realm {
            key: r.string("realm")?,
            label: r.string_or("label", Some("")).expect("default"),
            authentic: r.is_true("authenticClients"),
            tick_ms: r.number("tickMs").ok().filter(|t| *t > 0),
        });
    }
    Ok(out)
}

/// `/api/worlds`.
pub fn parse_worlds(v: &Value) -> Result<Vec<World>, String> {
    let mut out = Vec::new();
    if let Value::List(l) = v {
        for o in l {
            if let Value::Map(w) = o {
                out.push(World {
                    world: w.number("world")? as i32,
                    realm: w.string_or("realm", Some("")).expect("default"),
                    name: w.string_or("name", Some("")).expect("default"),
                    live: w.is_true("live"),
                    players: if let Some(Value::Long(p)) = w.get("players") { *p as i32 } else { 0 },
                    full: w.is_true("full"),
                });
            }
        }
    }
    Ok(out)
}

/// `/api/launcher/me`, its session's label as it stands.
pub fn parse_me(o: &Map) -> Result<Me, String> {
    let mut characters = Vec::new();
    for c in o.maps("characters")? {
        characters.push(Character {
            account: c.string("account")?,
            realm: c.string("realm")?,
            combat_level: c.number("combatLevel")? as i32,
            total_level: c.number("totalLevel")? as i32,
            online: if let Some(Value::Long(l)) = c.get("online") { Some(*l as i32) } else { None },
        });
    }
    let mut worlds = Vec::new();
    for w in o.maps("worlds")? {
        worlds.push(WorldLink {
            world: w.number("world")? as i32,
            realm: w.string_or("realm", Some("")).expect("default"),
            link: w.string("link")?,
        });
    }
    let session_label = o.map("session")?.string("label")?;
    let user = o.map("user")?;
    Ok(Me {
        user: user.string("name")?,
        user_label: user.string_or("label", Some("")).unwrap_or_default(),
        session_label,
        characters,
        worlds,
    })
}

impl SiteApi {
    pub fn new(site: &str, release: &str, label: Option<String>) -> SiteApi {
        SiteApi { site: site.to_string(), release: release.to_string(), label, relabelled: AtomicBool::new(false) }
    }

    pub fn at(&self, path: &str) -> String {
        format!("{}{}", self.site.strip_suffix('/').unwrap_or(&self.site), path)
    }

    pub async fn device(&self, label: &str) -> R<Device> {
        let body = Map::new().with("label", label).with("kind", "launcher");
        let o = self.post("/api/launcher/device", None, body, false).await?;
        let f = || -> Result<Device, String> {
            Ok(Device {
                device_code: o.string("deviceCode")?,
                user_code: o.string("userCode")?,
                interval: o.number("interval")?,
                expires_in: o.number("expiresIn")?,
            })
        };
        f().map_err(bad)
    }

    pub async fn poll(&self, device_code: &str) -> R<Machine> {
        let o = self.post("/api/launcher/token", None, Map::new().with("deviceCode", device_code), false).await?;
        let f = || -> Result<Machine, String> {
            let m = o.map("session")?;
            Ok(Machine { site: self.site.clone(), token: o.string("token")?, label: m.string("label")? })
        };
        f().map_err(bad)
    }

    pub async fn me(&self, token: &str) -> R<Me> {
        let o = self.get("/api/launcher/me", Some(token)).await?;
        let mut me = parse_me(&o).map_err(bad)?;
        if let Some(label) = &self.label {
            if *label != me.session_label && !self.relabelled.swap(true, Ordering::SeqCst) {
                if let Ok(a) =
                    self.post("/api/launcher/label", Some(token), Map::new().with("label", label.as_str()), true).await
                {
                    if let Ok(l) = a.string("label") {
                        me.session_label = l;
                    }
                }
            }
        }
        Ok(me)
    }

    /// The session ended on the website.
    pub async fn sign_out(&self, token: &str) -> R<()> {
        self.post("/api/launcher/signout", Some(token), Map::new(), true).await.map(|_| ())
    }

    /// The account's script files (`/api/launcher/scripts`).
    pub async fn scripts(&self, token: &str) -> R<Vec<ScriptFile>> {
        let o = self.get("/api/launcher/scripts", Some(token)).await?;
        let f = || -> Result<Vec<ScriptFile>, String> { o.maps("files")?.into_iter().map(script_file).collect() };
        f().map_err(bad)
    }

    /// The account's script file at `path`, whole.
    pub async fn script(&self, token: &str, path: &str) -> R<ScriptText> {
        let o = self.get(&format!("/api/launcher/scripts/file?path={}", query_value(path)), Some(token)).await?;
        let f = || -> Result<ScriptText, String> {
            Ok(ScriptText { version: o.number("version")?, text: o.string("text")?, api: o.number("api")? })
        };
        f().map_err(bad)
    }

    /// `text` written at `path` on version `base` (0 for a new file), for bot API `api`: the file as listed now. 409
    /// `stale` where the account's is no longer of `base`.
    pub async fn write_script(&self, token: &str, path: &str, text: &str, base: i64, api: u32) -> R<ScriptFile> {
        let body = Map::new()
            .with("path", path)
            .with("text", text)
            .with("base", Value::Long(base))
            .with("api", Value::Long(i64::from(api)));
        let b = json::write(&Value::Map(body)).into_bytes();
        let r = self.send("PUT", &self.at("/api/launcher/scripts/file"), Some(token), Some(b), false).await?;
        let o = json::object(&String::from_utf8_lossy(&r.body)).map_err(bad)?;
        script_file(&o).map_err(bad)
    }

    /// The account's script file at `path` deleted, on version `base`.
    pub async fn delete_script(&self, token: &str, path: &str, base: i64) -> R<()> {
        let body = Map::new().with("path", path).with("base", Value::Long(base));
        self.post("/api/launcher/scripts/delete", Some(token), body, false).await.map(|_| ())
    }

    pub async fn worlds(&self) -> R<Vec<World>> {
        let r = self.send("GET", &self.at("/api/worlds"), None, None, true).await?;
        let v = json::parse(&String::from_utf8_lossy(&r.body)).map_err(bad)?;
        parse_worlds(&v).map_err(bad)
    }

    pub async fn realms(&self) -> R<Vec<Realm>> {
        let o = self.get("/api/site", None).await?;
        parse_realms(&o).map_err(bad)
    }

    /// A file beside the manifest by its name, its bytes; at most `max`.
    pub async fn download(&self, name: &str, max: u64) -> R<Vec<u8>> {
        let url = Url::parse(&self.release).and_then(|u| u.resolve(name)).map_err(bad)?;
        let r = self.send_url("GET", url, None, None, true, max as usize + 1).await?;
        if r.body.len() as u64 > max {
            return Err(SiteError::Io(format!("{} is larger than {} bytes", name, max)));
        }
        Ok(r.body)
    }

    /// Where an artifact of the release is: a GitHub release's own tag's asset, else beside the manifest.
    pub fn file(&self, tag: &str, asset: &str) -> String {
        let latest = "/releases/latest/download/";
        match self.release.strip_suffix(latest) {
            Some(repo) => format!("{}/releases/download/{}/{}", repo, tag, asset),
            None => format!("{}{}", self.release, asset),
        }
    }

    /// An artifact's bytes, at most `size`.
    pub async fn fetch_artifact(&self, tag: &str, asset: &str, size: u64) -> R<Vec<u8>> {
        let url = Url::parse(&self.file(tag, asset)).map_err(bad)?;
        let r = http::send(http::Request {
            method: "GET",
            url,
            headers: vec![],
            body: None,
            timeout: Duration::from_secs(30 * 60),
            max: size as usize,
        })
        .await
        .map_err(|e| SiteError::Io(e.to_string()))?;
        if r.status != 200 {
            return Err(SiteError::Failed {
                status: r.status,
                code: "download".into(),
                message: format!("{}: HTTP {}", asset, r.status),
            });
        }
        Ok(r.body)
    }

    /// An artifact streamed into `to`, at most the size the manifest signed: a longer answer is refused once it passes
    /// it, so a server cannot fill the disk. `progress` hears the bytes written and the signed size at each block.
    pub async fn download_to(
        &self,
        a: &crate::release::Artifact,
        to: &std::path::Path,
        progress: &mut dyn FnMut(u64, u64),
    ) -> R<()> {
        use std::io::Write;
        let url = Url::parse(&self.file(&a.tag, &a.asset)).map_err(bad)?;
        let size = a.size.max(0) as u64;
        let mut out: Option<std::fs::File> = None;
        let mut total = 0u64;
        let mut write = |b: &[u8]| -> Result<(), String> {
            if out.is_none() {
                out = Some(std::fs::File::create(to).map_err(|e| crate::files::message(&e, to))?);
            }
            total += b.len() as u64;
            if total > size {
                return Err(format!("{} is larger than the release's {} bytes", a.asset, a.size));
            }
            out.as_mut().expect("opened").write_all(b).map_err(|e| crate::files::message(&e, to))?;
            progress(total, size);
            Ok(())
        };
        let status = http::stream(url, Duration::from_secs(30 * 60), &mut write)
            .await
            .map_err(|e| SiteError::Io(e.to_string()))?;
        if status != 200 {
            return Err(SiteError::Failed {
                status,
                code: "download".into(),
                message: format!("{}: HTTP {}", a.asset, status),
            });
        }
        if out.is_none() {
            std::fs::File::create(to).map_err(|e| SiteError::Io(crate::files::message(&e, to)))?;
        }
        Ok(())
    }

    async fn get(&self, path: &str, token: Option<&str>) -> R<Map> {
        let r = self.send("GET", &self.at(path), token, None, true).await?;
        json::object(&String::from_utf8_lossy(&r.body)).map_err(bad)
    }

    async fn post(&self, path: &str, token: Option<&str>, body: Map, repeatable: bool) -> R<Map> {
        let b = json::write(&Value::Map(body)).into_bytes();
        let r = self.send("POST", &self.at(path), token, Some(b), repeatable).await?;
        json::object(&String::from_utf8_lossy(&r.body)).map_err(bad)
    }

    async fn send(
        &self,
        method: &str,
        url: &str,
        token: Option<&str>,
        body: Option<Vec<u8>>,
        repeatable: bool,
    ) -> R<http::Response> {
        let url = Url::parse(url).map_err(bad)?;
        self.send_url(method, url, token, body, repeatable, 64 * 1024 * 1024).await
    }

    /// The request's 2xx answer, sent again through a restart as the class says; else its last failure.
    async fn send_url(
        &self,
        method: &str,
        url: Url,
        token: Option<&str>,
        body: Option<Vec<u8>>,
        repeatable: bool,
        max: usize,
    ) -> R<http::Response> {
        let start = Instant::now();
        let mut pause = FIRST_PAUSE_MS;
        loop {
            let mut headers = vec![("Accept", "application/json".to_string())];
            if body.is_some() {
                headers.push(("Content-Type", "application/json".to_string()));
            }
            if let Some(t) = token {
                headers.push(("Authorization", format!("Bearer {}", t)));
            }
            let r = http::send(http::Request {
                method,
                url: url.clone(),
                headers,
                body: body.clone(),
                timeout: Duration::from_secs(30),
                max,
            })
            .await;
            let (failure, again) = match r {
                Ok(r) if r.status / 100 == 2 => return Ok(r),
                Ok(r) => {
                    let again = repeatable && matches!(r.status, 502..=504);
                    (failed(&r), again)
                }
                Err(http::Error::Connect(m)) => (SiteError::Io(m), true),
                Err(http::Error::Other(m)) => (SiteError::Io(m), repeatable),
            };
            if !again || start.elapsed().as_millis() as u64 + pause > PATIENCE_MS {
                return Err(failure);
            }
            tokio::time::sleep(Duration::from_millis(pause)).await;
            pause = std::cmp::min(pause * 2, LONGEST_PAUSE_MS);
        }
    }
}

/// A refusal's status and the website's error code and message, or the status alone.
fn failed(r: &http::Response) -> SiteError {
    let body = String::from_utf8_lossy(&r.body[..std::cmp::min(r.body.len(), 64 * 1024)]).into_owned();
    let mut code = format!("http_{}", r.status);
    let mut message = format!("HTTP {}", r.status);
    if let Ok(e) = json::object(&body) {
        code = e.string_or("error", Some(&code)).expect("default");
        message = e.string_or("message", Some(&message)).expect("default");
    }
    SiteError::Failed { status: r.status, code, message }
}
