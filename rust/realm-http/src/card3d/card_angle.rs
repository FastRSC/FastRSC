//! `CardAngle`: a camera angle of the 3D map, orthographic: `yaw` and `pitch` in degrees as its URL names them, and
//! the image plane they give (World3DView, applyCamera and screenBasis). In three space, x mirrored
//! (`x3 = botXTiles * 128 - X`, `z3 = Z`, engine units, Y up), a point lies
//!
//! ```text
//!   U = x3 cos(yaw) - z3 sin(yaw)                                       across the image, rightward
//!   V = -x3 sin(pitch) sin(yaw) + Y cos(pitch) - z3 sin(pitch) cos(yaw)   up the image
//!   D = x3 cos(pitch) sin(yaw) + Y sin(pitch) + z3 cos(pitch) cos(yaw)    toward the camera
//! ```

use std::sync::LazyLock;

use fastrsc_java::number;

#[derive(Clone, Debug, PartialEq)]
pub struct CardAngle {
    pub id: String,
    pub yaw: f64,
    pub pitch: f64,
}

/// The angles the cards take in turn: yaws a quarter turn and an eighth apart, so the three a crowd is shown from
/// (`RealmCard3d::ANGLES_PER_CROWD`) differ by more than a mirror's.
pub static ALL: LazyLock<Vec<CardAngle>> = LazyLock::new(|| {
    vec![of(0, 45), of(135, 55), of(270, 45), of(45, 55), of(180, 45), of(315, 55), of(90, 45), of(225, 55)]
});

pub fn of(yaw: i32, pitch: i32) -> CardAngle {
    CardAngle { id: format!("y{yaw}p{pitch}"), yaw: f64::from(yaw), pitch: f64::from(pitch) }
}

/// The angle named `id`, as [`ALL`] names it; `IllegalArgumentException`'s message for none.
pub fn named(id: &str) -> Result<&'static CardAngle, String> {
    ALL.iter().find(|a| a.id == id).ok_or_else(|| format!("no card angle {id}"))
}

impl CardAngle {
    pub fn sin_yaw(&self) -> f64 {
        self.yaw.to_radians().sin()
    }

    pub fn cos_yaw(&self) -> f64 {
        self.yaw.to_radians().cos()
    }

    pub fn sin_pitch(&self) -> f64 {
        self.pitch.to_radians().sin()
    }

    pub fn cos_pitch(&self) -> f64 {
        self.pitch.to_radians().cos()
    }

    /// The client's camera yaw for this angle, in 1024ths of a turn: 512 looks as the 3D map's yaw 0 does.
    pub fn yaw1024(&self) -> i32 {
        (512 - number::round(self.yaw * 1024.0 / 360.0) as i32).rem_euclid(1024)
    }

    /// The client's camera pitch for this angle, in 1024ths of a turn: 768 looks straight down.
    pub fn pitch1024(&self) -> i32 {
        number::round(1024.0 - self.pitch * 1024.0 / 360.0) as i32
    }
}
