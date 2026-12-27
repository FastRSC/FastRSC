//! The map's eight directions.

/// Each step bit's offset: bit `(dy + 1) * 3 + dx + 1`, less one past the centre.
pub const DX: [i32; 8] = [-1, 0, 1, -1, 1, -1, 0, 1];
pub const DY: [i32; 8] = [-1, -1, -1, 0, 0, 1, 1, 1];
