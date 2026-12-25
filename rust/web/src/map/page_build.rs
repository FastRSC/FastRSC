//! `PageBuild`: the build of the pages the website serves (web/frontend's `home` and `world` pages): each page's
//! entry script, `index-<hash>.js`, which the bundler names by its content, and the realms' roots, which name their
//! bakes. A page's boot block names the build it was served as, and every answer under `/api/` the build served now,
//! in [`HEADER`]; a page that hears a newer one says it can be reloaded.
//!
//! Its value is `<digest> <started>`: a digest of the pages' versions, and when this service started, epoch ms. A
//! shared cache may hand out an answer it kept from before a restart; the page heeds a build only when it started
//! after its own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use fastrsc_java::regex::{CASE_INSENSITIVE, Pattern};
use fastrsc_java::string;
use sha2::{Digest, Sha256};

/// The answers' header naming the build served now.
pub const HEADER: &str = "Fastrsc-Build";

/// The pages whose versions make the build, by the name a page knows itself by.
pub const PAGES: [&str; 2] = ["home", "world"];

/// The world map's page.
pub const WORLD: &str = "world";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageBuild {
    /// The build served now; none where the pages have no bundled entry (a dev build), whose pages are never told.
    pub value: Option<String>,
}

impl PageBuild {
    /// The build of `versions` ([`versions`]) started at `started_ms`; none for no versions.
    pub fn of(versions: &BTreeMap<String, String>, started_ms: i64) -> PageBuild {
        if versions.is_empty() {
            return PageBuild { value: None };
        }
        let mut all = String::new();
        for (name, v) in versions {
            all.push_str(&format!("{name}={v}\n"));
        }
        let d = Sha256::digest(all.as_bytes());
        let hex: String = d[..8].iter().map(|b| format!("{b:02x}")).collect();
        PageBuild { value: Some(format!("{hex} {started_ms}")) }
    }
}

/// A page's `index.html` in `pages`, the folder the website serves its pages from (`<pages>/<name>/index.html`).
fn page(pages: &Path, name: &str) -> PathBuf {
    pages.join(name).join("index.html")
}

/// The page's first module script under `assets/`, as the bundler writes it.
static ENTRY: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::compile_with(r#"<script\b[^>]*\bsrc="(?:[^"]*/)?assets/([^"/]+\.js)""#, CASE_INSENSITIVE)
        .expect("the entry pattern compiles")
});

/// The served world map page's build; none when `pages` has no page, or one with no bundled entry (a dev build).
pub fn served(pages: &Path) -> Option<String> {
    served_page(pages, WORLD)
}

fn served_page(pages: &Path, name: &str) -> Option<String> {
    let bytes = std::fs::read(page(pages, name)).ok()?;
    entry(&string::decode_utf8(&bytes))
}

/// Each of [`PAGES`]' [`version`], by name, with the realms' `roots`; a page with none left out.
pub fn versions(pages: &Path, roots: &[String]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for name in PAGES {
        if let Some(v) = version(served_page(pages, name).as_deref(), roots) {
            out.insert(name.to_string(), v);
        }
    }
    out
}

/// The version of a page loaded from this service: the page's build and every realm's root, sorted, joined by
/// spaces; none for a page with no build.
pub fn version(build: Option<&str>, roots: &[String]) -> Option<String> {
    let build = build?;
    let mut sorted: Vec<&str> = roots.iter().map(String::as_str).collect();
    sorted.sort_by(|a, b| string::compare_to(a, b).cmp(&0));
    sorted.insert(0, build);
    Some(sorted.join(" "))
}

/// The build `html` loads; none for a page with no bundled entry.
pub fn entry(html: &str) -> Option<String> {
    let mut m = ENTRY.matcher(html);
    if !m.find().expect("the entry pattern runs") {
        return None;
    }
    m.group(1).expect("the entry pattern runs").map(str::to_string)
}
