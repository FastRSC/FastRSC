//! `java.util.Random` as a subclass that overrides only `next(int)` behaves.

/// A source of `next(bits)` with the methods `java.util.Random` derives from it, each drawing as many
/// times as the JDK's.
pub trait Random {
    /// `Random.next(int)`: the next `bits` bits, 1 to 32, as the low bits of a signed int.
    fn next(&mut self, bits: u32) -> i32;

    fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    /// `Random.nextInt(int)`: a power of two takes the high bits of one draw, any other bound draws
    /// again while the candidate falls in the incomplete top interval.
    fn next_int_bound(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        let mut r = self.next(31);
        let m = bound - 1;
        if bound & m == 0 {
            return ((bound as i64 * r as i64) >> 31) as i32;
        }
        let mut u = r;
        loop {
            r = u % bound;
            if u.wrapping_sub(r).wrapping_add(m) >= 0 {
                return r;
            }
            u = self.next(31);
        }
    }

    /// `Random.nextInt(int, int)`, which is `RandomSupport.boundedNextInt` over `nextInt()`: it masks
    /// the low bits for a power-of-two span, where `nextInt(int)` takes the high ones.
    fn next_int_range(&mut self, origin: i32, bound: i32) -> i32 {
        assert!(origin < bound, "bound must be greater than origin");
        let mut r = self.next_int();
        let n = bound.wrapping_sub(origin);
        let m = n.wrapping_sub(1);
        if n & m == 0 {
            return (r & m).wrapping_add(origin);
        }
        if n > 0 {
            let mut u = ((r as u32) >> 1) as i32;
            loop {
                r = u % n;
                if u.wrapping_add(m).wrapping_sub(r) >= 0 {
                    return r.wrapping_add(origin);
                }
                u = ((self.next_int() as u32) >> 1) as i32;
            }
        }
        while r < origin || r >= bound {
            r = self.next_int();
        }
        r
    }

    fn next_long(&mut self) -> i64 {
        let high = (self.next(32) as i64) << 32;
        high.wrapping_add(self.next(32) as i64)
    }

    fn next_boolean(&mut self) -> bool {
        self.next(1) != 0
    }

    fn next_double(&mut self) -> f64 {
        let high = (self.next(26) as i64) << 27;
        (high + self.next(27) as i64) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    fn next_float(&mut self) -> f32 {
        self.next(24) as f32 / (1 << 24) as f32
    }

    /// `Random.nextBytes`: one `nextInt()` for every four bytes, low byte first.
    fn next_bytes(&mut self, bytes: &mut [u8]) {
        for chunk in bytes.chunks_mut(4) {
            let mut rnd = self.next_int();
            for b in chunk {
                *b = rnd as u8;
                rnd >>= 8;
            }
        }
    }
}

impl<R: Random + ?Sized> Random for &mut R {
    fn next(&mut self, bits: u32) -> i32 {
        (**self).next(bits)
    }
}

/// `java.util.Random`'s own generator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lcg {
    seed: i64,
}

const MULTIPLIER: i64 = 0x5DEECE66D;
const MASK: i64 = (1 << 48) - 1;

impl Lcg {
    /// `new Random(seed)`: the seed is scrambled with the multiplier.
    pub fn new(seed: i64) -> Lcg {
        Lcg { seed: (seed ^ MULTIPLIER) & MASK }
    }
}

impl Random for Lcg {
    fn next(&mut self, bits: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(MULTIPLIER).wrapping_add(0xB) & MASK;
        (self.seed >> (48 - bits)) as i32
    }
}

/// `Collections.shuffle(list, rnd)`: from the last index down, each element swapped with one at
/// `nextInt(i)`. A list of fewer than two draws nothing.
pub fn shuffle<T, R: Random + ?Sized>(list: &mut [T], rnd: &mut R) {
    for i in (2..=list.len()).rev() {
        let bound = i32::try_from(i).expect("a list longer than a Java list");
        let j = rnd.next_int_bound(bound) as usize;
        list.swap(i - 1, j);
    }
}

/// `SplittableRandom`'s golden gamma.
const GOLDEN_GAMMA: i64 = 0x9e37_79b9_7f4a_7c15_u64 as i64;

/// `java.util.SplittableRandom`: its seed stepped by its gamma, each value a mix of the seed; `nextInt(bound)` and
/// `nextInt(origin, bound)` as `RandomSupport.boundedNextInt` draws them over `nextInt()`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplittableRandom {
    seed: i64,
    gamma: i64,
}

/// `SplittableRandom.defaultGen`, seeded as `RandomSupport.initialSeed` seeds it without `java.util.secureRandomSeed`.
static DEFAULT_GEN: std::sync::LazyLock<std::sync::atomic::AtomicI64> = std::sync::LazyLock::new(|| {
    let millis = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let nanos = NANO_ORIGIN.elapsed().as_nanos() as i64;
    std::sync::atomic::AtomicI64::new(mix64(millis) ^ mix64(nanos))
});

