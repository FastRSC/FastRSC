//! `BakedAssetsController`: serves the world's baked map ([`BakedWorld`]): under its root,
//! `/c/<key>/<hash>/api/…`, for good, and under the root of the bake it replaced while this ran, a root of any other
//! bake answering 404; and at the paths of the same files without the root, `/api/world3d/…`, `/api/world/…`,
//! `/api/items/…` and the 2D floors' and scenery atlas's under `/api/map/`, revalidated each time. Either answers 503
//! while the world bakes. `GET /api/map/root` names the root.

use std::sync::Arc;

use fastrsc_http::{Body, Entity, Failure, Reply, Request, Response, Site};
use fastrsc_map::json::{quote, write_string};
use fastrsc_map_bake::baked_tree::BakedTree;

use super::BakedWorld;
use super::baked_files;

pub fn register(site: &mut Site, world: Arc<BakedWorld>) -> Result<(), String> {
    let w = Arc::clone(&world);
    site.route(&["GET"], &["/api/map/root"], move |_: &mut Request, _: &mut Response| Ok(root(&w)))?;
    let w = Arc::clone(&world);
    site.route(&["GET"], &["/c/{key}/{hash}/api/**"], move |req: &mut Request, res: &mut Response| {
        rooted(&w, req, res)
    })?;
    site.route(
        &["GET"],
        &[
            "/api/world3d/**",
            "/api/world/**",
            "/api/items/defs",
            "/api/items/defs-full",
            "/api/map/scenery-atlas.png",
            "/api/map/scenery-atlas.json",
            "/api/map/floor/{floor:[0-9]+}.png",
            "/api/map/floor/{floor:[0-9]+}.walls-fill.png",
            "/api/map/floor/{floor:[0-9]+}.walls-lines.png",
        ],
        move |req: &mut Request, res: &mut Response| unrooted(&world, req, res),
    )
}

/// `{"root": "/c/<key>/<hash>", "baked": <whether it holds the 3D world>}`, the root null while the world bakes, with
/// `"failure"` when its bake failed.
fn root(world: &BakedWorld) -> Reply {
    let tree = world.tree();
    let mut out = String::from("{\"root\":");
    match world.root() {
        Some(r) => write_string(&r, &mut out),
        None => out.push_str("null"),
    }
    out.push_str(&format!(",\"baked\":{}", tree.is_some_and(|t| t.info().has3d)));
    if let Some(f) = world.failure() {
        out.push_str(&format!(",\"failure\":{}", quote(&f)));
    }
    out.push('}');
    Reply::Entity(Entity::new(200).header("Cache-Control", "no-cache").body(Body::Json(out)))
}

fn rooted(world: &BakedWorld, req: &mut Request, res: &mut Response) -> Result<Reply, Failure> {
    let uri = req.uri().to_string();
    let parts: Vec<&str> = uri.splitn(5, '/').collect();
    if world.tree().is_none() && world.failure().is_none() {
        baking(world, res);
        return Ok(Reply::Written);
    }
    let tree = if parts[2] == world.key() { world.tree_of(parts[3]) } else { None };
    let Some(tree) = tree.filter(|t| t.file(parts[4]).is_some()) else {
        res.set_header("Cache-Control", Some("no-store"));
        res.send_error(404);
        return Ok(Reply::Written);
    };
    res.set_header("Cache-Control", Some("public, max-age=31536000, immutable"));
    send(&tree, parts[4], req, res)
}

fn unrooted(world: &BakedWorld, req: &mut Request, res: &mut Response) -> Result<Reply, Failure> {
    let Some(tree) = world.tree() else {
        baking(world, res);
        return Ok(Reply::Written);
    };
    let path = req.uri()[1..].to_string();
    res.set_header("Cache-Control", Some("no-cache"));
    send(&tree, &path, req, res)
}

/// [`baked_files::send`], its exceptions leaving the handler as the Java method's `IOException` and runtime
/// exceptions do.
fn send(tree: &BakedTree, path: &str, req: &Request, res: &mut Response) -> Result<Reply, Failure> {
    match baked_files::send(tree, path, req, res) {
        Ok(Ok(())) => Ok(Reply::Written),
        Ok(Err(_)) | Err(_) => Err(Failure::Thrown(500)),
    }
}

fn baking(world: &BakedWorld, res: &mut Response) {
    res.set_header("Cache-Control", Some("no-store"));
    if world.failure().is_some() {
        res.send_error(404);
        return;
    }
    res.set_header("Retry-After", Some("10"));
    res.send_error(503);
}
