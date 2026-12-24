//! The digest's scenery category.

use crate::digest::{self, Canon};
use fastrsc_world::spawn::SceneryLoc;

/// The digest's scenery category (record/replay §10.6): the wrapping sum of a term per object registered minus per
/// object unregistered since boot, and the net count.
pub struct SceneryLedger {
    canon: Canon,
    sum: u64,
    count: i64,
    kept: bool,
}

impl Default for SceneryLedger {
    fn default() -> SceneryLedger {
        SceneryLedger { canon: Canon::new(), sum: 0, count: 0, kept: true }
    }
}

impl SceneryLedger {
    /// Keeps nothing from now on: a world without the test capability has no digest to keep it for.
    pub fn off(&mut self) {
        self.kept = false;
    }

    pub fn registered(&mut self, o: &SceneryLoc) {
        if self.kept {
            self.sum = self.sum.wrapping_add(self.term(o));
            self.count += 1;
        }
    }

    pub fn unregistered(&mut self, o: &SceneryLoc) {
        if self.kept {
            self.sum = self.sum.wrapping_sub(self.term(o));
            self.count -= 1;
        }
    }

    /// `XXH64(11, x, y, type, id, direction)`, the object's own location.
    fn term(&mut self, o: &SceneryLoc) -> u64 {
        self.canon.reset();
        self.canon.write_varint(i64::from(o.x));
        self.canon.write_varint(i64::from(o.y));
        self.canon.write_varint(i64::from(o.r#type));
        self.canon.write_varint(i64::from(o.id));
        self.canon.write_varint(i64::from(o.direction));
        self.canon.hash(digest::SCENERY as u64)
    }

    pub fn sum(&self) -> u64 {
        self.sum
    }

    pub fn count(&self) -> i64 {
        self.count
    }
}
