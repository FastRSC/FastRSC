//! `CardRender`: a realm's cards as the game client draws its world: the land, scenery and crowd round the camera
//! ([`RealmScene`], the client's own software renderer), with the definitions the realm's conf gives the client, seen
//! from a [`CardAngle`] with no perspective. Not safe for use by two threads at once: as the client's renderer, it is
//! not `Send`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use fastrsc_client_render::defs::{Config, EntityHandler};
use fastrsc_client_render::image::IntImage;
use fastrsc_client_render::render::overhead::Overhead;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_java::{number, string};
use fastrsc_server::host::local_time;
use fastrsc_world::config::ConfigParser;
use fastrsc_world3d_bake::realm_scene::{Change, RealmScene};

use super::card_angle::CardAngle;
use super::card_camera::{CardCamera, FLOOR_HEIGHT};

/// A tile's world units.
pub const TILE: i32 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Player,
    Npc,
    Item,
}

impl Kind {
    /// `Kind.valueOf`.
    pub fn value_of(name: &str) -> Result<Kind, String> {
        match name {
            "PLAYER" => Ok(Kind::Player),
            "NPC" => Ok(Kind::Npc),
            "ITEM" => Ok(Kind::Item),
            _ => Err(format!("No enum constant fastrsc.web.map.card3d.CardRender.Kind.{name}")),
        }
    }
}

/// A player, NPC or ground item on tile `x, z` (`z` absolute), facing `dir`; `look` a player's worn layers and colours.
/// A player or NPC stands at world units `unit_x, unit_z` (`unit_z` absolute; a tile's centre is `tile * 128 + 64`),
/// on its way between tiles while it walks, in the walk-cycle frame its `step_frame` picks (`MobGait`) moved on `phase`
/// quarters of the cycle, in a stride while it is `walking` ([`drawn_step`]), with `over` drawn over it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mob {
    pub kind: Kind,
    pub id: i32,
    pub x: i32,
    pub z: i32,
    pub dir: i32,
    pub look: Option<String>,
    pub unit_x: i32,
    pub unit_z: i32,
    pub step_frame: i32,
    pub over: Overhead,
    pub phase: i32,
    pub walking: bool,
}

impl Mob {
    /// One in the walk-cycle frame its `step_frame` picks, as the client draws it.
    #[allow(clippy::too_many_arguments)]
    pub fn stepped(
        kind: Kind,
        id: i32,
        x: i32,
        z: i32,
        dir: i32,
        look: Option<String>,
        unit_x: i32,
        unit_z: i32,
        step_frame: i32,
        over: Overhead,
    ) -> Mob {
        Mob { kind, id, x, z, dir, look, unit_x, unit_z, step_frame, over, phase: 0, walking: false }
    }

    /// One standing at its tile's centre, in its first walk-cycle frame, with nothing over it.
    pub fn standing(kind: Kind, id: i32, x: i32, z: i32, dir: i32, look: Option<String>) -> Mob {
        Mob::stepped(
            kind,
            id,
            x,
            z,
            dir,
            look,
            x.wrapping_mul(TILE).wrapping_add(TILE / 2),
            z.wrapping_mul(TILE).wrapping_add(TILE / 2),
            0,
            Overhead::none(),
        )
    }
}

/// The step frame a mob is drawn with, whose walk-cycle frame is `WALK[step / quarter % 4]` with `WALK` {0, 1, 2, 1}
/// (mudclient.java:398, 6404, 6656), `quarter` 6 for a player and an NPC's walk model: the client's `step_frame` moved on
/// `phase` quarters, and a mob that is `walking` drawn in the cycle's third quarter for its first, whose frame 0 is the
/// one a mob that never walked stands in: a walker is in frame 1 or 2, each half the time. The client draws every mob
/// that set out on the same frame in the same stride, so a crowd walking together reads as standing in a still; the
/// cards spread the crowd's strides and never draw a walker in the standing frame.
pub fn drawn_step(step_frame: i32, quarter: i32, phase: i32, walking: bool) -> i32 {
    let q = quarter.max(1);
    let mut at = (step_frame / q).wrapping_add(phase).rem_euclid(4);
    if walking && at == 0 {
        at = 2;
    }
    at * q
}

