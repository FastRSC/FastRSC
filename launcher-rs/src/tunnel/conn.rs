//! A client's connection on a realm's port, the world's own (`fastrsc_net::conn`): its frames read in order, its bytes
//! written in order through a queue, a client with more than 4 MiB waiting unread let go (U7), a close after the
//! writes or at once. One task a connection reads and writes it.

pub use fastrsc_net::conn::{Conn, MAX_QUEUED, run};
use std::sync::Arc;

/// Closes `conn` once everything written before is out, and at once when that has not happened in `within`, whatever
/// the client has still to read.
pub fn close_after_writes_within(conn: &Arc<Conn>, within: std::time::Duration) -> tokio::task::JoinHandle<()> {
    conn.close_after_writes();
    let conn = conn.clone();
    tokio::spawn(async move {
        tokio::time::sleep(within).await;
        conn.close();
    })
}
