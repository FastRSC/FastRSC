//! A connection another listener accepted, handed over to be served as [`crate::Server`] serves its own: the game
//! process's port, whose WebSocket upgrades it keeps and whose other requests it hands to an [`HttpService`] by their
//! path, with the bytes it read of them. The service owns the connection from then on, keep-alive included.
//!
//! [`HttpConn`] and [`HttpService`] are the listener's (fastrsc-net's), so a [`SiteService`] is routed on it as it is.

use std::sync::Arc;

use fastrsc_net::ws::{HttpConn, HttpService};

use crate::site::Site;

/// A [`Site`] served on the connections handed to it, each on the thread it is handed on, as [`crate::Server`] serves
/// one of its own. A request for a WebSocket upgrade is not taken over: the listener keeps those.
pub struct SiteService {
    site: Arc<Site>,
}

impl SiteService {
    pub fn new(site: Site) -> SiteService {
        SiteService { site: Arc::new(site) }
    }

    pub fn site(&self) -> &Arc<Site> {
        &self.site
    }
}

impl HttpService for SiteService {
    fn serve(&self, conn: Box<dyn HttpConn>, head: Vec<u8>) {
        crate::connector::serve_handed(conn, head, &self.site);
    }
}
