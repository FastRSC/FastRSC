//! `java.util.Arrays`, of an `int[]`.

use crate::cx::Cx;
use crate::fault::Result;
use crate::lang::Arr;

/// `Arrays.sort(int[])`: in place, ascending.
pub fn sort(_cx: &Cx, a: Arr<i32>) -> Result<()> {
    let mut sorted = a.to_vec();
    sorted.sort_unstable();
    for (i, v) in sorted.into_iter().enumerate() {
        a.set(i as i32, v)?;
    }
    Ok(())
}

/// `Arrays.binarySearch(int[], int)` (`binarySearch0`): the key's place, or `-(insertion point) - 1`; which of
/// several equal elements is found is the search's own.
pub fn binary_search(_cx: &Cx, a: Arr<i32>, key: i32) -> Result<i32> {
    let a = a.to_vec();
    let (mut low, mut high) = (0i32, a.len() as i32 - 1);
    while low <= high {
        let mid = ((low as u32 + high as u32) >> 1) as i32;
        let v = a[mid as usize];
        if v < key {
            low = mid + 1;
        } else if v > key {
            high = mid - 1;
        } else {
            return Ok(mid);
        }
    }
    Ok(-(low + 1))
}
