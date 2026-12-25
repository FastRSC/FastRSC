//! live-map's live feed tests, translated: `LiveFeedTest`, `WorldPoolTest`, `DetailFanoutTest`.

mod common;

use std::sync::Arc;

use common::{Viewer, json};
use fastrsc_live_map::dto::windows_dto::{Bank, Shop, ShopStack};
use fastrsc_live_map::dto::{BotLiveDto, MapEntityDto, PositionDto, WindowsDto};
use fastrsc_live_map::obj::{Obj, node_equals};
use fastrsc_map::json::Node;

fn same(want: &str, got: &Node, why: &str) {
    assert!(node_equals(&json(want), got), "{why}: want {want}, got {}", got.to_json());
}

mod live_feed_test {
    use super::*;
    use fastrsc_live_map::live::live_feed::{Sent, bot_delta};

    fn bot(
        name: &str,
        tick: i64,
        x: i32,
        z: i32,
        description: &str,
        msg: Option<&str>,
        dmg: Option<i32>,
    ) -> BotLiveDto {
        BotLiveDto {
            username: name.into(),
            status: Some("ONLINE".into()),
            description: Some(description.into()),
            server_tick: Some(tick),
            position: Some(PositionDto { x, z, floor: 0 }),
            dmg,
            msg: msg.map(str::to_string),
            ..BotLiveDto::default()
        }
    }

    fn part(o: &Obj, key: &str) -> Option<Obj> {
        match o {
            Obj::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()),
            _ => None,
        }
    }

    /// As a viewer parses it: a `Long` field is no `LongNode` once on the wire.
    fn reparsed(o: &Obj) -> Node {
        Node::parse(&o.to_json()).unwrap()
    }

    #[test]
    fn a_bot_is_sent_whole_once_then_only_its_changed_fields() {
        let mut sent = Sent::new();
        let first = bot_delta(&mut sent, &[bot("alice", 1, 10, 20, "walking", None, None)]).unwrap();
        assert!(matches!(part(&first, "f"), Some(Obj::List(l)) if l.len() == 1));
        assert!(part(&first, "d").is_none());

        let second = bot_delta(&mut sent, &[bot("alice", 1, 11, 20, "walking", Some("hi"), None)]).unwrap();
        assert!(part(&second, "f").is_none());
        same(
            r#"[{"username":"alice","position":{"x":11,"z":20,"floor":0},"msg":"hi"}]"#,
            &part(&second, "d").unwrap().to_node(),
            "the changed fields",
        );

        let third = bot_delta(&mut sent, &[bot("alice", 1, 11, 20, "walking", None, None)]).unwrap();
        same(
            r#"[{"username":"alice","msg":null}]"#,
            &part(&third, "d").unwrap().to_node(),
            "a field that is gone is sent as null",
        );

        assert!(
            bot_delta(&mut sent, &[bot("alice", 1, 11, 20, "walking", None, None)]).is_none(),
            "no change, no frame"
        );
    }

    #[test]
    fn the_tick_rides_along_with_a_change_but_is_no_change_of_its_own() {
        let mut sent = Sent::new();
        bot_delta(&mut sent, &[bot("alice", 1, 10, 20, "x", None, None)]);
        assert!(bot_delta(&mut sent, &[bot("alice", 2, 10, 20, "x", None, None)]).is_none(), "only the tick moved");
        let d = bot_delta(&mut sent, &[bot("alice", 3, 11, 20, "x", None, None)]).unwrap();
        same(
            r#"[{"username":"alice","position":{"x":11,"z":20,"floor":0},"serverTick":3}]"#,
            &reparsed(&part(&d, "d").unwrap()),
            "the tick with the change",
        );
    }

    #[test]
    fn a_repeated_event_is_sent_again_on_its_own_tick() {
        let mut sent = Sent::new();
        bot_delta(&mut sent, &[bot("alice", 1, 10, 20, "x", None, Some(4))]);
        let d = bot_delta(&mut sent, &[bot("alice", 2, 10, 20, "x", None, Some(4))]).unwrap();
        same(
            r#"[{"username":"alice","dmg":4,"serverTick":2}]"#,
            &reparsed(&part(&d, "d").unwrap()),
            "the same damage two ticks running is two hits",
        );
    }
}

