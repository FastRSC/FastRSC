//! The commands on the characters' files (docs/launcher-tunnel.md §10): `world` writes one realm's file alone, and
//! `characters` lists every realm's.

mod common;
use std::path::Path;
use std::process::Command;

fn run(home: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_fastrsc-cli"))
        .args(args)
        .args(["--home", home.to_str().unwrap()])
        .env_remove("FASTRSC_TOKEN_FILE")
        .output()
        .unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"))
}

#[test]
fn a_world_written_in_one_realm_leaves_every_other_realms_file_as_it_was() {
    let dir = std::env::temp_dir().join(format!("fastrsc-cli-commands-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let folders = dir.join("FastRSC");
    std::fs::create_dir_all(folders.join("Kimchi/characters")).unwrap();
    std::fs::create_dir_all(folders.join("Radium/characters")).unwrap();
    std::fs::write(folders.join("Kimchi/characters/Wren.properties"), "world=default\n").unwrap();
    std::fs::write(folders.join("Kimchi/characters/Robin.properties"), "# mine\n").unwrap();
    std::fs::write(folders.join("Radium/characters/Ash.properties"), "world=default\n").unwrap();

    assert_eq!(run(&dir, &["world", "Wren", "RADIUM", "3"]), (0, "Radium  Wren  world=3\n".into()));
    assert_eq!(std::fs::read_to_string(folders.join("Radium/characters/Wren.properties")).unwrap(), "world=3\n");
    assert_eq!(std::fs::read_to_string(folders.join("Kimchi/characters/Wren.properties")).unwrap(), "world=default\n");
    assert_eq!(
        run(&dir, &["characters"]),
        (0, "Kimchi  Robin\nKimchi  Wren  world=default\nRadium  Ash  world=default\nRadium  Wren  world=3\n".into())
    );
    assert_eq!(run(&dir, &["world", "Wren", "radium", "two"]).0, 2, "a world is a number or default");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `::world` told from any other line as the Java tunnel told it, by the vectors it wrote.
#[test]
fn a_world_command_is_told_as_java_told_it() {
    let v = common::vectors("world_command");
    for e in common::maps(&v, "isWorld") {
        assert_eq!(
            fastrsc_cli::tunnel::world_command::is(&common::s(e, "line")),
            common::b(e, "is"),
            "{:?}",
            common::s(e, "line")
        );
    }
}
