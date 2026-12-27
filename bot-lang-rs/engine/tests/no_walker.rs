//! The engine people download holds no walker: built with no features, with `socket` or with `selfhosted`, its
//! dependency graph (cargo's, normal and build dependencies) has no `fastrsc-walk`, which only `native-walker` brings.

use std::process::Command;

/// The packages of the engine's dependency graph with `features`, one a line.
fn graph(features: &str) -> String {
    let mut c = Command::new(env!("CARGO"));
    c.current_dir(env!("CARGO_MANIFEST_DIR")).args([
        "tree",
        "--locked",
        "-p",
        "fastrsc-bot-engine",
        "--no-default-features",
        "-e",
        "normal,build",
        "--prefix",
        "none",
        "--format",
        "{p}",
    ]);
    if !features.is_empty() {
        c.args(["--features", features]);
    }
    let out = c.output().expect("cargo tree");
    assert!(out.status.success(), "cargo tree --features '{features}': {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).expect("UTF-8")
}

fn holds(graph: &str, package: &str) -> bool {
    graph.lines().any(|l| l.split_whitespace().next() == Some(package))
}

#[test]
fn no_build_a_player_downloads_depends_on_the_walker() {
    for features in ["", "socket", "selfhosted"] {
        let g = graph(features);
        assert!(holds(&g, "fastrsc-bot-walker"), "the walker's open trait is in it: {g}");
        assert!(!holds(&g, "fastrsc-walk"), "the engine with '{features}' depends on the walker:\n{g}");
    }
    assert!(holds(&graph("native-walker"), "fastrsc-walk"), "the walker linked in, where asked for");
}
