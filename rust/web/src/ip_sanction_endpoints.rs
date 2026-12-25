//! `IpSanctionEndpoints`: the deployment's IP bans and IP mutes (docs/staff-pages.md §4), under `/api/staff/ips`
//! behind `StaffGuard`: those held read, and a host banned or muted, or lifted (`IpBans`), the `ip_sanctions`
//! capability's (Super Moderator unless the deployment's `staff_rules` move it). A change is posted to the staff
//! Discord channel ([`StaffPosts`]).

use std::sync::Arc;

use fastrsc_admin::accounts::{MapPolicy, Refusal, Refused};
use fastrsc_admin::staff_actor::StaffActor;
use fastrsc_admin::users;
use fastrsc_map::json::Value;

use crate::backend::Backend;
use crate::http::{Failure, Reply, Request, Site, bind, date};
use crate::logger::Logger;
use crate::map::map_settings::MapSettings;
use crate::map::staff_auth::StaffAuth;
use crate::records::{self, opt_str};
use crate::site_endpoints::ok;
use crate::staff_errors::{self, Error};
use crate::staff_posts::StaffPosts;
use crate::staff_sessions;

pub struct IpSanctionEndpoints {
    backend: Arc<Backend>,
    auth: Arc<StaffAuth>,
    map: Arc<MapSettings>,
    policy: MapPolicy,
    posts: Arc<StaffPosts>,
    /// `StaffErrors`' log.
    errors_log: Logger,
}

impl IpSanctionEndpoints {
    pub fn new(
        backend: Arc<Backend>,
        auth: Arc<StaffAuth>,
        map: Arc<MapSettings>,
        policy: MapPolicy,
        posts: Arc<StaffPosts>,
        errors_log: Logger,
    ) -> IpSanctionEndpoints {
        IpSanctionEndpoints { backend, auth, map, policy, posts, errors_log }
    }

    /// The routes, in the class's order.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/ips"], move |req, _| me.lists(req))?;
        let me = Arc::clone(self);
        site.route(&["PUT"], &["/api/staff/ips/{kind}"], move |req, _| me.set(req))
    }

    fn fail(&self, e: Error) -> Failure {
        staff_errors::answer(&e, date::now_ms(), &self.errors_log)
    }

    fn actor(&self, request: &Request) -> Result<StaffActor, Error> {
        staff_sessions::actor(&self.backend, &self.auth, &self.map, &self.policy, request)
    }

    fn lists(&self, request: &mut Request) -> Result<Reply, Failure> {
        (|| {
            let a = self.actor(request)?;
            let l = self.backend.call(|op| op.accounts().ip_bans().lists(&a))?;
            Ok(ok(records::ip_lists(&l)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// `kind` `ban` or `mute`: the host banned or muted, or lifted.
    fn set(&self, request: &mut Request) -> Result<Reply, Failure> {
        let kind = request.var("kind").unwrap_or_default().to_string();
        let raw = bind::json_body(request)?;
        let body = match bind::record(raw.as_ref())? {
            Some(p) => Some((p.string("target")?, p.long("minutes")?, p.string("reason")?)),
            None => None,
        };
        (|| {
            let a = self.actor(request)?;
            if kind != "ban" && kind != "mute" {
                return Err(Refused::new(Refusal::NotFound, "an IP sanction is a ban or a mute").into());
            }
            let Some((target, Some(asked), reason)) = body else {
                return Err(Refused::new(Refusal::Rules, "minutes is -1 (for good), 0 (lifted) or more").into());
            };
            let mute = kind == "mute";
            let minutes = if asked > users::FOR_GOOD_PAST { -1 } else { asked };
            let reason = reason.map_or_else(String::new, |r| fastrsc_java::string::strip(&r).to_string());
            let s = self
                .backend
                .call(|op| op.accounts().ip_bans().set(&a, mute, target.as_deref(), minutes, Some(&reason)))?;
            // Upstream's line to the staff member (SuperModerator.java:589-593, :670, :675), its doubled space gone; an
            // address found by an account's name, to one who may not see addresses, named as the account's last.
            let whom = if s.shown {
                format!("IP {}", s.host)
            } else {
                format!("{}'s last address", s.account.as_deref().unwrap_or("null"))
            };
            let what = if s.until == 0 {
                format!("un{kind}{}", if mute { "d." } else { "ned." })
            } else {
                let length = if s.until == -1 { "permanently.".to_string() } else { format!("for {minutes} minutes.") };
                format!("{}{length}", if mute { "muted " } else { "banned " })
            };
            let line = format!("{whom} has been {what}");
            let reason_text = if reason.is_empty() { String::new() } else { format!(" Reason: {reason}") };
            self.posts.changed_by(&a, &format!("{line}{reason_text}"));
            Ok(ok(Value::object(vec![
                ("host", if s.shown { Value::str(s.host.as_str()) } else { Value::Null }),
                ("until", Value::Int(s.until)),
                ("account", opt_str(s.account.as_deref())),
                ("message", Value::str(line)),
            ])))
        })()
        .map_err(|e| self.fail(e))
    }
}
