//! `fastrsc-web <web.properties>`: the website (`WebMain`), the jar's resources (`fastrsc/web/…`) read from
//! `resources/` beside the executable, its symbolic links followed (`:web:rustWeb` lays the two out). Exits 2, as on
//! settings it cannot use, where that folder lacks a file the website serves from it.

use std::path::Path;

use fastrsc_web::web_main;

/// A file of each part of the jar's resources the website reads: its pages, the Play page's frame and its icons.
const NEEDED: [&str; 5] = [
    "fastrsc/web/pages/home/index.html",
    "fastrsc/web/pages/world/index.html",
    "fastrsc/web/pages/lab/index.html",
    "fastrsc/web/map/play/frame.html",
    "fastrsc/web/icons/manifest.webmanifest",
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let exe = std::env::current_exe().expect("the executable's path");
    let classpath = exe.parent().expect("the executable's directory").join("resources");
    if let Some(missing) = missing(&classpath) {
        eprintln!("{}: no {missing}: the website's resources are its build's, beside the binary", classpath.display());
        std::process::exit(2);
    }
    std::process::exit(web_main::main(&args, Vec::new(), web_main::site_routes(), classpath));
}

fn missing(classpath: &Path) -> Option<&'static str> {
    NEEDED.into_iter().find(|f| !classpath.join(f).is_file())
}
