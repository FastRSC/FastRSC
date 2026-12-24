//! `Point` (model/Point.java): a tile. A point is its two coordinates and nothing else, so its handle carries them
//! and two points of one tile are one handle.

use crate::api::model::point::Point;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::fault::{Fault, Result, Throwable};

/// The point of a tile, each coordinate through `short` as the constructor takes it (Point.java:31-37).
pub(crate) fn of(x: i32, y: i32) -> Point {
    Point(handles::make(Tag::Point, (u64::from(x as i16 as u16) << 16) | u64::from(y as i16 as u16)))
}

pub(crate) fn xy(p: Point) -> Result<(i32, i32)> {
    if !handles::is(p.0, Tag::Point) {
        return Err(Fault::null());
    }
    let bits = handles::payload(p.0);
    Ok((i32::from((bits >> 16) as u16 as i16), i32::from(bits as u16 as i16)))
}

/// `Point.location` (Point.java:39-49): through `short`, and refusing negatives.
pub fn location(_cx: &Cx, x: i32, y: i32) -> Result<Point> {
    let (sx, sy) = (x as i16, y as i16);
    if sx < 0 || sy < 0 {
        return Err(Fault::with(
            Throwable::IllegalArgumentException,
            format!("Point may not contain non negative values x:{sx} y:{sy}"),
        ));
    }
    Ok(of(x, y))
}

pub fn point_new(_cx: &Cx, x: i32, y: i32) -> Result<Point> {
    Ok(of(x, y))
}

pub fn point_get_x(_cx: &Cx, this: Point) -> Result<i32> {
    Ok(xy(this)?.0)
}

pub fn point_get_y(_cx: &Cx, this: Point) -> Result<i32> {
    Ok(xy(this)?.1)
}

pub fn point_in_bounds(_cx: &Cx, this: Point, x1: i32, y1: i32, x2: i32, y2: i32) -> Result<bool> {
    let (x, y) = xy(this)?;
    Ok(x >= x1 && x <= x2 && y >= y1 && y <= y2)
}

/// `Point.getDistancePythagoras` (Point.java:408-410): the distance, truncated.
pub(crate) fn distance(x1: i32, y1: i32, x2: i32, y2: i32) -> i32 {
    let (dx, dy) = (f64::from(x1) - f64::from(x2), f64::from(y1) - f64::from(y2));
    (dx * dx + dy * dy).sqrt() as i32
}

/// `Point.equals` (Point.java:232-234): a point of the same tile.
pub fn point_equals(_cx: &Cx, this: Point, o: crate::handle::Obj) -> Result<bool> {
    xy(this)?;
    Ok(matches!(o, crate::handle::Obj::Handle(h) if h == this.0))
}

/// `Point.toString` (Point.java:404-406).
pub fn point_to_string(_cx: &Cx, this: Point) -> Result<String> {
    let (x, y) = xy(this)?;
    Ok(format!("({x}, {y})"))
}

pub fn point_to_java_string(cx: &Cx, this: Point) -> Result<String> {
    point_to_string(cx, this)
}

/// `Point.wildernessLevel` (Point.java:372-381), the engine's.
pub fn point_wilderness_level(_cx: &Cx, this: Point) -> Result<i32> {
    let (x, y) = xy(this)?;
    Ok(fastrsc_server::npc::npc_ai::wilderness_level(x, y))
}

/// `Point.inWilderness` (Point.java:268-270).
pub fn point_in_wilderness(_cx: &Cx, this: Point) -> Result<bool> {
    let (x, y) = xy(this)?;
    Ok(fastrsc_server::npc::npc_ai::in_wilderness(x, y))
}

/// `Point.inFreeWild` (Point.java:272-274).
pub fn point_in_free_wild(_cx: &Cx, this: Point) -> Result<bool> {
    let (x, y) = xy(this)?;
    Ok((1..=48).contains(&fastrsc_server::npc::npc_ai::wilderness_level(x, y)))
}

/// `Point.withinRange` (Point.java:215-217): by distance.
pub fn point_within_range(_cx: &Cx, this: Point, point: Option<Point>, radius: i32) -> Result<bool> {
    let (x, y) = xy(this)?;
    let (px, py) = xy(point.ok_or_else(Fault::null)?)?;
    Ok(distance(x, y, px, py) <= radius)
}

/// A tile whose bounds a predicate reads (Point.java:73-75).
#[derive(Clone, Copy)]
struct Tile {
    x: i32,
    y: i32,
}

