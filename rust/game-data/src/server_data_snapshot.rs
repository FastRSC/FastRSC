//! `ServerDataSnapshot`: a world's [`ServerData`] as bytes, which the pages' route planner rebuilds the world from
//! without the server's conf tree: the profile and rules, the defs' XML trees, the item and NPC defs, the locs and
//! spawns, and the collision map's planes. Big-endian (Java's `DataOutputStream`); a string is an i32 byte length
//! (-1 for none) and UTF-8.

use std::collections::HashMap;
use std::io;

use crate::defs::{
    DoorDefs, EXTRAS_FILES, ExtraDefs, ItemDef, ItemDefs, NpcDef, NpcDefs, ObjectDefs, SPELL_FILE, TileDefs, XmlTree,
    boundary_locs, ground_item_locs, npc_locs, object_tele_points, scenery_locs,
};
use crate::geometry::Point;
use crate::server_conf::ServerConf;
use crate::server_data::ServerData;
use crate::server_rules::{NpcBlocking, ServerRules};
use crate::world::collision_map::{CollisionMap, HEIGHT, Planes, WIDTH};
use crate::world_profile::{Feature, WorldProfile};

const MAGIC: i32 = 0x52534344;
/// Raised with every change to the layout.
const VERSION: i32 = 13;

const DEFS_XML: [&str; 4] = ["DoorDef.xml", "TileDef.xml", "GameObjectDef.xml", SPELL_FILE];

const TELEPORTS: &str = "ObjectTelePoints.xml";

/// Java's `DataOutputStream` over a byte array.
struct Out(Vec<u8>);

impl Out {
    fn int(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }

    fn short(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }

    fn boolean(&mut self, v: bool) {
        self.0.push(u8::from(v));
    }

    /// `writeDouble`: `doubleToLongBits`, every NaN its canonical one.
    fn double(&mut self, v: f64) {
        let bits = if v.is_nan() { 0x7ff8_0000_0000_0000u64 } else { v.to_bits() };
        self.0.extend_from_slice(&bits.to_be_bytes());
    }

    fn string(&mut self, s: Option<&str>) {
        match s {
            None => self.int(-1),
            Some(s) => {
                self.int(s.len() as i32);
                self.0.extend_from_slice(s.as_bytes());
            }
        }
    }
}

