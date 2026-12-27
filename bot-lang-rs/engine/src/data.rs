//! A realm's data as files: its defs as the lab's scripts see them (the lab's `gamedata/defs.ts`, a row a line, as the
//! compiler's build reads it), and what stands in the realm (`RulerWorld`'s file, :realm-bake).

use std::collections::HashMap;

/// The defs' kinds, in api.ts's `DEF_KINDS` order.
pub const ITEM: u8 = 0;
pub const NPC: u8 = 1;
pub const SCENERY: u8 = 2;
pub const WALL: u8 = 3;
pub const PRAYER: u8 = 4;
pub const SPELL: u8 = 5;

/// The skills, Kimchi's two last: a skill's id is its index (gamedata/index.ts SKILLS, KIMCHI_SKILLS), and its
/// `Set::Skill` id (bot_lang's sets.rs).
pub const SKILLS: [&str; 20] = [
    "Attack",
    "Defense",
    "Strength",
    "Hits",
    "Ranged",
    "Prayer",
    "Magic",
    "Cooking",
    "Woodcut",
    "Fletching",
    "Fishing",
    "Firemaking",
    "Crafting",
    "Smithing",
    "Mining",
    "Herblaw",
    "Agility",
    "Thieving",
    "Runecraft",
    "Harvesting",
];
/// The stock skills; the rest are Kimchi's.
pub const STOCK_SKILLS: usize = 18;
pub const HITS: usize = 3;

pub struct ItemDef {
    pub name: String,
    pub commands: Vec<String>,
    pub stackable: bool,
    pub members: bool,
    pub wearable: bool,
    pub value: f64,
    pub wield_level: f64,
    pub wield_skill: i64,
    pub heals: f64,
}

pub struct NpcDef {
    pub name: String,
    pub commands: Vec<String>,
    /// The menu answers that open its shop, and its bank, on the realm, in the order its menus ask them; none where
    /// talking to it opens neither (gamedata/openers.json, `MENU_OPENERS`).
    pub shop: Option<Vec<String>>,
    pub bank: Option<Vec<String>>,
    pub attack: f64,
    pub strength: f64,
    pub defense: f64,
    pub hits: f64,
    pub combat: f64,
}

impl NpcDef {
    /// Its hit at most, from its Strength (NpcDef.maxHit, CombatFormula.java:34).
    pub fn max_hit(&self) -> f64 {
        let roll = self.strength * 64.0;
        if roll <= 0.0 { 0.0 } else { ((roll - 1.0 + 320.0) / 640.0).floor() }
    }
}

pub struct SceneryDef {
    pub name: String,
    pub commands: Vec<String>,
    pub width: u8,
    pub height: u8,
    /// What its two commands gather: the level and the items.
    pub gathers: Gathers,
}

pub struct WallDef {
    pub name: String,
    pub commands: Vec<String>,
}

/// One kind's ids of each name, in id order, and the longest name's length.
type NameIds = (HashMap<Box<str>, Vec<i32>>, usize);

/// A realm's defs, Kimchi's changes to the stock ones applied on Kimchi, Kimchi's own kept on both: a script names
/// them on either, and Radium's lack stops it (`Host::lacks`).
pub struct Defs {
    pub kimchi: bool,
    pub items: Vec<ItemDef>,
    pub npcs: Vec<NpcDef>,
    pub scenery: Vec<SceneryDef>,
    pub walls: Vec<WallDef>,
    pub prayers: Vec<(String, f64)>,
    pub spells: Vec<(String, f64)>,
    /// Every answer a banker's menu opens the bank by on the realm, each once: a menu of no NPC known is answered from
    /// these few, not from every NPC's.
    pub bank_answers: Vec<String>,
    /// Per kind, the stock game's count: ids from it on are Kimchi's alone.
    stock: [usize; 6],
    /// Per kind, the ids of each name, in id order, and the longest name's length.
    by_name: [NameIds; 6],
}