impl Tile {
    fn of(p: Point) -> Result<Tile> {
        let (x, y) = xy(p)?;
        Ok(Tile { x, y })
    }

    fn in_bounds(self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        self.x >= x1 && self.x <= x2 && self.y >= y1 && self.y <= y2
    }

    fn is(self, x: i32, y: i32) -> bool {
        self.x == x && self.y == y
    }
}

/// `Point.aroundTutorialRatZone` (Point.java:434-436).
pub fn point_around_tutorial_rat_zone(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(around_tutorial_rat_zone(Tile::of(this)?))
}

fn around_tutorial_rat_zone(b: Tile) -> bool {
    b.in_bounds(226, 728, 234, 738)
}

/// `Point.inArdougne` (Point.java:444-446).
pub fn point_in_ardougne(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(in_ardougne(Tile::of(this)?))
}

fn in_ardougne(b: Tile) -> bool {
    b.in_bounds(500, 537, 600, 708)
}

/// `Point.inDwarfArea` (Point.java:449-451).
pub fn point_in_dwarf_area(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(in_dwarf_area(Tile::of(this)?))
}

fn in_dwarf_area(b: Tile) -> bool {
    b.in_bounds(240, 432, 309, 527)
}

/// `Point.inHeroQuestRangeRoom` (Point.java:429-431).
pub fn point_in_hero_quest_range_room(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(in_hero_quest_range_room(Tile::of(this)?))
}

fn in_hero_quest_range_room(b: Tile) -> bool {
    b.in_bounds(459, 672, 460, 673)
}

/// `Point.inKaramja` (Point.java:79-81).
pub fn point_in_karamja(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(in_karamja(Tile::of(this)?))
}

fn in_karamja(b: Tile) -> bool {
    b.in_bounds(323, 644, 679, 908)
}

/// `Point.inMageArena` (Point.java:459-461).
pub fn point_in_mage_arena(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(in_mage_arena(Tile::of(this)?))
}

fn in_mage_arena(b: Tile) -> bool {
    b.in_bounds(217, 119, 239, 141)
}

/// `Point.inModRoom` (Point.java:74-76).
pub fn point_in_mod_room(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(in_mod_room(Tile::of(this)?))
}

fn in_mod_room(b: Tile) -> bool {
    b.in_bounds(64, 1639, 80, 1643)
}

/// `Point.inPlatformArea` (Point.java:454-456).
pub fn point_in_platform_area(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(in_platform_area(Tile::of(this)?))
}

fn in_platform_area(b: Tile) -> bool {
    b.in_bounds(492, 614, 498, 620)
}

/// `Point.inTouristTrapCave` (Point.java:300-302).
pub fn point_in_tourist_trap_cave(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(in_tourist_trap_cave(Tile::of(this)?))
}

fn in_tourist_trap_cave(b: Tile) -> bool {
    b.in_bounds(49, 3600, 95, 3647)
}

/// `Point.inVarrock` (Point.java:439-441).
pub fn point_in_varrock(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(in_varrock(Tile::of(this)?))
}

fn in_varrock(b: Tile) -> bool {
    b.in_bounds(78, 490, 175, 537) || b.in_bounds(92, 444, 150, 490)
}

/// `Point.isAroundBoulderRock` (Point.java:469-473).
pub fn point_is_around_boulder_rock(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(is_around_boulder_rock(Tile::of(this)?))
}

fn is_around_boulder_rock(b: Tile) -> bool {
    b.in_bounds(404, 3730, 418, 3744) || b.in_bounds(407, 3718, 421, 3732) || b.in_bounds(417, 3716, 431, 3730)
}

/// `Point.isAroundTotemPole` (Point.java:476-480).
pub fn point_is_around_totem_pole(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(is_around_totem_pole(Tile::of(this)?))
}

fn is_around_totem_pole(b: Tile) -> bool {
    b.in_bounds(360, 881, 374, 895) || b.in_bounds(388, 889, 402, 903) || b.in_bounds(456, 882, 470, 896)
}

/// `Point.isInFisherKingRealm` (Point.java:84-90).
pub fn point_is_in_fisher_king_realm(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(is_in_fisher_king_realm(Tile::of(this)?))
}

fn is_in_fisher_king_realm(b: Tile) -> bool {
    b.in_bounds(388, 4, 427, 40)
        || b.in_bounds(484, 4, 523, 40)
        || b.in_bounds(411, 976, 519, 984)
        || b.in_bounds(411, 1920, 518, 1925)
        || b.in_bounds(511, 976, 519, 984)
        || b.in_bounds(511, 1920, 518, 1925)
}

