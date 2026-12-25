//! `LinkTagsTest`, the part that needs no served website: every page has the home page's title, counts and the
//! busiest world's realm's card. `aServedPageCarriesItsTags` needs `WebFixture`'s whole website and comes with it.

use std::path::PathBuf;

use fastrsc_map::json::Value;
use fastrsc_web::link_tags::{self, Card};
use fastrsc_web::map::map_settings::{BakeInputs, Realm};

fn realm(key: &str, name: &str, worlds: &[i32]) -> Realm {
    Realm {
        key: key.into(),
        name: name.into(),
        bake_dir: PathBuf::from(format!("bake-{key}")),
        bake: BakeInputs { data_root: None, realm_conf: None, client_cache: None },
        worlds: worlds.to_vec(),
    }
}

fn world(number: i32, realm: &str, players: Option<i64>) -> Value {
    Value::object(vec![
        ("world", Value::Int(i64::from(number))),
        ("realm", Value::str(realm)),
        ("players", players.map_or(Value::Null, Value::Int)),
    ])
}

fn realms() -> Vec<Realm> {
    vec![realm("radium", "Radium", &[1, 2]), realm("kimchi", "Kimchi", &[1001])]
}

#[test]
fn every_page_has_the_home_pages_card() {
    let listing = [world(1, "radium", Some(3)), world(2, "radium", None), world(1001, "kimchi", Some(12))];
    assert_eq!(
        Card {
            title: "FastRSC · RSC botting server".into(),
            description: Some("Radium: 3 online · Kimchi: 12 online".into()),
            realm: Some("kimchi".into()),
        },
        link_tags::card(&realms(), &listing)
    );
    assert_eq!(None, link_tags::card(&realms(), &[world(1, "radium", None)]).description, "no count known");
}

#[test]
fn the_image_is_the_realm_of_the_busiest_world() {
    let r = realms();
    let busiest = |l: &[Value]| link_tags::busiest(&r, l);
    assert_eq!(
        Some("kimchi".into()),
        busiest(&[world(1, "radium", Some(5)), world(2, "radium", Some(5)), world(1001, "kimchi", Some(9))]),
        "the busiest world's, not the busiest realm's: 9 over 5 and 5"
    );
    assert_eq!(
        Some("radium".into()),
        busiest(&[world(1, "radium", Some(9)), world(1001, "kimchi", Some(9))]),
        "the first among equals"
    );
    assert_eq!(
        Some("radium".into()),
        busiest(&[world(1, "radium", None), world(1001, "kimchi", None)]),
        "the first realm while no count is known"
    );
    assert_eq!(Some("kimchi".into()), busiest(&[world(1, "radium", None), world(1001, "kimchi", Some(0))]));
    assert_eq!(None, link_tags::busiest(&[], &[]));
}