mod world_pool_test {
    use super::*;
    use fastrsc_live_map::live::WorldPool;

    fn player(index: i32, name: &str, x: i32, z: i32) -> MapEntityDto {
        MapEntityDto::new(index, 0, Some(name), x, z, false)
    }

    fn bot(name: &str, server_index: i32, players: Vec<MapEntityDto>) -> BotLiveDto {
        BotLiveDto {
            username: name.into(),
            status: Some("ONLINE".into()),
            server_tick: Some(1),
            position: Some(PositionDto::default()),
            server_index: Some(server_index),
            players: Some(players),
            ..BotLiveDto::default()
        }
    }

    fn rows(delta: &Obj, cls: &str, kind: &str) -> Vec<Obj> {
        let get = |o: &Obj, k: &str| match o {
            Obj::Map(m) => m.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()),
            _ => None,
        };
        match get(delta, cls).and_then(|d| get(&d, kind)) {
            Some(Obj::List(l)) => l,
            _ => panic!("{cls}.{kind} in {}", delta.to_json()),
        }
    }

    #[test]
    fn our_own_bots_are_left_out_of_the_player_pool() {
        let pool = WorldPool::new();
        let alice = bot("alice", 5, vec![player(6, "Bob", 11, 20), player(7, "stranger", 12, 20)]);
        let bob = bot("Bob", 6, vec![player(5, "alice", 10, 20)]);
        let seed = pool.update(&[alice, bob]).unwrap();
        let keys: Vec<Obj> = rows(&seed, "players", "u")
            .into_iter()
            .map(|r| if let Obj::List(r) = r { r[0].clone() } else { r })
            .collect();
        assert_eq!(vec![Obj::Int(7)], keys, "players that are online bots come from the bot stream, not the pool");
    }

    #[test]
    fn a_moved_entity_sends_only_its_changed_columns() {
        let pool = WorldPool::new();
        pool.update(&[bot("alice", 5, vec![player(7, "stranger", 12, 20)])]);
        let delta = pool.update(&[bot("alice", 5, vec![player(7, "stranger", 13, 20)])]).unwrap();
        assert_eq!(r#"{"players":{"p":[[7,2,13]]}}"#, delta.to_json(), "[serverIndex, column, value]");
    }

    #[test]
    fn an_entity_seen_by_two_bots_keeps_the_view_of_one() {
        let pool = WorldPool::new();
        let a = bot("a", 1, vec![player(7, "stranger", 12, 20)]);
        let b = bot("b", 2, vec![player(7, "stranger", 13, 20)]);
        pool.update(&[a.clone(), b.clone()]);
        for i in 0..4 {
            let order = if i % 2 == 0 { [b.clone(), a.clone()] } else { [a.clone(), b.clone()] };
            assert!(pool.update(&order).is_none(), "the entity does not flip between the two bots' views");
        }
    }
}

mod detail_fanout_test {
    use super::*;
    use fastrsc_live_map::live::DetailFanout;

    fn fanout() -> DetailFanout {
        DetailFanout::new(Arc::new(|bot: &str| bot.starts_with("public")))
    }

    fn bot(name: &str, tick: i64, description: &str, windows: Option<WindowsDto>) -> BotLiveDto {
        BotLiveDto {
            username: name.into(),
            status: Some("ONLINE".into()),
            description: Some(description.into()),
            server_tick: Some(tick),
            position: Some(PositionDto { x: 1, z: 1, floor: 0 }),
            windows,
            ..BotLiveDto::default()
        }
    }

