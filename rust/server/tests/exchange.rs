//! Trades, duels, the bank's packets, shops and parties against the Java server's own classes:
//! tests/vectors/ExchangeVectors.java ran each script's packets through `Packets.handle` on players built directly
//! in a world of the data root and wrote what each handler threw, the bytes each player's outbox took, each
//! player's line where it changed and the streams drawn; the same packets run here, and every line is compared.

mod support;

use fastrsc_prelogin::isaac::Isaac;
use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_server::fault::Fault;
use fastrsc_server::login::world_entry;
use fastrsc_server::model::mob::CombatState;
use fastrsc_server::model::player::{CacheValue, Item, ItemRef};
use fastrsc_server::model::shop::{Shop, Stock};
use fastrsc_server::model::{GameWorld, MobRef, Player, PlayerId};
use fastrsc_server::player::packets::{self, Cx, Packets, Seams};
use fastrsc_server::player::{items, logout, player_tick, shops, trades};
use fastrsc_server::protocol::client_profile::{ClientProfile, LoginLimits};
use fastrsc_server::protocol::codecs::{self, Framing};
use fastrsc_server::protocol::inbound::{self, Inbound, Op};
use fastrsc_server::protocol::names::username_to_hash;
use fastrsc_server::protocol::text::{FromValue, Value};
use fastrsc_server::rng::Streams;
use num_bigint::BigUint;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use support::Out;

const PLAYERS: usize = 8;

/// The other packages' sides of an exchange, as the Java generator's stand-ins for them: a save and a link written
/// as a line, the game log's rows dropped.
struct Reached {
    out: Out,
}

impl world_entry::Seams for Reached {}

impl Reached {
    fn say(&self, world: &GameWorld, what: &str, players: &[PlayerId]) {
        let names: Vec<&str> = players.iter().map(|p| world.player(*p).username.as_str()).collect();
        self.out.borrow_mut().push(format!("{what} {}", names.join(" ")));
    }
}

impl Seams for Reached {
    fn as_entry(&mut self) -> &mut dyn world_entry::Seams {
        self
    }

    fn save(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        self.say(world, "save", &[p]);
        Ok(())
    }

    fn generic_logged(&mut self, _world: &mut GameWorld, _p: PlayerId, _line: &str) -> Result<(), Fault> {
        Ok(())
    }

    fn link(&mut self, world: &mut GameWorld, a: PlayerId, b: PlayerId) -> Result<(), Fault> {
        self.say(world, "link", &[a, b]);
        world.link(a, b);
        Ok(())
    }

    fn save_together(&mut self, world: &mut GameWorld, a: PlayerId, b: PlayerId) -> Result<(), Fault> {
        self.say(world, "saveTogether", &[a, b]);
        Ok(())
    }

    fn trade_logged(
        &mut self,
        _world: &mut GameWorld,
        _p: PlayerId,
        _other: PlayerId,
        _mine: &str,
        _theirs: &str,
    ) -> Result<(), Fault> {
        Ok(())
    }
}

struct Run {
    world: GameWorld,
    packets: Packets,
    reached: Reached,
    /// Set by a script's first `wear`: each player's line then ends with the sprite slots and the presets.
    wearing: bool,
    players: [Option<PlayerId>; PLAYERS],
    written: [Option<String>; PLAYERS],
}

fn int(s: &str) -> i32 {
    s.parse().unwrap_or_else(|_| panic!("a number: {s}"))
}

fn text(s: &str) -> Option<String> {
    (s != "~").then(|| s.replace('+', " "))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn items<'a>(items: impl Iterator<Item = &'a ItemRef>) -> String {
    items
        .map(|i| {
            let (noted, wielded) = (if i.noted() { "n" } else { "" }, if i.wielded() { "w" } else { "" });
            format!("{}*{}{noted}{wielded}.", i.id(), i.amount())
        })
        .collect()
}

fn keys() -> RsaKeys {
    RsaKeys::new(BigUint::from(65537u32), BigUint::from(3233u32), BigUint::from(2753u32))
}

