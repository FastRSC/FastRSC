//! The staff edits against the Java server's own `StaffEdit`, `LiveEdits` and `StoredEdits`:
//! tests/vectors/StaffEditVectors.java ran each script (staff_edit_scripts.py's) over a world of players, every kind
//! of edit read from its JSON, tried on the player's row as a stored character's and made to the player in play, the
//! well-formed beside the ones at a boundary and the ones refused, and wrote each answer, each player's line and
//! outbox and each row left; each line here is made again and compared.

#[path = "support/packet_run.rs"]
mod packet_run;
mod support;

use fastrsc_server::fault::Fault;
use fastrsc_server::login::world_entry;
use fastrsc_server::model::player::CacheValue;
use fastrsc_server::model::{GameWorld, PlayerId};
use fastrsc_server::persist::character_row::{CharacterRow, Slot};
use fastrsc_server::player::packets::{self, Cx};
use fastrsc_server::player::wield_staff::Wield;
use fastrsc_server::player::{items, lab_character, xp};
use fastrsc_server::social::staff_order::CharacterEdit;
use fastrsc_server::staff::staff_edit::{self, StaffEdit};
use fastrsc_server::staff::stored_edits::{self, StoredEdits};
use fastrsc_server::staff::{Capability, StaffRules, live_edits};
use packet_run::Run;
use support::Out;

fn hex(s: &str) -> String {
    if s.is_empty() { "-".to_string() } else { s.bytes().map(|b| format!("{b:02x}")).collect() }
}

/// The world's seams as the generator's world has them: content's check of the worn items a line naming its player.
struct Seams(Out);

impl world_entry::Seams for Seams {
    fn check_equipment(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        self.0.borrow_mut().push(format!("check equipment p{}", world.player(p).index));
        Ok(())
    }
}

impl packets::Seams for Seams {
    fn as_entry(&mut self) -> &mut dyn world_entry::Seams {
        self
    }
}

/// The edit `text` names, its JSON written again; none, with the refusal written, for none.
fn read(op: &str, text: &str, out: &Out) -> Option<StaffEdit> {
    let text = packet_run::unhex(if text == "-" { "" } else { text });
    match lab_character::edit(&text) {
        Ok(e) => {
            out.borrow_mut().push(format!("{op} json {} items={}", hex(&e.json()), e.items()));
            Some(e)
        }
        Err(bad) if staff_edit::is_illegal_argument(&bad) => {
            let message = bad.message.as_deref().map_or("~".to_string(), hex);
            out.borrow_mut().push(format!("{op} bad {} {message}", bad.exception));
            None
        }
        Err(bad) => {
            out.borrow_mut().push(format!("{op} threw {}", bad.exception));
            None
        }
    }
}

fn slots(b: &mut String, l: &[Slot]) {
    for s in l {
        b.push_str(&format!(
            "{}:{}*{}{}{}.",
            s.slot,
            s.id,
            s.amount,
            if s.noted { "n" } else { "" },
            if s.wielded { "w" } else { "" }
        ));
    }
}

/// What an edit can change of a row.
fn shown(r: &CharacterRow) -> String {
    let mut b = format!("at={},{} fat={} qp={} lv=", r.x, r.y, r.fatigue, r.quest_points);
    for i in 0..r.level.len() {
        b.push_str(&format!("{}/{}/{},", r.level[i], r.max_level[i], r.xp[i]));
    }
    b.push_str(" inv=");
    slots(&mut b, &r.inventory);
    b.push_str(" eq=");
    slots(&mut b, &r.equipment);
    b.push_str(" bank=");
    slots(&mut b, &r.bank);
    b.push_str(" cache=");
    for (k, v) in &r.cache {
        let (class, text) = match v {
            CacheValue::Int(n) => ('I', n.to_string()),
            CacheValue::Str(s) => ('S', s.clone()),
            CacheValue::Bool(v) => ('B', v.to_string()),
            CacheValue::Long(n) => ('L', n.to_string()),
            other => panic!("no script caches {other:?}"),
        };
        b.push_str(&format!("{}={class}{},", hex(&k.0), hex(&text)));
    }
    b.push_str(" quests=");
    for (k, v) in &r.quests {
        b.push_str(&format!("{k}={v},"));
    }
    b
}

