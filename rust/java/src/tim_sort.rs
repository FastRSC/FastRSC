//! `java.util.TimSort`: the stable sort `List.sort`, `Collections.sort` and `Arrays.sort` of objects use with a
//! comparator. Its order is the comparator's where that is a total order, as any stable sort's is; where it is not
//! (a comparison that is not transitive), this gives the order Java gives, comparison for comparison, and fails
//! where Java throws "Comparison method violates its general contract!". A comparison that fails ends the sort with
//! its fault, the slice in whatever order it had reached.

/// Why a sort ended early.
#[derive(Debug, PartialEq, Eq)]
pub enum SortError<E> {
    /// The comparator's own fault.
    Compare(E),
    /// `IllegalArgumentException("Comparison method violates its general contract!")`.
    Contract,
}

/// `IllegalArgumentException`'s message for a comparator that is not a total order.
pub const CONTRACT: &str = "Comparison method violates its general contract!";

const MIN_MERGE: usize = 32;
const MIN_GALLOP: usize = 7;

type Cmp<'a, T, E> = &'a mut dyn FnMut(&T, &T) -> Result<i32, E>;

/// `TimSort.sort(a, 0, a.length, c, null, 0, 0)`.
pub fn sort<T: Clone, E>(a: &mut [T], c: &mut dyn FnMut(&T, &T) -> Result<i32, E>) -> Result<(), SortError<E>> {
    let hi = a.len();
    let mut lo = 0;
    let mut n_remaining = hi;
    if n_remaining < 2 {
        return Ok(());
    }
    if n_remaining < MIN_MERGE {
        let init_run_len = count_run_and_make_ascending(a, lo, hi, c)?;
        return binary_sort(a, lo, hi, lo + init_run_len, c);
    }
    let mut ts = Runs { base: Vec::new(), len: Vec::new(), min_gallop: MIN_GALLOP };
    let min_run = min_run_length(n_remaining);
    loop {
        let mut run_len = count_run_and_make_ascending(a, lo, hi, c)?;
        if run_len < min_run {
            let force = if n_remaining <= min_run { n_remaining } else { min_run };
            binary_sort(a, lo, lo + force, lo + run_len, c)?;
            run_len = force;
        }
        ts.base.push(lo);
        ts.len.push(run_len);
        ts.merge_collapse(a, c)?;
        lo += run_len;
        n_remaining -= run_len;
        if n_remaining == 0 {
            break;
        }
    }
    ts.merge_force_collapse(a, c)
}

fn cmp<T, E>(c: Cmp<'_, T, E>, x: &T, y: &T) -> Result<i32, SortError<E>> {
    c(x, y).map_err(SortError::Compare)
}

/// `System.arraycopy` within one slice: as if through a copy.
fn copy_within<T: Clone>(a: &mut [T], from: usize, to: usize, n: usize) {
    let taken: Vec<T> = a[from..from + n].to_vec();
    a[to..to + n].clone_from_slice(&taken);
}

fn binary_sort<T: Clone, E>(
    a: &mut [T],
    lo: usize,
    hi: usize,
    mut start: usize,
    c: Cmp<'_, T, E>,
) -> Result<(), SortError<E>> {
    if start == lo {
        start += 1;
    }
    while start < hi {
        let pivot = a[start].clone();
        let (mut left, mut right) = (lo, start);
        while left < right {
            let mid = (left + right) >> 1;
            if cmp(c, &pivot, &a[mid])? < 0 {
                right = mid;
            } else {
                left = mid + 1;
            }
        }
        let n = start - left;
        copy_within(a, left, left + 1, n);
        a[left] = pivot;
        start += 1;
    }
    Ok(())
}

fn count_run_and_make_ascending<T, E>(
    a: &mut [T],
    lo: usize,
    hi: usize,
    c: Cmp<'_, T, E>,
) -> Result<usize, SortError<E>> {
    let mut run_hi = lo + 1;
    if run_hi == hi {
        return Ok(1);
    }
    let descending = cmp(c, &a[run_hi], &a[lo])? < 0;
    run_hi += 1;
    if descending {
        while run_hi < hi && cmp(c, &a[run_hi], &a[run_hi - 1])? < 0 {
            run_hi += 1;
        }
        a[lo..run_hi].reverse();
    } else {
        while run_hi < hi && cmp(c, &a[run_hi], &a[run_hi - 1])? >= 0 {
            run_hi += 1;
        }
    }
    Ok(run_hi - lo)
}

