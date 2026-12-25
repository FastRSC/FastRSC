//! `SiteIcons`: the site's icons and its web app manifest, from the jar's `fastrsc/web/icons/` (tools/brand/generate
//! writes the icons): each at `/icons/<name>`, and `/favicon.ico` and `/manifest.webmanifest` at the root as well,
//! where a browser asks for a site's icon without being told and a manifest's scope is the whole site. None is a route
//! of the home page's (`Home.ROUTES`), so its page never answers for them; each is revalidated (`CachePolicy`), as it
//! keeps its name when it changes. The manifest is sent as `application/manifest+json`, a type the servlet container
//! does not know by itself.

use std::path::Path;

use crate::http::{Resources, Site};

const LOCATION: &str = "fastrsc/web/icons";

/// `manifestType` and `addResourceHandlers`, the jar's resources under `classpath`.
pub fn configure(classpath: &Path, site: &mut Site) -> Result<(), String> {
    site.mime_type("webmanifest", "application/manifest+json");
    let icons = classpath.join(LOCATION);
    site.resources("/icons/**", Resources::new([icons.clone()]))?;
    // A pattern with a variable, so the path within it is the file's name (an exact pattern leaves it empty).
    site.resources(r"/{file:favicon\.ico|manifest\.webmanifest}", Resources::new([icons]))
}
