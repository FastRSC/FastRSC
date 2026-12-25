//! The end a player's own logout gives its session (Packets.java:950-970): the login history's `logout`, and the
//! CLOSED code a hosted seat's engine is told, so that a bot its owner stopped is given no reason.

#[path = "support/packet_run.rs"]
mod packet_run;
mod support;

use fastrsc_server::net::engine_frames;
use fastrsc_server::persist::login_history::End;
use std::rc::Rc;

#[test]
fn a_logout_the_player_asks_for_ends_its_session_as_a_logout() {
    for (version, op) in [("10009", "LOGOUT"), ("38", "CONFIRM_LOGOUT")] {
        let out: support::Out = Rc::default();
        let Some(mut run) = packet_run::build(&["world", "rsccabbage.conf", "0"], &out) else { return };
        run.exec(&out, &["player", "0", "220", "440", version]);
        run.exec(&out, &["in", "0", "NoPayload", op]);
        let p = run.p("0");
        let player = run.world.player_mut(p);
        assert!(player.unregister_requested, "{op}: asked to leave");
        player.request_taken();
        assert_eq!(Some(End::Logout), player.logout_end(), "{op}");
        assert_eq!(
            engine_frames::closed_code(Some(End::Logout)),
            player.closed_code.load(std::sync::atomic::Ordering::SeqCst),
            "{op}: the seat's CLOSED code"
        );
    }
}