/// `Point.isInSaradominMonksPlace` (Point.java:499-501).
pub fn point_is_in_saradomin_monks_place(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(is_in_saradomin_monks_place(Tile::of(this)?))
}

fn is_in_saradomin_monks_place(b: Tile) -> bool {
    b.in_bounds(249, 452, 265, 468)
}

/// `Point.isInSeersPartyHallDownstairs` (Point.java:488-490).
pub fn point_is_in_seers_party_hall_downstairs(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(is_in_seers_party_hall_downstairs(Tile::of(this)?))
}

fn is_in_seers_party_hall_downstairs(b: Tile) -> bool {
    b.in_bounds(490, 464, 500, 471)
}

/// `Point.isInSeersPartyHallUpstairs` (Point.java:289-291).
pub fn point_is_in_seers_party_hall_upstairs(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(is_in_seers_party_hall_upstairs(Tile::of(this)?))
}

fn is_in_seers_party_hall_upstairs(b: Tile) -> bool {
    b.in_bounds(490, 1408, 500, 1415)
}

/// `Point.isInZamorakMonksPlace` (Point.java:504-506).
pub fn point_is_in_zamorak_monks_place(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(is_in_zamorak_monks_place(Tile::of(this)?))
}

fn is_in_zamorak_monks_place(b: Tile) -> bool {
    b.in_bounds(679, 634, 704, 659)
}

/// `Point.isInsideFlameWall` (Point.java:464-466).
pub fn point_is_inside_flame_wall(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(is_inside_flame_wall(Tile::of(this)?))
}

fn is_inside_flame_wall(b: Tile) -> bool {
    b.in_bounds(450, 3704, 455, 3711)
}

/// `Point.isInsideGrandTreeGround` (Point.java:93-95).
pub fn point_is_inside_grand_tree_ground(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(is_inside_grand_tree_ground(Tile::of(this)?))
}

fn is_inside_grand_tree_ground(b: Tile) -> bool {
    b.in_bounds(410, 158, 422, 170)
}

/// `Point.onBlackHole` (Point.java:483-485).
pub fn point_on_black_hole(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(on_black_hole(Tile::of(this)?))
}

fn on_black_hole(b: Tile) -> bool {
    b.in_bounds(303, 3298, 307, 3302)
}

/// `Point.onTutorialIsland` (Point.java:269-271).
pub fn point_on_tutorial_island(_cx: &Cx, this: Point) -> Result<bool> {
    Ok(on_tutorial_island(Tile::of(this)?))
}

fn on_tutorial_island(b: Tile) -> bool {
    b.in_bounds(190, 720, 240, 770)
}

fn in_tutorial_landing(b: Tile) -> bool {
    b.in_bounds(214, 739, 221, 747)
}

fn in_edgeville(b: Tile) -> bool {
    b.in_bounds(198, 427, 229, 450) || b.in_bounds(208, 451, 227, 472)
}

fn in_barb_village(b: Tile) -> bool {
    b.in_bounds(209, 491, 247, 529)
}

fn in_draynor(b: Tile) -> bool {
    b.in_bounds(210, 608, 233, 659)
}

fn in_lumbridge(b: Tile) -> bool {
    b.in_bounds(108, 620, 147, 670)
}

fn in_al_kharid(b: Tile) -> bool {
    b.in_bounds(48, 659, 96, 703)
}

fn in_falador(b: Tile) -> bool {
    b.in_bounds(245, 531, 341, 583)
}

fn in_port_sarim(b: Tile) -> bool {
    b.in_bounds(246, 621, 286, 670)
}

fn in_taverly(b: Tile) -> bool {
    b.in_bounds(343, 454, 389, 512)
}

fn in_entrana(b: Tile) -> bool {
    b.in_bounds(395, 525, 441, 573)
}

fn in_catherby(b: Tile) -> bool {
    b.in_bounds(415, 475, 456, 508)
}

fn in_seers(b: Tile) -> bool {
    b.in_bounds(486, 438, 534, 482)
}

fn in_gnome_stronghold(b: Tile) -> bool {
    b.in_bounds(673, 432, 751, 537)
}

fn in_yanille(b: Tile) -> bool {
    b.in_bounds(577, 741, 647, 767)
}

fn in_brimhaven(b: Tile) -> bool {
    b.in_bounds(435, 644, 477, 709)
}

fn in_shilo_village(b: Tile) -> bool {
    b.in_bounds(384, 817, 430, 860)
}