/// A table of defs.ts: its rows, each a line of JSON.
fn rows(src: &str, table: &str) -> Vec<serde_json::Value> {
    let head = format!("export const {table}: ");
    let at = src.find(&head).unwrap_or_else(|| panic!("defs.ts has no {table}"));
    let body = &src[at..];
    let start = body.find("= [\n").unwrap_or_else(|| panic!("{table} in defs.ts: no `= [`")) + 4;
    let end = body[start..].find("\n];").unwrap_or_else(|| panic!("{table} in defs.ts: no `];`")) + start;
    body[start..end]
        .lines()
        .map(|l| {
            let l = l.trim().trim_end_matches(',');
            serde_json::from_str(l).unwrap_or_else(|e| panic!("{table} in defs.ts: {e}: {l}"))
        })
        .collect()
}

/// Rows with Kimchi's changes in place on Kimchi.
fn realm_rows(src: &str, table: &str, kimchi_table: &str, kimchi: bool) -> Vec<serde_json::Value> {
    let mut all = rows(src, table);
    if kimchi {
        for r in rows(src, kimchi_table) {
            let id = r[0].as_u64().expect("an id") as usize;
            all[id] = r[1].clone();
        }
    }
    all
}

fn text(v: &serde_json::Value) -> String {
    v.as_str().expect("text").to_owned()
}

fn num(v: &serde_json::Value) -> f64 {
    v.as_f64().expect("a number")
}

/// A def's two command slots, as the commands it has (gamedata/index.ts `slots`).
fn slots(a: &serde_json::Value, b: &serde_json::Value) -> Vec<String> {
    [text(a), text(b)].into_iter().filter(|c| !c.trim().is_empty()).collect()
}

impl Defs {
    pub fn load(src: &str, kimchi: bool) -> Defs {
        let stock_line = src.lines().find_map(|l| l.strip_prefix("export const STOCK = ")).expect("defs.ts's STOCK");
        let stock: serde_json::Value = serde_json::from_str(stock_line.trim_end_matches(';')).expect("STOCK's JSON");
        let items = realm_rows(src, "ITEM_ROWS", "KIMCHI_ITEM_ROWS", kimchi)
            .iter()
            .map(|r| {
                let wearable = r[4].as_bool().expect("wearable");
                ItemDef {
                    name: text(&r[0]),
                    commands: r[1].as_array().expect("commands").iter().map(text).collect(),
                    stackable: r[2].as_bool().expect("stackable"),
                    members: r[3].as_bool().expect("members"),
                    wearable,
                    value: num(&r[5]),
                    wield_level: if wearable { num(&r[6]) } else { f64::NAN },
                    wield_skill: if wearable { r[7].as_i64().expect("a skill") } else { -1 },
                    heals: num(&r[8]),
                }
            })
            .collect();
        let mut npcs = realm_rows(src, "NPC_ROWS", "KIMCHI_NPC_ROWS", kimchi)
            .iter()
            .map(|r| NpcDef {
                name: text(&r[0]),
                commands: slots(&r[1], &r[2]),
                shop: None,
                bank: None,
                attack: num(&r[3]),
                strength: num(&r[4]),
                defense: num(&r[5]),
                hits: num(&r[6]),
                combat: num(&r[7]),
            })
            .collect::<Vec<_>>();
        for r in rows(src, if kimchi { "KIMCHI_MENU_OPENERS" } else { "MENU_OPENERS" }) {
            let npc = &mut npcs[r[0].as_u64().expect("an NPC id") as usize];
            let answers = Some(r[2].as_array().expect("answers").iter().map(text).collect());
            match r[1].as_str() {
                Some("shop") => npc.shop = answers,
                Some("bank") => npc.bank = answers,
                k => panic!("MENU_OPENERS in defs.ts: no opener {k:?}"),
            }
        }
        let mut bank_answers: Vec<String> = npcs.iter().filter_map(|n| n.bank.as_ref()).flatten().cloned().collect();
        bank_answers.sort();
        bank_answers.dedup();
        let gather = gathers(src);
        let scenery = realm_rows(src, "SCENERY_ROWS", "KIMCHI_SCENERY_ROWS", kimchi)
            .iter()
            .enumerate()
            .map(|(id, r)| SceneryDef {
                name: text(&r[0]),
                commands: slots(&r[1], &r[2]),
                width: num(&r[3]) as u8,
                height: num(&r[4]) as u8,
                gathers: gather.get(&id).cloned().unwrap_or([None, None]),
            })
            .collect();
        let walls = realm_rows(src, "WALL_ROWS", "KIMCHI_WALL_ROWS", kimchi)
            .iter()
            .map(|r| WallDef { name: text(&r[0]), commands: slots(&r[1], &r[2]) })
            .collect();
        let named = |t: &str| rows(src, t).iter().map(|r| (text(&r[0]), num(&r[1]))).collect::<Vec<_>>();
        let prayers = named("PRAYER_ROWS");
        let spells = named("SPELL_ROWS");
        let count = |k: &str| stock[k].as_u64().expect("a stock count") as usize;
        let stock = [count("items"), count("npcs"), count("scenery"), count("walls"), prayers.len(), spells.len()];
        let mut defs = Defs {
            kimchi,
            items,
            npcs,
            scenery,
            walls,
            prayers,
            spells,
            bank_answers,
            stock,
            by_name: Default::default(),
        };
        defs.by_name = std::array::from_fn(|kind| {
            let kind = kind as u8;
            let mut ids: HashMap<Box<str>, Vec<i32>> = HashMap::new();
            for id in 0..defs.count(kind) as i32 {
                ids.entry(defs.name(kind, id).into()).or_default().push(id);
            }
            let longest = ids.keys().map(|n| n.len()).max().unwrap_or(0);
            (ids, longest)
        });
        defs
    }

