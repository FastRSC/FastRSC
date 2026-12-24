//! `CombatLevelSqlTest`: the combat level the staff pages sort by in SQL ([`users::combat_level_sql`]) is the one they
//! show ([`users::combat_level`], ViewUpdater.combatLevel): equal for every mask a realm's conf can give (-1, no combat
//! level, and each of 0 to 7) over random skill sets and the edges: all 1s, all 99s, melee against ranged at and either
//! side of its switch, prayer and magic through every level, and too few skills.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;

use std::collections::HashSet;

use common::Postgres;
use fastrsc_admin::users;
use fastrsc_backbone::sql::{Conn, P, get};
use fastrsc_java::random::{Lcg, Random};

const MASKS: [i32; 9] = [-1, 0, 1, 2, 3, 4, 5, 6, 7];

#[test]
fn the_sql_gives_the_java_level_under_every_mask() {
    let Some(bin) = common::pg_bin() else {
        return;
    };
    let sets = skill_sets();
    let pg = Postgres::start(&bin);
    let mut c = Conn::connect(&pg.target("postgres", "combat level sql test")).expect("the server's database");
    c.set_auto_commit(true).expect("auto-commit");
    c.update("CREATE TEMP TABLE levels (id integer PRIMARY KEY, skill_max integer[] NOT NULL)", &[])
        .expect("the table");
    for (i, set) in sets.iter().enumerate() {
        c.update("INSERT INTO levels VALUES (?, ?)", &[P::Int(i as i32), P::Ints(set.clone())]).expect("a set");
    }
    for mask in MASKS {
        let mut checked = 0;
        let sql = format!("SELECT id, {} FROM levels ORDER BY id", users::combat_level_sql("skill_max", mask));
        for rs in c.query(&sql, &[]).expect("the levels") {
            let set = &sets[get::int(&rs, 1).expect("an id") as usize];
            assert_eq!(
                users::combat_level(set, mask),
                get::int(&rs, 2).expect("a level"),
                "mask {mask}, max levels {set:?}"
            );
            checked += 1;
        }
        assert_eq!(sets.len(), checked, "mask {mask}");
    }
    let distinct: HashSet<i32> = sets.iter().map(|s| users::combat_level(s, 7)).collect();
    assert!(distinct.len() > 50, "the sets span the levels");
}

fn skill_sets() -> Vec<Vec<i32>> {
    let mut out = vec![filled(1), filled(99), filled(0), vec![0; 6], Vec::new()];
    let mut r = Lcg::new(7);
    for _ in 0..5_000 {
        let mut s = vec![0; 18];
        for k in s.iter_mut() {
            *k = 1 + r.next_int_bound(99);
        }
        out.push(s);
    }
    // Melee against ranged: twice attack plus strength at, one under and one over three times ranged.
    for ranged in 1..=99 {
        for d in -1..=1 {
            let attack = 3 * ranged + d;
            if attack % 2 != 0 || attack / 2 < 2 || attack / 2 > 198 {
                continue;
            }
            let sum = attack / 2;
            let mut s = filled(1);
            s[0] = 99.min(sum - 1);
            s[2] = sum - s[0];
            s[4] = ranged;
            s[1] = 1 + r.next_int_bound(99);
            s[3] = 1 + r.next_int_bound(99);
            out.push(s);
        }
    }
    // Prayer and magic through every level, the rest fixed, each eighth of a level crossed.
    for level in 1..=99 {
        for base in [1, 40, 99] {
            let mut prayer = filled(base);
            prayer[5] = level;
            out.push(prayer);
            let mut magic = filled(base);
            magic[6] = level;
            out.push(magic);
        }
    }
    out
}

fn filled(level: i32) -> Vec<i32> {
    vec![level; 18]
}
