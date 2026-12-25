//! `com.openrsc.client.entityhandling`: the client's definition tables (`EntityHandler` and its `defs`), and
//! `orsc.Config`, the world's flags they depend on.
//!
//! The client writes its tables as code (`EntityHandler.java`, 47,000 lines); here they are data:
//! `data/entity-tables.txt`, which `tools/EntityTables.java` writes from that class, holds the tables of each base (custom
//! sprites, or not with and without the members' items) and the fields each flag, and each pair of flags, changes.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// `orsc.Config`: the cache's directory and the flags the server's config packet sets, every one false at first.
#[derive(Clone, Debug, Default)]
pub struct Config {
    /// The directory holding the client cache's `video/`.
    pub cache_dir: String,
    pub s_want_custom_sprites: bool,
    /// The other `S_` flags that are on, by the client's names (`S_WANT_BANK_NOTES`).
    pub flags: Vec<String>,
}

impl Config {
    pub fn new(cache_dir: &str) -> Config {
        Config { cache_dir: cache_dir.to_string(), ..Config::default() }
    }

    pub fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|f| f == flag)
    }
}

/// `NPCDef`.
#[derive(Clone, Debug)]
pub struct NpcDef {
    pub name: Option<String>,
    pub command1: Option<String>,
    pub command2: Option<String>,
    pub sprites: Vec<i32>,
    pub hair_colour: i32,
    pub top_colour: i32,
    pub bottom_colour: i32,
    pub skin_colour: i32,
    pub camera1: i32,
    pub camera2: i32,
    pub walk_model: i32,
    pub combat_model: i32,
    pub combat_sprite: i32,
    pub hits: i32,
    pub attack: i32,
    pub defense: i32,
    pub strength: i32,
    pub attackable: bool,
    pub id: i32,
}

impl NpcDef {
    pub fn sprite(&self, index: usize) -> i32 {
        self.sprites[index]
    }
}

/// `ItemDef`.
#[derive(Clone, Debug)]
pub struct ItemDef {
    pub name: Option<String>,
    pub command: Option<Vec<String>>,
    pub base_price: i32,
    pub sprite_id: i32,
    pub sprite_location: Option<String>,
    pub stackable: bool,
    pub picture_mask: i32,
    pub blue_mask: i32,
    pub untradeable: bool,
    pub members_item: bool,
    pub noteable: bool,
    pub has_note_type: bool,
    pub id: i32,
}

impl ItemDef {
    /// `ItemDef.asNote`: the item's note, or the item when it has none.
    pub fn as_note(&self, cert_as_notes: bool) -> ItemDef {
        if !self.has_note_type {
            return self.clone();
        }
        let base = self.name.clone().unwrap_or_else(|| "null".to_string());
        let name = if cert_as_notes { base } else { base + " Certificate" };
        ItemDef {
            name: Some(name),
            command: None,
            stackable: true,
            noteable: false,
            // `calcHasNoteType` of a stackable item.
            has_note_type: false,
            ..self.clone()
        }
    }
}

/// `AnimationDef`.
#[derive(Clone, Debug)]
pub struct AnimationDef {
    pub name: Option<String>,
    pub category: Option<String>,
    pub char_colour: i32,
    pub blue_mask: i32,
    pub has_a: bool,
    pub has_f: bool,
}

/// `TileDef`.
#[derive(Clone, Copy, Debug)]
pub struct TileDef {
    pub colour: i32,
    pub tile_value: i32,
    pub object_type: i32,
}

/// `DoorDef`.
#[derive(Clone, Debug)]
pub struct DoorDef {
    pub name: Option<String>,
    pub command1: Option<String>,
    pub command2: Option<String>,
    pub door_type: i32,
    pub unknown: i32,
    pub wall_object_height: i32,
    pub model_var2: i32,
    pub model_var3: i32,
    pub id: i32,
}

/// `ElevationDef`.
#[derive(Clone, Copy, Debug)]
pub struct ElevationDef {
    pub unknown1: i32,
    pub unknown2: i32,
}

/// `GameObjectDef`.
#[derive(Clone, Debug)]
pub struct GameObjectDef {
    pub name: Option<String>,
    pub command1: Option<String>,
    pub command2: Option<String>,
    pub kind: i32,
    pub width: i32,
    pub height: i32,
    pub ground_item_var: i32,
    pub object_model: Option<String>,
    pub model_id: i32,
    pub id: i32,
}

