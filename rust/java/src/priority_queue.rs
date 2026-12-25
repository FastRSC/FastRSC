//! `java.util.PriorityQueue` under a comparator: a binary heap whose ties come out as its sifts leave them.

use std::cmp::Ordering;

/// `java.util.PriorityQueue<E>` with a `Comparator<E>`.
pub struct PriorityQueue<E, C: Fn(&E, &E) -> Ordering> {
    queue: Vec<E>,
    cmp: C,
}

impl<E, C: Fn(&E, &E) -> Ordering> PriorityQueue<E, C> {
    pub fn new(cmp: C) -> PriorityQueue<E, C> {
        PriorityQueue { queue: Vec::new(), cmp }
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// `offer` (and `add`): `siftUpUsingComparator`.
    pub fn add(&mut self, e: E) {
        self.queue.push(e);
        let mut k = self.queue.len() - 1;
        while k > 0 {
            let parent = (k - 1) >> 1;
            if (self.cmp)(&self.queue[k], &self.queue[parent]) != Ordering::Less {
                break;
            }
            self.queue.swap(k, parent);
            k = parent;
        }
    }

    /// `poll`: the head, the last element sifted down from the root in its place.
    pub fn poll(&mut self) -> Option<E> {
        let n = self.queue.len();
        if n == 0 {
            return None;
        }
        let result = self.queue.swap_remove(0);
        let n = n - 1;
        if n > 0 {
            let half = n >> 1;
            let mut k = 0;
            while k < half {
                let mut child = (k << 1) + 1;
                let right = child + 1;
                if right < n && (self.cmp)(&self.queue[child], &self.queue[right]) == Ordering::Greater {
                    child = right;
                }
                if (self.cmp)(&self.queue[k], &self.queue[child]) != Ordering::Greater {
                    break;
                }
                self.queue.swap(k, child);
                k = child;
            }
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The order JDK 27's `PriorityQueue` polls these in, ties included.
    #[test]
    fn ties_come_out_as_the_jdk_leaves_them() {
        let mut q = PriorityQueue::new(|x: &[i32; 2], y: &[i32; 2]| x[0].cmp(&y[0]));
        for it in [[5, 0], [3, 1], [5, 2], [3, 3], [1, 4], [5, 5], [3, 6], [1, 7], [5, 8], [3, 9]] {
            q.add(it);
        }
        let mut out = Vec::new();
        while let Some(x) = q.poll() {
            out.push(x[1]);
            if out.len() == 3 {
                q.add([1, 10]);
                q.add([5, 11]);
            }
        }
        assert_eq!(out, [4, 7, 9, 10, 1, 3, 6, 5, 0, 11, 2, 8]);
    }
}
