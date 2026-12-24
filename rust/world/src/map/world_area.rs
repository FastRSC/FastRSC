//! Upstream's world geometry (`constants/Constants.java:77-104`). One coordinate space holds every plane: plane `p`
//! is the band of rows from `p * 944`, and the world runs past the fourth plane to row 4031. Regions are 48 by 48
//! tiles and do not line up with planes (944 is not a multiple of 48), so a region can straddle two planes.

pub const WIDTH: i32 = 1008;
pub const HEIGHT: i32 = 4032;
pub const PLANE_HEIGHT: i32 = 944;
pub const REGION_SIZE: i32 = 48;
pub const REGIONS_X: i32 = WIDTH / REGION_SIZE;
pub const REGIONS_Y: i32 = HEIGHT / REGION_SIZE;
pub const REGIONS: i32 = REGIONS_X * REGIONS_Y;
pub const TILES_PER_REGION: i32 = REGION_SIZE * REGION_SIZE;

/// `RegionManager.withinWorld` (`RegionManager.java:211-213`).
pub fn within_world(x: i32, y: i32) -> bool {
    (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y)
}

/// The region holding a tile inside the world.
pub fn region(x: i32, y: i32) -> i32 {
    (x / REGION_SIZE) * REGIONS_Y + y / REGION_SIZE
}

pub fn region_x(region: i32) -> i32 {
    region / REGIONS_Y
}

pub fn region_y(region: i32) -> i32 {
    region % REGIONS_Y
}

/// A tile's place within its region, as upstream indexes `tiles[x % 48][y % 48]`.
pub fn local(x: i32, y: i32) -> i32 {
    (x % REGION_SIZE) * REGION_SIZE + y % REGION_SIZE
}

/// A tile coordinate packed into an int: `y << 10 | x`.
pub fn pack(x: i32, y: i32) -> i32 {
    y << 10 | x
}

pub fn x(packed: i32) -> i32 {
    packed & 0x3FF
}

pub fn y(packed: i32) -> i32 {
    ((packed as u32) >> 10) as i32
}