/// `System.nanoTime`'s stand-in: its origin is arbitrary, as the JDK's is.
static NANO_ORIGIN: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);

/// `SplittableRandom.mix64`, also `RandomSupport.mixStafford13`.
fn mix64(z: i64) -> i64 {
    let z = z as u64;
    let z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (z ^ (z >> 31)) as i64
}

fn mix32(z: i64) -> i32 {
    let z = z as u64;
    let z = (z ^ (z >> 33)).wrapping_mul(0x62a9_d9ed_7997_05f5);
    ((z ^ (z >> 28)).wrapping_mul(0xcb24_d0a5_c88c_35b3) >> 32) as i32
}

fn mix_gamma(z: i64) -> i64 {
    let z = z as u64;
    let z = (z ^ (z >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
    let z = (z ^ (z >> 33)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    let z = (z ^ (z >> 33)) | 1;
    let n = (z ^ (z >> 1)).count_ones();
    (if n < 24 { z ^ 0xaaaa_aaaa_aaaa_aaaa } else { z }) as i64
}

impl SplittableRandom {
    /// `new SplittableRandom(seed)`.
    pub fn new(seed: i64) -> SplittableRandom {
        SplittableRandom { seed, gamma: GOLDEN_GAMMA }
    }

    /// `new SplittableRandom()`: a split of the process's default generator.
    pub fn new_default() -> SplittableRandom {
        let s = DEFAULT_GEN.fetch_add(GOLDEN_GAMMA.wrapping_mul(2), std::sync::atomic::Ordering::SeqCst);
        SplittableRandom { seed: mix64(s), gamma: mix_gamma(s.wrapping_add(GOLDEN_GAMMA)) }
    }

    fn next_seed(&mut self) -> i64 {
        self.seed = self.seed.wrapping_add(self.gamma);
        self.seed
    }

    pub fn next_int(&mut self) -> i32 {
        mix32(self.next_seed())
    }

    pub fn next_long(&mut self) -> i64 {
        mix64(self.next_seed())
    }

    /// `nextInt(bound)`: `RandomSupport.boundedNextInt(rng, bound)`.
    pub fn next_int_bound(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        let m = bound - 1;
        let mut r = self.next_int();
        if bound & m == 0 {
            return r & m;
        }
        let mut u = ((r as u32) >> 1) as i32;
        loop {
            r = u % bound;
            if u.wrapping_add(m).wrapping_sub(r) >= 0 {
                return r;
            }
            u = ((self.next_int() as u32) >> 1) as i32;
        }
    }

    /// `nextInt(origin, bound)`: `RandomSupport.boundedNextInt(rng, origin, bound)`.
    pub fn next_int_range(&mut self, origin: i32, bound: i32) -> i32 {
        assert!(origin < bound, "bound must be greater than origin");
        let mut r = self.next_int();
        let n = bound.wrapping_sub(origin);
        let m = n.wrapping_sub(1);
        if n & m == 0 {
            return (r & m).wrapping_add(origin);
        }
        if n > 0 {
            let mut u = ((r as u32) >> 1) as i32;
            loop {
                r = u % n;
                if u.wrapping_add(m).wrapping_sub(r) >= 0 {
                    return r.wrapping_add(origin);
                }
                u = ((self.next_int() as u32) >> 1) as i32;
            }
        }
        while r < origin || r >= bound {
            r = self.next_int();
        }
        r
    }

    /// `nextLong(origin, bound)`: `RandomSupport.boundedNextLong(rng, origin, bound)`.
    pub fn next_long_range(&mut self, origin: i64, bound: i64) -> i64 {
        assert!(origin < bound, "bound must be greater than origin");
        let mut r = self.next_long();
        let n = bound.wrapping_sub(origin);
        let m = n.wrapping_sub(1);
        if n & m == 0 {
            return (r & m).wrapping_add(origin);
        }
        if n > 0 {
            let mut u = ((r as u64) >> 1) as i64;
            loop {
                r = u % n;
                if u.wrapping_add(m).wrapping_sub(r) >= 0 {
                    return r.wrapping_add(origin);
                }
                u = ((self.next_long() as u64) >> 1) as i64;
            }
        }
        while r < origin || r >= bound {
            r = self.next_long();
        }
        r
    }

    /// `nextDouble()`: the top 53 bits of a long.
    pub fn next_double(&mut self) -> f64 {
        ((self.next_long() as u64) >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// `nextBoolean()`: the sign of an int.
    pub fn next_boolean(&mut self) -> bool {
        self.next_int() < 0
    }
}