/// A projectile of sprite `sprite` flying from world units `from_x, from_z` to `to_x, to_z` (`z` absolute), `range` of
/// its frames left, cast by NPC `caster_npc_id` or by a player (0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    pub from_x: i32,
    pub from_z: i32,
    pub to_x: i32,
    pub to_z: i32,
    pub caster_npc_id: i32,
    pub sprite: i32,
    pub range: i32,
}

/// A teleport bubble of `kind` (0 a teleport, 1 a telegrab) on tile `x, z` (`z` absolute), `time` frames in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bubble {
    pub x: i32,
    pub z: i32,
    pub kind: i32,
    pub time: i32,
}

/// What nothing is drawn at, beyond the realm's land.
pub const BACKDROP: i32 = 0x10101A;
/// How far back along the view the camera stands, in world units: in front of all a card shows, whose ground lies
/// within half a card's height of the look point.
pub const DISTANCE: i32 = 8000;

/// A player's client frames to each quarter of its walk cycle (mudclient.java:6656).
pub const PLAYER_QUARTER: i32 = 6;

/// What a realm's cards are drawn from: its data root, its conf there and the client's `Cache` folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inputs {
    pub data_root: PathBuf,
    pub realm_conf: PathBuf,
    pub client_cache: PathBuf,
}

impl Inputs {
    /// These, each resolved; none where one is not given or not there.
    pub fn of(data_root: Option<&Path>, realm_conf: Option<&Path>, client_cache: Option<&Path>) -> Option<Inputs> {
        let (Some(data_root), Some(realm_conf), Some(client_cache)) = (data_root, realm_conf, client_cache) else {
            return None;
        };
        let conf = if realm_conf.is_absolute() { realm_conf.to_path_buf() } else { data_root.join(realm_conf) };
        if !data_root.join("conf/server").is_dir()
            || !conf.is_file()
            || !client_cache.join("video/models.orsc").is_file()
        {
            return None;
        }
        Some(Inputs { data_root: data_root.to_path_buf(), realm_conf: conf, client_cache: client_cache.to_path_buf() })
    }

    /// The client's definitions for the realm, its sprites among them: as the server's config packet sets every flag
    /// the client reads them by from the realm's conf (ServerConfigs.frame, the pride month as of `now_ms` in the
    /// system's zone), and its members' items as a members' world's.
    pub fn defs_at(&self, now_ms: i64) -> Result<EntityHandler, String> {
        let raw = game_server_confs(&self.data_root, &self.realm_conf)?;
        let name = self.realm_conf.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let c = ConfigParser::parse(&raw, &self.data_root, &name)
            .map_err(|e| format!("fastrsc.world.config.ConfigException: {}", e.message))?;
        let mut k = Config::new(&self.client_cache.to_string_lossy());
        k.s_want_custom_sprites = c.custom.want_custom_sprites;
        let june = local_time::june(None).or_else(|_| local_time::june(Some("UTC")))?;
        let flags = [
            ("S_SPAWN_AUCTION_NPCS", c.custom.spawn_auction_npcs),
            ("S_WANT_BANK_NOTES", c.bank.want_bank_notes),
            ("S_RIGHT_CLICK_BANK", c.bank.right_click_bank),
            ("S_RIGHT_CLICK_TRADE", c.bank.right_click_trade),
            ("S_WANT_EQUIPMENT_TAB", c.custom.want_equipment_tab),
            ("S_WANT_LEFTCLICK_WEBS", c.custom.want_leftclick_webs),
            ("S_BATCH_PROGRESSION", c.custom.batch_progression),
            ("S_WANT_CUSTOM_LANDSCAPE", c.custom.want_custom_landscape),
            ("S_SHOW_UNIDENTIFIED_HERB_NAMES", c.custom.show_unidentified_herb_names),
            ("S_IMPROVED_ITEM_OBJECT_NAMES", c.custom.improved_item_object_names),
            ("S_WANT_EXTENDED_CATS_BEHAVIOR", c.events.want_extended_cats_behavior),
            ("S_WANT_CERT_AS_NOTES", c.bank.want_cert_as_notes),
            ("S_WANT_OPENPK_POINTS", c.custom.want_openpk_points),
            ("S_ALLOW_BEARDED_LADIES", c.client.allow_bearded_ladies),
            ("S_PRIDE_MONTH", c.events.pride_month && june(now_ms)),
            ("S_WANT_FIXED_OVERHEAD_CHAT", c.custom.fix_overhead_chat),
        ];
        k.flags = flags.iter().filter(|(_, on)| *on).map(|(f, _)| f.to_string()).collect();
        Ok(EntityHandler::new(k, c.game.member_world))
    }