fn edit(run: &mut Run, out: &Out, a: &[&str]) {
    let Some(e) = read("edit", a[4], out) else { return };
    let p = run.p(a[1]);
    let player = run.world.player(p);
    let order = CharacterEdit {
        request_id: "request".to_string(),
        attempt: 1,
        world: 1,
        epoch: 0,
        character_id: player.database_id(),
        username: player.username.clone(),
        issuer_name: "Staff".to_string(),
        issuer_group: a[2].parse().expect("a group"),
        own: a[3] == "1",
        edit: e,
    };
    let mut seams = Seams(out.clone());
    let mut cx = Cx { packets: &run.packets, seams: &mut seams };
    let line = match live_edits::apply(&mut run.world, p, &order, &mut cx) {
        Ok(Err(refused)) => format!("edit refused {}", hex(&refused)),
        Ok(Ok(m)) => format!("edit made {} {} {}", hex(&m.before), hex(&m.after), hex(&m.line)),
        Err(bug) => format!("edit threw {}", bug.exception),
    };
    out.borrow_mut().push(line);
    run.dump(out);
}

fn stored(run: &mut Run, out: &Out, a: &[&str]) {
    let Some(e) = read("stored", a[2], out) else { return };
    let world = &run.world;
    let uncapped = xp::uncapped(&world.config);
    let rules = StoredEdits::stored(
        &world.image.definitions,
        items::max_bank_size(&world.config),
        world.config.game.restrict_item_id,
        world.config.game.player_level_limit,
        uncapped,
        stored_edits::experience_cap(&world.config, uncapped),
        world.config.game.want_fatigue,
        !world.config.custom.want_openpk_points,
        &world.skills.names,
        Wield::of(world),
    );
    let say = |line: String| out.borrow_mut().push(line);
    match rules.apply(&live_edits::row(world.player(run.p(a[1]))), &e) {
        Ok(Err(refused)) => say(format!("stored refused {}", hex(&refused))),
        Ok(Ok(r)) => {
            say(format!("stored made {} {} {}", hex(&r.before), hex(&r.after), hex(&r.line)));
            say(format!("row {}", shown(&r.next)));
        }
        Err(bug) => say(format!("stored threw {}", bug.exception)),
    }
}

fn replay(name: &str, script: &str, expected: &str) {
    packet_run::replay_with(name, script, expected, &mut |run, out, a| match a[0] {
        "edit" => {
            edit(run, out, a);
            true
        }
        "stored" => {
            stored(run, out, a);
            true
        }
        "staffrules" => {
            let min: Vec<(Capability, i32)> = a[1..]
                .iter()
                .map(|kv| kv.split_once('=').expect("capability=group"))
                .map(|(k, v)| (Capability::of_key(k).expect("a capability"), v.parse().expect("a group")))
                .collect();
            run.world.staff_rules = StaffRules::with(&min).expect("the staff rules");
            true
        }
        "banking" => {
            let p = run.p(a[1]);
            run.world.player_mut(p).accessing_bank = a[2] == "1";
            true
        }
        _ => false,
    });
}

#[test]
fn staff_edits_on_an_authentic_world_are_the_java_servers() {
    replay(
        "staff-edits-uranium",
        include_str!("vectors/staff-edits-uranium.script"),
        include_str!("vectors/staff-edits-uranium.txt"),
    );
}

#[test]
fn staff_edits_on_a_custom_world_are_the_java_servers() {
    replay(
        "staff-edits-cabbage",
        include_str!("vectors/staff-edits-cabbage.script"),
        include_str!("vectors/staff-edits-cabbage.txt"),
    );
}
