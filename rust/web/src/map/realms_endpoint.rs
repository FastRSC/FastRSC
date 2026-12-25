//! `RealmsEndpoint`: `GET /api/realms`: the realms the map shows, in the world picker's order, as
//! `[{"key", "name", "root", "baked", "worlds": [n, …], "client"}]`, `root` the path the realm's assets are served
//! under now ([`RealmAddress`](super::realm_address::RealmAddress)), `baked` whether its 3D world is there and
//! `client` the conf's flags the stock game GUI draws by ([`ClientFlags`]), absent where the settings name no conf.
//! Revalidated at each read by a browser: a bake's end changes a root. A shared cache keeps it [`SHARED_S`] s
//! ([`shared_cache`]).

use std::sync::Arc;

use fastrsc_map::json::Value;
use fastrsc_server::protocol::client_flags::Flag;

use crate::http::{Body, Entity, Failure, Reply, Site};
use crate::map::client_flags::ClientFlags;
use crate::map::map_settings::MapSettings;
use crate::map::realm_addresses::RealmAddresses;
use crate::map::shared_cache;

/// How long a shared cache keeps the list.
pub const SHARED_S: i32 = 1;

pub struct RealmsEndpoint {
    settings: Arc<MapSettings>,
    addresses: Arc<RealmAddresses>,
    client_flags: ClientFlags,
}

impl RealmsEndpoint {
    pub fn new(settings: Arc<MapSettings>, addresses: Arc<RealmAddresses>) -> RealmsEndpoint {
        RealmsEndpoint { settings, addresses, client_flags: ClientFlags::new() }
    }

    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/realms"], move |_, _| me.realms())
    }

    pub fn realms(&self) -> Result<Reply, Failure> {
        let mut out = Vec::new();
        for r in &self.settings.realms {
            let a = self.addresses.of(&r.key).map_err(|_| Failure::Thrown(500))?;
            let mut o = vec![
                ("key", Value::str(r.key.as_str())),
                ("name", Value::str(r.name.as_str())),
                ("root", Value::Str(a.root())),
                ("baked", Value::Bool(a.has3d())),
                ("worlds", Value::Array(r.worlds.iter().map(|&w| Value::Int(i64::from(w))).collect())),
            ];
            if let Some(flags) = self.client_flags.of(r).map_err(|_| Failure::Thrown(500))? {
                let client = flags
                    .iter()
                    .map(|(k, f)| {
                        let v = match f {
                            Flag::Bool(b) => Value::Bool(*b),
                            Flag::Int(n) => Value::Int(i64::from(*n)),
                            Flag::Text(s) => Value::str(s.as_str()),
                        };
                        (k.to_string(), v)
                    })
                    .collect();
                o.push(("client", Value::Object(client)));
            }
            out.push(Value::object(o));
        }
        Ok(Reply::Entity(
            Entity::new(200)
                .header("Cache-Control", "no-cache")
                .header(shared_cache::HEADER, &shared_cache::keep(SHARED_S))
                .body(Body::Json(Value::Array(out).to_json())),
        ))
    }
}
