//! `PlayEndpoints`: the browser game client, when the settings name one (`MapSettings.Play`); 404 otherwise. The
//! page, `GET /play/web`, is the website's (its home page's route, `SiteBoot`): the site's top bar and the client in a
//! frame, `GET /play/web/frame?world=<n>`, which runs it against that world with the client's own login, or, given
//! `&character=<account name>` of a signed-in user's character, logged in as it with a login token the frame asks
//! the website for (`POST /api/play/token`); signed out, each sends the browser to the sign-in itself, the page from
//! its session and the frame when the website mints it no token. `/play` redirects to the page. `GET /api/play`
//! answers the worlds that have a link as `[{"world", "name", "realm", "link"}]`, in the settings' order, `link` the
//! URL of the link of the game process serving the world and `name` the world's in its world list
//! ([`GameSite`]); the client's files
//! are at `/play/web/client/`. The frame takes a world's number alone and connects only where the website says, so
//! no link points the client, and the token given it, anywhere else.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use fastrsc_map::json::Value;

use crate::http::{Body, Entity, Failure, Reply, Resources, Site};
use crate::map::game_site::{self, GameSite};
use crate::map::map_settings::MapSettings;

/// The frame's page, under the classpath.
const FRAME: &str = "fastrsc/web/map/play/frame.html";
pub const CLIENT: &str = "/play/web/client/";

pub struct PlayEndpoints {
    settings: Arc<MapSettings>,
    worlds: Arc<GameSite>,
    /// The directory holding the jar's resources (`fastrsc/web/…`).
    classpath: PathBuf,
}

impl PlayEndpoints {
    pub fn new(settings: Arc<MapSettings>, worlds: Arc<GameSite>, classpath: PathBuf) -> PlayEndpoints {
        PlayEndpoints { settings, worlds, classpath }
    }

    /// The routes, in the class's order.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["GET"], &["/play", "/play/"], move |req, _| {
            if me.settings.play.is_none() {
                return Ok(Reply::Entity(Entity::new(404)));
            }
            let q = req.query().map_or(String::new(), |q| format!("?{q}"));
            Ok(Reply::Entity(Entity::new(302).header("Location", &format!("/play/web{q}"))))
        })?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/play/web/frame"], move |_, _| me.frame())?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/play"], move |_, _| me.worlds())
    }

    fn frame(&self) -> Result<Reply, Failure> {
        if self.settings.play.is_none() {
            return Ok(Reply::Entity(Entity::new(404)));
        }
        // FRAME is not on the classpath: an IOException.
        let bytes = std::fs::read(self.classpath.join(FRAME)).map_err(|_| Failure::Thrown(500))?;
        Ok(Reply::Entity(
            Entity::new(200)
                .header("Content-Type", "text/html;charset=UTF-8")
                .header("Cache-Control", "no-cache")
                // Framed by its own origin alone: the page frames the client, nothing else may.
                .header("X-Frame-Options", "SAMEORIGIN")
                .header("Content-Security-Policy", "frame-ancestors 'self'")
                .body(Body::Bytes(bytes)),
        ))
    }

    fn worlds(&self) -> Result<Reply, Failure> {
        if self.settings.play.is_none() {
            return Ok(Reply::Entity(Entity::new(404)));
        }
        let mut listed: HashMap<i32, (Option<String>, Option<String>)> = HashMap::new();
        for w in self.worlds.worlds() {
            let text = |k: &str| game_site::text(w.path(k));
            listed.insert(w.path("world").as_int_or(0), (text("name"), text("link")));
        }
        let mut out = Vec::new();
        for r in &self.settings.realms {
            for &a in &r.worlds {
                let Some((name, Some(link))) = listed.get(&a).cloned() else { continue };
                out.push(Value::object(vec![
                    ("world", Value::Int(i64::from(a))),
                    ("name", Value::Str(name.unwrap_or_else(|| a.to_string()))),
                    ("realm", Value::str(r.name.as_str())),
                    ("link", Value::Str(link)),
                ]));
            }
        }
        Ok(Reply::Entity(
            Entity::new(200).header("Cache-Control", "no-cache").body(Body::Json(Value::Array(out).to_json())),
        ))
    }
}

/// `clientFiles`: the client's files at [`CLIENT`], when there is a client: its code, `teavm/`, and its assets,
/// `cache/` and `pack/`, alone. The build's own `index.html` is never served: it takes its server from the query,
/// which would make a login page on this origin for any host.
pub fn client_files(settings: &MapSettings, site: &mut Site) -> Result<(), String> {
    if let Some(play) = &settings.play {
        let client = std::path::absolute(&play.client).map_err(|e| e.to_string())?;
        for dir in ["teavm", "cache", "pack"] {
            site.resources(&format!("{CLIENT}{dir}/**"), Resources::new([client.join(dir)]).cache_control("no-cache"))?;
        }
    }
    Ok(())
}