/// Writes `data`, which must have been loaded from `conf`: the XML parts are parsed again from that tree. An error
/// when an XML file of `conf` cannot be read.
pub fn write(conf: &ServerConf, data: &ServerData) -> io::Result<Vec<u8>> {
    let mut out = Out(Vec::with_capacity(1 << 24));
    out.int(MAGIC);
    out.int(VERSION);

    let world = data.world();
    out.string(Some(world.name()));
    out.string(Some(world.db_name()));
    out.int(world.based_map_data());
    out.int(world.location_data());
    out.boolean(world.member_world());
    out.int(world.view_distance());
    out.int(world.features().len() as i32);
    for f in world.features() {
        out.string(Some(f.java_name()));
    }
    write_rules(&mut out, world.rules());

    let mut docs: Vec<(String, XmlTree)> = Vec::new();
    for name in DEFS_XML {
        docs.push((name.to_string(), XmlTree::parse_file(&conf.defs().join(name))?));
    }
    for name in EXTRAS_FILES {
        docs.push((format!("extras/{name}"), XmlTree::parse_file(&conf.extras().join(name))?));
    }
    let teleports = conf.extras().join(TELEPORTS);
    if teleports.exists() {
        docs.push((format!("extras/{TELEPORTS}"), XmlTree::parse_file(&teleports)?));
    }
    let mut names: Vec<String> = Vec::new();
    let mut index: HashMap<String, i32> = HashMap::new();
    for (_, doc) in &docs {
        name_elements(doc, &mut names, &mut index);
    }
    out.int(names.len() as i32);
    for name in &names {
        out.string(Some(name));
    }
    out.int(docs.len() as i32);
    for (name, doc) in &docs {
        out.string(Some(name));
        write_tree(&mut out, doc, &index);
    }

    let items = data.item_defs();
    out.int(items.size());
    for id in 0..items.size() {
        let d = items.get(id);
        out.boolean(d.is_some());
        if let Some(d) = d {
            out.int(d.id);
            out.string(d.name.as_deref());
            out.string(d.description.as_deref());
            out.int(d.base_price);
            out.boolean(d.stackable);
            out.boolean(d.wearable);
            out.int(d.required_level);
            out.int(d.required_skill_id);
            out.int(d.wear_slot);
            out.int(d.wearable_id);
            out.boolean(d.untradable);
            out.boolean(d.noteable);
            out.boolean(d.members_only);
            out.boolean(d.female_only);
            out.string(d.command.as_deref());
            out.int(d.appearance_id);
            out.int(d.armour_bonus);
            out.int(d.weapon_aim_bonus);
            out.int(d.weapon_power_bonus);
            out.int(d.magic_bonus);
            out.int(d.prayer_bonus);
        }
    }

    let npcs = data.npc_defs();
    out.int(npcs.size());
    for id in 0..npcs.size() {
        let d = npcs.get(id);
        out.boolean(d.is_some());
        if let Some(d) = d {
            out.int(d.id);
            out.string(d.name.as_deref());
            out.int(d.combat_level);
            out.int(d.hits);
            out.boolean(d.attackable);
            out.boolean(d.aggressive);
            out.int(d.respawn_time);
            out.string(d.description.as_deref());
            out.int(d.attack);
            out.int(d.strength);
            out.int(d.defense);
            out.boolean(d.ranged);
            out.boolean(d.members);
        }
    }

    out.int(data.scenery_locs().len() as i32);
    for l in data.scenery_locs() {
        out.int(l.id);
        out.int(l.pos.x);
        out.int(l.pos.y);
        out.int(l.direction);
    }
    out.int(data.boundary_locs().len() as i32);
    for l in data.boundary_locs() {
        out.int(l.id);
        out.int(l.pos.x);
        out.int(l.pos.y);
        out.int(l.direction);
    }
    out.int(data.npc_locs().len() as i32);
    for s in data.npc_locs() {
        out.int(s.id);
        out.int(s.start.x);
        out.int(s.start.z);
        out.int(s.min.x);
        out.int(s.min.z);
        out.int(s.max.x);
        out.int(s.max.z);
    }
    out.int(data.ground_item_locs().len() as i32);
    for s in data.ground_item_locs() {
        out.int(s.id);
        out.int(s.x);
        out.int(s.z);
        out.int(s.amount);
        out.int(s.respawn);
    }

    let p = data.collision_map().planes();
    out.int(p.component_count);
    out.0.extend_from_slice(p.flags);
    out.0.extend_from_slice(p.object_flags);
    for &b in p.projectile_allowed {
        out.boolean(b);
    }
    for &v in p.components {
        out.short(v);
    }
    out.0.extend_from_slice(p.static_steps);
    out.0.extend_from_slice(p.ground_texture);
    out.0.extend_from_slice(p.ground_overlay);
    out.0.extend_from_slice(p.roof_texture);
    Ok(out.0)
}

fn write_rules(out: &mut Out, r: &ServerRules) {
    out.string(Some(r.npc_blocking.java_name()));
    out.int(r.max_pvp_melee_distance);
    out.boolean(r.fatigue);
    out.boolean(r.sleeping);
    out.boolean(r.equipment_tab);
    out.boolean(r.batching);
    out.int(r.bank_capacity);
    out.boolean(r.custom_banks);
    out.boolean(r.quick_bank);
    out.boolean(r.bank_pins);
    out.boolean(r.bank_notes);
    out.boolean(r.bank_presets);
    out.boolean(r.cert_deposit);
    out.boolean(r.certer_bank_exchange);
    out.boolean(r.drop_x);
    out.boolean(r.quick_trade);
    out.boolean(r.decanting);
    out.boolean(r.post_quest_regions_open);
    out.boolean(r.post_quest_items_reclaimable);
    out.boolean(r.wormbrain_barter);
    out.int(r.game_tick_ms);
    out.double(r.npc_respawn_multiplier);
    out.int(r.max_item_id);
    out.int(r.max_scenery_id);
    out.double(r.combat_exp_rate);
    out.double(r.skilling_exp_rate);
    out.boolean(r.fishing_spots_deplete);
    out.boolean(r.extended_mining_rocks);
    out.boolean(r.npcs_dont_retreat);
    out.boolean(r.left_click_webs);
    out.boolean(r.no_level_requirement_wield);
    out.boolean(r.equip_quest_items_without_quests);
    out.boolean(r.strict_check_all);
    out.boolean(r.strict_poisoned_dart_check);
    out.boolean(r.strict_poisoned_knife_check);
    out.boolean(r.strict_poisoned_spear_check);
    out.boolean(r.form_fitting_chainmail);
    out.boolean(r.combat_odyssey);
    out.boolean(r.kbd_rare_drop_table);
    out.int(r.aggro_range);
    out.boolean(r.stops_gathering_fatigued);
    out.boolean(r.looted_chests_stuck);
}

