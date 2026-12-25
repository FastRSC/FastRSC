//! `CardScene`: a crowd to draw cards of, as a file: its floor, the players, NPCs and ground items (`z` absolute), the
//! places whose scenery or boundary is not the locs' ([`Change`]: `id` -1 for the locs' one gone), the camera (else one
//! fitted to the players; its `y` else the ground's under it), the client's frame counter, and the cards to draw of
//! it, each a [`CardAngle`], a size and a zoom (else the camera's). A player or NPC may stand between tiles (`at`, world
//! units, else its tile's centre), in the walk-cycle frame of its step frame (`step`), with a line over its head
//! (`msg`), an action bubble's item (`bubble`), a hits bar's green steps of 30 (`bar`), a hit splat's damage (`hit`)
//! and a player's skull (`skull`); the projectiles in flight ([`Shot`]: from and to in world units, the caster's NPC id
//! or 0, the sprite and the frames left) and the teleport bubbles ([`Bubble`]: the tile, the kind and the frames
//! shown):
//!
//! ```text
//! {"floor": 0, "camera": {"x": 0, "z": 0, "y": 0, "zoom": 0}, "frame": 0,
//!  "mobs": [{"kind": "PLAYER", "id": 0, "x": 0, "z": 0, "dir": 0, "look": "1,2,…|2,8,14,0",
//!            "at": [0, 0], "step": 0, "msg": "Hello", "bubble": 0, "bar": 30, "hit": 0, "skull": 1}, …],
//!  "projectiles": [{"from": [0, 0], "to": [0, 0], "npc": 0, "sprite": 2, "range": 20}, …],
//!  "bubbles": [{"x": 0, "z": 0, "kind": 0, "time": 10}, …],
//!  "scenery": [{"boundary": true, "id": 2, "x": 0, "z": 0, "dir": 0}, …],
//!  "cards": [{"angle": "y0p45", "w": 480, "h": 252, "zoom": 9.5}, …]}
//! ```

use std::path::Path;

use fastrsc_client_render::render::overhead::Overhead;
use fastrsc_map::json::Node;
use fastrsc_world3d_bake::realm_scene::Change;

use super::card_angle::CardAngle;
use super::card_camera::{CardCamera, FLOOR_HEIGHT};
use super::card_render::{Bubble, CardRender, Kind, Mob, Shot, TILE};

#[derive(Clone, Debug, PartialEq)]
pub struct CardScene {
    pub floor: i32,
    pub camera: Option<Camera>,
    pub mobs: Vec<Mob>,
    pub scenery: Vec<Change>,
    pub cards: Vec<Card>,
    pub frame_counter: i32,
    pub shots: Vec<Shot>,
    pub bubbles: Vec<Bubble>,
}

/// The file's camera: `y` none for the ground's under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub x: f64,
    pub z: f64,
    pub y: Option<f64>,
    pub zoom: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub angle: String,
    pub w: i32,
    pub h: i32,
    pub zoom: f64,
}

/// `get(name)`, which must be there (Java reads a missing one as null and fails on it).
fn need<'a>(n: &'a Node, name: &str) -> Result<&'a Node, String> {
    n.get(name).ok_or_else(|| format!("java.lang.NullPointerException: no \"{name}\" in {}", n.to_json()))
}

fn int(n: &Node) -> Result<i32, String> {
    n.as_int().map_err(|e| e.0)
}

/// `asDouble()`: a number's value, 0 for null and missing; anything else fails.
fn double(n: &Node) -> Result<f64, String> {
    match n {
        Node::Missing | Node::Null => Ok(0.0),
        Node::Int(i) => Ok(f64::from(*i)),
        Node::Long(l) => Ok(*l as f64),
        Node::Double(d) => Ok(*d),
        Node::Big(s) => s.parse().map_err(|_| format!("{s} cannot be read as a double")),
        _ => Err(format!("{} cannot be read as a double", n.kind())),
    }
}

fn is_number(n: &Node) -> bool {
    matches!(n, Node::Int(_) | Node::Long(_) | Node::Double(_) | Node::Big(_))
}

fn string(n: &Node) -> Result<String, String> {
    n.as_string().map_err(|e| e.0)
}

impl CardScene {
    /// A crowd with no projectile and no teleport bubble.
    pub fn new(
        floor: i32,
        camera: Option<Camera>,
        mobs: Vec<Mob>,
        scenery: Vec<Change>,
        cards: Vec<Card>,
        frame_counter: i32,
    ) -> CardScene {
        CardScene { floor, camera, mobs, scenery, cards, frame_counter, shots: Vec::new(), bubbles: Vec::new() }
    }

    /// These cards of the crowd.
    pub fn with_cards(&self, some: Vec<Card>) -> CardScene {
        CardScene { cards: some, ..self.clone() }
    }

