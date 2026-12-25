//! The packet handlers against the Java server's own `Packets`: tests/vectors/PacketVectors.java built players
//! directly, placed them in a world of the data root, gave each parsed packets and ran ticks, and wrote every
//! player's line where it changed, what its outbox took as the client's bytes, the watched tiles' ground items and
//! the streams drawn. The same scripts run here, and every line is compared.

#[path = "support/packet_run.rs"]
mod packet_run;
mod support;

use packet_run::replay;

macro_rules! vectors {
    ($($test:ident: $name:literal,)*) => {
        $(
            #[test]
            fn $test() {
                replay(
                    $name,
                    include_str!(concat!("vectors/", $name, ".script")),
                    include_str!(concat!("vectors/", $name, ".txt")),
                );
            }
        )*
    };
}

vectors! {
    smoke: "packets-smoke",
    items_cabbage: "packets-items-cabbage",
    items_uranium: "packets-items-uranium",
    takes_cabbage: "packets-takes-cabbage",
    takes_uranium: "packets-takes-uranium",
    mobs_cabbage: "packets-mobs-cabbage",
    mobs_uranium: "packets-mobs-uranium",
    objects_cabbage: "packets-objects-cabbage",
    objects_uranium: "packets-objects-uranium",
    prayers_cabbage: "packets-prayers-cabbage",
    prayers_uranium: "packets-prayers-uranium",
    newplayers_cabbage: "packets-newplayers-cabbage",
    newplayers_uranium: "packets-newplayers-uranium",
    commands_cabbage: "packets-commands-cabbage",
    commands_uranium: "packets-commands-uranium",
    desert_cabbage: "packets-desert-cabbage",
    desert_uranium: "packets-desert-uranium",
    reports_cabbage: "packets-reports-cabbage",
    reports_uranium: "packets-reports-uranium",
    testsetup_corpus_cabbage: "testsetup-corpus-cabbage",
    testsetup_corpus_uranium: "testsetup-corpus-uranium",
    testsetup_corpus_coleslaw: "testsetup-corpus-coleslaw",
    testsetup_edges_cabbage: "testsetup-edges-cabbage",
    testsetup_edges_uranium: "testsetup-edges-uranium",
    testsetup_edges_coleslaw: "testsetup-edges-coleslaw",
    testsetup_json_cabbage: "testsetup-json-cabbage",
    testsetup_json_uranium: "testsetup-json-uranium",
}
