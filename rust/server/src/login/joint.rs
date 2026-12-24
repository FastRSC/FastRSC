//! Saves that commit in one transaction (`fastrsc.server.login.Joint`), and the world's table of them: a joint is
//! an object its members and the logins point at, here a row of the table named by its id.

use crate::model::{GameWorld, PlayerId};
use std::collections::{BTreeMap, BTreeSet};

/// A joint's place in [`Joints`]: what `Player.joint` holds.
pub type JointId = u64;

/// Saves that commit in one transaction: the players whose next saves they are. Game thread. Each member is held
/// ([`GameWorld::hold_player`]) while the joint keeps it, as the joint's set keeps a player gone from the world.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Joint {
    pub members: BTreeSet<PlayerId>,
    /// Set once its saves' failure has put its members together again.
    pub rejoined: bool,
    /// Its saves the store has and has not yet answered, each of whose answers reads it.
    pub asked: usize,
    /// The players taken out of its members, each of which may name it yet (`Player.joint`) and is held until it
    /// goes.
    left: Vec<PlayerId>,
}

/// Every joint something still points at.
#[derive(Debug, Default)]
pub struct Joints {
    table: BTreeMap<JointId, Joint>,
    made: JointId,
    /// The joints made by a hand-over, whose members are saved at the next pass whether or not they asked
    /// (`Logins.linked`).
    pub linked: BTreeSet<JointId>,
}

impl Joints {
    pub fn get(&self, j: JointId) -> &Joint {
        self.table.get(&j).expect("a joint something points at is kept")
    }

    pub fn get_mut(&mut self, j: JointId) -> &mut Joint {
        self.table.get_mut(&j).expect("a joint something points at is kept")
    }

    pub fn members(&self, j: JointId) -> Vec<PlayerId> {
        self.get(j).members.iter().copied().collect()
    }

    fn make(&mut self) -> JointId {
        self.made += 1;
        self.table.insert(self.made, Joint::default());
        self.made
    }

    pub fn len(&self) -> usize {
        self.table.len()
    }

    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }
}

impl GameWorld {
    /// `Logins.together`: `a`'s and `b`'s next saves commit together.
    pub fn together(&mut self, a: PlayerId, b: PlayerId) {
        let j = match (self.player(a).joint, self.player(b).joint) {
            (Some(j), _) | (None, Some(j)) => j,
            (None, None) => self.joints.make(),
        };
        self.join(j, a);
        self.join(j, b);
    }

    /// `Logins.link` (`GameWorld.link`): an item passed between `a` and `b`, so their saves commit together, at the
    /// next pass, as the autosave interval's do, without waiting for the log's flush unless another save of theirs
    /// must. A deliberate deviation (design §2, D-handovers-saved-together).
    pub fn link(&mut self, a: PlayerId, b: PlayerId) {
        self.together(a, b);
        let j = self.player(a).joint.expect("joined above");
        self.joints.linked.insert(j);
    }

    /// `Logins.join`: `p`, and with it everyone of the joint it was in, into `into`.
    fn join(&mut self, into: JointId, p: PlayerId) {
        let was = self.player(p).joint;
        if was == Some(into) {
            return;
        }
        let moved = match was {
            None => vec![p],
            Some(was) => self.joints.members(was),
        };
        for m in moved {
            self.joint_put(into, m);
            self.player_mut(m).joint = Some(into);
        }
    }

    /// `m` among `j`'s members, held for it.
    fn joint_put(&mut self, j: JointId, m: PlayerId) {
        if self.joints.get_mut(j).members.insert(m) {
            self.hold_player(m);
        }
    }

    /// `m` out of `j`'s members.
    pub fn joint_drop(&mut self, j: JointId, m: PlayerId) {
        let joint = self.joints.get_mut(j);
        if joint.members.remove(&m) {
            joint.left.push(m);
        }
    }

    /// The joints nothing points at any more go, their holds on their members with them: one no member's `joint`
    /// names, no hand-over marked, and none of whose saves the store has yet to answer. `kept` are the ones the
    /// logins still name.
    pub fn joints_sweep(&mut self, kept: &BTreeSet<JointId>) {
        let gone: Vec<JointId> = self
            .joints
            .table
            .iter()
            .filter(|(id, j)| {
                j.asked == 0
                    && !kept.contains(id)
                    && !self.joints.linked.contains(id)
                    && !j.members.iter().any(|m| self.player(*m).joint == Some(**id))
                    && !j.left.iter().any(|m| {
                        let gone = self.player(*m);
                        gone.joint == Some(**id) && !(gone.mob.removed && !gone.departing)
                    })
            })
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            let j = self.joints.table.remove(&id).expect("listed above");
            // A player that has left the world, its final answered, is read as no joint's again.
            for m in &j.left {
                let gone = self.player_mut(*m);
                if gone.joint == Some(id) {
                    gone.joint = None;
                }
            }
            for m in j.members.into_iter().chain(j.left) {
                self.release_player(m);
            }
        }
    }
}