/// Java's `LinkedHashMap.putIfAbsent(name, size)` over the tree, depth first.
fn name_elements(node: &XmlTree, names: &mut Vec<String>, index: &mut HashMap<String, i32>) {
    if !index.contains_key(&node.name) {
        index.insert(node.name.clone(), names.len() as i32);
        names.push(node.name.clone());
    }
    for child in node.children() {
        name_elements(child, names, index);
    }
}

fn write_tree(out: &mut Out, node: &XmlTree, names: &HashMap<String, i32>) {
    out.int(names[&node.name]);
    out.string(Some(node.text()));
    out.int(node.children().len() as i32);
    for child in node.children() {
        write_tree(out, child, names);
    }
}

/// Rebuilds the world `snapshot` holds. An error when `snapshot` is not one, has another version, or has bytes left
/// over. Java reports its stages to `LoadProgress`, which Rust has no reader of.
pub fn read(snapshot: &[u8]) -> Result<ServerData, String> {
    let mut r = Reader { b: snapshot, at: 0 };
    if r.i32()? != MAGIC {
        return Err("not a ServerData snapshot".to_string());
    }
    let version = r.i32()?;
    if version != VERSION {
        return Err(format!("snapshot version {version}, this reads {VERSION}"));
    }

    let name = r.req_string()?;
    let mut wb = WorldProfile::builder(&name)
        .db_name(&r.req_string()?)
        .based_map_data(r.i32()?)
        .location_data(r.i32()?)
        .member_world(r.bool()?)
        .view_distance(r.i32()?);
    let feature_count = r.i32()?;
    let mut features = Vec::new();
    for _ in 0..feature_count {
        let f = r.req_string()?;
        features.push(
            Feature::ALL
                .into_iter()
                .find(|x| x.java_name() == f)
                .ok_or_else(|| format!("no enum constant WorldProfile.Feature.{f}"))?,
        );
    }
    wb = wb.enable(&features);
    let world = wb.rules(read_rules(&mut r)?).build();

    let mut element_names = Vec::new();
    for _ in 0..r.i32()? {
        element_names.push(r.req_string()?);
    }
    let mut docs: HashMap<String, XmlTree> = HashMap::new();
    for _ in 0..r.i32()? {
        let name = r.req_string()?;
        let tree = read_tree(&mut r, &element_names)?;
        docs.insert(name, tree);
    }

    let mut items = Vec::new();
    for _ in 0..r.i32()? {
        items.push(if r.bool()? {
            Some(ItemDef {
                id: r.i32()?,
                name: r.string()?,
                description: r.string()?,
                base_price: r.i32()?,
                stackable: r.bool()?,
                wearable: r.bool()?,
                required_level: r.i32()?,
                required_skill_id: r.i32()?,
                wear_slot: r.i32()?,
                wearable_id: r.i32()?,
                untradable: r.bool()?,
                noteable: r.bool()?,
                members_only: r.bool()?,
                female_only: r.bool()?,
                command: r.string()?,
                appearance_id: r.i32()?,
                armour_bonus: r.i32()?,
                weapon_aim_bonus: r.i32()?,
                weapon_power_bonus: r.i32()?,
                magic_bonus: r.i32()?,
                prayer_bonus: r.i32()?,
            })
        } else {
            None
        });
    }
    let mut npcs = Vec::new();
    for _ in 0..r.i32()? {
        npcs.push(if r.bool()? {
            Some(NpcDef {
                id: r.i32()?,
                name: r.string()?,
                combat_level: r.i32()?,
                hits: r.i32()?,
                attackable: r.bool()?,
                aggressive: r.bool()?,
                respawn_time: r.i32()?,
                description: r.string()?,
                attack: r.i32()?,
                strength: r.i32()?,
                defense: r.i32()?,
                ranged: r.bool()?,
                members: r.bool()?,
            })
        } else {
            None
        });
    }

    let mut scenery = Vec::new();
    for _ in 0..r.i32()? {
        let id = r.i32()?;
        let pos = Point::of(r.i32()?, r.i32()?);
        scenery.push(scenery_locs::Loc { id, pos, direction: r.i32()? });
    }
    let mut boundaries = Vec::new();
    for _ in 0..r.i32()? {
        let id = r.i32()?;
        let pos = Point::of(r.i32()?, r.i32()?);
        boundaries.push(boundary_locs::Loc { id, pos, direction: r.i32()? });
    }
    let mut spawns = Vec::new();
    for _ in 0..r.i32()? {
        let id = r.i32()?;
        let start = npc_locs::Pos { x: r.i32()?, z: r.i32()? };
        let min = npc_locs::Pos { x: r.i32()?, z: r.i32()? };
        let max = npc_locs::Pos { x: r.i32()?, z: r.i32()? };
        spawns.push(npc_locs::Spawn { id, start, min, max });
    }
    let mut ground_items = Vec::new();
    for _ in 0..r.i32()? {
        ground_items.push(ground_item_locs::Spawn {
            id: r.i32()?,
            x: r.i32()?,
            z: r.i32()?,
            amount: r.i32()?,
            respawn: r.i32()?,
        });
    }

    let tiles = (WIDTH * HEIGHT) as usize;
    let component_count = r.i32()?;
    let flags = r.bytes(tiles)?;
    let object_flags = r.bytes(tiles)?;
    let mut projectile_allowed = Vec::with_capacity(tiles);
    for _ in 0..tiles {
        projectile_allowed.push(r.bool()?);
    }
    let mut components = Vec::with_capacity(tiles);
    for _ in 0..tiles {
        components.push(r.i16()? as u16);
    }
    let planes = Planes {
        flags,
        object_flags,
        projectile_allowed,
        components,
        component_count,
        static_steps: r.bytes(tiles)?,
        ground_texture: r.bytes(tiles)?,
        ground_overlay: r.bytes(tiles)?,
        roof_texture: r.bytes(tiles)?,
    };
    if r.at != snapshot.len() {
        return Err("trailing bytes after the collision planes".to_string());
    }

    let e = |e: io::Error| e.to_string();
    let doors = DoorDefs::from_xml(tree(&docs, "DoorDef.xml")?).map_err(e)?;
    let tile_defs = TileDefs::from_xml(tree(&docs, "TileDef.xml")?).map_err(e)?;
    let objects = ObjectDefs::from_xml(tree(&docs, "GameObjectDef.xml")?).map_err(e)?;
    let extras = ExtraDefs::from(
        |name| tree(&docs, &format!("extras/{name}")).cloned().map_err(io::Error::other),
        tree(&docs, SPELL_FILE)?,
    )
    .map_err(e)?;
    let tele_points = match docs.get(&format!("extras/{TELEPORTS}")) {
        None => Vec::new(),
        Some(t) => object_tele_points::from(t).map_err(e)?,
    };
    let map = CollisionMap::restore(planes, &scenery, &objects, &boundaries, &doors)?;
    Ok(ServerData::assemble(
        world,
        ItemDefs::of(items),
        doors,
        tile_defs,
        objects,
        NpcDefs::of(npcs),
        map,
        scenery,
        boundaries,
        tele_points,
        extras,
        spawns,
        ground_items,
    ))
}

