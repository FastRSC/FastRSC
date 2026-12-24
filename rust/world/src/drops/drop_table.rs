//! One of upstream's `DropTable`s as `NpcDrops.load` leaves it (content/DropTable.java): its entries in the order
//! they were added, the accessors the KBD's rare table rolls against, and the total weight as the table keeps it.
//! Tables refer to tables, and one table may serve several NPCs, as upstream shares them; here a table is known by
//! its place among its [`super::NpcDrops`]' tables. Read only once loaded.

/// A table of an [`super::NpcDrops`]: two references to one table are equal ids.
pub type TableId = usize;

/// `DropTable.dropType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Nothing,
    Item,
    Table,
}

/// `DropTable.Drop`. An empty drop's id is `ItemId.NOTHING`, -1, and its amount 0; a table drop's id is -1 and its
/// amount 0 (DropTable.java:107, :325-345).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drop {
    pub kind: Kind,
    pub id: i32,
    pub amount: i32,
    pub weight: i32,
    pub noted: bool,
    pub table: Option<TableId>,
}

/// `DropTable.Accessor`: the chance an NPC reaches the table, numerator over denominator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accessor {
    pub npc_id: i32,
    pub numerator: i32,
    pub denominator: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropTable {
    description: String,
    drop_table_id: String,
    rare: bool,
    total_weight: i32,
    drops: Vec<Drop>,
    accessors: Vec<Accessor>,
    sealed: bool,
}

impl DropTable {
    pub fn new(description: &str, drop_table_id: &str, rare: bool, total_weight: i32) -> DropTable {
        DropTable {
            description: description.to_string(),
            drop_table_id: drop_table_id.to_string(),
            rare,
            total_weight,
            drops: Vec::new(),
            accessors: Vec::new(),
            sealed: false,
        }
    }

    pub fn add_drop(&mut self, d: Drop) {
        assert!(!self.sealed, "sealed");
        self.drops.push(d);
    }

    pub(crate) fn add_accessor(&mut self, a: Accessor) {
        assert!(!self.sealed, "sealed");
        self.accessors.push(a);
    }

    pub(crate) fn seal(&mut self) {
        self.sealed = true;
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    /// The id bad-luck mitigation keys on; empty for most tables, and for every clone (DropTable.java:74-75).
    pub fn drop_table_id(&self) -> &str {
        &self.drop_table_id
    }

    pub fn rare(&self) -> bool {
        self.rare
    }

    /// `totalWeight` as the table holds it, the sum of its entries' weights as added.
    pub fn total_weight(&self) -> i32 {
        self.total_weight
    }

    pub fn drops(&self) -> &[Drop] {
        &self.drops
    }

    pub fn accessors(&self) -> &[Accessor] {
        &self.accessors
    }
}

impl std::fmt::Display for DropTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DropTable{{{}, {} drops, total {}}}", self.description, self.drops.len(), self.total_weight)
    }
}
