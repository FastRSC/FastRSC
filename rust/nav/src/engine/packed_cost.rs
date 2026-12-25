//! `PackedCost`: a route's weight and time in one long: the weight in the high half, so comparing two compares weight
//! first.

/// No route. Far above any sum of real costs, so adding one to it stays above them too.
pub const INF: i64 = 1 << 61;

/// Both in [0, 2^31).
pub fn pack(weight: i32, time: i32) -> i64 {
    ((weight as i64) << 32) | (time as i64 & 0xFFFF_FFFF)
}

pub fn weight_of(packed: i64) -> i32 {
    ((packed as u64) >> 32) as i32
}
