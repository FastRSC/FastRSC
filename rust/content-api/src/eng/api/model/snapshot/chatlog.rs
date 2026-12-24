//! `Chatlog` (model/snapshot/Chatlog.java): a line a player sent, kept for the abuse report.

use crate::api::model::snapshot::chatlog::Chatlog;
use crate::cx::Cx;
use crate::eng::objects::SnapshotObj;
use crate::fault::Result;

/// `new Chatlog(sender, chatstring)` (Chatlog.java:7-10).
pub fn chatlog_new(cx: &Cx, sender: &str, chatstring: &str) -> Result<Chatlog> {
    Ok(cx.content().heap.alloc(SnapshotObj { owner: sender.to_string(), message: Some(chatstring.to_string()) }))
}
