//! `MapWeb`: the service's web wiring apart from the map's assets and the staff login: the write guard, the build
//! header and the Play now page.

use std::sync::Arc;

use crate::http::{Chain, Request, Response, Site, Thrown};
use crate::map::build_header::BuildHeader;
use crate::map::map_service::Beans;
use crate::map::page_build::PageBuild;
use crate::map::play_endpoints::{self, PlayEndpoints};
use crate::map::write_guard;

/// `writeGuard`.
pub fn write_guard() -> impl Fn(&mut Request, &mut Response, Chain<'_>) -> Result<(), Thrown> + Send + Sync {
    write_guard::filter
}

/// `buildHeader`.
pub fn build_header(build: Arc<PageBuild>) -> BuildHeader {
    BuildHeader::new(build)
}

/// `@Import(PlayEndpoints.class)` and `playClientFiles`: the page's routes, and the client's files.
pub fn play(beans: &Beans, site: &mut Site) -> Result<(), String> {
    let play =
        Arc::new(PlayEndpoints::new(Arc::clone(&beans.settings), Arc::clone(&beans.game), beans.classpath.clone()));
    play.routes(site)?;
    play_endpoints::client_files(&beans.settings, site)
}