fn build(a: &[&str], out: &Out, wearing: bool) -> Option<Run> {
    let data_root = support::common::data_root()?;
    let mut overrides = BTreeMap::new();
    for pair in &a[2..] {
        let (key, value) = pair.split_once('=').unwrap();
        overrides.insert(key.to_string(), value.to_string());
    }
    let loaded = fastrsc_server::boot::load(&data_root, a[1], &overrides).expect("the conf loads");
    let duration_tick = loaded.config.game.game_tick;
    let mut world = GameWorld::new(
        loaded.config,
        loaded.image,
        Streams::seeded(support::SEED),
        support::CLOCK_ORIGIN,
        duration_tick,
    );
    support::log_to(&mut world, out);
    Some(Run {
        world,
        packets: Packets::of(Arc::new(keys())),
        reached: Reached { out: out.clone() },
        wearing,
        players: [None; PLAYERS],
        written: std::array::from_fn(|_| None),
    })
}

impl Run {
    fn name(&self, p: Option<PlayerId>) -> String {
        p.map_or("-".to_string(), |p| self.world.player(p).username.clone())
    }

    fn line(&self, id: PlayerId) -> String {
        let p = self.world.player(id);
        let mut b = format!(
            "{},{} busy={} inv={} bank={} eq=",
            p.mob.x,
            p.mob.y,
            p.mob.busy,
            items(p.inventory.iter()),
            items(p.bank.iter())
        );
        for (i, e) in p.equipment.iter().enumerate() {
            if let Some(e) = e {
                b.push_str(&format!("{i}:{}*{}.", e.id(), e.amount()));
            }
        }
        let t = &p.trade;
        b.push_str(&format!(
            " trade={}/{}/{}/{}/{}",
            t.active,
            self.name(t.recipient),
            t.accepted,
            t.confirm_accepted,
            items(t.offer.iter())
        ));
        let d = &p.duel;
        b.push_str(&format!(
            " duel={}/{}/{}/{}/{}/",
            d.active,
            self.name(d.recipient),
            d.accepted,
            d.confirm_accepted,
            items(d.offer.iter())
        ));
        for o in d.options {
            b.push(if o { '1' } else { '0' });
        }
        b.push_str(&format!(" shop={} banking={} party=", p.shop.map_or(-1, |s| s as i32), p.accessing_bank));
        if let Some(party) = &p.party {
            let party = party.borrow();
            let null = || "null".to_string();
            b.push_str(&format!(
                "{}/{}/{}/{}{}{}/",
                party.name.clone().unwrap_or_else(null),
                party.tag.clone().unwrap_or_else(null),
                party.leader.as_ref().map_or("-".to_string(), |l| l.borrow().username.clone()),
                party.settings[0],
                party.settings[1],
                party.settings[2]
            ));
            for m in &party.members {
                let m = m.borrow();
                b.push_str(&format!("{}:{}:{}.", m.username, m.rank, self.name(m.player)));
            }
        }
        b.push_str(&format!(" invite={} hand=", p.party_invite.is_some()));
        for h in &p.handovers {
            b.push_str(&format!("{}:{}:{}:{}:{}:{}.", h.pair & 0xfffff, h.giver, h.item, h.noted, h.amount, h.cause));
        }
        b.push_str(" pray=");
        for on in &p.prayers {
            b.push(if *on { '1' } else { '0' });
        }
        let state = match p.mob.combat_state {
            CombatState::Waiting => "WAITING",
            CombatState::Running => "RUNNING",
            CombatState::Won => "WON",
            CombatState::Lost => "LOST",
            CombatState::Error => "ERROR",
        };
        let opponent = match p.mob.opponent {
            Some(MobRef::Player(q)) => self.name(Some(q)),
            Some(MobRef::Npc(_)) => "npc".to_string(),
            None => "-".to_string(),
        };
        b.push_str(&format!(
            " cs={state} opp={opponent} walk={} app={} exp={} unreg={}/{} cache=",
            p.walk_to_action.is_some(),
            p.appearance_changed,
            p.exp_shared,
            p.unregistering,
            p.unregister_requested
        ));
        for (key, value) in p.cache.iter() {
            let value = match value {
                CacheValue::Int(i) => i.to_string(),
                CacheValue::Long(l) => l.to_string(),
                CacheValue::Bool(v) => v.to_string(),
                CacheValue::Str(s) => s.clone(),
                other => panic!("the script puts no {other:?}"),
            };
            b.push_str(&format!("{key}:{value};"));
        }
        if self.wearing {
            b.push_str(" worn=");
            for sprite in &p.worn_items {
                b.push_str(&format!("{sprite}."));
            }
            for k in 0..p.preset_inventory.len() {
                b.push_str(&format!(" preset{k}="));
                for i in &p.preset_inventory[k] {
                    match i {
                        Some(i) => {
                            b.push_str(&format!("{}*{}{}.", i.id(), i.amount(), if i.noted() { "n" } else { "" }))
                        }
                        None => b.push_str("-."),
                    }
                }
                b.push('/');
                for i in &p.preset_equipment[k] {
                    match i {
                        Some(i) => b.push_str(&format!("{}*{}.", i.id(), i.amount())),
                        None => b.push_str("-."),
                    }
                }
            }
        }
        b.replace(' ', "_")
    }