fn min_run_length(mut n: usize) -> usize {
    let mut r = 0;
    while n >= MIN_MERGE {
        r |= n & 1;
        n >>= 1;
    }
    n + r
}

/// `gallopLeft(key, a, base, len, hint, c)` over `a[base..base + len]`.
fn gallop_left<T, E>(
    key: &T,
    a: &[T],
    base: usize,
    len: usize,
    hint: usize,
    c: Cmp<'_, T, E>,
) -> Result<usize, SortError<E>> {
    let (mut last_ofs, mut ofs): (isize, isize) = (0, 1);
    let hint_i = hint as isize;
    if cmp(c, key, &a[base + hint])? > 0 {
        let max_ofs = (len - hint) as isize;
        while ofs < max_ofs && cmp(c, key, &a[base + (hint_i + ofs) as usize])? > 0 {
            last_ofs = ofs;
            ofs = (ofs << 1) + 1;
        }
        if ofs > max_ofs {
            ofs = max_ofs;
        }
        last_ofs += hint_i;
        ofs += hint_i;
    } else {
        let max_ofs = hint_i + 1;
        while ofs < max_ofs && cmp(c, key, &a[base + (hint_i - ofs) as usize])? <= 0 {
            last_ofs = ofs;
            ofs = (ofs << 1) + 1;
        }
        if ofs > max_ofs {
            ofs = max_ofs;
        }
        let tmp = last_ofs;
        last_ofs = hint_i - ofs;
        ofs = hint_i - tmp;
    }
    last_ofs += 1;
    while last_ofs < ofs {
        let m = last_ofs + ((ofs - last_ofs) >> 1);
        if cmp(c, key, &a[base + m as usize])? > 0 {
            last_ofs = m + 1;
        } else {
            ofs = m;
        }
    }
    Ok(ofs as usize)
}

/// `gallopRight(key, a, base, len, hint, c)` over `a[base..base + len]`.
fn gallop_right<T, E>(
    key: &T,
    a: &[T],
    base: usize,
    len: usize,
    hint: usize,
    c: Cmp<'_, T, E>,
) -> Result<usize, SortError<E>> {
    let (mut last_ofs, mut ofs): (isize, isize) = (0, 1);
    let hint_i = hint as isize;
    if cmp(c, key, &a[base + hint])? < 0 {
        let max_ofs = hint_i + 1;
        while ofs < max_ofs && cmp(c, key, &a[base + (hint_i - ofs) as usize])? < 0 {
            last_ofs = ofs;
            ofs = (ofs << 1) + 1;
        }
        if ofs > max_ofs {
            ofs = max_ofs;
        }
        let tmp = last_ofs;
        last_ofs = hint_i - ofs;
        ofs = hint_i - tmp;
    } else {
        let max_ofs = (len - hint) as isize;
        while ofs < max_ofs && cmp(c, key, &a[base + (hint_i + ofs) as usize])? >= 0 {
            last_ofs = ofs;
            ofs = (ofs << 1) + 1;
        }
        if ofs > max_ofs {
            ofs = max_ofs;
        }
        last_ofs += hint_i;
        ofs += hint_i;
    }
    last_ofs += 1;
    while last_ofs < ofs {
        let m = last_ofs + ((ofs - last_ofs) >> 1);
        if cmp(c, key, &a[base + m as usize])? < 0 {
            ofs = m;
        } else {
            last_ofs = m + 1;
        }
    }
    Ok(ofs as usize)
}

/// The pending runs and the gallop threshold: a `TimSort` instance.
struct Runs {
    base: Vec<usize>,
    len: Vec<usize>,
    min_gallop: usize,
}

impl Runs {
    fn merge_collapse<T: Clone, E>(&mut self, a: &mut [T], c: Cmp<'_, T, E>) -> Result<(), SortError<E>> {
        while self.len.len() > 1 {
            let mut n = self.len.len() - 2;
            let l = &self.len;
            if (n > 0 && l[n - 1] <= l[n] + l[n + 1]) || (n > 1 && l[n - 2] <= l[n] + l[n - 1]) {
                if l[n - 1] < l[n + 1] {
                    n -= 1;
                }
            } else if l[n] > l[n + 1] {
                break;
            }
            self.merge_at(a, n, c)?;
        }
        Ok(())
    }

