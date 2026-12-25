//! `ClientFlags`, the part of `MapRealmsTest`'s `/api/realms` `client` that needs no endpoint: none for a realm whose
//! settings name no conf, a conf that is not there refused, and a realm's flags read once, from `connections.conf`
//! and its conf as a world boots from them.

use std::path::PathBuf;
use std::sync::Arc;

use fastrsc_server::protocol::client_flags::Flag;
use fastrsc_web::map::client_flags::{self, ClientFlags};
use fastrsc_web::map::map_settings::{BakeInputs, Realm};

fn root() -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("client-flags").join(std::process::id().to_string());
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("connections.conf"), "").unwrap();
    std::fs::write(d.join("realm.conf"), "server_name: Radium\n").unwrap();
    d
}

fn realm(data_root: Option<PathBuf>, conf: Option<&str>) -> Realm {
    Realm {
        key: "radium".to_string(),
        name: "Radium".to_string(),
        bake_dir: PathBuf::from("bake"),
        bake: BakeInputs { data_root, realm_conf: conf.map(PathBuf::from), client_cache: None },
        worlds: vec![1],
    }
}

#[test]
fn a_realms_flags_are_read_once_from_its_conf() {
    let root = root();
    let flags = ClientFlags::new();
    assert_eq!(None, flags.of(&realm(None, Some("realm.conf"))).unwrap(), "no data root: the client's defaults");
    assert_eq!(None, flags.of(&realm(Some(root.clone()), None)).unwrap(), "no conf");
    let first = flags.of(&realm(Some(root.clone()), Some("realm.conf"))).unwrap().expect("flags");
    assert_eq!("equipmentTab", first[0].0);
    assert!(first.iter().any(|(_, v)| *v == Flag::Text("Radium".to_string())), "{first:?}");
    std::fs::remove_file(root.join("realm.conf")).unwrap();
    let again = flags.of(&realm(Some(root.clone()), Some("realm.conf"))).unwrap().expect("flags");
    assert!(Arc::ptr_eq(&first, &again), "read once");
    let gone = client_flags::read(&root, std::path::Path::new("realm.conf")).unwrap_err();
    assert_eq!(
        format!(
            "java.lang.IllegalStateException: the realm's conf is not there: {}",
            root.join("realm.conf").display()
        ),
        gone.to_string()
    );
}
