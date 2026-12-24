//! Bytes a view generator encoded for an entity, by the entity's index, kept for every later viewer while the
//! world's `view_epoch` stands: what they encode reads only state no viewer's update changes. Game thread.

use super::outbox::Outbox;

#[derive(Default)]
pub struct Encoded {
    bytes: Vec<Vec<u8>>,
    /// The epoch each entry was kept at, plus one; 0 for none.
    stamp: Vec<i32>,
}

impl Encoded {
    pub fn new() -> Encoded {
        Encoded::default()
    }

    /// Writes entry `i` into `o` when it was kept at `epoch`; whether it was.
    pub fn write_to(&self, o: &mut Outbox, i: i32, epoch: i32) -> bool {
        let i = i as usize;
        if i >= self.stamp.len() || self.stamp[i] != epoch.wrapping_add(1) {
            return false;
        }
        o.write(&self.bytes[i]);
        true
    }

    /// Keeps what `o` holds from `from` on as entry `i` at `epoch`.
    pub fn keep(&mut self, o: &Outbox, from: usize, i: i32, epoch: i32) {
        let i = i as usize;
        if i >= self.stamp.len() {
            let n = (self.stamp.len() * 2).max(i + 1).max(64);
            self.bytes.resize_with(n, Vec::new);
            self.stamp.resize(n, 0);
        }
        let b = &mut self.bytes[i];
        b.clear();
        b.extend_from_slice(o.written(from));
        self.stamp[i] = epoch.wrapping_add(1);
    }
}