/// `Point.isInBank` (Point.java:35-59): a bank's floor, some only from the map data that has them.
pub fn point_is_in_bank(_cx: &Cx, this: Point, map_data: i32) -> Result<bool> {
    let b = Tile::of(this)?;
    Ok((b.in_bounds(87, 689, 93, 700) && map_data >= 29)
        || b.in_bounds(437, 491, 443, 496)
        || (b.in_bounds(216, 634, 223, 638) && map_data >= 24)
        || b.in_bounds(577, 572, 585, 576)
        || b.in_bounds(551, 609, 554, 616)
        || (b.in_bounds(212, 448, 220, 453) && map_data >= 23)
        || (b.in_bounds(280, 564, 286, 573) && map_data >= 27)
        || b.in_bounds(328, 549, 334, 557)
        || b.in_bounds(714, 1399, 718, 1403)
        || b.in_bounds(508, 2421, 517, 2423)
        || b.in_bounds(451, 3376, 457, 3380)
        || b.in_bounds(498, 447, 504, 453)
        || b.in_bounds(59, 731, 59, 731)
        || b.in_bounds(399, 848, 404, 854)
        || b.in_bounds(196, 746, 203, 754)
        || b.in_bounds(712, 1440, 716, 1464)
        || (b.in_bounds(98, 510, 106, 515) && map_data >= 24)
        || b.in_bounds(147, 498, 153, 506)
        || b.in_bounds(585, 750, 590, 758)
        || b.in_bounds(172, 3521, 176, 3528)
        || b.in_bounds(172, 3529, 174, 3529)
        || b.in_bounds(170, 3521, 171, 3525))
}

/// `Point.isInSeersPartyHall` (Point.java:284-286).
pub fn point_is_in_seers_party_hall(_cx: &Cx, this: Point) -> Result<bool> {
    let b = Tile::of(this)?;
    Ok(is_in_seers_party_hall_upstairs(b) || is_in_seers_party_hall_downstairs(b))
}

/// `Point.isInWatchtowerPedestal` (Point.java:493-496).
pub fn point_is_in_watchtower_pedestal(_cx: &Cx, this: Point) -> Result<bool> {
    let b = Tile::of(this)?;
    Ok(b.is(490, 3520) || b.is(495, 3520) || b.is(490, 3525) || b.is(495, 3525))
}

/// `Point.fromHopper` (Point.java:509-514): a mill's chute.
pub fn point_from_hopper(_cx: &Cx, this: Point) -> Result<bool> {
    let b = Tile::of(this)?;
    Ok(b.is(166, 599) || b.is(179, 481) || b.is(565, 532) || b.is(162, 3533))
}

/// `Point.returnLocationName` (Point.java:125-196): the first place of the list the tile is in, else its
/// coordinates.
pub fn point_return_location_name(_cx: &Cx, this: Point) -> Result<String> {
    let b = Tile::of(this)?;
    let level = fastrsc_server::npc::npc_ai::wilderness_level(b.x, b.y);
    let places: [(bool, &str); 29] = [
        (in_hero_quest_range_room(b), "Hero's Quest Range Room"),
        (in_tutorial_landing(b), "Tutorial Landing"),
        (around_tutorial_rat_zone(b), "Tutorial Rats"),
        (on_tutorial_island(b), "Tutorial Island"),
        (on_black_hole(b), "Black Hole"),
        (in_mod_room(b), "Mod Room"),
        ((1..=48).contains(&level), "F2P Wilderness"),
        (level > 0, "Wilderness"),
        (in_varrock(b), "Varrock"),
        (in_edgeville(b), "Edgeville"),
        (in_barb_village(b), "Barbarian Village"),
        (in_draynor(b), "Draynor"),
        (in_lumbridge(b), "Lumbridge"),
        (in_al_kharid(b), "Al Kharid"),
        (in_falador(b), "Falador"),
        (in_port_sarim(b), "Port Sarim"),
        (in_taverly(b), "Taverly"),
        (in_entrana(b), "Entrana"),
        (in_catherby(b), "Catherby"),
        (is_in_seers_party_hall_upstairs(b) || is_in_seers_party_hall_downstairs(b), "Seers Party Hall"),
        (in_seers(b), "Seers"),
        (in_gnome_stronghold(b), "Gnome Stronghold"),
        (in_ardougne(b), "Ardougne"),
        (in_yanille(b), "Yanille"),
        (in_brimhaven(b), "Brimhaven"),
        (in_shilo_village(b), "Shilo Village"),
        (in_karamja(b), "Karamja"),
        (is_in_fisher_king_realm(b), "Fisher King Realm"),
        (is_inside_grand_tree_ground(b), "Grand Tree"),
    ];
    Ok(places
        .iter()
        .find(|(inside, _)| *inside)
        .map_or_else(|| format!("{},{}", b.x, b.y), |(_, name)| name.to_string()))
}