fn read_rules(r: &mut Reader<'_>) -> Result<ServerRules, String> {
    let blocking = r.req_string()?;
    let npc_blocking = [
        NpcBlocking::None,
        NpcBlocking::AggressiveToLevel,
        NpcBlocking::Aggressive,
        NpcBlocking::Attackable,
        NpcBlocking::All,
    ]
    .into_iter()
    .find(|b| b.java_name() == blocking)
    .ok_or_else(|| format!("no enum constant ServerRules.NpcBlocking.{blocking}"))?;
    Ok(ServerRules {
        npc_blocking,
        max_pvp_melee_distance: r.i32()?,
        fatigue: r.bool()?,
        sleeping: r.bool()?,
        equipment_tab: r.bool()?,
        batching: r.bool()?,
        bank_capacity: r.i32()?,
        custom_banks: r.bool()?,
        quick_bank: r.bool()?,
        bank_pins: r.bool()?,
        bank_notes: r.bool()?,
        bank_presets: r.bool()?,
        cert_deposit: r.bool()?,
        certer_bank_exchange: r.bool()?,
        drop_x: r.bool()?,
        quick_trade: r.bool()?,
        decanting: r.bool()?,
        post_quest_regions_open: r.bool()?,
        post_quest_items_reclaimable: r.bool()?,
        wormbrain_barter: r.bool()?,
        game_tick_ms: r.i32()?,
        npc_respawn_multiplier: r.f64()?,
        max_item_id: r.i32()?,
        max_scenery_id: r.i32()?,
        combat_exp_rate: r.f64()?,
        skilling_exp_rate: r.f64()?,
        fishing_spots_deplete: r.bool()?,
        extended_mining_rocks: r.bool()?,
        npcs_dont_retreat: r.bool()?,
        left_click_webs: r.bool()?,
        no_level_requirement_wield: r.bool()?,
        equip_quest_items_without_quests: r.bool()?,
        strict_check_all: r.bool()?,
        strict_poisoned_dart_check: r.bool()?,
        strict_poisoned_knife_check: r.bool()?,
        strict_poisoned_spear_check: r.bool()?,
        form_fitting_chainmail: r.bool()?,
        combat_odyssey: r.bool()?,
        kbd_rare_drop_table: r.bool()?,
        aggro_range: r.i32()?,
        stops_gathering_fatigued: r.bool()?,
        looted_chests_stuck: r.bool()?,
    })
}