    /// How many defs of the kind there are, Kimchi's own among them.
    #[inline]
    pub fn count(&self, kind: u8) -> usize {
        match kind {
            ITEM => self.items.len(),
            NPC => self.npcs.len(),
            SCENERY => self.scenery.len(),
            WALL => self.walls.len(),
            PRAYER => self.prayers.len(),
            _ => self.spells.len(),
        }
    }

    /// The realm running has the def: every realm the stock ones, Kimchi its own too.
    #[inline]
    pub fn has(&self, kind: u8, id: i32) -> bool {
        id >= 0 && (id as usize) < self.count(kind) && (self.kimchi || (id as usize) < self.stock[kind as usize])
    }

    #[inline]
    pub fn name(&self, kind: u8, id: i32) -> &str {
        let id = id as usize;
        match kind {
            ITEM => &self.items[id].name,
            NPC => &self.npcs[id].name,
            SCENERY => &self.scenery[id].name,
            WALL => &self.walls[id].name,
            PRAYER => &self.prayers[id].0,
            _ => &self.spells[id].0,
        }
    }

    /// The commands of a def that has them; none for the rest.
    #[inline]
    pub fn commands(&self, kind: u8, id: i32) -> &[String] {
        if id < 0 {
            return &[];
        }
        let id = id as usize;
        match kind {
            ITEM => &self.items[id].commands,
            NPC => &self.npcs[id].commands,
            SCENERY => &self.scenery[id].commands,
            WALL => &self.walls[id].commands,
            _ => &[],
        }
    }

    /// The defs of the kind named so, by id order.
    pub fn named(&self, kind: u8, name: &str) -> &[i32] {
        let (ids, longest) = &self.by_name[kind as usize];
        if name.len() > *longest {
            return &[];
        }
        ids.get(name).map_or(&[], Vec::as_slice)
    }

    /// The item's id by its name, its letters' case aside (the defs spell "bronze Axe" and "Iron Axe"); the first of
    /// those so named.
    pub fn item_named(&self, name: &str) -> u16 {
        self.items.iter().position(|i| i.name.eq_ignore_ascii_case(name)).unwrap_or_else(|| panic!("no item {name}"))
            as u16
    }

