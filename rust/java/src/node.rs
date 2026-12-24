//! The nodes of the hash maps and the red-black tree of a bin, which `HashMap.TreeNode` and
//! `ConcurrentHashMap.TreeBin` share method for method.

use std::cmp::Ordering;
use std::ops::{Index, IndexMut};

use crate::hash::JavaHash;

pub(crate) const NIL: u32 = u32::MAX;

pub(crate) const MAXIMUM_CAPACITY: i32 = 1 << 30;
pub(crate) const TREEIFY_THRESHOLD: i32 = 8;
pub(crate) const UNTREEIFY_THRESHOLD: i32 = 6;
pub(crate) const MIN_TREEIFY_CAPACITY: usize = 64;

/// `tableSizeFor`: the power of two at or above `cap`.
pub(crate) fn table_size_for(cap: i32) -> i32 {
    let n = (u32::MAX).wrapping_shr(cap.wrapping_sub(1).leading_zeros()) as i32;
    if n < 0 {
        1
    } else if n >= MAXIMUM_CAPACITY {
        MAXIMUM_CAPACITY
    } else {
        n + 1
    }
}

pub(crate) struct Node<K, V> {
    pub hash: i32,
    pub key: K,
    pub value: V,
    /// The bin's list, which iteration follows in a tree bin as well.
    pub next: u32,
    pub prev: u32,
    pub parent: u32,
    pub left: u32,
    pub right: u32,
    pub red: bool,
    /// Whether this is a `TreeNode`.
    pub tree: bool,
    /// `LinkedHashMap.Entry`'s links.
    pub before: u32,
    pub after: u32,
}

pub(crate) struct Arena<K, V> {
    slots: Vec<Option<Node<K, V>>>,
    free: Vec<u32>,
}

impl<K, V> Index<u32> for Arena<K, V> {
    type Output = Node<K, V>;

    fn index(&self, i: u32) -> &Node<K, V> {
        self.slots[i as usize].as_ref().expect("a link to a freed node")
    }
}

impl<K, V> IndexMut<u32> for Arena<K, V> {
    fn index_mut(&mut self, i: u32) -> &mut Node<K, V> {
        self.slots[i as usize].as_mut().expect("a link to a freed node")
    }
}

impl<K, V> Arena<K, V> {
    pub fn new() -> Arena<K, V> {
        Arena { slots: Vec::new(), free: Vec::new() }
    }

    pub fn alloc(&mut self, hash: i32, key: K, value: V) -> u32 {
        let node = Node {
            hash,
            key,
            value,
            next: NIL,
            prev: NIL,
            parent: NIL,
            left: NIL,
            right: NIL,
            red: false,
            tree: false,
            before: NIL,
            after: NIL,
        };
        match self.free.pop() {
            Some(i) => {
                self.slots[i as usize] = Some(node);
                i
            }
            None => {
                self.slots.push(Some(node));
                u32::try_from(self.slots.len() - 1)
                    .ok()
                    .filter(|&i| i != NIL)
                    .expect("more nodes than a Java map holds")
            }
        }
    }

    pub fn release(&mut self, i: u32) -> Node<K, V> {
        self.free.push(i);
        self.slots[i as usize].take().expect("a node freed twice")
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.free.clear();
    }

    pub fn root(&self, mut r: u32) -> u32 {
        loop {
            let p = self[r].parent;
            if p == NIL {
                return r;
            }
            r = p;
        }
    }

    /// The list from `first` as plain nodes: `untreeify`.
    pub fn untreeify(&mut self, first: u32) {
        let mut q = first;
        while q != NIL {
            let n = &mut self[q];
            n.tree = false;
            n.parent = NIL;
            n.left = NIL;
            n.right = NIL;
            n.prev = NIL;
            n.red = false;
            q = n.next;
        }
    }

    fn rotate_left(&mut self, mut root: u32, p: u32) -> u32 {
        if p == NIL {
            return root;
        }
        let r = self[p].right;
        if r != NIL {
            let rl = self[r].left;
            self[p].right = rl;
            if rl != NIL {
                self[rl].parent = p;
            }
            let pp = self[p].parent;
            self[r].parent = pp;
            if pp == NIL {
                root = r;
                self[r].red = false;
            } else if self[pp].left == p {
                self[pp].left = r;
            } else {
                self[pp].right = r;
            }
            self[r].left = p;
            self[p].parent = r;
        }
        root
    }

    fn rotate_right(&mut self, mut root: u32, p: u32) -> u32 {
        if p == NIL {
            return root;
        }
        let l = self[p].left;
        if l != NIL {
            let lr = self[l].right;
            self[p].left = lr;
            if lr != NIL {
                self[lr].parent = p;
            }
            let pp = self[p].parent;
            self[l].parent = pp;
            if pp == NIL {
                root = l;
                self[l].red = false;
            } else if self[pp].right == p {
                self[pp].right = l;
            } else {
                self[pp].left = l;
            }
            self[l].right = p;
            self[p].parent = l;
        }
        root
    }

