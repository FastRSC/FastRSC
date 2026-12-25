//! The routes' keys in the game process's settings (its `deployment.properties`), each under `site.`; the routes are
//! served on the process's WebSocket ports:
//!
//! - `site.client_cache`: the game client's `Cache` folder the realms' 3D cards draw with; unset, no realm has a card;
//! - `site.card_nice`: how many steps of priority (nice) the cards' threads run below the worlds, 0 to 19, default
//!   [`CARD_NICE`];
//! - `site.link_origin`: the `ws://` or `wss://` origin the worlds' WebSocket endpoints are reached at, which
//!   `/api/worlds` names each world's link by (`<origin>/ws/<fastrsc_websocket_name>`); unset, no world has a link;
//! - `site.link_ports`: whether each world's link is the origin's host on the port its endpoint published, for no
//!   proxy routing the paths at the origin, default false;
//! - `site.browser`: whether the website serves the browser client, which may play a world with a link
//!   (`/api/worlds`' `browser`), default false;
//! - `site.bake_dir.<realm>`: the map's bake of the realm, whose public ground floor tells the card's shot land from
//!   sea when no one is about; unset, the realm's fixed spot.
//!
//! A path is relative to the settings file's folder.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use fastrsc_java::properties::Properties;

pub const CARD_NICE: i32 = 7;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteSettings {
    pub client_cache: Option<PathBuf>,
    pub card_nice: i32,
    pub link_origin: Option<String>,
    pub link_ports: bool,
    pub browser: bool,
    pub bake_dirs: HashMap<String, PathBuf>,
}

fn trim(v: &str) -> &str {
    v.trim_matches(|c: char| c <= ' ')
}

impl SiteSettings {
    pub fn of(p: &Properties, base: &Path) -> Result<SiteSettings, String> {
        let set = |k: &str| p.get(k).map(trim).filter(|v| !v.is_empty());
        let card_nice = match set("site.card_nice") {
            None => CARD_NICE,
            Some(v) => match v.parse::<i32>() {
                Ok(n) if (0..=19).contains(&n) => n,
                _ => return Err(format!("site.card_nice is 0 to 19, not {v}")),
            },
        };
        let link_origin = set("site.link_origin").map(|v| v.trim_end_matches('/').to_string());
        if let Some(o) = &link_origin
            && !(o.starts_with("ws://") || o.starts_with("wss://"))
        {
            return Err(format!("site.link_origin is a ws:// or wss:// origin, not {o}"));
        }
        let mut bake_dirs = HashMap::new();
        for k in p.string_property_names() {
            if let Some(realm) = k.strip_prefix("site.bake_dir.")
                && let Some(v) = set(&k)
            {
                bake_dirs.insert(realm.to_string(), base.join(v));
            }
        }
        Ok(SiteSettings {
            client_cache: set("site.client_cache").map(|v| base.join(v)),
            card_nice,
            link_origin,
            link_ports: set("site.link_ports").is_some_and(|v| v.eq_ignore_ascii_case("true")),
            browser: set("site.browser").is_some_and(|v| v.eq_ignore_ascii_case("true")),
            bake_dirs,
        })
    }
}
