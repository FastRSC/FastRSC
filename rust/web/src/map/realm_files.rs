//! `RealmFiles`: serves each realm's baked files at `/c/<key>/<hash>/<path>`, the file `<path>` of its bake
//! (`BakedFiles`): 404 for a root it does not serve or a file the bake has not, and 403 for a staff's floor
//! (`BakedTree.staffOnly`) to any request but a staff session's. [`CachePolicy`](super::cache_policy) decides the same
//! beforehand, and for how long an answer may be kept; both read the path the servlet container mapped the request by
//! ([`Asked::of`]), so no spelling of a path is read one way by one and another way by the other.

use std::collections::HashMap;
use std::sync::Arc;

use fastrsc_live_map::assets::baked_files;
use fastrsc_map_bake::baked_tree::{self, BakedTree};

use crate::http::{Request, Response, Thrown};
use crate::map::realm_address::RealmAddress;
use crate::map::staff_auth::{Session, StaffAuth};

/// The servlet's mapping, `/c/*`.
pub const MAPPING: &str = "/c/*";

const SERVLET_PATH: &str = "/c";

/// A request for `path` under the root `/c/<key>/<hash>`, read from the path the container mapped it to this
/// servlet by: decoded, normalised (`.`, `..`, repeated `/`) and without its path parameters (`;…`), never the raw
/// request URI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub key: String,
    pub hash: String,
    pub path: String,
}

impl Asked {
    /// What `request` asks of this servlet; none for one the container did not map to it, or no file's.
    pub fn of(request: &Request) -> Option<Asked> {
        let info = request.servlet_path().strip_prefix(SERVLET_PATH).filter(|i| i.starts_with('/'))?;
        // /<key>/<hash>/<path>
        let parts: Vec<&str> = info.splitn(4, '/').collect();
        (parts.len() == 4).then(|| Asked { key: parts[1].into(), hash: parts[2].into(), path: parts[3].into() })
    }

    pub fn staff_only(&self) -> bool {
        baked_tree::staff_only(&self.path)
    }
}

pub struct RealmFiles {
    trees: HashMap<String, Arc<BakedTree>>,
    auth: Arc<StaffAuth>,
}

impl RealmFiles {
    pub fn new(realms: &[RealmAddress], auth: Arc<StaffAuth>) -> RealmFiles {
        RealmFiles { trees: realms.iter().map(|r| (r.key.clone(), Arc::clone(&r.tree))).collect(), auth }
    }

    /// `doGet`.
    pub fn get(&self, req: &mut Request, res: &mut Response) -> Result<(), Thrown> {
        let asked = Asked::of(req);
        let found = asked.and_then(|a| self.trees.get(&a.key).filter(|t| t.hash() == a.hash).map(|t| (a, t)));
        let Some((asked, tree)) = found else {
            res.send_error(404);
            return Ok(());
        };
        if asked.staff_only() && !staff(self.auth.session_of(req).as_deref()) {
            res.send_error(403);
            return Ok(());
        }
        match baked_files::send(tree, &asked.path, &*req, res) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(_)) | Err(_) => Err(Thrown(500)),
        }
    }
}

/// Whether `s` is a session sent the staff's view, whose floors these are.
pub fn staff(s: Option<&Session>) -> bool {
    s.is_some_and(|s| s.login().staff)
}