/// `Point.pointToJagexPoint` (Point.java:348-360): the floor, the sector and, off the sector's middle, the offset in
/// it.
pub(crate) fn jagex_point(x: i32, y: i32) -> String {
    let height = y / 944;
    let y_calc = y - height * 944;
    let (sector_x, sector_y) = (x / 48 + 48, y_calc / 48 + 37);
    let (offset_x, offset_y) = (x % 48, y_calc % 48);
    if offset_x == 24 && offset_y == 24 {
        return format!("{height}{sector_x:02}{sector_y:02}");
    }
    format!("{height}{sector_x:02}{sector_y:02} {offset_x:02}{offset_y:02}")
}

pub fn point_point_to_jagex_point(_cx: &Cx, this: Point) -> Result<String> {
    let (x, y) = xy(this)?;
    Ok(jagex_point(x, y))
}

/// `Point.jagexPointToPoint` (Point.java:371-405): of five characters a sector's middle, of ten a tile in it; a
/// refusal is a point too, `UNABLE_TO_CONVERT` and why.
pub fn jagex_point_to_point(_cx: &Cx, jagex_point: Option<&str>) -> Result<Point> {
    use crate::lang::text as jstr;
    const UNABLE_TO_CONVERT: i32 = -10000;
    let s = jagex_point.ok_or_else(Fault::null)?;
    let length = jstr::length(s);
    if length != 5 && length != 10 {
        return Ok(of(UNABLE_TO_CONVERT, 0));
    }
    let field = |from: i32, to: i32| jstr::parse_int(&jstr::substring(s, from, to)?);
    let parsed = (|| {
        let offsets = if length == 10 { (field(6, 8)?, field(8, 10)?) } else { (24, 24) };
        Ok::<_, Fault>((offsets, field(0, 1)?, field(1, 3)?, field(3, 5)?))
    })();
    let ((mut offset_x, mut offset_y), height, mut sector_x, mut sector_y) = match parsed {
        Ok(fields) => fields,
        Err(f) if f.is(Throwable::NumberFormatException) => return Ok(of(UNABLE_TO_CONVERT, 1)),
        Err(f) => return Err(f),
    };
    while offset_x > 47 {
        sector_x += 1;
        offset_x -= 48;
    }
    while offset_y > 47 {
        sector_y += 1;
        offset_y -= 48;
    }
    Ok(of(
        (sector_x - 48).wrapping_mul(48).wrapping_add(offset_x),
        height.wrapping_mul(944).wrapping_add((sector_y - 37).wrapping_mul(48)).wrapping_add(offset_y),
    ))
}

/// `Point.furthestWalkableTile` (Point.java:309-345): from the radius inwards, the first of eight tiles around this
/// one, the first side drawn, that a straight walk from it reaches and nothing fills; this tile for none.
pub fn point_furthest_walkable_tile(
    cx: &Cx,
    this: Point,
    _world: crate::api::model::world::world::World,
    radius: i32,
) -> Result<Point> {
    let (x, y) = xy(this)?;
    let initial_dir = crate::eng::api::util::rsc::data_conversions::random(cx, 0, 3)?;
    let mut radius = radius;
    while radius > 0 {
        for attempt in 0..8 {
            let (x_offset, y_offset) = match (initial_dir + attempt) % 4 {
                0 => (radius, if attempt < 4 { 0 } else { radius }),
                1 => (-radius, if attempt < 4 { 0 } else { radius }),
                2 => (if attempt < 4 { 0 } else { radius }, if attempt < 4 { radius } else { -radius }),
                _ => (if attempt < 4 { 0 } else { -radius }, -radius),
            };
            let candidate = of(x.wrapping_add(x_offset), y.wrapping_add(y_offset));
            let (cx_, cy_) = xy(candidate)?;
            let free = crate::eng::engine(cx, |w| {
                Ok(fastrsc_server::action::reach::path(w, cx_, cy_, x, y)? && w.traversal_mask(cx_, cy_)? & 0x70 == 0)
            })?;
            if free {
                return Ok(candidate);
            }
        }
        radius -= 1;
    }
    Ok(this)
}