    fn red(&self, i: u32) -> bool {
        i != NIL && self[i].red
    }

    pub fn balance_insertion(&mut self, mut root: u32, mut x: u32) -> u32 {
        self[x].red = true;
        loop {
            let mut xp = self[x].parent;
            if xp == NIL {
                self[x].red = false;
                return x;
            }
            if !self[xp].red {
                return root;
            }
            let mut xpp = self[xp].parent;
            if xpp == NIL {
                return root;
            }
            let xppl = self[xpp].left;
            if xp == xppl {
                let xppr = self[xpp].right;
                if self.red(xppr) {
                    self[xppr].red = false;
                    self[xp].red = false;
                    self[xpp].red = true;
                    x = xpp;
                } else {
                    if x == self[xp].right {
                        x = xp;
                        root = self.rotate_left(root, x);
                        xp = self[x].parent;
                        xpp = if xp == NIL { NIL } else { self[xp].parent };
                    }
                    if xp != NIL {
                        self[xp].red = false;
                        if xpp != NIL {
                            self[xpp].red = true;
                            root = self.rotate_right(root, xpp);
                        }
                    }
                }
            } else if self.red(xppl) {
                self[xppl].red = false;
                self[xp].red = false;
                self[xpp].red = true;
                x = xpp;
            } else {
                if x == self[xp].left {
                    x = xp;
                    root = self.rotate_right(root, x);
                    xp = self[x].parent;
                    xpp = if xp == NIL { NIL } else { self[xp].parent };
                }
                if xp != NIL {
                    self[xp].red = false;
                    if xpp != NIL {
                        self[xpp].red = true;
                        root = self.rotate_left(root, xpp);
                    }
                }
            }
        }
    }

    pub fn balance_deletion(&mut self, mut root: u32, mut x: u32) -> u32 {
        loop {
            if x == NIL || x == root {
                return root;
            }
            let mut xp = self[x].parent;
            if xp == NIL {
                self[x].red = false;
                return x;
            }
            if self[x].red {
                self[x].red = false;
                return root;
            }
            let mut xpl = self[xp].left;
            if xpl == x {
                let mut xpr = self[xp].right;
                if self.red(xpr) {
                    self[xpr].red = false;
                    self[xp].red = true;
                    root = self.rotate_left(root, xp);
                    xp = self[x].parent;
                    xpr = if xp == NIL { NIL } else { self[xp].right };
                }
                if xpr == NIL {
                    x = xp;
                } else {
                    let sl = self[xpr].left;
                    let mut sr = self[xpr].right;
                    if !self.red(sr) && !self.red(sl) {
                        self[xpr].red = true;
                        x = xp;
                    } else {
                        if !self.red(sr) {
                            if sl != NIL {
                                self[sl].red = false;
                            }
                            self[xpr].red = true;
                            root = self.rotate_right(root, xpr);
                            xp = self[x].parent;
                            xpr = if xp == NIL { NIL } else { self[xp].right };
                        }
                        if xpr != NIL {
                            self[xpr].red = xp != NIL && self[xp].red;
                            sr = self[xpr].right;
                            if sr != NIL {
                                self[sr].red = false;
                            }
                        }
                        if xp != NIL {
                            self[xp].red = false;
                            root = self.rotate_left(root, xp);
                        }
                        x = root;
                    }
                }
            } else {
                if self.red(xpl) {
                    self[xpl].red = false;
                    self[xp].red = true;
                    root = self.rotate_right(root, xp);
                    xp = self[x].parent;
                    xpl = if xp == NIL { NIL } else { self[xp].left };
                }
                if xpl == NIL {
                    x = xp;
                } else {
                    let mut sl = self[xpl].left;
                    let sr = self[xpl].right;
                    if !self.red(sl) && !self.red(sr) {
                        self[xpl].red = true;
                        x = xp;
                    } else {
                        if !self.red(sl) {
                            if sr != NIL {
                                self[sr].red = false;
                            }
                            self[xpl].red = true;
                            root = self.rotate_left(root, xpl);
                            xp = self[x].parent;
                            xpl = if xp == NIL { NIL } else { self[xp].left };
                        }
                        if xpl != NIL {
                            self[xpl].red = xp != NIL && self[xp].red;
                            sl = self[xpl].left;
                            if sl != NIL {
                                self[sl].red = false;
                            }
                        }
                        if xp != NIL {
                            self[xp].red = false;
                            root = self.rotate_right(root, xp);
                        }
                        x = root;
                    }
                }
            }
        }
    }