    /// Whether the item chops trees: an axe but a battle axe or the dragon axe, a weapon.
    #[inline]
    pub fn is_axe(&self, id: u16) -> bool {
        let n = self.items[id as usize].name.to_ascii_lowercase();
        (n.ends_with(" axe") && !n.contains("battle") && n != "dragon axe") || n == "dragon woodcutting axe"
    }

    #[inline]
    pub fn is_pickaxe(&self, id: u16) -> bool {
        self.items[id as usize].name.to_ascii_lowercase().ends_with("pickaxe")
    }
}

/// What a scenery's two commands gather, each the level it needs and the items it gives.
type Gathers = [Option<(f64, Vec<u16>)>; 2];

/// defs.ts's GATHER: by scenery id, what each of its two commands gathers.
fn gathers(src: &str) -> HashMap<usize, Gathers> {
    let head = "export const GATHER: ";
    let at = src.find(head).expect("defs.ts has no GATHER");
    let body = &src[at..];
    let start = body.find("= {\n").expect("GATHER: no `= {`") + 4;
    let end = body[start..].find("\n};").expect("GATHER: no `};`") + start;
    let mut out = HashMap::new();
    for line in body[start..end].lines() {
        let (id, rest) = line.trim().trim_end_matches(',').split_once(':').expect("a GATHER row");
        let v: serde_json::Value = serde_json::from_str(rest.trim()).expect("a GATHER row's JSON");
        let one = |g: &serde_json::Value| {
            g.as_array().map(|a| {
                let items = a[1].as_array().expect("items").iter().map(|i| i.as_u64().expect("an item") as u16);
                (num(&a[0]), items.collect())
            })
        };
        out.insert(id.trim().parse().expect("an id"), [one(&v[0]), one(&v[1])]);
    }
    out
}

/// The realm's rules.
pub struct Rules {
    pub tick_ms: u32,
    pub fatigue: bool,
    pub batching: bool,
    pub npc_blocking: u32,
    pub equipment_tab: bool,
    pub respawn: (u16, u16),
    /// The ticks from the warning to move to the logout of a player who does not, and whether a fight's ticks count
    /// towards it (the world's movement timer).
    pub idle_time_out: u32,
    pub idle_in_fights: bool,
    /// A banker's `Bank` command opens the bank (`right_click_bank`, Bankers.java:163).
    pub right_click_bank: bool,
}

/// An NPC's facts, as the server has them.
#[derive(Clone, Copy)]
pub struct NpcFacts {
    pub attackable: bool,
    pub aggressive: bool,
    pub level: u16,
    pub hits: u16,
    pub respawn_s: u32,
}

/// Scenery standing: its tile, def, direction and footprint as its def has it.
#[derive(Clone, Copy)]
pub struct Placed {
    pub id: u16,
    pub x: u16,
    pub y: u16,
    pub dir: u8,
    pub w: u8,
    pub h: u8,
}

/// What a tree or a rock gives.
#[derive(Clone, Copy)]
pub struct Gather {
    pub skill: usize,
    pub level: u8,
    pub item: u16,
    /// The percent chance a take empties it.
    pub empties: u32,
    pub respawn_s: u32,
}

/// The placement file's version, its `version` row (RulerWorld.java's `VERSION`).
pub const PLACEMENT_VERSION: i64 = 3;

/// A placement row's kind and its fields, as RulerWorld.java writes them.
const ROWS: [(&str, usize); 9] = [
    ("version", 1),
    ("rules", 10),
    ("npc", 7),
    ("spawn", 3),
    ("scenery", 6),
    ("wall", 4),
    ("door", 1),
    ("gate", 3),
    ("gather", 6),
];

