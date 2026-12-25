//! `openrsc.nav.eligibility.RouteContext`.

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::server_data::ServerData;

use crate::nav_policy::NavPolicy;

/// What a [`super::prereq::Prereq`] is evaluated against: the account's state, the caller's routing policy, and the
/// world whose item definitions classify what the account carries.
#[derive(Clone, Copy)]
pub struct RouteContext<'a> {
    pub account: &'a dyn AccountFacts,
    pub policy: &'a NavPolicy,
    pub server_data: &'a ServerData,
}

impl<'a> RouteContext<'a> {
    pub fn new(account: &'a dyn AccountFacts, policy: &'a NavPolicy, server_data: &'a ServerData) -> RouteContext<'a> {
        RouteContext { account, policy, server_data }
    }

    /// The same policy and world over another view of the account, such as the pack after a bank stop.
    pub fn with_account(&self, projected: &'a dyn AccountFacts) -> RouteContext<'a> {
        RouteContext { account: projected, policy: self.policy, server_data: self.server_data }
    }
}
