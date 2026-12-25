//! `CrowdsApartTest`, translated: the realms' cards of a frame kept apart (`CrowdsApart`, `RealmCard3d.pickApart`): no
//! two looking at places near each other, none looking at a tile of the hidden area or the wilderness, each on a crowd
//! with players in view, whatever the crowds.

use fastrsc_game_data::world::collision_map::FLOOR_HEIGHT;
use fastrsc_java::SplittableRandom;
use fastrsc_realm_http::crowds_apart::{near, pick};
use fastrsc_realm_http::realm_card3d::{self, hidden, pick_apart};
use fastrsc_realm_http::realm_shot::{Choice, Land, REACH, RealmShot, fallback};

#[test]
fn near_is_within_four_sectors_both_ways_on_any_floor() {
    let floor = f64::from(FLOOR_HEIGHT);
    assert!(near([100.0, 500.0], [100.0, 500.0]));
    assert!(near([100.0, 500.0], [244.0, 500.0]), "windows a sector apart");
    assert!(!near([100.0, 500.0], [292.0, 500.0]), "a whole sector between them");
    assert!(!near([100.0, 500.0], [100.0, 692.0]));
    assert!(near([100.0, 500.0], [100.0, 500.0 + 3.0 * floor]), "under it");
}

#[test]
fn each_realm_takes_its_first_place_not_near_an_earlier_pick_else_the_farthest() {
    let a = vec![[100.0, 500.0], [500.0, 500.0]];
    let b = vec![[110.0, 510.0], [120.0, 600.0], [700.0, 200.0]];
    assert_eq!(vec![0, 2], pick(&[a.clone(), b.clone()]));
    assert_eq!(vec![0, 1], pick(&[b, a.clone()]));
    assert_eq!(vec![0, 1], pick(&[a.clone(), vec![[100.0, 500.0], [150.0, 520.0]]]), "all near: the farthest");
    assert_eq!(vec![-1, 0], pick(&[vec![], a]));
}

/// `n` players about `x, z`, a few tiles apart.
fn crowd(x: i64, z: i64, n: i64) -> Vec<i64> {
    let mut out = Vec::new();
    for i in 0..n {
        out.push(x + i % 5);
        out.push(z + i % 3);
    }
    out
}

fn all_land() -> Land {
    use fastrsc_game_data::world::collision_map::WIDTH;
    Land::new(vec![true; (WIDTH * FLOOR_HEIGHT) as usize]).unwrap()
}

fn focus(number: i64, c: &Choice, at: &[i64]) -> [f64; 2] {
    realm_card3d::focus(number, c.bounds, at)
}

/// The players at `at` the camera shows at every angle round `focus`.
fn in_view(focus: [f64; 2], at: &[i64]) -> i32 {
    let mut n = 0;
    let mut i = 0;
    while i + 1 < at.len() {
        if (at[i] as f64 + 0.5 - focus[0]).hypot(at[i + 1] as f64 + 0.5 - focus[1]) <= f64::from(REACH) {
            n += 1;
        }
        i += 2;
    }
    n
}

#[test]
fn two_realms_whose_crowds_coincide_show_two_of_them_apart() {
    let at = [crowd(120, 650, 40), crowd(420, 650, 30)].concat();
    let radium = RealmShot::new("radium", None, SplittableRandom::new(1));
    let kimchi = RealmShot::new("kimchi", None, SplittableRandom::new(2));
    let picks = pick_apart(0, &[&radium, &kimchi], &[at.clone(), at.clone()], &[]);
    assert!(picks[0].spot.is_some());
    assert!(picks[1].spot.is_some());
    assert!(
        !near(focus(0, &picks[0], &at), focus(0, &picks[1], &at)),
        "the second realm shows the other crowd: {picks:?}"
    );
}

#[test]
fn a_realm_whose_only_crowd_the_other_shows_shows_a_spot_of_land_apart() {
    let at = crowd(120, 650, 40);
    let radium = RealmShot::new("radium", Some(all_land()), SplittableRandom::new(1));
    let kimchi = RealmShot::new("kimchi", Some(all_land()), SplittableRandom::new(2));
    let picks = pick_apart(0, &[&radium, &kimchi], &[at.clone(), at.clone()], &[]);
    assert!(picks[0].spot.is_some());
    assert!(picks[1].spot.is_none(), "a spot of land");
    assert!(!near(focus(0, &picks[0], &at), focus(0, &picks[1], &at)));

    let bare = RealmShot::new("kimchi", None, SplittableRandom::new(2));
    let only = pick_apart(0, &[&bare], std::slice::from_ref(&at), &[focus(0, &picks[0], &at)])[0];
    assert_eq!(fallback("kimchi"), only.bounds, "no land to wander: the farthest, its fallback");
}

#[test]
fn the_fallbacks_are_outside_the_hidden_area() {
    for realm in ["radium", "kimchi", "other"] {
        let b = fallback(realm);
        assert!(!hidden(realm_card3d::focus(0, b, &[])), "{realm}");
    }
}

#[test]
fn over_a_long_run_no_frame_pairs_nearby_places_and_none_looks_into_the_hidden_area() {
    // Where the realms' bots gather, the same for both: two spots of the mainland, one at the wilderness's south
    // edge, and two crowds either side of its corner whose middle is inside it.
    let sites: [[i64; 2]; 5] = [[120, 650], [420, 650], [215, 433], [338, 425], [330, 432]];
    let radium = RealmShot::new("radium", Some(all_land()), SplittableRandom::new(1));
    let kimchi = RealmShot::new("kimchi", Some(all_land()), SplittableRandom::new(2));
    let mut r = SplittableRandom::new(9);
    let mut crowds = 0;
    let mut land = 0;
    for n in 0..1500i64 {
        let mut at: Vec<Vec<i64>> = Vec::new();
        for s in &sites {
            if r.next_int_bound(3) > 0 {
                let x = s[0] + i64::from(r.next_int_range(-2, 3));
                let z = s[1] + i64::from(r.next_int_range(-1, 2));
                at.push(crowd(x, z, 4 + i64::from(r.next_int_bound(40))));
            }
        }
        let a = at.concat();
        let b = if r.next_int_bound(4) == 0 { Vec::new() } else { a.clone() };
        // Each crowd a different realm picks first, as the cards' plan has them.
        let flip = n % 2 == 1;
        let picks = if flip {
            let mut p = pick_apart(n, &[&kimchi, &radium], &[b.clone(), a.clone()], &[]);
            p.reverse();
            p
        } else {
            pick_apart(n, &[&radium, &kimchi], &[a.clone(), b.clone()], &[])
        };
        let fa = focus(n, &picks[0], &a);
        let fb = focus(n, &picks[1], &b);
        assert!(!near(fa, fb), "{n}: {fa:?} and {fb:?}");
        assert!(!hidden(fa), "{n}: {fa:?}");
        assert!(!hidden(fb), "{n}: {fb:?}");
        for (i, pick) in picks.iter().enumerate() {
            let (f, at) = if i == 0 { (fa, &a) } else { (fb, &b) };
            if pick.spot.is_some() {
                assert!(in_view(f, at) > 0, "{n}: no one in view at {f:?}");
            }
        }
        crowds += picks.iter().filter(|p| p.spot.is_some()).count();
        land += picks.iter().filter(|p| p.spot.is_none()).count();
    }
    assert!(crowds > 2000, "mostly crowds: {crowds}");
    assert!(land > 0, "and spots of land: {land}");
}