    /// [`Inputs::defs_at`] now, as the server decides its pride month at boot.
    pub fn defs(&self) -> Result<EntityHandler, String> {
        self.defs_at(fastrsc_http::date::now_ms())
    }

    pub fn server_conf(&self) -> Result<ServerConf, String> {
        ServerConf::at(&self.data_root.join("conf/server")).map_err(|e| format!("java.io.UncheckedIOException: {e}"))
    }

    pub fn world(&self) -> Result<WorldProfile, String> {
        WorldProfile::from_conf_file(&self.realm_conf, &[]).map_err(|e| format!("java.io.IOException: {e}"))
    }
}

/// `GameServer.confs(dataRoot, realmConf.toString(), Map.of())`.
fn game_server_confs(data_root: &Path, realm_conf: &Path) -> Result<fastrsc_world::config::ConfSettings, String> {
    fastrsc_server::host::live_check::confs(data_root, &realm_conf.to_string_lossy(), &BTreeMap::new())
        .map_err(|e| format!("java.io.IOException: {e}"))
}

impl std::fmt::Display for Inputs {
    /// The record's `toString`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Inputs[dataRoot={}, realmConf={}, clientCache={}]",
            self.data_root.display(),
            self.realm_conf.display(),
            self.client_cache.display()
        )
    }
}

pub struct CardRender {
    scene: RealmScene,
    defs: Rc<EntityHandler>,
    width: i32,
    height: i32,
}

impl CardRender {
    /// Cards of `w` by `h` px of the realm `input` names, drawn with `defs`.
    pub fn new(input: &Inputs, defs: Rc<EntityHandler>, w: i32, h: i32) -> Result<CardRender, String> {
        let conf = input.server_conf()?;
        let world = input.world()?;
        let scene =
            RealmScene::new(Rc::clone(&defs), &conf, &world, w, h).map_err(|e| format!("java.io.IOException: {e}"))?;
        Ok(CardRender { scene, defs, width: w, height: h })
    }

    /// The height things stand at on tile `x, z` of `floor`, in world units up.
    pub fn stand_at(&mut self, floor: i32, x: i32, z: i32) -> f64 {
        self.scene.show(floor, x, z);
        f64::from(self.scene.ground_y(x.wrapping_mul(128).wrapping_add(64), z.wrapping_mul(128).wrapping_add(64)))
    }