/// `EntityHandler`: a world's tables.
#[derive(Clone, Debug)]
pub struct EntityHandler {
    pub config: Config,
    npcs: Vec<NpcDef>,
    items: Vec<ItemDef>,
    textures: usize,
    animations: Vec<AnimationDef>,
    tiles: Vec<TileDef>,
    doors: Vec<DoorDef>,
    elevation: Vec<ElevationDef>,
    objects: Vec<GameObjectDef>,
    /// `storeModel` adds to it after the tables are read, as the Java list grows.
    models: RefCell<Vec<String>>,
}

/// A table's rows as the data file holds them, each a row's fields.
type Rows = Vec<Vec<Option<String>>>;

/// One base's tables and its patches.
struct Base {
    tables: BTreeMap<String, Rows>,
    /// Each flag's fields: table, row, field, value.
    flags: Vec<(String, Vec<Patch>)>,
    /// Each pair's fields.
    pairs: Vec<((String, String), Vec<Patch>)>,
}

type Patch = (String, usize, usize, Option<String>);

/// The data file's bases by (custom sprites, members' items).
static BASES: LazyLock<BTreeMap<(bool, bool), Base>> =
    LazyLock::new(|| parse(include_str!("../data/entity-tables.txt")));

fn unescape(field: &str) -> Option<String> {
    if field == "\\N" {
        return None;
    }
    let mut out = String::with_capacity(field.len());
    let mut chars = field.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(o) => out.push(o),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    Some(out)
}

fn parse(text: &str) -> BTreeMap<(bool, bool), Base> {
    let mut bases = BTreeMap::new();
    let mut key = None;
    let mut base: Option<Base> = None;
    // Where set lines go: 0 the base's rows, 1 the last flag, 2 the last pair.
    let mut into = 0;
    for line in text.lines() {
        if line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("base ") {
            if let (Some(k), Some(b)) = (key.take(), base.take()) {
                bases.insert(k, b);
            }
            let mut it = rest.split(' ');
            let custom = it.next() == Some("1");
            let members = it.next() == Some("1");
            key = Some((custom, members));
            base = Some(Base { tables: BTreeMap::new(), flags: Vec::new(), pairs: Vec::new() });
            into = 0;
            continue;
        }
        if line == "end" {
            break;
        }
        let b = base.as_mut().expect("a base before its rows");
        if let Some(name) = line.strip_prefix("flag ") {
            b.flags.push((name.to_string(), Vec::new()));
            into = 1;
            continue;
        }
        if let Some(names) = line.strip_prefix("pair ") {
            let (x, y) = names.split_once(' ').expect("a pair of flags");
            b.pairs.push(((x.to_string(), y.to_string()), Vec::new()));
            into = 2;
            continue;
        }
        let mut fields = line.split('\t');
        let first = fields.next().expect("a line's first field");
        if first == "set" {
            let table = fields.next().expect("a table").to_string();
            let row = fields.next().expect("a row").parse().expect("a row number");
            let field = fields.next().expect("a field").parse().expect("a field number");
            let value = unescape(fields.next().expect("a value"));
            let patch = (table, row, field, value);
            match into {
                1 => b.flags.last_mut().expect("a flag").1.push(patch),
                2 => b.pairs.last_mut().expect("a pair").1.push(patch),
                _ => panic!("a set line outside a flag or pair"),
            }
            continue;
        }
        b.tables.entry(first.to_string()).or_default().push(fields.map(unescape).collect());
    }
    if let (Some(k), Some(b)) = (key, base) {
        bases.insert(k, b);
    }
    bases
}

fn text(v: &Option<String>) -> Option<String> {
    v.clone()
}

fn int(v: &Option<String>) -> i32 {
    v.as_deref().expect("an int field").parse().expect("an int")
}

fn flag(v: &Option<String>) -> bool {
    v.as_deref() == Some("1")
}

fn ints(v: &Option<String>) -> Vec<i32> {
    match v.as_deref() {
        None | Some("") => Vec::new(),
        Some(s) => s.split(',').map(|x| x.parse().expect("an int")).collect(),
    }
}

