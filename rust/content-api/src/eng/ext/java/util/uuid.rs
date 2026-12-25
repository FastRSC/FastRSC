//! `java.util.UUID`, as the facade makes one: a mob's (`Mob.getUUID`, Mob.java:167, :972-974).

use crate::api::model::entity::mob::Mob;
use crate::cx::Cx;
use crate::eng::handles;
use crate::ext::java::util::uuid::UUID;
use crate::fault::Result;
use crate::handle::HandleType;
use fastrsc_server::model::MobRef;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// `java.util.SplittableRandom`'s golden gamma (SplittableRandom.java).
const GOLDEN_GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

/// The world's UUIDs: `World.uuids`, a `new SplittableRandom(0)` of the world's own, and each mob's, made on first
/// use, one object per mob.
#[derive(Default)]
pub(crate) struct Uuids {
    seed: Cell<u64>,
    of: RefCell<HashMap<MobRef, UUID>>,
}

/// `SplittableRandom.mix64`.
fn mix64(z: u64) -> u64 {
    let z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

impl Uuids {
    /// `SplittableRandom.nextLong`.
    fn next_long(&self) -> u64 {
        let s = self.seed.get().wrapping_add(GOLDEN_GAMMA);
        self.seed.set(s);
        mix64(s)
    }

    /// `World.randomUUID` (World.java:131-140): `UUID.randomUUID`'s distribution (version 4, 122 random bits), from
    /// a generator of the world's own, fixed so that a replay repeats it.
    fn random(&self) -> (u64, u64) {
        let msb = self.next_long();
        let lsb = self.next_long();
        ((msb & !0xf000) | 0x4000, (lsb & 0x3fff_ffff_ffff_ffff) | 0x8000_0000_0000_0000)
    }
}

/// The bits of a UUID the facade made.
pub(crate) struct UuidObj {
    msb: u64,
    lsb: u64,
}

/// `Mob.getUUID` (Mob.java:167, :972-974): one random UUID per mob, made on first use.
pub(crate) fn of_mob(cx: &Cx, mob: Mob) -> Result<UUID> {
    let m = handles::mob_ref(mob)?;
    let uuids = &cx.content().uuids;
    if let Some(u) = uuids.of.borrow().get(&m) {
        return Ok(*u);
    }
    let (msb, lsb) = uuids.random();
    let u: UUID = cx.content().heap.alloc_kept(UuidObj { msb, lsb });
    uuids.of.borrow_mut().insert(m, u);
    Ok(u)
}

/// `UUID.toString`: the 128 bits in hexadecimal, 8-4-4-4-12.
pub fn uuid_to_java_string(cx: &Cx, this: UUID) -> Result<String> {
    let u = cx.content().heap.get::<UuidObj>(this.handle())?;
    let (m, l) = (u.msb, u.lsb);
    Ok(format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        m >> 32,
        (m >> 16) & 0xffff,
        m & 0xffff,
        l >> 48,
        l & 0xffff_ffff_ffff
    ))
}
