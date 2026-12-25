//! `HostedSeatAddressTest`'s translation: a hosted seat's address (docs/hosted-engine.md §4). A seat logs in under
//! `public_clients_only`, its token and not its address opening it; it logs in from its OPEN's address, else from the
//! one its wanted bot carries, its user's as the website recorded it, else from 0.0.0.0, which names no host; an
//! address that is not public is recorded nowhere, a public one as any login's; and an admin's seat makes no admin host
//! of its address. A deliberate deviation (design §2, D-hosted-engine).
//!
//! Needs the test data root (`FASTRSC_DATA_ROOT`) and the Postgres binaries (`FASTRSC_PG_BIN`).

#[path = "../../backbone/tests/common/mod.rs"]
mod pg;
mod stepped;
#[path = "../src/store.rs"]
mod store;
#[path = "../../world/tests/common/mod.rs"]
mod world_common;

use fastrsc_backbone::sql::P;
use fastrsc_server::net::engine_links::Wanted;
use fastrsc_server::protocol::hosted_generator;
use stepped::{Character, Stepped};

const SEED: i64 = 11;
/// A public address of the user's, as the website recorded it.
const HOME: &str = "5.6.7.8";

#[test]
fn under_public_clients_only_every_seat_logs_in_from_its_users_address_or_none() {
    let (none, given, wanted) = ("noaddress", "givenaddr", "wantedaddr");
    let Some(mut w) = Stepped::boot(
        "seataddress",
        SEED,
        &[("public_clients_only", "true"), ("max_players_per_ip", "1")],
        &[
            Character { name: none, x: 120, y: 648 },
            Character { name: given, x: 121, y: 648 },
            Character { name: wanted, x: 122, y: 648 },
        ],
    ) else {
        return;
    };
    let mut c = w.database();
    let ranked = c
        .update(
            "UPDATE users SET rank = 1 WHERE id = (SELECT user_id FROM accounts WHERE lower(username) = ?)",
            &[P::Str(Some(none.to_string()))],
        )
        .expect("the rank");
    c.commit().expect("the rank committed");
    assert_eq!(1, ranked, "an admin's character");
    let world = w.links.world_numbers()[0];
    w.links.want(
        world,
        &[Wanted {
            id: 1,
            user: "u1".into(),
            character: wanted.into(),
            token: stepped::token(wanted),
            program: "00".repeat(32),
            ir: "{}".into(),
            mine: Vec::new(),
            address: HOME.into(),
        }],
    );
    let all = hosted_generator::ALL as u16;
    w.open(none, all, "");
    w.open(given, all, HOME);
    w.open(wanted, all, "");
    w.login_all(20);
    let online = w.online();
    assert!(
        [none, given, wanted].iter().all(|n| online.iter().any(|o| o == n)),
        "every seat logs in under public_clients_only: {:?}",
        w.controls()
    );
    assert_eq!(
        Some("0.0.0.0".to_string()),
        w.player(none, |p| p.login_ip.clone()),
        "a seat of no known address logs in from none"
    );
    assert_eq!(
        Some(HOME.to_string()),
        w.player(given, |p| p.login_ip.clone()),
        "a seat logs in from its OPEN's address"
    );
    assert_eq!(
        Some(HOME.to_string()),
        w.player(wanted, |p| p.login_ip.clone()),
        "a seat logs in from its wanted bot's address"
    );
    assert!(w.player(none, |p| p.operator_local), "its address, not public, recorded nowhere");
    assert!(!w.player(wanted, |p| p.operator_local), "a public one recorded as any login's");
    let admin_host =
        w.world.call(|server| Ok(server.pre_login.filter().is_host_admin("0.0.0.0"))).expect("the world answers");
    assert!(!admin_host, "an admin's seat makes no admin host");
}