impl EntityHandler {
    /// `new EntityHandler(config, loadMembers)`.
    pub fn new(config: Config, load_members: bool) -> EntityHandler {
        let key = (config.s_want_custom_sprites, !config.s_want_custom_sprites && load_members);
        let base = &BASES[&key];
        let mut tables = base.tables.clone();
        let apply = |tables: &mut BTreeMap<String, Rows>, patches: &[Patch]| {
            for (table, row, field, value) in patches {
                tables.get_mut(table).expect("a patched table")[*row][*field] = value.clone();
            }
        };
        for (name, patches) in &base.flags {
            if config.has(name) {
                apply(&mut tables, patches);
            }
        }
        for ((a, b), patches) in &base.pairs {
            if config.has(a) && config.has(b) {
                apply(&mut tables, patches);
            }
        }
        let rows = |name: &str| tables.get(name).cloned().unwrap_or_default();
        let npcs = rows("npc")
            .iter()
            .map(|r| NpcDef {
                name: text(&r[0]),
                command1: text(&r[1]),
                command2: text(&r[2]),
                sprites: ints(&r[3]),
                hair_colour: int(&r[4]),
                top_colour: int(&r[5]),
                bottom_colour: int(&r[6]),
                skin_colour: int(&r[7]),
                camera1: int(&r[8]),
                camera2: int(&r[9]),
                walk_model: int(&r[10]),
                combat_model: int(&r[11]),
                combat_sprite: int(&r[12]),
                hits: int(&r[13]),
                attack: int(&r[14]),
                defense: int(&r[15]),
                strength: int(&r[16]),
                attackable: flag(&r[17]),
                id: int(&r[18]),
            })
            .collect();
        let items = rows("item")
            .iter()
            .map(|r| ItemDef {
                name: text(&r[0]),
                command: r[1].as_ref().map(|c| c.split('\u{1}').map(str::to_string).collect()),
                base_price: int(&r[2]),
                sprite_id: int(&r[3]),
                sprite_location: text(&r[4]),
                stackable: flag(&r[5]),
                picture_mask: int(&r[6]),
                blue_mask: int(&r[7]),
                untradeable: flag(&r[8]),
                members_item: flag(&r[9]),
                noteable: flag(&r[10]),
                has_note_type: flag(&r[11]),
                id: int(&r[12]),
            })
            .collect();
        let animations = rows("anim")
            .iter()
            .map(|r| AnimationDef {
                name: text(&r[0]),
                category: text(&r[1]),
                char_colour: int(&r[2]),
                blue_mask: int(&r[3]),
                has_a: flag(&r[4]),
                has_f: flag(&r[5]),
            })
            .collect();
        let tiles = rows("tile")
            .iter()
            .map(|r| TileDef { colour: int(&r[0]), tile_value: int(&r[1]), object_type: int(&r[2]) })
            .collect();
        let doors = rows("door")
            .iter()
            .map(|r| DoorDef {
                name: text(&r[0]),
                command1: text(&r[1]),
                command2: text(&r[2]),
                door_type: int(&r[3]),
                unknown: int(&r[4]),
                wall_object_height: int(&r[5]),
                model_var2: int(&r[6]),
                model_var3: int(&r[7]),
                id: int(&r[8]),
            })
            .collect();
        let elevation =
            rows("elevation").iter().map(|r| ElevationDef { unknown1: int(&r[0]), unknown2: int(&r[1]) }).collect();
        let objects = rows("object")
            .iter()
            .map(|r| GameObjectDef {
                name: text(&r[0]),
                command1: text(&r[1]),
                command2: text(&r[2]),
                kind: int(&r[3]),
                width: int(&r[4]),
                height: int(&r[5]),
                ground_item_var: int(&r[6]),
                object_model: text(&r[7]),
                model_id: int(&r[8]),
                id: int(&r[9]),
            })
            .collect();
        let models = rows("model").iter().map(|r| r[0].clone().expect("a model name")).collect();
        EntityHandler {
            config,
            npcs,
            items,
            textures: rows("texture").len(),
            animations,
            tiles,
            doors,
            elevation,
            objects,
            models: RefCell::new(models),
        }
    }

    pub fn model_count(&self) -> i32 {
        self.models.borrow().len() as i32
    }

    pub fn model_name(&self, id: i32) -> Option<String> {
        let models = self.models.borrow();
        if id < 0 || id as usize >= models.len() {
            return None;
        }
        Some(models[id as usize].clone())
    }

