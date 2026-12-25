//! `openrsc.nav.transports.ErnestBasementMazeTransport`.

use std::sync::{Arc, LazyLock};

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::engage_spec::{BespokeScript, EngageSpec};
use crate::transports::ernest_basement_maze::ErnestBasementMaze;

pub static ENGAGE: LazyLock<EngageSpec> = LazyLock::new(|| EngageSpec::bespoke(BespokeScript::ERNEST_BASEMENT_MAZE));

const MOVE_COST: i32 = 30;

/// The whole way into one room of the [`ErnestBasementMaze`] from any other, lever pulls and door crossings included,
/// played by a hand-written script. One transport per room, fired from the anchor of every other room and landing on
/// its own. It is always open: the levers are state the script reads and changes, not a gate. Its cost is 30 per move
/// of the way from lever A's room with every lever up, as a fresh descent finds the basement.
#[derive(Debug)]
pub struct ErnestBasementMazeTransport {
    constant: String,
    maze: Arc<ErnestBasementMaze>,
    target: i32,
    entries: Vec<Point>,
    cost: i32,
    name: String,
}

/// One transport into each room of `env`'s basement, or none when the world has none.
pub fn for_world(env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
    let Some(maze) = ErnestBasementMaze::for_world(env) else {
        return Vec::new();
    };
    let maze = Arc::new(maze);
    let entry_room = maze.levers()[0].room;
    let mut out: Vec<Box<dyn Transport>> = Vec::new();
    for to in maze.rooms() {
        let mut entries = Vec::new();
        for from in maze.rooms() {
            if from.index != to.index {
                entries.push(from.anchor);
            }
        }
        let moves = maze.distance(entry_room, 0, to.index);
        out.push(Box::new(ErnestBasementMazeTransport {
            constant: id.to_string(),
            maze: Arc::clone(&maze),
            target: to.index,
            entries,
            cost: MOVE_COST * 1.max(moves),
            name: String::new(),
        }));
    }
    out
}

impl ErnestBasementMazeTransport {
    pub fn maze(&self) -> &ErnestBasementMaze {
        &self.maze
    }

    pub fn target_room(&self) -> i32 {
        self.target
    }
}

impl Transport for ErnestBasementMazeTransport {
    fn prereq(&self) -> Prereq {
        Prereq::always()
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.entries.iter().any(|e| e.x == x && e.y == y)
    }

    fn entries(&self) -> Vec<Point> {
        self.entries.clone()
    }

    fn destination_from(&self, _from: Point) -> Point {
        self.maze.rooms()[self.target as usize].anchor
    }

    fn cost(&self) -> i32 {
        self.cost
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        Some(ENGAGE.clone())
    }

    fn arm(&self) -> Option<String> {
        let a = self.maze.rooms()[self.target as usize].anchor;
        Some(format!("to_{}_{}", a.x, a.y))
    }

    fn cost_override_key(&self) -> String {
        self.constant.clone()
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn assign_name(&mut self, name: String) {
        self.name = name;
    }
}
