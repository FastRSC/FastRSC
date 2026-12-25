//! `StaffSessions`: the staff member a staff route acts for.

use fastrsc_admin::accounts::{self, MapPolicy, Refusal};
use fastrsc_admin::staff_actor::StaffActor;

use crate::backend::{Backend, CallError};
use crate::http::Request;
use crate::map::map_settings::MapSettings;
use crate::map::staff_auth::StaffAuth;
use crate::staff_errors::Error;

/// The staff member of the request's session, as the database answers for it now: its user's group, a banned user's
/// a player's; [`Error::Unauthorized`] (401) for a session that no longer holds.
pub fn actor(
    backend: &Backend,
    auth: &StaffAuth,
    map: &MapSettings,
    policy: &MapPolicy,
    request: &Request,
) -> Result<StaffActor, Error> {
    let token = auth.token(request);
    let peer = map.client_address.recorded_request(request);
    match backend.call(|op| op.accounts().staff_actor(token.as_deref(), Some(&peer), policy)) {
        Ok(a) => Ok(a),
        Err(CallError::Failed(accounts::Error::Refused(r))) if r.kind() == Refusal::Denied => Err(Error::Unauthorized),
        Err(e) => Err(e.into()),
    }
}