    pub fn read(file: &Path) -> Result<CardScene, String> {
        let text = std::fs::read(file).map_err(|e| format!("java.io.IOException: {}: {e}", file.display()))?;
        let s = Node::parse_bytes(&text).map_err(|e| format!("{}: {e:?}", e.class()))?;
        let floor = s.path("floor").as_int_or(0);
        let c = s.path("camera");
        let camera = if c.is_object() {
            Some(Camera {
                x: double(need(c, "x")?)?,
                z: double(need(c, "z")?)?,
                y: if is_number(c.path("y")) { Some(double(need(c, "y")?)?) } else { None },
                zoom: double(need(c, "zoom")?)?,
            })
        } else {
            None
        };
        let mut mobs = Vec::new();
        for m in s.path("mobs").elements() {
            let x = int(need(m, "x")?)?;
            let z = int(need(m, "z")?)?;
            let at = m.path("at");
            let over = Overhead {
                message: if m.path("msg").is_string() { Some(string(need(m, "msg")?)?) } else { None },
                bubble_item: m.path("bubble").as_int_or(-1),
                health_step: m.path("bar").as_int_or(-1),
                damage: m.path("hit").as_int_or(-1),
                skull: m.path("skull").as_int_or(0),
            };
            let unit_x = if at.is_array() { int(at.at(0))? } else { x.wrapping_mul(TILE).wrapping_add(TILE / 2) };
            let unit_z = if at.is_array() { int(at.at(1))? } else { z.wrapping_mul(TILE).wrapping_add(TILE / 2) };
            mobs.push(Mob::stepped(
                Kind::value_of(&string(need(m, "kind")?)?)?,
                m.path("id").as_int_or(0),
                x,
                z,
                m.path("dir").as_int_or(-1),
                if m.path("look").is_string() { Some(string(need(m, "look")?)?) } else { None },
                unit_x,
                unit_z,
                m.path("step").as_int_or(0),
                over,
            ));
        }
        let mut scenery = Vec::new();
        for o in s.path("scenery").elements() {
            scenery.push(Change {
                boundary: o.path("boundary").as_boolean_or(false),
                id: int(need(o, "id")?)?,
                x: int(need(o, "x")?)?,
                y: int(need(o, "z")?)?,
                direction: o.path("dir").as_int_or(0),
            });
        }
        let mut shots = Vec::new();
        for p in s.path("projectiles").elements() {
            let from = need(p, "from")?;
            let to = need(p, "to")?;
            shots.push(Shot {
                from_x: int(from.at(0))?,
                from_z: int(from.at(1))?,
                to_x: int(to.at(0))?,
                to_z: int(to.at(1))?,
                caster_npc_id: p.path("npc").as_int_or(0),
                sprite: int(need(p, "sprite")?)?,
                range: int(need(p, "range")?)?,
            });
        }
        let mut bubbles = Vec::new();
        for b in s.path("bubbles").elements() {
            bubbles.push(Bubble {
                x: int(need(b, "x")?)?,
                z: int(need(b, "z")?)?,
                kind: b.path("kind").as_int_or(0),
                time: int(need(b, "time")?)?,
            });
        }
        let mut cards = Vec::new();
        for k in s.path("cards").elements() {
            cards.push(Card {
                angle: string(need(k, "angle")?)?,
                w: int(need(k, "w")?)?,
                h: int(need(k, "h")?)?,
                zoom: double_or(k.path("zoom"), 0.0),
            });
        }
        Ok(CardScene {
            floor,
            camera,
            mobs,
            scenery,
            cards,
            frame_counter: s.path("frame").as_int_or(0),
            shots,
            bubbles,
        })
    }

    /// The players' tiles, `x, z` pairs floor-local.
    pub fn players(&self) -> Vec<i64> {
        let mut out = Vec::new();
        for m in &self.mobs {
            if m.kind == Kind::Player && m.z / FLOOR_HEIGHT == self.floor {
                out.push(i64::from(m.x));
                out.push(i64::from(m.z % FLOOR_HEIGHT));
            }
        }
        out
    }

    /// The scene's camera, its zoom `zoom` where that is above 0, standing where `render` has the ground; or one fitted
    /// to its players at `angles` for `render`'s cards.
    pub fn camera(&self, render: &mut CardRender, angles: &[CardAngle], zoom: f64) -> CardCamera {
        let floor = self.floor;
        if let Some(camera) = self.camera {
            let y = match camera.y {
                Some(y) => y,
                None => render.stand_at(floor, camera.x.floor() as i32, camera.z.floor() as i32),
            };
            return CardCamera::new(camera.x, camera.z, floor, y, if zoom > 0.0 { zoom } else { camera.zoom });
        }
        let at = self.players();
        let mut sx = 0.0;
        let mut sz = 0.0;
        let mut i = 0;
        while i + 1 < at.len() {
            sx += at[i] as f64;
            sz += at[i + 1] as f64;
            i += 2;
        }
        let n = f64::from((at.len() / 2).max(1) as i32);
        let (w, h) = (render.width(), render.height());
        let mut stand = |x: i32, z: i32| render.stand_at(floor, x, z);
        let fitted = CardCamera::of_crowd(&at, floor, sx / n, sz / n, angles, w, h, &mut stand);
        if zoom > 0.0 { CardCamera::new(fitted.x, fitted.z, floor, fitted.y, zoom) } else { fitted }
    }
}

/// `asDouble(default)`: a number's value, a string that reads as one; else `default`.
fn double_or(n: &Node, default: f64) -> f64 {
    match n {
        Node::Str(s) => s.trim().parse().unwrap_or(default),
        Node::Missing | Node::Null | Node::Array(_) | Node::Object(_) | Node::Bool(_) => default,
        _ => double(n).unwrap_or(default),
    }
}