    fn merge_force_collapse<T: Clone, E>(&mut self, a: &mut [T], c: Cmp<'_, T, E>) -> Result<(), SortError<E>> {
        while self.len.len() > 1 {
            let mut n = self.len.len() - 2;
            if n > 0 && self.len[n - 1] < self.len[n + 1] {
                n -= 1;
            }
            self.merge_at(a, n, c)?;
        }
        Ok(())
    }

    fn merge_at<T: Clone, E>(&mut self, a: &mut [T], i: usize, c: Cmp<'_, T, E>) -> Result<(), SortError<E>> {
        let (mut base1, mut len1) = (self.base[i], self.len[i]);
        let (base2, mut len2) = (self.base[i + 1], self.len[i + 1]);
        self.len[i] = len1 + len2;
        self.base.remove(i + 1);
        self.len.remove(i + 1);
        let key = a[base2].clone();
        let k = gallop_right(&key, a, base1, len1, 0, c)?;
        base1 += k;
        len1 -= k;
        if len1 == 0 {
            return Ok(());
        }
        let key = a[base1 + len1 - 1].clone();
        len2 = gallop_left(&key, a, base2, len2, len2 - 1, c)?;
        if len2 == 0 {
            return Ok(());
        }
        if len1 <= len2 {
            self.merge_lo(a, base1, len1, base2, len2, c)
        } else {
            self.merge_hi(a, base1, len1, base2, len2, c)
        }
    }

