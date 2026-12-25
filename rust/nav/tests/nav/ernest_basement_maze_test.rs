//! `ErnestBasementMazeTest`.

use std::collections::VecDeque;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::transport::downcast;
use fastrsc_nav::transports::ernest_basement_maze::{self, ErnestBasementMaze, Move, Room};
use fastrsc_nav::transports::ernest_basement_maze_transport::{self, ErnestBasementMazeTransport};

use crate::real_defs;

const D: i32 = 1 << 3;
const C: i32 = 1 << 2;
const F: i32 = 1 << 5;

fn list<T: ToString>(items: &[T]) -> String {
    let parts: Vec<String> = items.iter().map(T::to_string).collect();
    format!("[{}]", parts.join(", "))
}

/// both worlds: seven rooms, nine lever doors, six levers, the stray door 32 left out
#[test]
fn derives_the_basement() {
    for env in [real_defs::server_data(), real_defs::server_data_of(real_defs::COLESLAW)] {
        let maze = ErnestBasementMaze::for_world(env).expect("a basement");
        assert_eq!(7, maze.rooms().len(), "rooms {}", list(maze.rooms()));
        assert_eq!(9, maze.doors().len(), "doors {}", list(maze.doors()));
        assert_eq!(6, maze.levers().len());
        for d in maze.doors() {
            assert!(d.wall.y > 3370 && d.wall.y < 3390, "a basement door: {d}");
        }
        // (223,3383) is beside the ladder. A and B are by it, C and D in one room, E and F in another.
        let entry = room(&maze, env, Point::of(223, 3383));
        assert_eq!(entry.index, maze.levers()[0].room);
        assert_eq!(entry.index, maze.levers()[1].room);
        assert_eq!(maze.levers()[2].room, maze.levers()[3].room);
        assert_eq!(maze.levers()[4].room, maze.levers()[5].room);
    }
}

/// every combination asks a lever down: the ladder's removed keys open what all-up opens
#[test]
fn removed_keys_read_as_all_up() {
    for &(door, combinations) in ernest_basement_maze::COMBINATIONS {
        for c in combinations {
            assert!(c.down != 0, "door {door}");
        }
    }
}

/// from every state a descent can reach, every room can be reached
#[test]
fn every_room_from_everywhere() {
    let env = real_defs::server_data();
    let maze = ErnestBasementMaze::for_world(env).expect("a basement");
    let entry = room(&maze, env, Point::of(223, 3383)).index;
    let mut seen = vec![false; maze.rooms().len() * 64];
    let mut queue: VecDeque<i32> = VecDeque::new();
    seen[(entry * 64) as usize] = true;
    queue.push_back(entry * 64);
    let mut reachable = 0;
    while let Some(s) = queue.pop_front() {
        reachable += 1;
        let r = s / 64;
        let l = s % 64;
        for target in 0..maze.rooms().len() as i32 {
            assert!(maze.distance(r, l, target) >= 0, "no way from room {r} levers {l} to {target}");
        }
        for lv in maze.levers() {
            if lv.room == r {
                let t = r * 64 + (l ^ (1 << lv.index));
                if !seen[t as usize] {
                    seen[t as usize] = true;
                    queue.push_back(t);
                }
            }
        }
        for d in maze.doors() {
            if (d.low_room == r || d.high_room == r) && d.opens(l) {
                let t = d.across(r) * 64 + l;
                if !seen[t as usize] {
                    seen[t as usize] = true;
                    queue.push_back(t);
                }
            }
        }
    }
    assert!(reachable > maze.rooms().len(), "the flood went somewhere: {reachable}");
}

/// A wedged maze: north-east room under C, D and F down walks out by 26, 30 and 33, not 31
#[test]
fn wedged_maze_walks_out() {
    let env = real_defs::server_data_of(real_defs::COLESLAW);
    let maze = ErnestBasementMaze::for_world(env).expect("a basement");
    let here = maze.room_of(env.collision_map(), Point::of(229, 3377));
    let entry = room(&maze, env, Point::of(223, 3383)).index;
    // Under C, D and F down door 31 (D down, B and F up) is locked; 26, 30 and 33 are open.
    let levers = C | D | F;
    let first = match maze.next(here, levers, ernest_basement_maze::ALL_LEVERS, 0, entry) {
        Some(Move::Cross(c)) => c,
        other => panic!("expected a Cross, got {other:?}"),
    };
    assert_eq!(26, first.door.id);
    assert_eq!(3, maze.distance(here, levers, entry));
}

/// in doubt, a door is crossed only once every lever it reads has been re-read by a pull
#[test]
fn doubt_rereads_before_trusting() {
    let env = real_defs::server_data_of(real_defs::COLESLAW);
    let maze = ErnestBasementMaze::for_world(env).expect("a basement");
    let ne = maze.room_of(env.collision_map(), Point::of(229, 3377));
    let entry = room(&maze, env, Point::of(223, 3383)).index;
    // Door 26 reads F, so with F alone in doubt it is pulled before 26 is crossed.
    let sure = ernest_basement_maze::ALL_LEVERS & !F;
    let pull = match maze.next(ne, C | D | F, sure, 0, entry) {
        Some(Move::Pull(p)) => p,
        other => panic!("expected a Pull, got {other:?}"),
    };
    assert_eq!('F', pull.lever.letter());
    assert_eq!(None, maze.next(ne, C | D | F, 0, 0, entry));
}

/// a door refused here is never chosen again from here
#[test]
fn refused_doors_are_excluded() {
    let env = real_defs::server_data_of(real_defs::COLESLAW);
    let maze = ErnestBasementMaze::for_world(env).expect("a basement");
    let ne = maze.room_of(env.collision_map(), Point::of(229, 3377));
    let entry = room(&maze, env, Point::of(223, 3383)).index;
    let first = match maze.next(ne, C | D | F, ernest_basement_maze::ALL_LEVERS, 0, entry) {
        Some(Move::Cross(c)) => c,
        other => panic!("expected a Cross, got {other:?}"),
    };
    let refused = 1 << maze.index_of(&first.door);
    let next = maze.next(ne, C | D | F, ernest_basement_maze::ALL_LEVERS, refused, entry);
    assert!(
        !matches!(next, Some(Move::Cross(c)) if c.door.id == first.door.id),
        "not door {} again: {}",
        first.door.id,
        next.map_or("null".to_string(), |m| m.to_string())
    );
}

/// one transport into each room, from every other, always open
#[test]
fn transports() {
    let env = real_defs::server_data();
    let ts = ernest_basement_maze_transport::for_world(env, "ERNEST_BASEMENT_MAZE");
    assert_eq!(7, ts.len());
    for t in &ts {
        assert_eq!(6, t.entries().len());
        assert!(t.cost() > 0);
        let m = downcast::<ErnestBasementMazeTransport>(t.as_ref()).expect("an ErnestBasementMazeTransport");
        let landing = t.destination_from(t.entries()[0]);
        assert_eq!(m.target_room(), m.maze().room_of(env.collision_map(), landing));
    }
}

fn room(maze: &ErnestBasementMaze, env: &ServerData, p: Point) -> Room {
    maze.rooms()[maze.room_of(env.collision_map(), p) as usize]
}