    /// The tree part of `removeTreeNode`, after the node has left the bin's list: `p` out of the tree
    /// under `root`, and the new root. `HashMap` blackens a replacement that becomes the root before
    /// rebalancing; `ConcurrentHashMap` does not.
    pub fn unlink_from_tree(&mut self, mut root: u32, p: u32, blacken_root: bool) -> u32 {
        let pl = self[p].left;
        let pr = self[p].right;
        // Assigned in each branch, as `removeTreeNode` assigns it.
        #[allow(clippy::needless_late_init)]
        let replacement;
        if pl != NIL && pr != NIL {
            let mut s = pr;
            loop {
                let sl = self[s].left;
                if sl == NIL {
                    break;
                }
                s = sl;
            }
            let c = self[s].red;
            self[s].red = self[p].red;
            self[p].red = c;
            let sr = self[s].right;
            let pp = self[p].parent;
            if s == pr {
                self[p].parent = s;
                self[s].right = p;
            } else {
                let sp = self[s].parent;
                self[p].parent = sp;
                if sp != NIL {
                    if s == self[sp].left {
                        self[sp].left = p;
                    } else {
                        self[sp].right = p;
                    }
                }
                self[s].right = pr;
                if pr != NIL {
                    self[pr].parent = s;
                }
            }
            self[p].left = NIL;
            self[p].right = sr;
            if sr != NIL {
                self[sr].parent = p;
            }
            self[s].left = pl;
            if pl != NIL {
                self[pl].parent = s;
            }
            self[s].parent = pp;
            if pp == NIL {
                root = s;
            } else if p == self[pp].left {
                self[pp].left = s;
            } else {
                self[pp].right = s;
            }
            replacement = if sr != NIL { sr } else { p };
        } else if pl != NIL {
            replacement = pl;
        } else if pr != NIL {
            replacement = pr;
        } else {
            replacement = p;
        }
        if replacement != p {
            let pp = self[p].parent;
            self[replacement].parent = pp;
            if pp == NIL {
                root = replacement;
                if blacken_root {
                    self[replacement].red = false;
                }
            } else if p == self[pp].left {
                self[pp].left = replacement;
            } else {
                self[pp].right = replacement;
            }
            self[p].left = NIL;
            self[p].right = NIL;
            self[p].parent = NIL;
        }
        let r = if self[p].red { root } else { self.balance_deletion(root, replacement) };
        if replacement == p {
            let pp = self[p].parent;
            self[p].parent = NIL;
            if pp != NIL {
                if p == self[pp].left {
                    self[pp].left = NIL;
                } else if p == self[pp].right {
                    self[pp].right = NIL;
                }
            }
        }
        r
    }
}

impl<K: JavaHash, V> Arena<K, V> {
    /// `TreeNode.find`: by hash, then by the keys' order where they have one, else both subtrees.
    pub fn find(&self, mut p: u32, h: i32, k: &K) -> u32 {
        while p != NIL {
            let n = &self[p];
            let (pl, pr) = (n.left, n.right);
            if n.hash > h {
                p = pl;
            } else if n.hash < h {
                p = pr;
            } else if n.key == *k {
                return p;
            } else if pl == NIL {
                p = pr;
            } else if pr == NIL {
                p = pl;
            } else {
                match k.java_compare(&n.key) {
                    Some(Ordering::Less) => p = pl,
                    Some(Ordering::Greater) => p = pr,
                    _ => {
                        let q = self.find(pr, h, k);
                        if q != NIL {
                            return q;
                        }
                        p = pl;
                    }
                }
            }
        }
        NIL
    }

    /// Whether node `x`, whose key is in no node of the tree, goes to the left of `p`: by hash, then by
    /// the keys' order, and a tie to the left (`JavaHash::java_compare`).
    pub fn goes_left(&self, p: u32, x: u32) -> bool {
        let (pn, xn) = (&self[p], &self[x]);
        if pn.hash != xn.hash {
            return pn.hash > xn.hash;
        }
        xn.key.java_compare(&pn.key) != Some(Ordering::Greater)
    }

    /// The tree of the list from `first`, built node by node in list order, and its root: `treeify`
    /// without its `moveRootToFront`, and `TreeBin`'s constructor.
    pub fn build_tree(&mut self, first: u32) -> u32 {
        let mut root = NIL;
        let mut x = first;
        while x != NIL {
            let next = self[x].next;
            self[x].left = NIL;
            self[x].right = NIL;
            self[x].tree = true;
            if root == NIL {
                self[x].parent = NIL;
                self[x].red = false;
                root = x;
            } else {
                let mut p = root;
                loop {
                    let left = self.goes_left(p, x);
                    let xp = p;
                    p = if left { self[p].left } else { self[p].right };
                    if p == NIL {
                        self[x].parent = xp;
                        if left {
                            self[xp].left = x;
                        } else {
                            self[xp].right = x;
                        }
                        root = self.balance_insertion(root, x);
                        break;
                    }
                }
            }
            x = next;
        }
        root
    }

    /// The leaf position for node `x` under `root`: its parent and whether it is the left child.
    pub fn leaf_for(&self, root: u32, x: u32) -> (u32, bool) {
        let mut p = root;
        loop {
            let left = self.goes_left(p, x);
            let child = if left { self[p].left } else { self[p].right };
            if child == NIL {
                return (p, left);
            }
            p = child;
        }
    }
}
