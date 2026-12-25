//! The player model against the Java server's own classes: tests/vectors/ModelVectors.java wrote model.txt, each line
//! an operation and, after " = ", what the Java class answered. Each operation runs here on the Rust model, and the
//! answer is compared.

mod support;

use fastrsc_server::digest;
use fastrsc_server::event::{Body, Dedup, EventId, GameEvent};
use fastrsc_server::fault::Fault;
use fastrsc_server::model::player::player::UserFlags;
use fastrsc_server::model::player::{
    CacheValue, ConcurrentHashOrder, Item, ItemList, ItemRef, MenuHandler, PlayerCache,
};
use fastrsc_server::model::regions::region_of;
use fastrsc_server::model::{GameWorld, MobRef, NpcId, Player, PlayerId};
use fastrsc_server::player::batch::Batch;
use fastrsc_world::spawn::NpcLoc;
use std::collections::BTreeSet;
use std::rc::Rc;

const VECTORS: &str = include_str!("vectors/model.txt");

fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

fn long(s: &str) -> i64 {
    s.parse().unwrap()
}

fn flag(s: &str) -> bool {
    s.parse().unwrap()
}

fn unhex(s: &str) -> String {
    if s == "-" {
        return String::new();
    }
    let units: Vec<u16> = (0..s.len()).step_by(4).map(|i| u16::from_str_radix(&s[i..i + 4], 16).unwrap()).collect();
    String::from_utf16(&units).unwrap()
}

fn hex(s: &str) -> String {
    if s.is_empty() {
        return "-".to_string();
    }
    s.encode_utf16().map(|u| format!("{u:04x}")).collect()
}

fn value(s: &str) -> CacheValue {
    let (kind, v) = s.split_at(2);
    match kind {
        "i:" => CacheValue::Int(int(v)),
        "s:" => CacheValue::Str(unhex(v)),
        "b:" => CacheValue::Bool(flag(v)),
        "l:" => CacheValue::Long(long(v)),
        "o:" => CacheValue::Other(v.to_string()),
        _ => CacheValue::Null,
    }
}

fn shown(v: Option<&CacheValue>) -> String {
    match v {
        None | Some(CacheValue::Null) => "n:~".to_string(),
        Some(CacheValue::Int(i)) => format!("i:{i}"),
        Some(CacheValue::Str(s)) => format!("s:{}", hex(s)),
        Some(CacheValue::Bool(b)) => format!("b:{b}"),
        Some(CacheValue::Long(l)) => format!("l:{l}"),
        Some(CacheValue::Other(s)) => format!("o:{s}"),
    }
}

