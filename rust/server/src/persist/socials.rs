//! A name's friends, ignores and four stored privacy settings as the bus orders the changes to them
//! (`fastrsc.server.persist.Socials`): what a save stores and a login reads, each change made in the bus's order.
//! A deliberate deviation (design §2, D-socials-every-realm).

use super::character_row::{CharacterRow, Friend, Ignore, JavaKey};
use crate::model::player::CacheValue;
use crate::social::notice::SocialChange;
use fastrsc_java::string as jstr;
use std::collections::BTreeMap;

/// The cache key a row keeps the waiting delayed ignores under: `hash:expiry:adds` entries, the expiry wall time in
/// ms (`Friends.DELAYED_IGNORES_KEPT`).
pub const DELAYED_IGNORES_KEPT: &str = "delayed_ignores";

/// Where a row's friends, ignores and privacy settings stand among the changes to them that the bus orders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SocialsAt {
    /// No bus orders them: a save writes them as they differ from the stored ones.
    #[default]
    Unordered,
    /// They hold every change to the name's socials up to this place on the bus and none after: a save writes them
    /// over stored ones of an earlier place only.
    At(i64),
    /// A save writes none of them.
    Kept,
}

/// The lists and settings, each change made to them as its own session's packet makes it to the player's
/// (`Friends`), without its limits or lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Socials {
    /// By hash, the stored order: the name as added and its former name.
    pub friends: BTreeMap<i64, (String, String)>,
    /// In the order added, a name twice when ignored twice.
    pub ignores: Vec<i64>,
    /// Each ignored hash's former name's hash, kept when the hash is unignored.
    pub ignore_former_hashes: BTreeMap<i64, i64>,
    /// Chat, private, trade, duel.
    pub privacy: [i32; 4],
    /// The waiting delayed ignores by hash: when each comes off, wall time in ms, and how many listings it takes off.
    pub delayed: BTreeMap<i64, (i64, i32)>,
}

impl Socials {
    /// The row's.
    pub fn of(row: &CharacterRow) -> Socials {
        let mut s = Socials {
            friends: row
                .friends
                .iter()
                .map(|f| (f.hash, (f.name.clone(), f.former_name.clone().unwrap_or_default())))
                .collect(),
            ignores: row.ignores.iter().map(|g| g.hash).collect(),
            ignore_former_hashes: row.ignores.iter().map(|g| (g.hash, g.former_hash)).collect(),
            privacy: [
                row.settings.block_chat,
                row.settings.block_private,
                row.settings.block_trade,
                row.settings.block_duel,
            ],
            delayed: BTreeMap::new(),
        };
        if let Some(CacheValue::Str(kept)) = row.cache.get(&JavaKey(DELAYED_IGNORES_KEPT.to_string())) {
            s.delayed = delayed_of(kept);
        }
        s
    }

    /// Into the row, as its save stores them and a login reads them.
    pub fn put(&self, row: &mut CharacterRow) {
        row.friends = self
            .friends
            .iter()
            .map(|(hash, (name, former))| Friend { hash: *hash, name: name.clone(), former_name: Some(former.clone()) })
            .collect();
        row.ignores = self
            .ignores
            .iter()
            .map(|hash| Ignore { hash: *hash, former_hash: self.ignore_former_hashes.get(hash).copied().unwrap_or(0) })
            .collect();
        [row.settings.block_chat, row.settings.block_private, row.settings.block_trade, row.settings.block_duel] =
            self.privacy;
        let key = JavaKey(DELAYED_IGNORES_KEPT.to_string());
        match self.kept_delayed() {
            Some(kept) => row.cache.insert(key, CacheValue::Str(kept)),
            None => row.cache.remove(&key),
        };
    }

    /// The waiting delayed ignores as a row's cache keeps them; none for none.
    pub fn kept_delayed(&self) -> Option<String> {
        if self.delayed.is_empty() {
            return None;
        }
        let entries: Vec<String> =
            self.delayed.iter().map(|(hash, (expires, adds))| format!("{hash}:{expires}:{adds}")).collect();
        Some(entries.join(";"))
    }

    /// `change` made, each delayed ignore due by `now` first taken off.
    pub fn apply(&mut self, change: &SocialChange, now: i64) {
        self.expire(now);
        match change {
            SocialChange::FriendAdded { hash, name, former_name } => {
                self.friends.insert(*hash, (name.clone(), former_name.clone()));
            }
            SocialChange::FriendRemoved { hash } => {
                self.friends.remove(hash);
            }
            SocialChange::IgnoreAdded { hash, former_hash } => {
                self.ignores.push(*hash);
                self.ignore_former_hashes.insert(*hash, *former_hash);
            }
            SocialChange::DelayedIgnoreAdded { hash, expires } => {
                self.ignores.push(*hash);
                self.ignore_former_hashes.insert(*hash, 0);
                let d = self.delayed.entry(*hash).or_insert((0, 0));
                *d = (*expires, d.1 + 1);
            }
            SocialChange::IgnoreRemoved { hash } => {
                if let Some(at) = self.ignores.iter().position(|h| h == hash) {
                    self.ignores.remove(at);
                }
                if !self.ignores.contains(hash) {
                    self.delayed.remove(hash);
                }
            }
            SocialChange::PrivacyChanged { setting, value } => {
                if let Some(v) = usize::try_from(*setting).ok().and_then(|i| self.privacy.get_mut(i)) {
                    *v = *value;
                }
            }
        }
    }

    /// Each delayed ignore due by `now` taken off, one listing for each add it stands for.
    pub fn expire(&mut self, now: i64) {
        if self.delayed.is_empty() {
            return;
        }
        let due: Vec<(i64, i32)> =
            self.delayed.iter().filter(|(_, (expires, _))| *expires <= now).map(|(h, (_, adds))| (*h, *adds)).collect();
        for (hash, adds) in due {
            self.delayed.remove(&hash);
            for _ in 0..adds {
                if let Some(at) = self.ignores.iter().position(|h| *h == hash) {
                    self.ignores.remove(at);
                }
            }
        }
    }

    /// A rename as every lister's world makes it (`Friends.renamed`): a friend of the old name moved to the new one,
    /// a released name's former name kept with "$"; one listing of the old name's ignores moved to the list's end
    /// under the new name, the old kept as its former. Whether they named it.
    pub fn renamed(&mut self, former_name: &str, new_name: &str, old_hash: i64, new_hash: i64, released: bool) -> bool {
        let mut named = false;
        if self.friends.remove(&old_hash).is_some() {
            let kept = if released { format!("${former_name}") } else { former_name.to_string() };
            self.friends.insert(new_hash, (new_name.to_string(), kept));
            named = true;
        }
        if let Some(at) = self.ignores.iter().position(|h| *h == old_hash) {
            self.ignores.remove(at);
            self.ignores.push(new_hash);
            self.ignore_former_hashes.insert(new_hash, old_hash);
            named = true;
        }
        named
    }
}

/// A row cache's kept delayed ignores; an entry set by hand that is not one is passed over.
fn delayed_of(kept: &str) -> BTreeMap<i64, (i64, i32)> {
    let mut out = BTreeMap::new();
    for entry in jstr::split(kept, ';') {
        let f = jstr::split(entry, ':');
        if let (Some(hash), Some(expires), Some(adds)) = (
            f.first().and_then(|s| fastrsc_java::number::parse_long(s, 10).ok()),
            f.get(1).and_then(|s| fastrsc_java::number::parse_long(s, 10).ok()),
            f.get(2).and_then(|s| fastrsc_java::number::parse_int(s, 10).ok()),
        ) {
            out.insert(hash, (expires, adds));
        }
    }
    out
}