    fn dump(&mut self, out: &Out) {
        for k in 0..PLAYERS {
            let Some(p) = self.players[k] else { continue };
            let took = self.world.player_mut(p).out.take();
            if !took.is_empty() {
                out.borrow_mut().push(format!("out {k} {}", hex(&took)));
            }
            let line = self.line(p);
            if self.written[k].as_ref() != Some(&line) {
                out.borrow_mut().push(format!("p{k} {line}"));
                self.written[k] = Some(line);
            }
        }
        for (i, shop) in self.world.shops.iter().enumerate() {
            let mut b = format!("shop {i}");
            for j in 0..shop.get_shop_size() {
                let s = shop.get_shop_item(j);
                b.push_str(&format!(" {}*{}", s.id, s.amount));
            }
            out.borrow_mut().push(b);
        }
        for r in self.world.streams.drawn(true) {
            out.borrow_mut().push(format!("rng {} {} {}", r.purpose, r.owner, r.counter));
        }
        let mut b = "events".to_string();
        for e in self.world.events.tracked() {
            let event = self.world.events.get(e).expect("tracked");
            b.push_str(&format!(
                " {}:{}{}",
                event.name().replace(' ', "_"),
                self.world.events.ticks_before_run(e).expect("tracked"),
                if self.world.events.running(e) { "" } else { "!" }
            ));
        }
        out.borrow_mut().push(b);
    }

    fn act(&mut self, out: &Out, what: &str, r: Result<(), Fault>) {
        let result = match r {
            Ok(()) => "ok".to_string(),
            Err(e) => format!("threw {}", e.exception),
        };
        out.borrow_mut().push(format!("{what} {result}"));
        self.dump(out);
    }

    fn packet(a: &[&str]) -> Inbound {
        let op = Op::from_value(&Value::parse(a[2]).expect("an op")).expect("an op");
        match a[0] {
            "trade" | "duel" => {
                let trade = a[0] == "trade";
                let from = if trade { 5 } else { 8 };
                let offer = op == Op::PlayerAddedItemsToTradeOffer || op == Op::DuelOfferItem;
                let each: Vec<Vec<&str>> =
                    if offer { a[from..].iter().map(|s| s.split(',').collect()).collect() } else { Vec::new() };
                let ids = offer.then(|| each.iter().map(|i| int(i[0])).collect());
                let amounts = offer.then(|| each.iter().map(|i| int(i[1])).collect());
                let noted = offer.then(|| each.iter().map(|i| i[2] == "n").collect());
                if trade {
                    Inbound::PlayerTrade(inbound::PlayerTrade {
                        op,
                        target_player_id: int(a[3]),
                        trade_count: each.len() as i32,
                        trade_catalog_ids: ids,
                        trade_amounts: amounts,
                        trade_noted: noted,
                        trade_accepted: int(a[4]),
                    })
                } else {
                    Inbound::PlayerDuel(inbound::PlayerDuel {
                        op,
                        target_player_id: int(a[3]),
                        duel_count: each.len() as i32,
                        duel_catalog_ids: ids,
                        duel_amounts: amounts,
                        duel_noted: noted,
                        disallow_retreat: int(a[4]),
                        disallow_magic: int(a[5]),
                        disallow_prayer: int(a[6]),
                        disallow_weapons: int(a[7]),
                    })
                }
            }
            "bank" => Inbound::Bank(inbound::Bank {
                op,
                catalog_id: int(a[3]),
                amount: int(a[4]),
                noted: a[5] == "n",
                magic_number: int(a[6]),
                preset_slot: int(a[7]),
            }),
            "shop" => Inbound::Shop(inbound::Shop {
                op,
                catalog_id: int(a[3]),
                stock_amount: int(a[4]),
                price: int(a[5]),
                amount: int(a[6]),
            }),
            "opt" => Inbound::Options(inbound::Options {
                op,
                index: int(a[3]),
                value: int(a[4]),
                value2: int(a[5]),
                value3: int(a[6]),
                slot: int(a[7]),
                to: int(a[8]),
                pin: text(a[9]),
                id: int(a[10]),
                amount: int(a[11]),
                price: int(a[12]),
                name: text(a[13]),
                tag: text(a[14]),
                player: text(a[15]),
            }),
            other => panic!("no packet {other}"),
        }
    }

