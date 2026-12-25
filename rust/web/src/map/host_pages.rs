//! `HostPages`: serves each host page ([`HostPage`]): its files under its path, and its `index.html` at the path itself
//! and for any path below it that names no file and has no extension, so that each of the page's own routes loads it.
//! The root page serves its `index.html`, its `/assets/` and its routes, nothing more; its path, `/`, is the host's.
//! [`CachePolicy`](super::cache_policy) says how long each answer is kept.

use crate::http::{Resources, Site, View};
use crate::map::map_service::HostPage;

/// `addResourceHandlers`.
pub fn resource_handlers(pages: &[HostPage], site: &mut Site) -> Result<(), String> {
    for p in pages {
        if p.root() {
            site.resources("/assets/**", Resources::new([p.location.join("assets")]))?;
            site.resources("/index.html", Resources::new([p.location.clone()]))?;
            continue;
        }
        site.resources(&format!("{}/**", p.path), Resources::new([p.location.clone()]).fallback(or_index))?;
    }
    Ok(())
}

/// `addViewControllers`.
pub fn view_controllers(pages: &[HostPage], site: &mut Site) -> Result<(), String> {
    for p in pages {
        if p.root() {
            for r in &p.routes {
                site.view(r, View::Forward("/index.html".into()))?;
            }
            continue;
        }
        // The resource handler takes no empty path within it: the page's own path is its index's.
        site.view(&p.path, View::Forward(format!("{}/index.html", p.path)))?;
        site.view(&format!("{}/", p.path), View::Forward(format!("{}/index.html", p.path)))?;
    }
    Ok(())
}

/// `OrIndex`: a file of the location, or its `index.html` for a path outside `assets/` whose last segment has no
/// extension: a file missing from `assets/`, kept for good when found, is never the page.
fn or_index(path: &str) -> Option<String> {
    let path = path.strip_prefix('/').unwrap_or(path);
    let last = &path[path.rfind('/').map_or(0, |i| i + 1)..];
    (!last.contains('.') && !path.starts_with("assets/")).then(|| "index.html".to_string())
}
