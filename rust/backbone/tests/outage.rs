//! What is an outage to wait out, and what it logs: `OutageTest`'s cases (backbone/src/test/java/fastrsc/backbone/
//! OutageTest.java), each with its expectations.

mod common;
mod fixtures;

use fastrsc_backbone::outage::Outage;
use fastrsc_backbone::sql::Failure;
use fastrsc_server::persist::StoreError;
use std::sync::{Arc, Mutex};

/// `new DatabaseException(new SQLException("failed", state))`.
fn sql(state: Option<&str>) -> StoreError {
    StoreError::Sql { state: state.map(str::to_string), message: "failed".to_string() }
}

#[test]
fn the_database_out_of_reach_is_an_outage_and_nothing_else_is() {
    for state in [
        None,
        Some("08006"),
        Some("08001"),
        Some("53300"),
        Some("53100"),
        Some("57P01"),
        Some("57P02"),
        Some("57P03"),
        Some("57P05"),
    ] {
        assert!(Outage::out_of_reach(&sql(state)), "{state:?}");
    }
    for state in ["23505", "22001", "42P01", "40001", "57014", "57P04"] {
        assert!(!Outage::out_of_reach(&sql(Some(state))), "{state}");
    }
    assert!(!Outage::out_of_reach(&StoreError::IllegalState("a member is no identity".to_string())));
    // Java's `RuntimeException(new SQLException("wrapped", "08003"))`: a cause chain is one error here
    assert!(Outage::out_of_reach(&StoreError::Sql {
        state: Some("08003".to_string()),
        message: "wrapped".to_string()
    }));
}

/// Logged as it starts and as it ends, not on every try; a failure of the work's own is the caller's, not logged here.
#[test]
fn an_outage_is_logged_as_it_starts_and_ends() {
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = lines.clone();
    let o = Outage::new("the work", Arc::new(move |line| into.lock().expect("the lines").push(line.to_string())));
    o.reached();
    assert!(!o.wait_out(&sql(Some("23505"))));
    assert!(o.wait_out(&sql(Some("08006"))));
    assert!(o.wait_out(&sql(Some("08006"))));
    assert!(o.wait_out(&sql(Some("57P01"))));
    o.reached();
    o.reached();
    let lines = lines.lock().expect("the lines").clone();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].starts_with("the work: the database is out of reach, waiting: "), "{}", lines[0]);
    assert_eq!(lines[1], "the work: the database is reached again, after 3 failed tries");
}

/// A closed database opens no connection outside its pool, its own lines' included, as its pool gives none: a world
/// whose database was closed beats no more. What either throws is the database out of reach.
#[test]
fn a_closed_database_opens_no_connection_of_its_own() {
    let Some(pg) = fixtures::server() else { return };
    let db = fixtures::fresh(&pg).open("closing");
    let mut line = db.own("line", None);
    assert_eq!(line.tx(|_| Ok::<i32, Failure>(1)).expect("a transaction on the line"), 1);
    db.close();
    let own = line.tx(|_| Ok::<i32, Failure>(1)).expect_err("refused");
    assert!(Outage::out_of_reach(&own), "{own:?}");
    let dedicated = db.dedicated("after").map(|_| ()).expect_err("refused");
    assert!(Outage::out_of_reach(&StoreError::from(dedicated.clone())), "{dedicated:?}");
    let pooled = db.tx(|_| Ok::<i32, Failure>(1)).expect_err("refused");
    assert!(Outage::out_of_reach(&pooled), "{pooled:?}");
    line.close();
}