/// What stands in the realm (RulerWorld.java).
pub struct Placement {
    pub rules: Rules,
    /// By NPC id.
    pub npcs: Vec<Option<NpcFacts>>,
    /// NPC spawns, by server index: id, x, y.
    pub spawns: Vec<(u16, u16, u16)>,
    pub scenery: Vec<Placed>,
    /// Boundaries: id, x, y, direction.
    pub walls: Vec<Placed>,
    pub doors: Vec<u16>,
    pub gates: Vec<(u16, u8, u8)>,
    /// By scenery id.
    pub gather: HashMap<u16, Gather>,
}

impl Placement {
    /// The placement of RulerWorld.java's file `text`; an error naming the row, or the version, where it is not one
    /// this engine reads.
    pub fn parse(text: &str) -> Result<Placement, String> {
        let mut version = None;
        let mut rules = None;
        let mut p = Placement {
            rules: Rules {
                tick_ms: 0,
                fatigue: false,
                batching: false,
                npc_blocking: 0,
                equipment_tab: false,
                respawn: (0, 0),
                idle_time_out: 0,
                idle_in_fights: false,
                right_click_bank: false,
            },
            npcs: Vec::new(),
            spawns: Vec::new(),
            scenery: Vec::new(),
            walls: Vec::new(),
            doors: Vec::new(),
            gates: Vec::new(),
            gather: HashMap::new(),
        };
        for (at, line) in text.lines().enumerate() {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let row = at + 1;
            let mut f = line.split('\t');
            let kind = f.next().unwrap_or_default();
            let n = f
                .map(|v| v.parse::<i64>())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("the placement's row {row} ({kind}): {e}"))?;
            let Some(&(_, fields)) = ROWS.iter().find(|r| r.0 == kind) else {
                return Err(format!("the placement's row {row}: no row of kind {kind:?}"));
            };
            if version.is_none() && kind != "version" {
                return Err(format!(
                    "the placement: no version row before row {row}, a file older than version {PLACEMENT_VERSION}"
                ));
            }
            if n.len() != fields {
                return Err(format!(
                    "the placement's row {row}: a {kind} row of {} fields, not {fields} (version {PLACEMENT_VERSION})",
                    n.len()
                ));
            }
            match kind {
                "version" => {
                    if version.is_some() || n[0] != PLACEMENT_VERSION {
                        return Err(format!("the placement: version {}, not {PLACEMENT_VERSION}", n[0]));
                    }
                    version = Some(n[0]);
                }
                "rules" => {
                    rules = Some(Rules {
                        tick_ms: n[0] as u32,
                        fatigue: n[1] != 0,
                        batching: n[2] != 0,
                        npc_blocking: n[3] as u32,
                        equipment_tab: n[4] != 0,
                        respawn: (n[5] as u16, n[6] as u16),
                        idle_time_out: n[7] as u32,
                        idle_in_fights: n[8] != 0,
                        right_click_bank: n[9] != 0,
                    })
                }
                "npc" => {
                    let id = n[0] as usize;
                    if p.npcs.len() <= id {
                        p.npcs.resize(id + 1, None);
                    }
                    p.npcs[id] = Some(NpcFacts {
                        attackable: n[1] != 0,
                        aggressive: n[2] != 0,
                        level: n[3] as u16,
                        hits: n[4].max(1) as u16,
                        respawn_s: n[6] as u32,
                    });
                }
                "spawn" => p.spawns.push((n[0] as u16, n[1] as u16, n[2] as u16)),
                "scenery" => p.scenery.push(Placed {
                    id: n[0] as u16,
                    x: n[1] as u16,
                    y: n[2] as u16,
                    dir: n[3] as u8,
                    w: n[4].max(1) as u8,
                    h: n[5].max(1) as u8,
                }),
                "wall" => p.walls.push(Placed {
                    id: n[0] as u16,
                    x: n[1] as u16,
                    y: n[2] as u16,
                    dir: n[3] as u8,
                    w: 1,
                    h: 1,
                }),
                "door" => p.doors.push(n[0] as u16),
                "gate" => p.gates.push((n[0] as u16, n[1] as u8, n[2] as u8)),
                "gather" => {
                    p.gather.insert(
                        n[0] as u16,
                        Gather {
                            skill: n[1] as usize,
                            level: n[2] as u8,
                            item: n[3] as u16,
                            empties: n[4] as u32,
                            respawn_s: n[5] as u32,
                        },
                    );
                }
                _ => unreachable!("a kind of ROWS"),
            }
        }
        p.rules = rules.ok_or("the placement: no rules row")?;
        Ok(p)
    }
}

