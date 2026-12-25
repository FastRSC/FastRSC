//! `openrsc.bot.render.MobGait`: a player's or NPC's walk as the game client steps it, a client frame
//! ([`FRAME_MS`] ms) at a time, from the tiles the server sends it to: where it stands between them, which way it faces
//! and its step frame. The client keeps the last ten tiles sent, moves [`MOVE_PER_FRAME`] units a frame toward the
//! next (a tile is [`TILE`]), faster while more than two are still to walk, and places the mob outright on a tile more
//! than three tiles away or past eight still to walk. A mob that stops keeps its step frame. Positions are world
//! units: a tile's centre is `tile * 128 + 64` (mudclient.java:2302-2344, 2379-2420, 11748-11830, 11859-11945).

/// A client frame.
pub const FRAME_MS: i64 = 20;
/// How far a mob moves a frame (Config.java:58, `C_MOVE_PER_FRAME`).
pub const MOVE_PER_FRAME: i32 = 4;
pub const TILE: i32 = 128;
const WAYPOINTS: usize = 10;
/// The most tiles still to walk the client walks rather than places the mob on (Config.java:134).
const MOST_STEPS: i32 = 8;
/// The NPC whose step frame runs while it stands (mudclient.java:11863-11865).
const STEPS_IN_PLACE: i32 = 43;

const NORTH: i32 = 0;
const NORTH_WEST: i32 = 1;
const WEST: i32 = 2;
const SOUTH_WEST: i32 = 3;
const SOUTH: i32 = 4;
const SOUTH_EAST: i32 = 5;
const EAST: i32 = 6;
const NORTH_EAST: i32 = 7;

#[derive(Clone, Debug)]
pub struct MobGait {
    waypoints_x: [i32; WAYPOINTS],
    waypoints_z: [i32; WAYPOINTS],
    waypoint_current: usize,
    waypoint_next: usize,
    x: i32,
    z: i32,
    step_frame: i32,
    direction: i32,
    animation_next: i32,
    /// The NPC's id, -1 for a player.
    npc_id: i32,
    /// The frame it has been stepped to: wall-clock ms over [`FRAME_MS`].
    frame: i64,
}

impl MobGait {
    /// `placed`: a mob the client is sent for the first time, at world units `x, z` facing `dir`, at wall-clock `ms`.
    pub fn placed(x: i32, z: i32, dir: i32, npc_id: i32, ms: i64) -> MobGait {
        let mut waypoints_x = [0; WAYPOINTS];
        let mut waypoints_z = [0; WAYPOINTS];
        waypoints_x[0] = x;
        waypoints_z[0] = z;
        MobGait {
            waypoints_x,
            waypoints_z,
            waypoint_current: 0,
            waypoint_next: 0,
            x,
            z,
            step_frame: 0,
            direction: dir,
            animation_next: dir,
            npc_id,
            frame: ms.div_euclid(FRAME_MS),
        }
    }

    /// `copy`.
    pub fn copy(&self) -> MobGait {
        self.clone()
    }

    /// `sent`: the server's next word of the mob, at wall-clock `ms`.
    pub fn sent(&mut self, x: i32, z: i32, dir: i32, npc_id: i32, ms: i64) {
        self.step_to(ms);
        self.animation_next = dir;
        if npc_id >= 0 {
            self.npc_id = npc_id;
        }
        let mut i = self.waypoint_current;
        if x != self.waypoints_x[i] || z != self.waypoints_z[i] {
            i = (i + 1) % WAYPOINTS;
            self.waypoint_current = i;
            self.waypoints_x[i] = x;
            self.waypoints_z[i] = z;
        }
    }

    /// `stepTo`: steps every client frame up to wall-clock `ms`.
    pub fn step_to(&mut self, ms: i64) {
        let to = ms.div_euclid(FRAME_MS);
        while self.frame < to {
            if self.idle() {
                self.direction = self.animation_next;
                if self.npc_id == STEPS_IN_PLACE {
                    self.step_frame =
                        self.step_frame.wrapping_add((i64::from(i32::MAX / 2)).min(to - self.frame) as i32);
                }
                self.frame = to;
                return;
            }
            self.step();
            self.frame += 1;
        }
    }

    fn idle(&self) -> bool {
        (self.waypoint_current + 1) % WAYPOINTS == self.waypoint_next
    }

    fn step(&mut self) {
        let target = (self.waypoint_current + 1) % WAYPOINTS;
        let next = self.waypoint_next;
        let steps = if next < target { target - next } else { WAYPOINTS + target - next } as i32;
        let mut amount = MOVE_PER_FRAME;
        if steps > 2 {
            amount = (steps - 1) * MOVE_PER_FRAME;
        }
        let (nx, nz) = (self.waypoints_x[next], self.waypoints_z[next]);
        let dx = nx - self.x;
        let dz = nz - self.z;
        let mut faced = -1;
        if dx <= TILE * 3 && dz <= TILE * 3 && dx >= -TILE * 3 && dz >= -TILE * 3 && steps <= MOST_STEPS {
            if nx > self.x {
                faced = WEST;
                self.x += amount;
                self.step_frame += 1;
            } else if nx < self.x {
                faced = EAST;
                self.x -= amount;
                self.step_frame += 1;
            }
            if self.x - nx < amount && self.x - nx > -amount {
                self.x = nx;
            }
            if nz > self.z {
                faced = if faced < 0 {
                    SOUTH
                } else if faced == WEST {
                    SOUTH_WEST
                } else {
                    SOUTH_EAST
                };
                self.z += amount;
                self.step_frame += 1;
            } else if nz < self.z {
                faced = if faced < 0 {
                    NORTH
                } else if faced == WEST {
                    NORTH_WEST
                } else {
                    NORTH_EAST
                };
                self.z -= amount;
                self.step_frame += 1;
            }
            if self.z - nz < amount && self.z - nz > -amount {
                self.z = nz;
            }
        } else {
            self.x = nx;
            self.z = nz;
        }
        if faced >= 0 {
            self.direction = faced;
        }
        if nx == self.x && nz == self.z {
            self.waypoint_next = (next + 1) % WAYPOINTS;
        }
    }

    pub fn x(&self) -> i32 {
        self.x
    }

    pub fn z(&self) -> i32 {
        self.z
    }

    pub fn step_frame(&self) -> i32 {
        self.step_frame
    }

    pub fn direction(&self) -> i32 {
        self.direction
    }
}
