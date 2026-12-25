//! `DropTable` (content/DropTable.java): a table content builds, of weighted items, nothing, or other tables.

use crate::api::content::drop_table::DropTable;
use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::api::util::rsc::data_conversions::draw_stream;
use crate::eng::objects::item_made;
use crate::eng::{engine, handles};
use crate::fault::{Fault, Result};
use crate::lang::List;
use fastrsc_server::npc::npc_death;
use fastrsc_world::drops::{DropTable as Engine, Kind};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// `DropTable.Drop` (DropTable.java:325-358).
#[derive(Clone, Copy)]
enum Drop {
    Item { id: i32, amount: i32, weight: i32, noted: bool },
    Table { table: DropTable, weight: i32 },
}

struct Table {
    drops: RefCell<Vec<Drop>>,
    total_weight: Cell<i32>,
}

fn table(cx: &Cx, this: DropTable) -> Result<Rc<Table>> {
    cx.content().heap.get::<Table>(this.0)
}

/// DropTable.java:35-37.
pub fn drop_table_new(cx: &Cx) -> Result<DropTable> {
    Ok(cx.content().heap.alloc(Table { drops: RefCell::default(), total_weight: Cell::new(0) }))
}

fn push(cx: &Cx, this: DropTable, drop: Drop, weight: i32) -> Result<()> {
    let t = table(cx, this)?;
    if matches!(drop, Drop::Table { .. }) {
        crate::regions::escaped();
    }
    t.drops.borrow_mut().push(drop);
    t.total_weight.set(t.total_weight.get().wrapping_add(weight));
    Ok(())
}

/// DropTable.java:111-113.
pub fn drop_table_add_item_drop_i32_i32_i32(
    cx: &Cx,
    this: DropTable,
    item_id: i32,
    amount: i32,
    weight: i32,
) -> Result<()> {
    drop_table_add_item_drop(cx, this, item_id, amount, weight, false)
}

/// DropTable.java:115-118.
pub fn drop_table_add_item_drop(
    cx: &Cx,
    this: DropTable,
    item_id: i32,
    amount: i32,
    weight: i32,
    noted: bool,
) -> Result<()> {
    push(cx, this, Drop::Item { id: item_id, amount, weight, noted }, weight)
}

/// DropTable.java:120-123: the table may be null, which only a roll that reaches it finds.
pub fn drop_table_add_table_drop(cx: &Cx, this: DropTable, table: Option<DropTable>, weight: i32) -> Result<()> {
    let table = table.unwrap_or(DropTable(crate::handle::Handle::UNSET));
    push(cx, this, Drop::Table { table, weight }, weight)
}

/// `this` and every table it reaches as the engine's tables, `this` first: a table reached twice is one table.
fn arena(cx: &Cx, this: DropTable) -> Result<Vec<Engine>> {
    let mut order = vec![this];
    let mut out = Vec::new();
    let mut at = 0;
    while at < order.len() {
        let t = table(cx, order[at])?;
        let mut e = Engine::new("", "", false, t.total_weight.get());
        for drop in t.drops.borrow().iter() {
            e.add_drop(match *drop {
                Drop::Item { id, amount, weight, noted } => {
                    fastrsc_world::drops::Drop { kind: Kind::Item, id, amount, weight, noted, table: None }
                }
                Drop::Table { table, weight } => {
                    let id = if table.0 == crate::handle::Handle::UNSET {
                        None
                    } else {
                        Some(order.iter().position(|o| *o == table).unwrap_or_else(|| {
                            order.push(table);
                            order.len() - 1
                        }))
                    };
                    fastrsc_world::drops::Drop { kind: Kind::Table, id: -1, amount: 0, weight, noted: false, table: id }
                }
            });
        }
        out.push(e);
        at += 1;
    }
    Ok(out)
}

/// DropTable.java:139-210, the engine's roll of an NPC's table ([`npc_death::roll_table`]), on the stream content
/// draws on.
pub fn drop_table_roll_item(
    cx: &Cx,
    this: DropTable,
    ring_of_wealth: bool,
    owner: Option<Player>,
) -> Result<List<Item>> {
    let rng = draw_stream(cx)?;
    let tables = arena(cx, this)?;
    let Some(owner) = owner else {
        // The draw comes before the first entry asks the owner's world anything.
        let t = table(cx, this)?;
        crate::eng::api::util::rsc::data_conversions::random(cx, 0, t.total_weight.get().wrapping_sub(1))?;
        return if t.drops.borrow().is_empty() { Ok(List::from_vec(Vec::new())) } else { Err(Fault::null()) };
    };
    let owner = handles::player_id(owner)?;
    let items = engine(cx, |w| npc_death::roll_table(w, &tables, 0, owner, rng, ring_of_wealth))?;
    Ok(List::from_vec(items.into_iter().map(|i| item_made(cx, i.id, i.amount, i.noted)).collect()))
}