    fn merge_lo<T: Clone, E>(
        &mut self,
        a: &mut [T],
        base1: usize,
        mut len1: usize,
        base2: usize,
        mut len2: usize,
        c: Cmp<'_, T, E>,
    ) -> Result<(), SortError<E>> {
        let tmp: Vec<T> = a[base1..base1 + len1].to_vec();
        let (mut cursor1, mut cursor2, mut dest) = (0usize, base2, base1);
        a[dest] = a[cursor2].clone();
        dest += 1;
        cursor2 += 1;
        len2 -= 1;
        if len2 == 0 {
            a[dest..dest + len1].clone_from_slice(&tmp[cursor1..cursor1 + len1]);
            return Ok(());
        }
        if len1 == 1 {
            copy_within(a, cursor2, dest, len2);
            a[dest + len2] = tmp[cursor1].clone();
            return Ok(());
        }
        let mut min_gallop = self.min_gallop;
        'outer: loop {
            let (mut count1, mut count2) = (0usize, 0usize);
            loop {
                if cmp(c, &a[cursor2], &tmp[cursor1])? < 0 {
                    a[dest] = a[cursor2].clone();
                    dest += 1;
                    cursor2 += 1;
                    count2 += 1;
                    count1 = 0;
                    len2 -= 1;
                    if len2 == 0 {
                        break 'outer;
                    }
                } else {
                    a[dest] = tmp[cursor1].clone();
                    dest += 1;
                    cursor1 += 1;
                    count1 += 1;
                    count2 = 0;
                    len1 -= 1;
                    if len1 == 1 {
                        break 'outer;
                    }
                }
                if (count1 | count2) >= min_gallop {
                    break;
                }
            }
            loop {
                let key = a[cursor2].clone();
                count1 = gallop_right(&key, &tmp, cursor1, len1, 0, c)?;
                if count1 != 0 {
                    a[dest..dest + count1].clone_from_slice(&tmp[cursor1..cursor1 + count1]);
                    dest += count1;
                    cursor1 += count1;
                    len1 -= count1;
                    if len1 <= 1 {
                        break 'outer;
                    }
                }
                a[dest] = a[cursor2].clone();
                dest += 1;
                cursor2 += 1;
                len2 -= 1;
                if len2 == 0 {
                    break 'outer;
                }
                let key = tmp[cursor1].clone();
                count2 = gallop_left(&key, a, cursor2, len2, 0, c)?;
                if count2 != 0 {
                    copy_within(a, cursor2, dest, count2);
                    dest += count2;
                    cursor2 += count2;
                    len2 -= count2;
                    if len2 == 0 {
                        break 'outer;
                    }
                }
                a[dest] = tmp[cursor1].clone();
                dest += 1;
                cursor1 += 1;
                len1 -= 1;
                if len1 == 1 {
                    break 'outer;
                }
                min_gallop = min_gallop.wrapping_sub(1);
                if !(count1 >= MIN_GALLOP || count2 >= MIN_GALLOP) {
                    break;
                }
            }
            if (min_gallop as isize) < 0 {
                min_gallop = 0;
            }
            min_gallop += 2;
        }
        self.min_gallop = if (min_gallop as isize) < 1 { 1 } else { min_gallop };
        if len1 == 1 {
            copy_within(a, cursor2, dest, len2);
            a[dest + len2] = tmp[cursor1].clone();
        } else if len1 == 0 {
            return Err(SortError::Contract);
        } else {
            a[dest..dest + len1].clone_from_slice(&tmp[cursor1..cursor1 + len1]);
        }
        Ok(())
    }

    fn merge_hi<T: Clone, E>(
        &mut self,
        a: &mut [T],
        base1: usize,
        mut len1: usize,
        base2: usize,
        mut len2: usize,
        c: Cmp<'_, T, E>,
    ) -> Result<(), SortError<E>> {
        let tmp: Vec<T> = a[base2..base2 + len2].to_vec();
        // Cursors and dest as signed: Java's run below zero once a side is spent.
        let mut cursor1 = (base1 + len1) as isize - 1;
        let mut cursor2 = len2 as isize - 1;
        let mut dest = (base2 + len2) as isize - 1;
        let at = |i: isize| i as usize;
        a[at(dest)] = a[at(cursor1)].clone();
        dest -= 1;
        cursor1 -= 1;
        len1 -= 1;
        if len1 == 0 {
            let to = at(dest - (len2 as isize - 1));
            a[to..to + len2].clone_from_slice(&tmp[..len2]);
            return Ok(());
        }
        if len2 == 1 {
            dest -= len1 as isize;
            cursor1 -= len1 as isize;
            copy_within(a, at(cursor1 + 1), at(dest + 1), len1);
            a[at(dest)] = tmp[at(cursor2)].clone();
            return Ok(());
        }
        let mut min_gallop = self.min_gallop;
        'outer: loop {
            let (mut count1, mut count2) = (0usize, 0usize);
            loop {
                if cmp(c, &tmp[at(cursor2)], &a[at(cursor1)])? < 0 {
                    a[at(dest)] = a[at(cursor1)].clone();
                    dest -= 1;
                    cursor1 -= 1;
                    count1 += 1;
                    count2 = 0;
                    len1 -= 1;
                    if len1 == 0 {
                        break 'outer;
                    }
                } else {
                    a[at(dest)] = tmp[at(cursor2)].clone();
                    dest -= 1;
                    cursor2 -= 1;
                    count2 += 1;
                    count1 = 0;
                    len2 -= 1;
                    if len2 == 1 {
                        break 'outer;
                    }
                }
                if (count1 | count2) >= min_gallop {
                    break;
                }
            }
            loop {
                let key = tmp[at(cursor2)].clone();
                count1 = len1 - gallop_right(&key, a, base1, len1, len1 - 1, c)?;
                if count1 != 0 {
                    dest -= count1 as isize;
                    cursor1 -= count1 as isize;
                    len1 -= count1;
                    copy_within(a, at(cursor1 + 1), at(dest + 1), count1);
                    if len1 == 0 {
                        break 'outer;
                    }
                }
                a[at(dest)] = tmp[at(cursor2)].clone();
                dest -= 1;
                cursor2 -= 1;
                len2 -= 1;
                if len2 == 1 {
                    break 'outer;
                }
                let key = a[at(cursor1)].clone();
                count2 = len2 - gallop_left(&key, &tmp, 0, len2, len2 - 1, c)?;
                if count2 != 0 {
                    dest -= count2 as isize;
                    cursor2 -= count2 as isize;
                    len2 -= count2;
                    let (from, to) = (at(cursor2 + 1), at(dest + 1));
                    a[to..to + count2].clone_from_slice(&tmp[from..from + count2]);
                    if len2 <= 1 {
                        break 'outer;
                    }
                }
                a[at(dest)] = a[at(cursor1)].clone();
                dest -= 1;
                cursor1 -= 1;
                len1 -= 1;
                if len1 == 0 {
                    break 'outer;
                }
                min_gallop = min_gallop.wrapping_sub(1);
                if !(count1 >= MIN_GALLOP || count2 >= MIN_GALLOP) {
                    break;
                }
            }
            if (min_gallop as isize) < 0 {
                min_gallop = 0;
            }
            min_gallop += 2;
        }
        self.min_gallop = if (min_gallop as isize) < 1 { 1 } else { min_gallop };
        if len2 == 1 {
            dest -= len1 as isize;
            cursor1 -= len1 as isize;
            copy_within(a, at(cursor1 + 1), at(dest + 1), len1);
            a[at(dest)] = tmp[at(cursor2)].clone();
        } else if len2 == 0 {
            return Err(SortError::Contract);
        } else {
            let to = at(dest - (len2 as isize - 1));
            a[to..to + len2].clone_from_slice(&tmp[..len2]);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(mut v: Vec<i32>) -> Vec<i32> {
        sort::<i32, ()>(&mut v, &mut |a, b| Ok(a.cmp(b) as i32)).unwrap();
        v
    }

    #[test]
    fn sorts_as_a_stable_sort_does_for_a_total_order() {
        let mut seed = 12345u64;
        for n in [0usize, 1, 2, 5, 31, 32, 33, 64, 100, 257, 1000, 5000] {
            let v: Vec<i32> = (0..n)
                .map(|_| {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    ((seed >> 33) % 50) as i32
                })
                .collect();
            let mut want = v.clone();
            want.sort();
            assert_eq!(sorted(v), want, "n = {n}");
        }
        // Stability: equal keys keep their order.
        let mut pairs: Vec<(i32, usize)> = (0..2000).map(|i| ((i * 7919 % 13) as i32, i)).collect();
        let mut want = pairs.clone();
        want.sort_by_key(|p| p.0);
        sort::<(i32, usize), ()>(&mut pairs, &mut |a, b| Ok(a.0.cmp(&b.0) as i32)).unwrap();
        assert_eq!(pairs, want);
    }

    #[test]
    fn a_comparator_that_is_no_order_never_panics() {
        let mut v: Vec<i32> = (0..3000).map(|i| (i * 37) % 101).collect();
        let r = sort::<i32, ()>(&mut v, &mut |a, b| Ok(if (a ^ b) & 1 == 0 { -1 } else { 1 }));
        assert!(r.is_ok() || r == Err(SortError::Contract));
    }
}