fn tree<'d>(docs: &'d HashMap<String, XmlTree>, name: &str) -> Result<&'d XmlTree, String> {
    docs.get(name).ok_or_else(|| format!("snapshot has no {name}"))
}

fn read_tree(r: &mut Reader<'_>, names: &[String]) -> Result<XmlTree, String> {
    let index = r.i32()?;
    let name = usize::try_from(index).ok().and_then(|i| names.get(i)).ok_or_else(|| format!("element name {index}"))?;
    let text = r.string()?;
    let n = r.i32()?;
    let mut children = Vec::with_capacity(n.max(0) as usize);
    for _ in 0..n {
        children.push(read_tree(r, names)?);
    }
    Ok(XmlTree::of(name, text.as_deref().unwrap_or(""), children))
}

/// The snapshot's bytes, read as Java's `Reader` reads them; running past the end is an error where Java throws.
struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.b.len()).ok_or("the snapshot ends early")?;
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }

    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into().expect("4 bytes")))
    }

    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_bits(u64::from_be_bytes(self.take(8)?.try_into().expect("8 bytes"))))
    }

    fn i16(&mut self) -> Result<i16, String> {
        Ok(i16::from_be_bytes(self.take(2)?.try_into().expect("2 bytes")))
    }

    fn bool(&mut self) -> Result<bool, String> {
        Ok(self.take(1)?[0] != 0)
    }

    fn bytes(&mut self, n: usize) -> Result<Vec<u8>, String> {
        Ok(self.take(n)?.to_vec())
    }

    /// A string, `None` for a negative length; malformed UTF-8 is replaced, as `new String(b, UTF_8)` does.
    fn string(&mut self) -> Result<Option<String>, String> {
        let n = self.i32()?;
        if n < 0 {
            return Ok(None);
        }
        Ok(Some(String::from_utf8_lossy(self.take(n as usize)?).into_owned()))
    }

    /// A string Java dereferences straight away.
    fn req_string(&mut self) -> Result<String, String> {
        self.string()?.ok_or_else(|| "a null string".to_string())
    }
}