    fn set(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_watched_bot_is_sent_whole_then_every_change_including_each_tick() {
        let f = fanout();
        f.flush(&[bot("alice", 1, "walking\nstep 1", None)]);
        let v = Viewer::new(true);
        f.interest(&v.client, &set(&["alice"]), &[]);
        same(
            r#"[{"username":"alice","serverTick":1,"description":"walking\nstep 1","dialog":null,"fatiguePercent":null,"windows":null}]"#,
            &v.next_event("bx"),
            "the bot's fields whole when the viewer starts watching",
        );
        f.flush(&[bot("alice", 2, "walking\nstep 1", None)]);
        same(r#"[{"username":"alice","serverTick":2}]"#, &v.next_event("bx"), "the tick alone is a change");
    }

    #[test]
    fn a_listed_bot_is_sent_only_its_first_line_and_only_when_that_changes() {
        let f = fanout();
        let v = Viewer::new(true);
        f.interest(&v.client, &[], &set(&["alice"]));
        f.flush(&[bot("alice", 1, "walking\nstep 1", None)]);
        same(r#"[{"username":"alice","doing":"walking"}]"#, &v.next_event("bx"), "the first line");
        f.flush(&[bot("alice", 2, "walking\nstep 2", None)]);
        f.flush(&[bot("alice", 3, "banking\nstep 1", None)]);
        same(
            r#"[{"username":"alice","doing":"banking"}]"#,
            &v.next_event("bx"),
            "a tick or a later line moving is nothing a listing shows",
        );
    }

    #[test]
    fn an_anonymous_viewer_sees_no_description_and_only_bots_it_may_see() {
        let f = fanout();
        let v = Viewer::new(false);
        f.interest(&v.client, &set(&["publicBot", "private"]), &[]);
        f.flush(&[bot("publicBot", 1, "walking", None), bot("private", 1, "walking", None)]);
        same(r#"[{"username":"publicBot","serverTick":1}]"#, &v.next_event("bx"), "the public bot, scoped");
    }

    #[test]
    fn an_open_window_goes_to_a_watching_viewer_and_its_closing_as_null() {
        let f = fanout();
        let v = Viewer::new(true);
        f.interest(&v.client, &set(&["alice"]), &[]);
        let bank = Bank { worn_deposits: true, ..Bank::default() };
        f.flush(&[bot("alice", 1, "banking", Some(WindowsDto { bank: Some(bank), ..WindowsDto::default() }))]);
        same(
            r#"[{"username":"alice","serverTick":1,"description":"banking","windows":{"bank":{"notes":false,"wornDeposits":true,"depositAll":false,"depositWorn":false,"unequip":false,"rearrange":false}}}]"#,
            &v.next_event("bx"),
            "the bank",
        );
        f.flush(&[bot("alice", 2, "banking", None)]);
        same(r#"[{"username":"alice","serverTick":2,"windows":null}]"#, &v.next_event("bx"), "closed");
    }

    #[test]
    fn an_open_shop_goes_as_the_map_reads_it_its_unseen_keeper_left_out() {
        let f = fanout();
        let v = Viewer::new(true);
        f.interest(&v.client, &set(&["alice"]), &[]);
        let shop = Shop {
            keeper: None,
            general: true,
            sell_modifier: 40,
            buy_modifier: 130,
            sensitivity: 3,
            items: vec![ShopStack { id: 166, amount: 2, base: 3 }],
        };
        f.flush(&[bot("alice", 1, "shopping", Some(WindowsDto { shop: Some(shop), ..WindowsDto::default() }))]);
        same(
            r#"[{"username":"alice","serverTick":1,"description":"shopping","windows":{"shop":{"general":true,"sellModifier":40,"buyModifier":130,"sensitivity":3,"items":[{"id":166,"amount":2,"base":3}]}}}]"#,
            &v.next_event("bx"),
            "the shop",
        );
    }

    #[test]
    fn a_bot_nobody_asks_for_is_sent_to_nobody() {
        let f = fanout();
        let v = Viewer::new(true);
        f.interest(&v.client, &set(&["alice"]), &[]);
        f.flush(&[bot("bob", 1, "walking", None)]);
        assert!(v.poll().is_none());
    }
}
