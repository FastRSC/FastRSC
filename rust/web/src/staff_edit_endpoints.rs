//! `StaffEditEndpoints`: a staff member's edits of a character (docs/staff-edits.md, `staff-api.yaml`) under
//! `/api/staff` behind `StaffGuard`: each the admin module's `StaffEdits`, which refuses it below its capability. An
//! edit is answered once it is made or refused, or as pending (202) after [`WAIT`], its page asking again by its id
//! until it is. An edit is named by the id its page drew, so one sent again is answered as the first was.

use std::sync::Arc;
use std::time::Duration;

use fastrsc_admin::accounts::{self, MapPolicy, Refusal, Refused};
use fastrsc_admin::staff_actor::StaffActor;
use fastrsc_admin::staff_edits::{self, Outcome};
use fastrsc_map::json::Value;

use crate::backend::Backend;
use crate::http::{Entity, Failure, Reply, Request, Site, bind, date};
use crate::logger::Logger;
use crate::map::map_settings::MapSettings;
use crate::map::staff_auth::StaffAuth;
use crate::records::{self, opt_int, opt_str};
use crate::site_endpoints::json;
use crate::staff_edits_hub::StaffEditsHub;
use crate::staff_errors::{self, Error};
use crate::staff_sessions;

/// How long a request waits for the world holding the character to make the edit.
pub const WAIT: Duration = Duration::from_secs(5);

pub struct StaffEditEndpoints {
    backend: Arc<Backend>,
    auth: Arc<StaffAuth>,
    map: Arc<MapSettings>,
    policy: MapPolicy,
    edits: Arc<StaffEditsHub>,
    /// `StaffErrors`' log.
    errors_log: Logger,
}

impl StaffEditEndpoints {
    pub fn new(
        backend: Arc<Backend>,
        auth: Arc<StaffAuth>,
        map: Arc<MapSettings>,
        policy: MapPolicy,
        edits: Arc<StaffEditsHub>,
        errors_log: Logger,
    ) -> StaffEditEndpoints {
        StaffEditEndpoints { backend, auth, map, policy, edits, errors_log }
    }

    /// The routes, in the class's order.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/staff/characters/{realm}/{name}/edits"], move |req, _| me.edit(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/edits/{id}"], move |req, _| me.outcome(req))
    }

    fn fail(&self, e: Error) -> Failure {
        staff_errors::answer(&e, date::now_ms(), &self.errors_log)
    }

    fn actor(&self, request: &Request) -> Result<StaffActor, Error> {
        staff_sessions::actor(&self.backend, &self.auth, &self.map, &self.policy, request)
    }

    /// The edit of the character made where it is (`StaffEdits#submit`).
    fn edit(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = request.var("realm").unwrap_or_default().to_string();
        let name = request.var("name").unwrap_or_default().to_string();
        let raw = bind::json_body(request)?;
        let body = match bind::record(raw.as_ref())? {
            Some(p) => Some((p.string("id")?, p.object("edit")?.map(|e| e.to_json()))),
            None => None,
        };
        (|| {
            let a = self.actor(request)?;
            let Some((Some(id), Some(edit))) = body else {
                return Err(Refused::new(Refusal::Rules, "an edit names its id and the edit").into());
            };
            // The edit's map as Jackson bound it, read as the admin module reads one: `StaffEdit.of`'s
            // `IllegalArgumentException` a refusal.
            let e = staff_edits::edit(&edit)?;
            let o = self.backend.call(|op| op.staff_edits().submit(&a, Some(&id), &name, &realm, &e))?;
            let Some(o) = o else { return Err(npe()) };
            if !o.done() {
                let waited = self.awaited(&a, &o.request_id)?;
                return answer(&waited.unwrap_or(o));
            }
            answer(&o)
        })()
        .map_err(|e| self.fail(e))
    }

    /// The edit `id` once it is made or refused, or as it stands after [`WAIT`].
    fn outcome(&self, request: &mut Request) -> Result<Reply, Failure> {
        let id = request.var("id").unwrap_or_default().to_string();
        (|| {
            let a = self.actor(request)?;
            let Some(o) = self.awaited(&a, &id)? else {
                return Err(Refused::new(Refusal::NotFound, "no such edit").into());
            };
            answer(&o)
        })()
        .map_err(|e| self.fail(e))
    }

    /// `backend.call(op -> edits.bell().await(a, id, WAIT))`.
    fn awaited(&self, a: &StaffActor, id: &str) -> Result<Option<Outcome>, Error> {
        let o = self.backend.call(|_| match self.edits.bell() {
            Ok(bell) => bell.await_edit(a, Some(id), WAIT).map(Ok),
            Err(u) => Ok::<_, accounts::Error>(Err(u)),
        })??;
        Ok(o)
    }
}

fn npe() -> Error {
    Error::Thrown("java.lang.NullPointerException".to_string())
}

/// `Json.read` of a stored value failing: `Json.Malformed`, which no handler takes.
fn malformed(e: fastrsc_admin::json::Malformed) -> Error {
    Error::Thrown(format!("fastrsc.backbone.admin.Json$Malformed: {}", e.message))
}

fn answer(o: &Outcome) -> Result<Reply, Error> {
    let op = o.op_object().map_err(malformed)?;
    let before = o.before_object().map_err(malformed)?;
    let after = o.after_object().map_err(malformed)?;
    let out = Value::object(vec![
        ("id", Value::str(o.request_id.as_str())),
        ("status", Value::str(o.status.as_str())),
        ("line", opt_str(o.line.as_deref())),
        ("op", records::admin(&op)),
        ("before", before.as_ref().map_or(Value::Null, records::admin)),
        ("after", after.as_ref().map_or(Value::Null, records::admin)),
        ("world", opt_int(o.world)),
        ("issuer", Value::str(o.issuer.as_str())),
        ("atMs", Value::Int(o.at_ms)),
    ]);
    let status = if o.done() { 200 } else { 202 };
    Ok(Reply::Entity(Entity::new(status).header("Cache-Control", "no-store").body(json(out))))
}
