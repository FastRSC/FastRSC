//! `fastrsc.server.social.Backbone.Account` as content holds it: an account as the world's backbone knows it, kept on
//! content's heap.

use crate::cx::Cx;
use crate::ext::fastrsc::server::social::backbone::BackboneAccount;
use crate::fault::Result;
use crate::handle::HandleType;
use fastrsc_server::social::backbone::Account;

pub(crate) fn account(cx: &Cx, a: Account) -> BackboneAccount {
    cx.content().heap.alloc::<BackboneAccount, Account>(a)
}

/// `Account.groupId`.
pub fn backbone_account_group_id(cx: &Cx, this: BackboneAccount) -> Result<i32> {
    Ok(cx.content().heap.get::<Account>(this.handle())?.group_id)
}

/// `Account.username`.
pub fn backbone_account_username(cx: &Cx, this: BackboneAccount) -> Result<String> {
    Ok(cx.content().heap.get::<Account>(this.handle())?.username.clone())
}