    /// The card of `mobs`, `shots` and `bubbles` that `cam` sees from `angle`, the realm's scenery and boundaries as
    /// `scenery` says they stand now (`RealmScene.change`), the client's frame counter at `frame_counter`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        cam: &CardCamera,
        angle: &CardAngle,
        mobs: &[Mob],
        scenery: &[Change],
        shots: &[Shot],
        bubbles: &[Bubble],
        frame_counter: i32,
    ) -> IntImage {
        let floor = cam.floor;
        self.scene.show(floor, cam.x.floor() as i32, cam.z.floor() as i32);
        self.scene.change(scenery);
        self.scene.set_frame_counter(frame_counter);
        let base = i64::from(floor) * i64::from(FLOOR_HEIGHT);
        let height = i64::from(FLOOR_HEIGHT);
        for m in mobs {
            if i64::from(m.z) < base || i64::from(m.z) >= base + height {
                continue;
            }
            let z = (i64::from(m.z) - base) as i32;
            let unit_z = (i64::from(m.unit_z) - base * i64::from(TILE)) as i32;
            let dir = if (0..=9).contains(&m.dir) { m.dir } else { 0 };
            match m.kind {
                Kind::Player => self.player(m, unit_z, dir),
                Kind::Npc => {
                    let step = drawn_step(m.step_frame, self.npc_quarter(m.id), m.phase, m.walking);
                    self.scene.add_npc(m.unit_x, unit_z, dir, step, m.id, m.over.clone());
                }
                Kind::Item => self.scene.add_item(m.x, z, m.id),
            }
        }
        let base_units = base * i64::from(TILE);
        let floor_units = height * i64::from(TILE);
        for s in shots {
            let fz = i64::from(s.from_z) - base_units;
            let tz = i64::from(s.to_z) - base_units;
            if fz >= 0 && fz < floor_units && tz >= 0 && tz < floor_units {
                self.scene.add_projectile(s.from_x, fz as i32, s.to_x, tz as i32, s.caster_npc_id, s.sprite, s.range);
            }
        }
        for b in bubbles {
            if i64::from(b.z) >= base && i64::from(b.z) < base + height {
                self.scene.add_teleport_bubble(b.x, (i64::from(b.z) - base) as i32, b.kind, b.time);
            }
        }
        let scale = number::round(f64::from(self.height.wrapping_mul(256)) / (cam.zoom * 128.0)) as i32;
        self.scene.render(
            number::round(cam.x * 128.0) as i32,
            number::round(cam.y) as i32,
            number::round(cam.z * 128.0) as i32,
            angle.pitch1024(),
            angle.yaw1024(),
            DISTANCE,
            scale,
            BACKDROP,
        )
    }

    /// [`CardRender::draw`] with no projectile and no teleport bubble.
    pub fn draw_still(
        &mut self,
        cam: &CardCamera,
        angle: &CardAngle,
        mobs: &[Mob],
        scenery: &[Change],
        frame_counter: i32,
    ) -> IntImage {
        self.draw(cam, angle, mobs, scenery, &[], &[], frame_counter)
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    /// A player of `look` `"<12 layers>|<hair>,<top>,<bottom>,<skin>"`; one without a look is not drawn.
    fn player(&mut self, m: &Mob, unit_z: i32, dir: i32) {
        let Some(look) = m.look.as_deref().filter(|l| !l.is_empty()) else { return };
        let halves: Vec<&str> = look.split('|').collect();
        let ls = string::split(halves[0], ',');
        let mut layers = [0i32; 12];
        for (i, l) in layers.iter_mut().enumerate().take(ls.len()) {
            *l = parse(ls[i]);
        }
        let cs = if halves.len() > 1 { string::split(halves[1], ',') } else { Vec::new() };
        let step = drawn_step(m.step_frame, PLAYER_QUARTER, m.phase, m.walking);
        self.scene.add_player(
            m.unit_x,
            unit_z,
            dir,
            step,
            layers,
            colour(&cs, 0),
            colour(&cs, 1),
            colour(&cs, 2),
            colour(&cs, 3),
            m.over.clone(),
        );
    }

    /// An NPC's client frames to each quarter of its walk cycle: its walk model (mudclient.java:6404).
    fn npc_quarter(&self, id: i32) -> i32 {
        self.defs.npc_def(id).walk_model
    }
}

fn colour(cs: &[&str], i: usize) -> i32 {
    if i < cs.len() { parse(cs[i]) } else { 0 }
}

/// `Integer.parseInt(s.trim())`, 0 for what does not read.
fn parse(s: &str) -> i32 {
    number::parse_int(string::trim(s), 10).unwrap_or(0)
}