#[cfg(test)]
mod java_vectors {
    /// Java's `List.sort` of the clockwise comparator `FireCannonEvent` sorts by, which is no total order, over
    /// 200 seeded lists of 5 to 3000 points: each list's order, or CONTRACT where Java threw, one line each. The
    /// lines' FNV-1a 64 and length are those of Java 27's output (`tests/java/TimSortVectors.java` prints them).
    #[test]
    fn sorts_as_java_does_where_the_comparator_is_no_order() {
        let mut seed: i64 = 42;
        let mut out = String::new();
        for s in [5usize, 20, 31, 32, 40, 64, 100, 300, 1000, 3000] {
            for _ in 0..20 {
                let mut l: Vec<[i32; 3]> = Vec::new();
                for i in 0..s {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let u = seed as u64;
                    l.push([((u >> 33) % 17) as i32 - 8, ((u >> 13) % 17) as i32 - 8, i as i32]);
                }
                let r = super::sort::<[i32; 3], ()>(&mut l, &mut |p, q| {
                    let (adx, ady, bdx, bdy) = (p[0], p[1], q[0], q[1]);
                    if adx < 0 && bdx >= 0 {
                        return Ok(-1);
                    }
                    if adx >= 0 && bdx < 0 {
                        return Ok(1);
                    }
                    if adx == 0 && bdx == 0 {
                        return Ok(if ady >= 0 || bdy >= 0 { ady - bdy } else { bdy - ady });
                    }
                    let det = adx * bdy - bdx * ady;
                    if det < 0 {
                        return Ok(-1);
                    }
                    if det > 0 {
                        return Ok(1);
                    }
                    Ok((adx * adx + ady * ady) - (bdx * bdx + bdy * bdy))
                });
                let res = match r {
                    Ok(()) => l.iter().map(|p| format!("{},", p[2])).collect::<String>(),
                    Err(_) => "CONTRACT".to_string(),
                };
                out.push_str(&format!("{s} {res}\n"));
            }
        }
        let mut h: u64 = 0xcbf29ce484222325;
        for b in out.bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
        assert_eq!((h, out.len()), (0xb3c0dbf0e3fd9919, 252972));
    }
}
