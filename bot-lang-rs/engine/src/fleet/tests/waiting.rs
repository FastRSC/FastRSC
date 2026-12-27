//! The hosted engine's waiting bots (`Fleet::wait`, `link::hold`): a bot whose seat goes for the server's trouble, or
//! for what passes, is parked, its script and its variables kept, told to the world as stopped for what holds it, and
//! logs in again on its seat when the world runs it again; one its script, its owner or the game ended stops for good.
//! A deliberate deviation (design §2, D-hosted-engine).

use super::*;
use crate::link::{
    CLOSED_BANNED, CLOSED_CLIENT_TIMEOUT, CLOSED_CONNECTION_LOST, CLOSED_KICKED, CLOSED_LOGOUT, CLOSED_SERVER_RESTART,
};

/// A fleet of the worlds' own bots that waits, as fastrsc-hosted's link mode makes it.
fn waiting_fleet() -> Fleet<'static> {
    let mut f = link_fleet();
    f.wait = true;
    f.shard.trace = true;
    f
}

fn opened(seat: u32) -> Control {
    Control { kind: OPENED, seat, code: LOGIN_OK }
}

/// Bot 10 of user `u` on seat 1, running `p`, in the world from tick 2 and run on tick 3: its `ticks` 2. A run of it
/// again names the same program, as the link's do by its hash.
fn running(f: &mut Fleet<'static>) -> Arc<Program> {
    let p = program(COUNTS);
    f.run(1, spec(10, "u", "alice", &p));
    assert_eq!(world_tick(f, 1, Vec::new()), [(OPEN, 1)]);
    mirrored_tick(f, 2, mirrored(2, &[1]), vec![in_world(1, Vec::new())], vec![opened(1)]);
    mirrored_tick(f, 3, mirrored(3, &[1]), vec![in_world(1, Vec::new())], Vec::new());
    assert_eq!(ticks_of(f, 1), "2");
    p
}

#[test]
fn a_seat_timed_out_by_a_stall_waits_its_variables_kept_and_a_run_of_it_logs_in_again_and_runs_on() {
    let mut f = waiting_fleet();
    let p = running(&mut f);
    let timed_out = Control { kind: CLOSED, seat: 1, code: CLOSED_CLIENT_TIMEOUT };
    let entries = mirrored_tick(&mut f, 4, mirrored(4, &[]), Vec::new(), vec![timed_out]);
    assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Parked(Parked::Closed(CLOSED_CLIENT_TIMEOUT))));
    let told = statuses(&entries);
    assert_eq!(told, [(STATE_STOPPED, END_CLOSED, CLOSED_CLIENT_TIMEOUT, "logged out: client time-out".to_owned())]);
    assert_eq!(crate::link::hold(told[0].0, told[0].1, told[0].2, &told[0].3), Some(crate::link::Hold::Again));
    for n in 5..8 {
        assert!(mirrored_tick(&mut f, n, mirrored(n, &[]), Vec::new(), Vec::new()).is_empty(), "waiting: nothing sent");
    }
    assert!(f.prune().is_empty(), "a waiting bot and its user are kept");
    assert_eq!(ticks_of(&f, 1), "2", "its variables kept");

    // Its hub wakes it: a run of it logs it in on its own seat, and its script runs on where it stood.
    assert!(!f.run(9, spec(10, "u", "alice", &p)), "no new bot: the waiting one logs in again");
    assert_eq!(world_tick(&mut f, 8, Vec::new()), [(OPEN, 1)], "on its own seat");
    let entries = mirrored_tick(&mut f, 9, mirrored(9, &[1]), vec![in_world(1, Vec::new())], vec![opened(1)]);
    assert_eq!(statuses(&entries), [(STATE_RUNNING, END_NONE, 0, String::new())]);
    assert_eq!(ticks_of(&f, 1), "3", "counting on from where it stood");
}

#[test]
fn a_first_login_refused_for_a_full_world_waits_and_gets_in_when_run_again() {
    let mut f = waiting_fleet();
    let p = program(COUNTS);
    f.run(1, spec(10, "u", "alice", &p));
    world_tick(&mut f, 1, Vec::new());
    let entries = seats_tick(&mut f, 2, Vec::new(), vec![Control { kind: REFUSED, seat: 1, code: 14 }]);
    assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Parked(Parked::Refused(14))));
    assert_eq!(statuses(&entries), [(STATE_STOPPED, END_REFUSED, 14, "refused: answer 14".to_owned())]);
    assert!(f.prune().is_empty());
    // Refused again as it tries: still waiting, told again, so its hub counts the try.
    f.run(2, spec(10, "u", "alice", &p));
    assert_eq!(world_tick(&mut f, 3, Vec::new()), [(OPEN, 1)]);
    let entries = seats_tick(&mut f, 4, Vec::new(), vec![Control { kind: REFUSED, seat: 1, code: 14 }]);
    assert_eq!(statuses(&entries), [(STATE_STOPPED, END_REFUSED, 14, "refused: answer 14".to_owned())]);
    assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Parked(Parked::Refused(14))));
    f.run(3, spec(10, "u", "alice", &p));
    world_tick(&mut f, 5, Vec::new());
    mirrored_tick(&mut f, 6, mirrored(6, &[1]), vec![in_world(1, Vec::new())], vec![opened(1)]);
    assert_eq!(ticks_of(&f, 1), "1", "in, and its script started");
}

