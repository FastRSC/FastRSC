//! `orsc.util.FastMath`: the client's fixed-point sine and cosine tables, sines first and cosines after, in 1/32768ths.

use std::sync::LazyLock;

/// `FastMath.trigTable256`: 256 steps to the turn.
pub static TRIG_TABLE_256: LazyLock<Vec<i32>> = LazyLock::new(|| {
    let mut t = vec![0; 512];
    for i in 0..256 {
        t[i] = (32768.0 * (0.02454369 * i as f64).sin()) as i32;
        t[256 + i] = (32768.0 * (i as f64 * 0.02454369).cos()) as i32;
    }
    t
});

/// `FastMath.trigTable1024`: 1024 steps to the turn.
pub static TRIG_TABLE_1024: LazyLock<Vec<i32>> = LazyLock::new(|| {
    let mut t = vec![0; 2048];
    for i in 0..1024 {
        t[i] = ((i as f64 * 0.00613592315).sin() * 32768.0) as i32;
        t[i + 1024] = ((i as f64 * 0.00613592315).cos() * 32768.0) as i32;
    }
    t
});

/// Java's `>>>` on an `int`.
#[inline]
pub fn ushr(a: i32, b: i32) -> i32 {
    ((a as u32) >> (b & 31)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tables as the JDK's `Math.sin` and `Math.cos` make them: their sums weighted by place and a few entries, taken from Java.
    #[test]
    fn tables_are_the_jdks() {
        let weighted = |t: &[i32]| t.iter().zip(1i64..).map(|(&v, i)| i * i64::from(v)).sum::<i64>();
        assert_eq!((TRIG_TABLE_256[1], TRIG_TABLE_256[256 + 64], TRIG_TABLE_1024[1023]), (804, 0, -201));
        assert_eq!((weighted(&TRIG_TABLE_256), weighted(&TRIG_TABLE_1024)), (JAVA_SUM_256, JAVA_SUM_1024));
    }

    const JAVA_SUM_256: i64 = -345_952_063;
    const JAVA_SUM_1024: i64 = -5_485_164_544;
}