    /// `storeModel` (EntityHandler.java:46999): the index of model `name`, added at the end if new; 0 for `na`.
    pub fn store_model(&self, name: &str) -> i32 {
        if fastrsc_java::string::equals_ignore_case(name, "na") {
            return 0;
        }
        let mut models = self.models.borrow_mut();
        match models.iter().position(|m| m == name) {
            Some(index) => index as i32,
            None => {
                models.push(name.to_string());
                (models.len() - 1) as i32
            }
        }
    }

    pub fn npc_count(&self) -> i32 {
        self.npcs.len() as i32
    }

    /// `getNpcDef`: an id out of range is Ana, 825.
    pub fn npc_def(&self, id: i32) -> &NpcDef {
        if id < 0 || id as usize >= self.npcs.len() {
            return &self.npcs[825];
        }
        &self.npcs[id as usize]
    }

    pub fn item_count(&self) -> i32 {
        self.items.len() as i32
    }

    /// `getItemDef`: a negative id is the note of item `-(id + 1)`; one past the table is Unobtanium, 1544.
    pub fn item_def(&self, id: i32) -> Option<ItemDef> {
        let mut new_id = id;
        let mut noted = false;
        if id < 0 {
            new_id = -(new_id + 1);
            noted = true;
        }
        if id >= self.items.len() as i32 {
            return Some(self.items[1544].clone());
        }
        self.find_item(new_id, noted)
    }

    /// `findItem`: the first item of the id, as a note when asked.
    pub fn find_item(&self, id: i32, is_note: bool) -> Option<ItemDef> {
        let it = self.items.iter().find(|it| it.id == id)?;
        Some(if is_note { it.as_note(self.config.has("S_WANT_CERT_AS_NOTES")) } else { it.clone() })
    }

    /// The items in the table's order.
    pub fn items(&self) -> &[ItemDef] {
        &self.items
    }

    pub fn texture_count(&self) -> i32 {
        self.textures as i32
    }

    pub fn animation_count(&self) -> i32 {
        self.animations.len() as i32
    }

    /// `getAnimationDef`: an id out of range is the first.
    pub fn animation_def(&self, id: i32) -> &AnimationDef {
        if id < 0 || id as usize >= self.animations.len() {
            return &self.animations[0];
        }
        &self.animations[id as usize]
    }

    pub fn tile_def(&self, id: i32) -> Option<&TileDef> {
        if id < 0 {
            return None;
        }
        self.tiles.get(id as usize)
    }

    pub fn door_count(&self) -> i32 {
        self.doors.len() as i32
    }

    pub fn door_def(&self, id: i32) -> Option<&DoorDef> {
        if id < 0 {
            return None;
        }
        self.doors.get(id as usize)
    }

    pub fn elevation_def(&self, id: i32) -> Option<&ElevationDef> {
        if id < 0 {
            return None;
        }
        self.elevation.get(id as usize)
    }

    pub fn object_count(&self) -> i32 {
        self.objects.len() as i32
    }

    /// `getObjectDef`: an id whose place holds another is looked for from the end; one not found is the tree stump, 4.
    pub fn object_def(&self, id: i32) -> &GameObjectDef {
        if id < 0 || id as usize >= self.objects.len() || self.objects[id as usize].id != id {
            for o in self.objects.iter().rev() {
                if o.id == id {
                    return o;
                }
            }
            return &self.objects[4];
        }
        &self.objects[id as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_load_for_each_base() {
        let mut custom = Config::new("");
        custom.s_want_custom_sprites = true;
        let defs = EntityHandler::new(custom, false);
        assert_eq!(defs.npc_def(1).name.as_deref(), Some("Bob"));
        assert_eq!(defs.npc_def(-1).name, defs.npc_def(825).name);
        assert!(defs.model_count() > 400);
        let authentic = EntityHandler::new(Config::new(""), false);
        let members = EntityHandler::new(Config::new(""), true);
        let names =
            |d: &EntityHandler| d.items().iter().filter(|i| i.name.as_deref() == Some("Members object")).count();
        assert!(names(&authentic) > 0);
        assert_eq!(names(&members), 0);
    }

    #[test]
    fn a_flag_patches_its_fields() {
        let mut c = Config::new("");
        c.s_want_custom_sprites = true;
        let plain = EntityHandler::new(c.clone(), false);
        c.flags.push("S_WANT_BANK_NOTES".to_string());
        let notes = EntityHandler::new(c, false);
        let differ = plain.items().iter().zip(notes.items()).filter(|(a, b)| a.name != b.name).count();
        assert!(differ > 0);
    }
}