/// A scenery's tiles, turned as it stands: x, y, width, height.
#[inline]
pub fn footprint(p: &Placement, i: u32) -> (u16, u16, u16, u16) {
    let s = &p.scenery[i as usize];
    let turned = s.dir != 0 && s.dir != 4;
    let (w, h) = if turned { (s.h, s.w) } else { (s.w, s.h) };
    (s.x, s.y, w as u16, h as u16)
}

#[cfg(test)]
mod tests {
    use super::{Defs, ITEM, Placement, SPELL};

    /// `named` finds just the defs a look at each one's name does, in id order, for every name of every kind and for
    /// names no def has, on both realms.
    #[test]
    fn named_finds_the_defs_a_scan_of_their_names_does() {
        let src = include_str!("../../../web/frontend/src/lab/bots/gamedata/defs.ts");
        let mut shared = 0;
        for kimchi in [false, true] {
            let defs = Defs::load(src, kimchi);
            for kind in ITEM..=SPELL {
                let scan = |name: &str| {
                    (0..defs.count(kind) as i32).filter(|&id| defs.name(kind, id) == name).collect::<Vec<_>>()
                };
                let mut names: Vec<String> =
                    (0..defs.count(kind) as i32).map(|id| defs.name(kind, id).to_owned()).collect();
                let others: Vec<String> = names
                    .iter()
                    .take(50)
                    .flat_map(|n| {
                        [
                            n.to_uppercase(),
                            n.to_lowercase(),
                            format!("{n} "),
                            format!("{n}x"),
                            n[..n.len() / 2].to_owned(),
                        ]
                    })
                    .collect();
                names.extend(others);
                names.extend(["", " ", "nothing", "Bronze Axe ", "\0"].map(str::to_owned));
                names.push("a".repeat(4096));
                for name in &names {
                    shared += usize::from(scan(name).len() > 1);
                    assert_eq!(defs.named(kind, name), scan(name), "kind {kind}, {name:?}, on kimchi {kimchi}");
                }
            }
        }
        assert!(shared > 0, "no name two defs share");
    }

    #[test]
    fn a_placement_of_another_version_or_shape_is_refused_by_its_row() {
        let rules9 = "rules\t640\t1\t0\t0\t0\t120\t648\t500\t1\n";
        let rules10 = "rules\t640\t1\t0\t0\t0\t120\t648\t500\t1\t1\n";
        let err = |t: &str| Placement::parse(t).err().expect("refused");
        assert_eq!(
            err(&format!("# ruler world of x.conf\n{rules9}npc\t0\t1\t0\t2\t7\t1\t30\n")),
            "the placement: no version row before row 2, a file older than version 3"
        );
        assert_eq!(
            err(&format!("version\t3\n{rules9}")),
            "the placement's row 2: a rules row of 9 fields, not 10 (version 3)"
        );
        assert_eq!(err(&format!("version\t2\n{rules10}")), "the placement: version 2, not 3");
        assert_eq!(err(&format!("version\t3\n{rules10}tree\t1\n")), "the placement's row 3: no row of kind \"tree\"");
        assert_eq!(err("version\t3\n"), "the placement: no rules row");
        let p = Placement::parse(&format!("version\t3\n{rules10}spawn\t3\t120\t648\n")).expect("a placement");
        assert_eq!(
            (p.rules.idle_time_out, p.rules.idle_in_fights, p.rules.right_click_bank, p.spawns.len()),
            (500, true, true, 1)
        );
    }
}