fn list(l: &ItemList) -> String {
    let items: Vec<String> = l
        .iter()
        .map(|i| {
            format!(
                "{}*{}{}{}",
                i.id(),
                i.amount(),
                if i.noted() { "n" } else { "" },
                if i.wielded() { "w" } else { "" }
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// The lines of one area, each as its operation's words and the answer the Java class gave, none where it wrote none.
fn lines(area: &str) -> Vec<(usize, Vec<&'static str>, Option<&'static str>)> {
    VECTORS
        .lines()
        .enumerate()
        .filter(|(_, l)| l.starts_with(area) && l.as_bytes()[area.len()] == b' ')
        .map(|(n, l)| {
            let l = &l[area.len() + 1..];
            let (op, answer) = match l.split_once(" = ") {
                Some((op, answer)) => (op, Some(answer)),
                None => (l.strip_suffix(" =").unwrap_or(l), l.ends_with(" =").then_some("")),
            };
            (n + 1, op.split(' ').collect(), answer)
        })
        .collect()
}

fn check(n: usize, op: &[&str], java: Option<&str>, rust: &str) {
    if let Some(java) = java {
        assert!(java == rust, "model.txt line {n}: {}\n  Java: {java}\n  Rust: {rust}", op.join(" "));
    }
}

#[test]
fn item_lists_count_and_order_as_java() {
    let mut lists: Vec<ItemList> = Vec::new();
    let mut items: Vec<ItemRef> = Vec::new();
    let mut seen = 0;
    for (n, a, java) in lines("il") {
        let mut result: Result<String, Fault> = Ok("ok".to_string());
        match a[0] {
            "new" => {
                lists = vec![ItemList::new(), ItemList::new(), ItemList::new()];
                items.clear();
                continue;
            }
            "item" => {
                items.push(Item::new(int(a[2]), int(a[3]), flag(a[4]), flag(a[5])));
                continue;
            }
            "add" => lists[a[1].parse::<usize>().unwrap()].push(items[a[2].parse::<usize>().unwrap()].clone()),
            "addat" | "set" | "rm" => {
                let l = &mut lists[a[1].parse::<usize>().unwrap()];
                let idx = int(a[2]);
                // A negative index is out of bounds for any length, and reported as itself.
                let at = usize::try_from(idx).unwrap_or(usize::MAX);
                let r = match a[0] {
                    "addat" => l.add(at, items[a[3].parse::<usize>().unwrap()].clone()),
                    "set" => l.set(at, items[a[3].parse::<usize>().unwrap()].clone()).map(|_| ()),
                    _ => l.remove(at).map(|_| ()),
                };
                if let Err(mut f) = r {
                    if idx < 0 {
                        f.message = f.message.map(|m| m.replace(&usize::MAX.to_string(), &idx.to_string()));
                    }
                    result = Err(f);
                }
            }
            "rmitem" => {
                let had = lists[a[1].parse::<usize>().unwrap()].remove_item(&items[a[2].parse::<usize>().unwrap()]);
                result = Ok(had.to_string());
            }
            "clear" => lists[a[1].parse::<usize>().unwrap()].clear(),
            "sort" => lists[a[1].parse::<usize>().unwrap()].sort_by(|x, y| x.id().cmp(&y.id())),
            "amount" => items[a[1].parse::<usize>().unwrap()].set_amount(int(a[2])),
            "wield" => items[a[1].parse::<usize>().unwrap()].set_wielded(flag(a[2])),
            "noted" => items[a[1].parse::<usize>().unwrap()].set_noted(flag(a[2])),
            "id" => items[a[1].parse::<usize>().unwrap()].set_id(int(a[2])),
            other => panic!("no such operation: {other}"),
        }
        let result = match result {
            Ok(s) => s,
            Err(f) => f.to_string().replace(' ', "_"),
        };
        let rust = format!(
            "{result} {} {} {} {} {} {}",
            lists[0].writes(),
            lists[1].writes(),
            lists[2].writes(),
            list(&lists[0]),
            list(&lists[1]),
            list(&lists[2])
        );
        check(n, &a, java, &rust);
        seen += 1;
    }
    assert_eq!(seen, 1800);
}

#[test]
fn a_concurrent_hash_maps_key_order_as_java() {
    let mut o = ConcurrentHashOrder::new();
    let mut seen = 0;
    for (n, a, java) in lines("cho") {
        if a[0] == "new" {
            o = ConcurrentHashOrder::new();
            continue;
        }
        let rust = match o.put_new(int(a[1])) {
            Ok(()) => {
                let size = o.size();
                if size <= 48 || size.is_multiple_of(8) {
                    let order: Vec<String> = o.order().iter().map(i32::to_string).collect();
                    format!("{size} [{}]", order.join(","))
                } else {
                    size.to_string()
                }
            }
            Err(f) => f.to_string(),
        };
        check(n, &a, java, &rust);
        seen += 1;
    }
    assert!(seen > 500, "{seen}");
}

#[test]
fn a_player_caches_keys_and_writes_as_java() {
    let mut c = PlayerCache::new();
    let mut seen = 0;
    for (n, a, java) in lines("pc") {
        let key = a.get(1).map(|k| unhex(k)).unwrap_or_default();
        let back = match a[0] {
            "new" => {
                c = PlayerCache::new();
                continue;
            }
            "put" => shown(c.put(key, value(a[2])).as_ref()),
            "rm" => shown(c.remove(&key).as_ref()),
            "pia" => shown(c.put_if_absent(key, value(a[2])).as_ref()),
            "rep" => shown(c.replace(&key, value(a[2])).as_ref()),
            "all" => {
                c.put_all([(key, value(a[2])), (unhex(a[3]), value(a[4]))]);
                "-".to_string()
            }
            "alls" => {
                // The source TreeMap's entries: the second put wins a shared key, and the keys are in order.
                let mut source = PlayerCache::new();
                source.put(key, value(a[2]));
                source.put(unhex(a[3]), value(a[4]));
                c.put_all_sorted(source.iter().map(|(k, v)| (k.to_string(), v.clone())).collect());
                "-".to_string()
            }
            "clear" => {
                c.clear();
                "-".to_string()
            }
            "get" => shown(c.get(&key)),
            other => panic!("no such operation: {other}"),
        };
        let keys: Vec<String> = c.keys().map(hex).collect();
        let entries: Vec<String> = c.iter().map(|(k, v)| format!("{}={}", hex(k), shown(Some(v)))).collect();
        let rust = format!("{back} {} {} [{}] [{}]", c.writes(), c.len(), keys.join(","), entries.join(","));
        check(n, &a, java, &rust);
        seen += 1;
    }
    assert_eq!(seen, 720);
}

#[test]
fn an_npcs_damagers_iterate_as_java() {
    let out = Rc::default();
    let Some(mut world) = support::world("uranium.conf", &out) else { return };
    let loc = NpcLoc { id: 1, start_x: 100, start_y: 500, min_x: 98, max_x: 102, min_y: 498, max_y: 502 };
    let mut npc = world.new_npc(loc);
    let mut seen = 0;
    for (n, a, java) in lines("dm") {
        if a[0] == "new" {
            npc = world.new_npc(loc);
            continue;
        }
        let (hash, damage) = (long(a[1]), int(a[2]));
        let n_ = world.npc_mut(npc);
        let map = match a[0] {
            "c" => {
                n_.add_combat_damage(hash, damage);
                &n_.combat_damagers
            }
            "r" => {
                n_.add_range_damage(hash, damage);
                &n_.range_damagers
            }
            _ => {
                n_.add_mage_damage(hash, damage);
                &n_.mage_damagers
            }
        };
        let entries: Vec<String> = map.iter().map(|(k, v)| format!("{k}:{}:{}", v[0], v[1])).collect();
        check(n, &a, java, &format!("[{}]", entries.join(",")));
        seen += usize::from(java.is_some());
    }
    assert!(seen > 300, "{seen}");
}

#[test]
fn the_regions_player_lists_as_java() {
    let out = Rc::default();
    let Some(mut world) = support::world("uranium.conf", &out) else { return };
    let xs = [140, 141, 143, 144, 145, 150];
    let ys = [524, 527, 528, 529];
    let regions: BTreeSet<i32> = xs.iter().flat_map(|x| ys.iter().map(|y| region_of(*x, *y))).collect();
    let mut ps: Vec<PlayerId> = Vec::new();
    let mut seen = 0;
    for (n, a, java) in lines("rg") {
        let mut result = String::new();
        match a[0] {
            "new" => {
                for p in ps.drain(..) {
                    world.regions.remove_player(&mut world.players, p);
                }
                for k in 0..7 {
                    let p = world.make_player(Player::new(format!("p{k}"), 500 + k, 18, 14));
                    world.hold_player(p);
                    ps.push(p);
                }
                continue;
            }
            "move" => {
                let p = ps[a[1].parse::<usize>().unwrap()];
                world.player_mut(p).mob.x = int(a[2]);
                world.player_mut(p).mob.y = int(a[3]);
                world.regions.moved_player(&mut world.players, p);
            }
            "rm" => world.regions.remove_player(&mut world.players, ps[a[1].parse::<usize>().unwrap()]),
            "at" => {
                let (x, y) = (int(a[1]), int(a[2]));
                let name = |p: Option<PlayerId>| p.map_or("none".to_string(), |p| world.player(p).username.clone());
                let at = world.regions.player_at(&world.players, x, y);
                let odd =
                    world.regions.player_at_seen(&world.players, x, y, |p| world.player(p).username_hash % 2 == 1);
                result = format!("{} {} {} ", name(at), name(odd), world.regions.player_may_stand(x, y));
            }
            other => panic!("no such operation: {other}"),
        }
        for r in &regions {
            let first = world.regions.first_player(*r);
            result
                .push_str(&format!("{r}:{}[", first.map_or("none".to_string(), |p| world.player(p).username.clone())));
            for p in world.regions.players(&world.players, *r) {
                result.push_str(&world.player(p).username);
                result.push(' ');
            }
            result.push_str("] ");
        }
        for p in &ps {
            let p = world.player(*p);
            result.push_str(&format!("{}/{}/{} ", p.region, p.counted_tile, p.region_removals));
        }
        check(n, &a, java, result.trim());
        seen += 1;
    }
    assert_eq!(seen, 1200);
}

#[test]
fn an_impersonated_npcs_colours_as_java() {
    use fastrsc_server::model::player::NpcAppearance;
    let mut seen = 0;
    for (n, a, java) in lines("na") {
        let npc = NpcAppearance {
            hair_colour: int(a[0]),
            top_colour: int(a[1]),
            bottom_colour: int(a[2]),
            skin_colour: int(a[3]),
        };
        let rust =
            format!("{} {} {} {}", npc.shown_hair(), npc.shown_top(), npc.shown_trousers(), npc.shown_skin(int(a[4])));
        check(n, &a, java, &rust);
        seen += 1;
    }
    assert_eq!(seen, 400);
}

#[test]
fn a_shops_stock_prices_and_sales_as_java() {
    use fastrsc_server::model::shop::{Shop, Stock};
    let out = Rc::default();
    let Some(mut world) = support::world("uranium.conf", &out) else { return };
    let mut shop = Shop::new(false, 0, 0, 0, 0, Vec::new());
    let mut ps: Vec<PlayerId> = Vec::new();
    let mut numbers = 0i64;
    let mut seen = 0;
    for (n, a, java) in lines("sh") {
        let mut result = String::new();
        match a[0] {
            "new" => {
                let base: Vec<Stock> = if a[5] == "-" {
                    Vec::new()
                } else {
                    a[5].split(',')
                        .map(|s| {
                            let (id, amount) = s.split_once(':').unwrap();
                            Stock::new(int(id), int(amount))
                        })
                        .collect()
                };
                shop = Shop::new(flag(a[1]), 30000, int(a[2]), int(a[3]), int(a[4]), base);
                ps.clear();
                for k in 0..4 {
                    let mut player = Player::new(format!("s{k}"), 900 + k, 18, 14);
                    player.set_database_id(100 + k);
                    let p = world.make_player(player);
                    world.hold_player(p);
                    ps.push(p);
                }
                numbers = 0;
                continue;
            }
            "oncycle" => {
                let cycles: Vec<i32> = if a[1] == "-" { Vec::new() } else { a[1].split(',').map(int).collect() };
                shop.set_on_cycle(&cycles).expect("a period for each base item");
                continue;
            }
            "add" => shop.add_shop_item(int(a[1]), int(a[2])),
            "remove" => shop.remove_shop_item(int(a[1]), int(a[2])),
            "cycle" => {
                shop.cycle(long(a[1]));
            }
            "restock" => {
                shop.restock();
            }
            "prices" => {
                let (id, def, total, retro) = (int(a[1]), int(a[2]), int(a[3]), flag(a[4]));
                result = format!(
                    "{} {} ",
                    shop.calc_item_buy_price(id, def, total, retro),
                    shop.calc_item_sell_price(id, def, total, retro)
                );
            }
            "runs" => {
                let (id, total, retro, limit) = (int(a[1]), int(a[2]), flag(a[3]), int(a[4]));
                let pr = shop.pricing(id);
                result = format!(
                    "{}/{}/{}/{} {} {} ",
                    pr.count,
                    pr.buy_base,
                    pr.sell_base,
                    pr.stock,
                    shop.buy_run(pr, total, retro, limit),
                    shop.sell_run(pr, total, retro, limit)
                );
            }
            "reads" => {
                let id = int(a[1]);
                result = format!(
                    "{} {} {} {} {} {} ",
                    shop.can_hold_item(id),
                    shop.should_stock(id),
                    shop.get_item_count(id),
                    shop.get_stock(id),
                    shop.get_retro_stock_offset(id),
                    shop.get_filtered_size(id - 1)
                );
            }
            "sold" => {
                let (k, id, amount, pass) = (a[1].parse::<usize>().unwrap(), int(a[2]), int(a[3]), long(a[4]));
                let number = shop.sold(&mut world.players, ps[k], id, amount, pass, || {
                    numbers += 1;
                    numbers
                });
                shop.add_shop_item(id, amount);
                result = format!("{number} ");
            }
            "bought" => {
                let (k, id, amount) = (a[1].parse::<usize>().unwrap(), int(a[2]), int(a[3]));
                let said = std::cell::RefCell::new(String::from("links"));
                let names: Vec<(PlayerId, String)> =
                    ps.iter().map(|p| (*p, world.player(*p).username.clone())).collect();
                shop.bought(
                    &mut world.players,
                    ps[k],
                    id,
                    amount,
                    |p| {
                        let name = &names.iter().find(|(id, _)| *id == p).unwrap().1;
                        said.borrow_mut().push_str(&format!("_{name}"));
                    },
                    |seller, number, part| said.borrow_mut().push_str(&format!("_{seller}:{number}:{part}")),
                );
                shop.remove_shop_item(id, amount);
                result = format!("{} ", said.into_inner());
            }
            "seller" => {
                let p = world.player_mut(ps[a[1].parse::<usize>().unwrap()]);
                p.mob.removed = flag(a[2]);
                p.departing = flag(a[3]);
                p.committed_pass = long(a[4]);
            }
            other => panic!("no such operation: {other}"),
        }
        let stock: Vec<String> = (0..shop.get_shop_size())
            .map(|i| format!("{}*{}", shop.get_shop_item(i).id, shop.get_shop_item(i).amount))
            .collect();
        result.push_str(&format!("[{}] {} {}", stock.join(","), shop.price_reads.get(), shop.stock_reads.get()));
        check(n, &a, java, &result);
        seen += 1;
    }
    assert_eq!(seen, 14 * 220);
}

struct Timer;

impl Body for Timer {
    fn run(&mut self, _id: EventId, _world: &mut GameWorld) -> Result<(), Fault> {
        Ok(())
    }
}

struct Menu(Option<Vec<Option<String>>>);

impl MenuHandler for Menu {
    fn options(&self) -> Option<Vec<Option<String>>> {
        self.0.clone()
    }

    fn option(&self, _index: i32) -> Option<String> {
        None
    }

    fn handle_reply(&mut self, _world: &mut GameWorld, _option: i32, _reply: Option<&str>) -> Result<(), Fault> {
        Ok(())
    }
}

fn hashes(h: &[u64]) -> String {
    let h: Vec<String> = h.iter().map(|v| format!("{v:x}")).collect();
    h.join(" ")
}

fn timer(world: &mut GameWorld, p: PlayerId, name: &str, ticks: i64) -> EventId {
    let hash = world.player(p).username_hash;
    world.events.make(
        GameEvent::new(Some(MobRef::Player(p)), name, Dedup::AllowMultiple, ticks, Box::new(Timer)).of_player(hash),
    )
}

fn mob(s: &str, ps: &[PlayerId], npcs: &[NpcId]) -> Option<MobRef> {
    match s.as_bytes()[0] {
        b'-' => None,
        b'p' => Some(MobRef::Player(ps[s[1..].parse::<usize>().unwrap()])),
        _ => Some(MobRef::Npc(npcs[s[1..].parse::<usize>().unwrap()])),
    }
}

#[test]
fn the_digest_of_players_built_field_by_field_as_java() {
    let out = Rc::default();
    let mut world: Option<GameWorld> = None;
    let mut ps: Vec<PlayerId> = Vec::new();
    let mut npcs: Vec<NpcId> = Vec::new();
    let mut joined: Vec<PlayerId> = Vec::new();
    let mut seen = 0;
    for (n, a, java) in lines("dg") {
        if a[0] == "world" {
            let Some(w) = support::world(a[1], &out) else { return };
            world = Some(w);
            ps.clear();
            npcs.clear();
            joined.clear();
            continue;
        }
        let w = world.as_mut().expect("a world first");
        let player = |k: &str| ps[k.parse::<usize>().unwrap()];
        match a[0] {
            "npc" => {
                let loc = NpcLoc {
                    id: int(a[1]),
                    start_x: int(a[2]),
                    start_y: int(a[3]),
                    min_x: 118,
                    max_x: 125,
                    min_y: 498,
                    max_y: 503,
                };
                npcs.push(w.register_npc(loc).expect("a free index"));
            }
            "player" => {
                let p = w.make_player(Player::new(unhex(a[2]), long(a[3]), 18, 14));
                w.hold_player(p);
                ps.push(p);
            }
            "join" => joined.push(player(a[1])),
            "leave" => {
                let p = player(a[1]);
                joined.retain(|x| *x != p);
            }
            "pos" => {
                let p = w.player_mut(player(a[1]));
                p.index = int(a[2]);
                p.mob.x = int(a[3]);
                p.mob.y = int(a[4]);
                p.mob.sprite = int(a[5]);
            }
            "stat" => {
                let p = w.player_mut(player(a[1]));
                let s: usize = a[2].parse().unwrap();
                p.level[s] = int(a[3]);
                p.max_level[s] = int(a[4]);
                p.xp[s] = long(a[5]);
            }
            "vit" => {
                let p = w.player_mut(player(a[1]));
                p.fatigue = int(a[2]);
                p.combat_style = int(a[3]);
            }
            "pray" => {
                let p = w.player_mut(player(a[1]));
                let i: usize = a[2].parse().unwrap();
                p.prayers[i] = !p.prayers[i];
            }
            "skull" => {
                let p = player(a[1]);
                let e = (a[2] != "-").then(|| timer(w, p, "Player Add Skull", long(a[2])));
                if let Some(old) = std::mem::replace(&mut w.player_mut(p).skull_event, e) {
                    w.events.release(old);
                }
            }
            "inv" => {
                let item = Item::new(int(a[2]), int(a[3]), flag(a[4]), flag(a[5]));
                w.player_mut(player(a[1])).inventory.push(item);
            }
            "invrm" => {
                w.player_mut(player(a[1])).inventory.remove(a[2].parse().unwrap()).expect("in bounds");
            }
            "worn" => {
                let item = (a[3] != "-").then(|| Item::new(int(a[3]), int(a[4]), false, true));
                w.player_mut(player(a[1])).equipment[a[2].parse::<usize>().unwrap()] = item;
            }
            "bank" => {
                let item = Item::new(int(a[2]), int(a[3]), false, false);
                w.player_mut(player(a[1])).bank.push(item);
            }
            "preset" => {
                let item = (a[5] != "-").then(|| Item::new(int(a[5]), int(a[6]), flag(a[7]), false));
                let p = w.player_mut(player(a[1]));
                let (preset, slot): (usize, usize) = (a[2].parse().unwrap(), a[4].parse().unwrap());
                if a[3] == "i" {
                    p.preset_inventory[preset][slot] = item;
                } else {
                    p.preset_equipment[preset][slot] = item;
                }
            }
            "quest" => w.player_mut(player(a[1])).set_quest_stage(int(a[2]), int(a[3])).expect("no bin of eight"),
            "qp" => w.player_mut(player(a[1])).quest_points = int(a[2]),
            "kills" => w.player_mut(player(a[1])).put_kills(int(a[2]), int(a[3])),
            "cache" => {
                w.player_mut(player(a[1])).cache.put(unhex(a[2]), value(a[3]));
            }
            "flags" => {
                w.player_mut(player(a[1])).flags = UserFlags {
                    mute_expires: (a[2] != "-").then(|| long(a[2])),
                    global_mute: (a[3] != "-").then(|| long(a[3])),
                    shadow_mute: (a[4] != "-").then(|| flag(a[4])),
                    map_hidden: flag(a[5]),
                };
            }
            "flagsb" => {
                let p = w.player_mut(player(a[1]));
                p.mob.busy = flag(a[2]);
                p.accessing_bank = flag(a[3]);
                p.sleeping = flag(a[4]);
                p.shop = flag(a[5]).then_some(0);
            }
            "opp" => w.player_mut(player(a[1])).mob.opponent = mob(a[2], &ps, &npcs),
            "trade" => {
                let p = player(a[1]);
                w.player_mut(p).trade.active = flag(a[2]);
                w.set_trade_recipient(p, (a[3] != "-").then(|| player(a[3])));
            }
            "duel" => {
                let p = player(a[1]);
                w.player_mut(p).duel.active = flag(a[2]);
                w.set_duel_recipient(p, (a[3] != "-").then(|| player(a[3])));
            }
            "menu" => {
                let handler: Option<Box<dyn MenuHandler>> = match a[2] {
                    "none" => None,
                    "null" => Some(Box::new(Menu(None))),
                    "empty" => Some(Box::new(Menu(Some(Vec::new())))),
                    list => Some(Box::new(Menu(Some(list.split(',').map(|o| (o != "~").then(|| unhex(o))).collect())))),
                };
                w.player_mut(player(a[1])).menu_handler = handler;
            }
            "follow" => {
                let p = player(a[1]);
                let e = flag(a[3]).then(|| timer(w, p, "Following", 1));
                let m = &mut w.player_mut(p).mob;
                m.following = mob(a[2], &ps, &npcs);
                if let Some(old) = std::mem::replace(&mut m.follow_event, e) {
                    w.events.release(old);
                }
            }
            "nopp" => {
                let n_ = npcs[a[1].parse::<usize>().unwrap()];
                let m = &mut w.npc_mut(n_).mob;
                m.opponent = mob(a[2], &ps, &npcs);
                m.sprite = int(a[3]);
            }
            "tick" => w.advance_tick(),
            "compute" => check(n, &a, java, &hashes(&digest::compute_of(w, &joined, &[]))),
            "saved" => check(n, &a, java, &hashes(&digest::saved(w, player(a[1])))),
            "dumpsha" => {
                check(n, &a, java, &support::common::sha256(digest::dump_of(w, &joined, &[]).as_bytes()));
            }
            "dump" => check(n, &a, java, &digest::dump_of(w, &joined, &[])),
            other => panic!("no such operation: {other}"),
        }
        seen += usize::from(java.is_some());
    }
    assert!(seen > 150, "{seen}");
}

/// A batch's bar closes by an event of no owner three ticks after the batch stops: the event holds the player's
/// object, so a player who logs out before it runs is written to and taken back only after it.
#[test]
fn a_batch_bar_closes_after_its_player_has_gone() {
    let out = Rc::default();
    let Some(mut w) = support::world("rsccabbage.conf", &out) else { return };
    let p = w.make_player(Player::new("batcher".to_string(), 1, 18, 14));
    w.hold_player(p);
    let batch = Batch::new(&w, p);
    batch.borrow_mut().initialize(&w, 5);
    batch.borrow_mut().start(&mut w).expect("the bar is sent");
    batch.borrow_mut().stop(&mut w);
    w.release_player(p);
    w.advance_tick();
    assert!(w.has_player(p), "the close event holds the player");
    for _ in 0..10 {
        w.run_non_player_events().expect("the events run");
        w.advance_tick();
    }
    assert!(!w.has_player(p), "the player is taken back once the bar has closed");
}