    fn exec(&mut self, out: &Out, line: &str, a: &[&str]) {
        let player = |i: usize| self.players[a[i].parse::<usize>().unwrap()].expect("a player made");
        match a[0] {
            "player" => {
                let k: usize = a[1].parse().unwrap();
                let name = text(a[2]).unwrap();
                let hash = username_to_hash(&name);
                let prayers = self.world.image.definitions.prayers.len();
                let mut q = Player::new(name, hash, self.world.skills.count(), prayers);
                q.set_database_id(100 + k as i64);
                q.mob.x = int(a[4]);
                q.mob.y = int(a[5]);
                q.membership.admitted().expect("a loaded player");
                q.logged_in = true;
                q.level.fill(50);
                q.max_level.fill(50);
                q.xp.fill(101_333);
                let limits = LoginLimits {
                    max_item_id: int(a[6]),
                    max_npc_id: 10000,
                    max_scenery_id: 10000,
                    max_boundary_id: 10000,
                    max_animation_id: 10000,
                    max_skin_color: 100,
                    android_client: false,
                };
                let profile = ClientProfile::of(int(a[3]), limits, false).expect("a client's version");
                let family = profile.family;
                q.profile = Rc::new(profile);
                match codecs::framing(family) {
                    Framing::Custom => {}
                    Framing::Isaac => q.out.authentic(Isaac::new(&[k as i32 + 1, 2, 3, 4]), family),
                    framing => q.out.plain(framing, codecs::generator(family, Some(self.world.image.clone()))),
                }
                let w = &mut self.world;
                let p = w.make_player(q);
                w.hold_player(p);
                w.roster.put(&mut w.players, p, k).expect("a free slot");
                w.regions.moved_player(&mut w.players, p);
                self.players[k] = Some(p);
            }
            "offline" => {
                let p = player(1);
                self.world.roster.take(&mut self.world.players, p);
            }
            "place" => {
                let p = player(1);
                let q = self.world.player_mut(p);
                q.mob.x = int(a[2]);
                q.mob.y = int(a[3]);
                self.world.regions.moved_player(&mut self.world.players, p);
            }
            "stat" => {
                let q = self.world.player_mut(player(1));
                let skill: usize = a[2].parse().unwrap();
                q.level[skill] = int(a[3]);
                q.max_level[skill] = int(a[4]);
            }
            "inv" => {
                let item = Item::new(int(a[2]), int(a[3]), a[4] == "n", a[5] == "w");
                self.world.player_mut(player(1)).inventory.push(item);
            }
            "banked" => {
                let item = Item::new(int(a[2]), int(a[3]), false, false);
                self.world.player_mut(player(1)).bank.push(item);
            }
            "invdel" => {
                let inventory = &mut self.world.player_mut(player(1)).inventory;
                if !inventory.is_empty() {
                    inventory.remove(a[2].parse::<usize>().unwrap() % inventory.len()).expect("a slot held");
                }
            }
            "eq" => {
                let item = Item::new(int(a[3]), int(a[4]), false, true);
                self.world.player_mut(player(1)).equipment[a[2].parse::<usize>().unwrap()] = Some(item);
            }
            "wear" => {
                self.wearing = true;
                let p = player(1);
                let (id, amount) = (int(a[2]), int(a[3]));
                let def = self.world.image.definitions.item(id);
                let wearable = def.is_some_and(|d| d.is_wearable);
                let slot = def.map_or(0, |d| d.worn_item_index) as usize;
                let tab = self.world.config.custom.want_equipment_tab;
                let q = self.world.player_mut(p);
                if wearable && tab {
                    if q.equipment[slot].is_none() {
                        q.equipment[slot] = Some(Item::new(id, amount, false, true));
                    }
                } else if q.inventory.len() < 30 {
                    q.inventory.push(Item::new(id, amount, false, wearable));
                }
            }
            "pass" => self.world.save_pass += 1,
            "ground" => {
                // The OpenPK points of a player, and what lies at its feet with each item's owner.
                let q = self.world.player(player(1));
                let mut line = format!("ground {} ", q.open_pk_points);
                for g in self.world.ground.at(q.mob.x, q.mob.y) {
                    let g = self.world.ground.get(*g);
                    line.push_str(&format!("{}*{}{}/{}.", g.id, g.amount, if g.noted { "n" } else { "" }, g.owner));
                }
                out.borrow_mut().push(line);
            }
            "committed" => {
                let pass = self.world.save_pass - 1;
                self.world.player_mut(player(1)).committed_pass = pass;
            }
            "set" => {
                let p = player(1);
                let other = |i: usize| {
                    let q = self.world.player(self.players[a[i].parse::<usize>().unwrap()].expect("a player"));
                    (q.username_hash, q.username.clone())
                };
                match a[2] {
                    "iron" => self.world.player_mut(p).iron_man = int(a[3]),
                    "points" => self.world.player_mut(p).open_pk_points = a[3].parse().unwrap(),
                    "privacy" => self.world.player_mut(p).privacy[a[3].parse::<usize>().unwrap()] = int(a[4]),
                    "ignore" => {
                        let (hash, _) = other(3);
                        let q = self.world.player_mut(p);
                        let at = q.ignores.len();
                        q.ignores.add(at, hash);
                    }
                    "friend" => {
                        let (hash, name) = other(3);
                        self.world.player_mut(p).friends.insert(hash, name);
                    }
                    "busy" => self.world.player_mut(p).mob.busy = a[3] == "1",
                    "pray" => self.world.player_mut(p).prayers[a[3].parse::<usize>().unwrap()] = a[4] == "1",
                    "group" => self.world.player_mut(p).group_id = int(a[3]),
                    "banking" => self.world.player_mut(p).accessing_bank = a[3] == "1",
                    "cachei" => {
                        self.world.player_mut(p).cache.put(a[3], CacheValue::Int(int(a[4])));
                    }
                    "cacheb" => {
                        self.world.player_mut(p).cache.put(a[3], CacheValue::Bool(a[4] == "1"));
                    }
                    "male" => self.world.player_mut(p).male = a[3] == "1",
                    "fatigue" => self.world.player_mut(p).fatigue = int(a[3]),
                    other => panic!("no field {other}"),
                }
            }
            "newshop" => {
                let stock = a[6..]
                    .iter()
                    .map(|s| {
                        let (id, amount) = s.split_once(',').unwrap();
                        Stock::new(int(id), int(amount))
                    })
                    .collect();
                self.world.register_shop(Shop::new(a[1] == "1", int(a[2]), int(a[3]), int(a[4]), int(a[5]), stock));
            }
            "openshop" => shops::set_accessing_shop(&mut self.world, player(1), Some(a[2].parse().unwrap())),
            "showshop" => {
                let r = shops::show(&mut self.world, player(1), a[2].parse().unwrap());
                self.act(out, line, r);
            }
            "showbank" => {
                let r = items::show_bank(&mut self.world, player(1));
                self.act(out, line, r);
            }
            "trade" | "duel" | "bank" | "shop" | "opt" => {
                let (p, packet) = (player(1), Run::packet(a));
                let mut cx = Cx { packets: &self.packets, seams: &mut self.reached };
                let r = packets::handle(&mut self.world, p, &packet, &mut cx);
                self.act(out, line, r);
            }
            "unregister" => {
                let p = player(1);
                // The request's own half reaches the sleep words, which the generator's world has none of.
                self.world.player_mut(p).unregistering = true;
                let r = logout::process_logout(&mut self.world, p).map(|left| {
                    out.borrow_mut().push(format!("left {left}"));
                });
                self.act(out, line, r);
            }
            "tick" => {
                for _ in 0..a.get(1).map_or(1, |s| int(s)) {
                    out.borrow_mut().push(format!("tick {}", self.world.tick()));
                    for p in self.players.into_iter().flatten() {
                        if self.world.player(p).mob.removed {
                            continue;
                        }
                        let mut cx = Cx { packets: &self.packets, seams: &mut self.reached };
                        let r = player_tick::after_packets(&mut self.world, p)
                            .and_then(|()| trades::send_offer_update(&mut self.world, p, &mut cx));
                        if let Err(e) = r {
                            let name = self.world.player(p).username.clone();
                            out.borrow_mut().push(format!("{name} threw {}", e.exception));
                        }
                    }
                    self.world.run_non_player_events().expect("the events run");
                    self.world.events.cleanup();
                    self.dump(out);
                    for p in self.players.into_iter().flatten() {
                        let q = self.world.player_mut(p);
                        q.mob.has_moved = false;
                        q.mob.sprite_changed = false;
                        q.mob.teleporting = false;
                        q.appearance_changed = false;
                    }
                    self.world.advance_tick();
                }
            }
            other => panic!("no such operation: {other}"),
        }
    }
}

