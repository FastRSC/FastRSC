//! The walk rule every host shares (src/walks.rs: what of a script's walk is sent, and whether its bot follows its
//! route's stretch) against the lab's, which asks the same rule through the page's bridge: every one the recorder's
//! scenarios asked (harness/record.ts, tests/walks.json.gz), answered here as the lab answered it. So a hosted world
//! or the ruler, calling the rule on the same walk, sends what the lab sent and steps its route when the lab did.

use bot_lang::walks::{Flight, clear, cut, follows};
use serde_json::Value as Json;
use std::io::Read;

fn ints(v: &Json) -> Vec<i32> {
    v.as_array().expect("tiles").iter().map(|n| n.as_i64().expect("an int") as i32).collect()
}

#[test]
fn every_walk_the_lab_asked_is_answered_as_the_lab_answered_it() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/walks.json.gz");
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut json = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut json).expect("the walks, gunzipped");
    let asked: Json = serde_json::from_str(&json).expect("the walks' JSON");
    let (mut cuts, mut kept, mut followed, mut stepped, mut cleared, mut held_up) = (0, 0, 0, 0, 0, 0);
    for a in asked.as_array().expect("walks") {
        let tiles = ints(&a["tiles"]);
        let pos = (a["x"].as_i64().expect("x") as i32, a["y"].as_i64().expect("y") as i32);
        let sent = a["flight"].as_object().map(|f| (ints(&f["tiles"]), f["from"].as_u64().expect("from") as usize));
        let flight = sent.as_ref().map(|(tiles, from)| Flight { tiles, from: *from });
        let walking = a["walking"].as_bool().unwrap_or(false);
        match a["rule"].as_str() {
            Some("clear") => {
                let got = clear(&tiles, pos, &ints(&a["doors"]), &ints(&a["bodies"]));
                assert_eq!(Some(got), a["answer"].as_bool(), "{a}");
                if got { cleared += 1 } else { held_up += 1 }
            }
            Some("cut") => {
                let c = cut(&tiles, pos, flight, walking);
                let want = &a["answer"];
                let got = serde_json::json!({"from": c.tiles.start, "to": c.tiles.end, "send": c.send});
                assert_eq!(&got, want, "{a}");
                if c.send { cuts += 1 } else { kept += 1 }
            }
            Some("follows") => {
                let at = a["at"].as_u64().expect("at") as usize;
                let got = follows(&tiles, at, pos, flight, walking);
                assert_eq!(Some(got), a["answer"].as_bool(), "{a}");
                if got { followed += 1 } else { stepped += 1 }
            }
            rule => panic!("a rule of {rule:?}"),
        }
    }
    // The scenarios walk: each answer is among them.
    assert!(cuts > 100 && kept > 100 && followed > 100 && stepped > 100, "{cuts} {kept} {followed} {stepped}");
    assert!(cleared > 100 && held_up > 10, "{cleared} {held_up}");
    println!(
        "{cuts} walks sent, {kept} kept back; {followed} stretches followed, {stepped} not; {cleared} clear ahead, \
         {held_up} not"
    );
}