#[test]
fn its_own_logout_a_ban_a_kick_and_a_fault_stop_a_bot_for_good() {
    for (code, why) in [
        (CLOSED_LOGOUT, "its own logout: bot.logout(), or its script's end"),
        (CLOSED_BANNED, "a ban that kicks it"),
        (CLOSED_KICKED, "a kick"),
    ] {
        let mut f = waiting_fleet();
        running(&mut f);
        let c = Control { kind: CLOSED, seat: 1, code };
        let entries = mirrored_tick(&mut f, 4, mirrored(4, &[]), Vec::new(), vec![c]);
        assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Gone(Gone::Closed(code))), "{why}");
        let told = statuses(&entries);
        assert_eq!(crate::link::hold(told[0].0, told[0].1, told[0].2, &told[0].3), None, "{why}");
        assert_eq!(f.prune(), ["u"], "{why}: let go of once told");
    }
    for code in [11, 12] {
        let mut f = waiting_fleet();
        f.run(1, spec(10, "u", "alice", &program(COUNTS)));
        world_tick(&mut f, 1, Vec::new());
        seats_tick(&mut f, 2, Vec::new(), vec![Control { kind: REFUSED, seat: 1, code }]);
        assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Gone(Gone::Refused(code))), "refused {code}");
    }

    // Its script faulted: the seat's time-out after it parks nothing.
    let mut f = waiting_fleet();
    running(&mut f);
    f.bots[0].fault = Some("tick 3: x is not defined".into());
    let timed_out = Control { kind: CLOSED, seat: 1, code: CLOSED_CLIENT_TIMEOUT };
    let entries = mirrored_tick(&mut f, 4, mirrored(4, &[]), Vec::new(), vec![timed_out]);
    assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Gone(Gone::Closed(CLOSED_CLIENT_TIMEOUT))));
    assert_eq!(statuses(&entries)[0].0, STATE_FAULTED);

    // Its owner's stop while it waits lets it go, told nothing new.
    let mut f = waiting_fleet();
    running(&mut f);
    let lost = Control { kind: CLOSED, seat: 1, code: CLOSED_CONNECTION_LOST };
    mirrored_tick(&mut f, 4, mirrored(4, &[]), Vec::new(), vec![lost]);
    f.stop(10);
    assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Gone(Gone::Closed(CLOSED_CONNECTION_LOST))));
    assert!(statuses(&mirrored_tick(&mut f, 5, mirrored(5, &[]), Vec::new(), Vec::new())).is_empty());
    assert_eq!(f.prune(), ["u"]);
}

#[test]
fn a_bot_logged_out_idle_is_let_go_of_and_told_as_waiting_out_its_back_off() {
    let mut f = waiting_fleet();
    running(&mut f);
    let idle = Control { kind: CLOSED, seat: 1, code: CLOSED_IDLE };
    let entries = mirrored_tick(&mut f, 4, mirrored(4, &[]), Vec::new(), vec![idle]);
    assert_eq!(
        f.bot(1).map(|b| b.life.clone()),
        Some(Life::Gone(Gone::Closed(CLOSED_IDLE))),
        "its world runs it afresh"
    );
    let told = statuses(&entries);
    assert_eq!(crate::link::hold(told[0].0, told[0].1, told[0].2, &told[0].3), Some(crate::link::Hold::Idle));
    assert_eq!(f.prune(), ["u"]);
}

#[test]
fn a_world_refusing_a_bot_as_members_only_holds_it_back_as_the_servers_fault() {
    let mut f = waiting_fleet();
    f.run(1, spec(10, "u", "alice", &program(COUNTS)));
    world_tick(&mut f, 1, Vec::new());
    seats_tick(&mut f, 2, Vec::new(), vec![Control { kind: REFUSED, seat: 1, code: 15 }]);
    assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Parked(Parked::Refused(15))));
}

#[test]
fn a_waiting_bot_banned_as_it_logs_in_again_stops_for_good() {
    let mut f = waiting_fleet();
    let p = running(&mut f);
    let restart = Control { kind: CLOSED, seat: 1, code: CLOSED_SERVER_RESTART };
    mirrored_tick(&mut f, 4, mirrored(4, &[]), Vec::new(), vec![restart]);
    assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Parked(Parked::Closed(CLOSED_SERVER_RESTART))));
    f.run(2, spec(10, "u", "alice", &p));
    world_tick(&mut f, 5, Vec::new());
    let entries = seats_tick(&mut f, 6, Vec::new(), vec![Control { kind: REFUSED, seat: 1, code: 11 }]);
    assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Gone(Gone::Refused(11))));
    assert_eq!(statuses(&entries), [(STATE_STOPPED, END_REFUSED, 11, "refused: answer 11".to_owned())]);
    assert!(crate::link::banned(STATE_STOPPED, END_REFUSED, 11));
    assert_eq!(f.prune(), ["u"]);
}

#[test]
fn a_fleet_that_does_not_wait_stops_a_timed_out_bot_as_before() {
    let mut f = link_fleet();
    running(&mut f);
    let timed_out = Control { kind: CLOSED, seat: 1, code: CLOSED_CLIENT_TIMEOUT };
    mirrored_tick(&mut f, 4, mirrored(4, &[]), Vec::new(), vec![timed_out]);
    assert_eq!(f.bot(1).map(|b| b.life.clone()), Some(Life::Gone(Gone::Closed(CLOSED_CLIENT_TIMEOUT))));
}