fn replay(name: &str, script: &str, expected: &str) {
    let out: Out = Out::default();
    let mut run: Option<Run> = None;
    for line in script.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let a: Vec<&str> = line.split(' ').collect();
        if a[0] == "world" {
            // A script's lines keep the worn part once one of its worlds has worn anything.
            let wearing = run.as_ref().is_some_and(|r| r.wearing);
            run = build(&a, &out, wearing);
            if run.is_none() {
                return;
            }
        } else {
            run.as_mut().expect("a world first").exec(&out, line, &a);
        }
    }
    support::same(name, expected, &out.borrow());
}

macro_rules! vectors {
    ($($test:ident: $name:literal;)*) => {
        $(
            #[test]
            fn $test() {
                replay(
                    $name,
                    include_str!(concat!("vectors/", $name, ".script")),
                    include_str!(concat!("vectors/", $name, ".txt")),
                );
            }
        )*
    };
}

vectors! {
    smoke: "exchange-smoke";
    trades_go_as_the_java_trades: "exchange-trades-uranium";
    trades_go_as_the_java_trades_on_cabbage: "exchange-trades-cabbage";
    trades_go_as_the_java_trades_on_coleslaw: "exchange-trades-coleslaw";
    duels_go_as_the_java_duels: "exchange-duels-uranium";
    duels_go_as_the_java_duels_on_cabbage: "exchange-duels-cabbage";
    banks_go_as_the_java_banks: "exchange-banks-uranium";
    banks_go_as_the_java_banks_on_cabbage: "exchange-banks-cabbage";
    shops_go_as_the_java_shops: "exchange-shops-uranium";
    shops_go_as_the_java_shops_on_cabbage: "exchange-shops-cabbage";
    points_go_as_the_java_points_on_cabbage: "exchange-points-cabbage";
    parties_go_as_the_java_parties: "exchange-parties-uranium";
    parties_go_as_the_java_parties_on_cabbage: "exchange-parties-cabbage";
    worn_items_trade_and_duel_as_the_java_ones: "exchange-worn-uranium";
    worn_items_trade_and_duel_as_the_java_ones_on_cabbage: "exchange-worn-cabbage";
    worn_items_trade_and_duel_as_the_java_ones_on_coleslaw: "exchange-worn-coleslaw";
    presets_load_as_the_java_presets_on_cabbage: "exchange-presets-cabbage";
    presets_are_refused_as_the_java_ones_on_uranium: "exchange-presets-uranium";
    resold_stock_links_as_the_java_shops: "exchange-resale-uranium";
    resold_stock_links_as_the_java_shops_on_cabbage: "exchange-resale-cabbage";
    open_banks_go_as_the_java_banks: "exchange-tellers-uranium";
    open_banks_go_as_the_java_banks_on_cabbage: "exchange-tellers-cabbage";
    open_shops_go_as_the_java_shops: "exchange-stores-uranium";
    open_shops_go_as_the_java_shops_on_cabbage: "exchange-stores-cabbage";
}
