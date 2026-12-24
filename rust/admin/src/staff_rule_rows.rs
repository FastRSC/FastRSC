//! `fastrsc.backbone.admin.StaffRuleRows`: the deployment's staff rules: `StaffRules.DEFAULT` with each `staff_rules`
//! row's least group in its capability's place (V7__staff_reads.sql). The admin module reads them at every staff read
//! and each world at its boot, so both hold the same rules. A row naming a capability this build does not have is
//! refused, as a group off the staff chain is.

use crate::accounts::{self, Error};
use fastrsc_backbone::database::Database;
use fastrsc_backbone::sql::{Conn, P, get};
use fastrsc_server::staff::staff_rules::{Capability, StaffRules};

pub fn read(db: &Database) -> Result<StaffRules, Error> {
    accounts::snapshot(db, read_in)
}

/// `read(Connection)`: inside `c`'s transaction.
pub fn read_in(c: &mut Conn) -> Result<StaffRules, Error> {
    let mut min: Vec<(Capability, i32)> = Vec::new();
    for rs in c.query("SELECT capability, min_group FROM staff_rules", &[])? {
        min.push((Capability::of_key(&get::string(&rs, 1)?)?, get::int(&rs, 2)?));
    }
    // An EnumMap's order: each capability's group checked in the enum's.
    min.sort_by_key(|(c, _)| c.ordinal());
    Ok(StaffRules::with(&min)?)
}

/// `c`'s least group set to `group` for every reader, the admin module at once and each world at its boot.
pub fn set(db: &Database, c: Capability, group: i32) -> Result<(), Error> {
    StaffRules::with(&[(c, group)])?;
    accounts::tx(db, |x| {
        x.update(
            "INSERT INTO staff_rules (capability, min_group) VALUES (?, ?) ON CONFLICT (capability) DO UPDATE SET min_group = excluded.min_group",
            &[P::str(c.key()), P::Int(group)],
        )?;
        Ok(())
    })
}
