//! A player's ignore list.

use fastrsc_java::string as jstr;
use fastrsc_prelogin::usernames::hash_to_username;
use std::cell::RefCell;
use std::collections::HashMap;

/// `Social.ignoreList`: the hashes in the order added, a name twice when ignored twice; whether it holds a hash is
/// answered from a sorted copy made once a change, as every chat line a player is shown asks it. Game thread.
#[derive(Clone, Debug, Default)]
pub struct Ignores {
    list: Vec<i64>,
    /// The hashes sorted; none since a change.
    sorted: RefCell<Option<Vec<i64>>>,
    /// Each listed hash's name as the list sends it, and its former name's, by the former name's hash it was made
    /// for ([`Ignores::names`]): at most the list's own entries and as many again.
    names: RefCell<HashMap<i64, Named>>,
}

/// A listed hash's names as an ignore list sends them.
#[derive(Clone, Debug)]
struct Named {
    former_hash: i64,
    name: String,
    /// The former name, "" where it equals the name.
    former: String,
}

impl Ignores {
    pub fn new() -> Ignores {
        Ignores { list: Vec::new(), sorted: RefCell::new(Some(Vec::new())), names: RefCell::default() }
    }

    /// Whether `hash` is ignored.
    pub fn contains(&self, hash: i64) -> bool {
        let mut sorted = self.sorted.borrow_mut();
        let s = sorted.get_or_insert_with(|| {
            let mut s = self.list.clone();
            s.sort_unstable();
            s
        });
        s.binary_search(&hash).is_ok()
    }

    pub fn get(&self, index: usize) -> i64 {
        self.list[index]
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The hashes in the order added.
    pub fn iter(&self) -> std::slice::Iter<'_, i64> {
        self.list.iter()
    }

    pub fn set(&mut self, index: usize, hash: i64) -> i64 {
        *self.sorted.get_mut() = None;
        std::mem::replace(&mut self.list[index], hash)
    }

    pub fn add(&mut self, index: usize, hash: i64) {
        *self.sorted.get_mut() = None;
        self.list.insert(index, hash);
    }

    /// `add(hash)`: at the end.
    pub fn push(&mut self, hash: i64) {
        let end = self.list.len();
        self.add(end, hash);
    }

    pub fn remove(&mut self, index: usize) -> i64 {
        *self.sorted.get_mut() = None;
        self.list.remove(index)
    }

    /// The names and former names of the first `count` hashes as an ignore list sends them: each name from its hash,
    /// its former name from the former name's hash `former_of` gives, "" where it equals the name, none where
    /// `former_of` has none. Each hash's are made once for its former name's hash and kept while it is listed.
    pub fn names(&self, count: usize, former_of: impl Fn(i64) -> Option<i64>) -> Option<(Vec<String>, Vec<String>)> {
        let mut names = self.names.borrow_mut();
        if names.len() > 2 * self.list.len() + 16 {
            let listed: std::collections::HashSet<i64> = self.list.iter().copied().collect();
            names.retain(|hash, _| listed.contains(hash));
        }
        let count = count.min(self.list.len());
        let (mut shown, mut former_shown) = (Vec::with_capacity(count), Vec::with_capacity(count));
        for &hash in &self.list[..count] {
            let former_hash = former_of(hash)?;
            let named = match names.get(&hash) {
                Some(n) if n.former_hash == former_hash => n,
                _ => {
                    let name = hash_to_username(hash);
                    let former = hash_to_username(former_hash);
                    let former = if jstr::equals_ignore_case(&former, &name) { String::new() } else { former };
                    names.insert(hash, Named { former_hash, name, former });
                    &names[&hash]
                }
            };
            shown.push(named.name.clone());
            former_shown.push(named.former.clone());
        }
        Some((shown, former_shown))
    }

    /// `remove(Object)`: the first of the hash; whether one was there.
    pub fn remove_hash(&mut self, hash: i64) -> bool {
        match self.list.iter().position(|&h| h == hash) {
            Some(at) => {
                self.remove(at);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fastrsc_prelogin::usernames::username_to_hash;

    /// The names as each list makes them afresh.
    fn afresh(list: &Ignores, count: usize, formers: &HashMap<i64, i64>) -> (Vec<String>, Vec<String>) {
        let mut out = (Vec::new(), Vec::new());
        for hash in list.iter().take(count) {
            let name = hash_to_username(*hash);
            let former = hash_to_username(formers[hash]);
            out.1.push(if jstr::equals_ignore_case(&former, &name) { String::new() } else { former });
            out.0.push(name);
        }
        out
    }

    /// The kept names are those made afresh across adds, removals, a former name changed and a list cut short, and
    /// they keep to the list's size and as many again.
    #[test]
    fn the_kept_names_are_those_made_afresh() {
        let mut list = Ignores::new();
        let mut formers: HashMap<i64, i64> = HashMap::new();
        for k in 0..300 {
            let hash = username_to_hash(&format!("zq{k}"));
            list.push(hash);
            formers.insert(hash, if k % 3 == 0 { username_to_hash(&format!("ZQ{k}")) } else { 0 });
            if k % 2 == 1 {
                list.remove_hash(username_to_hash(&format!("zq{}", k - 1)));
            }
            if k % 7 == 0 {
                formers.insert(list.get(0), username_to_hash(&format!("r{k}")));
            }
            let count = if k % 5 == 0 { 3 } else { 100 };
            assert_eq!(list.names(count, |h| formers.get(&h).copied()), Some(afresh(&list, count, &formers)), "{k}");
            assert!(list.names.borrow().len() <= 2 * list.len() + 17, "{k}: {} kept", list.names.borrow().len());
        }
        let hash = list.get(0);
        formers.remove(&hash);
        assert_eq!(list.names(100, |h| formers.get(&h).copied()), None, "a listed hash with no former name's hash");
    }
}
