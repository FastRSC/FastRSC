//! `PublicIds.java`: the public map's ids for players, one per login shared by every public viewer, so a world's
//! public frame is encoded once. An id is a block's number and a place in the block: the block's first number drawn at
//! random, the place a secret permutation of how many ids the block gave out before. Ids are from 1 below 2^51.

const PLACE_HALF: u32 = 10;
const PLACE_BITS: u32 = 2 * PLACE_HALF;

#[derive(Debug)]
pub struct PublicIds {
    round_keys: [i64; 4],
    block: i64,
    given: i64,
}

impl PublicIds {
    /// Ids from `round_keys` and a first block in 1 below 2^30: Java draws both from a `SecureRandom`
    /// ([`PublicIds::drawn`]).
    pub fn new(round_keys: [i64; 4], block: i64) -> PublicIds {
        assert!((1..1 << 30).contains(&block), "the block {block}");
        PublicIds { round_keys, block, given: 0 }
    }

    /// Ids drawn from `entropy`, a source of uniform 64-bit words (the host's secure random).
    pub fn drawn(entropy: &mut dyn FnMut() -> u64) -> PublicIds {
        let round_keys = [entropy() as i64, entropy() as i64, entropy() as i64, entropy() as i64];
        let block = 1 + (entropy() % ((1 << 30) - 1)) as i64;
        PublicIds::new(round_keys, block)
    }

    /// An id never given out before.
    #[allow(clippy::should_implement_trait)] // never ends: no iterator
    pub fn next(&mut self) -> i64 {
        if self.given == 1 << PLACE_BITS {
            self.block += 1;
            self.given = 0;
        }
        let place = self.permute(self.given);
        self.given += 1;
        self.block << PLACE_BITS | place
    }

    /// A four-round Feistel permutation of the [`PLACE_BITS`]-bit numbers.
    fn permute(&self, x: i64) -> i64 {
        let mask = (1i64 << PLACE_HALF) - 1;
        let mut l = ((x as u64) >> PLACE_HALF) as i64 & mask;
        let mut r = x & mask;
        for k in self.round_keys {
            let t = l ^ (mix(r ^ k) & mask);
            l = r;
            r = t;
        }
        l << PLACE_HALF | r
    }
}

fn mix(z: i64) -> i64 {
    let mut z = z as u64;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    (z ^ (z >> 31)) as i64
}
