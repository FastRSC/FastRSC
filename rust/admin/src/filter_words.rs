//! `fastrsc.backbone.admin.FilterWords`: the deployment's chat filter lists for the admin module (`filter_words`,
//! D-filter-words-shared): read, and a word put on or taken off, for a staff member's live session ([`StaffActor`])
//! whose group holds [`Capability::ManageFilter`] under the deployment's rules ([`staff_rule_rows`]); below it refused
//! ([`Refusal::Forbidden`]). A read is a staff read, with its staff row ([`StaffReads::filter_words`]). A change is the
//! store's as a world's sync is: the list's version bumped, a staff row by the staff member's account with the session
//! and the address, and an order every running world applies at its next tick boundary.
//!
//! A word is lower-cased, as the word commands put it on (MessageFilter.java:103-125), and is 3 to 255 characters on
//! one line; a bad word already bad or good is refused, a good word already bad or good, an alert word already bad or
//! alert, as the commands refuse them (Moderator.java:231-404).

use std::sync::Arc;

use fastrsc_backbone::bus::Message;
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::sql::Conn;
use fastrsc_backbone::store::word_lists;
use fastrsc_java::string as jstr;
use fastrsc_server::player::word_filter::Kind;
use fastrsc_server::social::staff_order::FilterWordsChanged;
use fastrsc_server::staff::staff_rules::Capability;

use crate::accounts::{self, Error, Refusal, refuse};
use crate::staff_actor::StaffActor;
use crate::staff_reads::StaffReads;
use crate::staff_rule_rows;

/// `FilterWords.Lists`: the three lists, each in its order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lists {
    pub bad: Vec<String>,
    pub good: Vec<String>,
    pub alert: Vec<String>,
}

pub struct FilterWords {
    deployment: Deployment,
    reads: Arc<StaffReads>,
}

/// `FilterWords.Change`: the words a change takes off and puts on.
struct Change {
    removed: Vec<String>,
    added: Vec<String>,
}

const MAX_WORD: usize = 255;

impl FilterWords {
    pub fn new(deployment: Deployment, reads: Arc<StaffReads>) -> FilterWords {
        FilterWords { deployment, reads }
    }

    /// The lists, for `staff`.
    pub fn lists(&self, staff: &StaffActor) -> Result<Lists, Error> {
        self.reads.filter_words(staff)
    }

    /// `word` put on the `kind` list's end by `staff`; the list after.
    pub fn add(&self, staff: &StaffActor, kind: Kind, word: &str) -> Result<Vec<String>, Error> {
        let w = word_of(word)?;
        self.changed(staff, kind, |c, _lists| {
            let refusing = match kind {
                Kind::Bad | Kind::Good => [Kind::Bad, Kind::Good],
                Kind::Alert => [Kind::Bad, Kind::Alert],
            };
            for k in refusing {
                if word_lists::words(c, k)?.contains(&w) {
                    return refuse(Refusal::Rules, format!("{}words already contains the word: {w}", k.key()));
                }
            }
            Ok(Change { removed: Vec::new(), added: vec![w.clone()] })
        })
    }

    /// `word` taken off the `kind` list by `staff`, the first of it; the list after.
    pub fn remove(&self, staff: &StaffActor, kind: Kind, word: &str) -> Result<Vec<String>, Error> {
        let w = jstr::to_lower_case(jstr::strip(word));
        self.changed(staff, kind, |_c, lists| {
            if !lists.contains(&w) {
                return refuse(Refusal::NotFound, format!("{}words already lacked the word: {w}", kind.key()));
            }
            Ok(Change { removed: vec![w.clone()], added: Vec::new() })
        })
    }

    /// `check`'s change of the `kind` list in one transaction, which locks the list's version first so the check and
    /// the change see one list; the order on the bus inside the transaction when the bus is the database's, else
    /// after it commits.
    fn changed(
        &self,
        staff: &StaffActor,
        kind: Kind,
        check: impl Fn(&mut Conn, &[String]) -> Result<Change, Error>,
    ) -> Result<Vec<String>, Error> {
        let mut after: Vec<Message> = Vec::new();
        let out = accounts::tx(self.deployment.db(), |c| {
            after.clear();
            if !staff_rule_rows::read_in(c)?.allows(staff.group(), Capability::ManageFilter) {
                return refuse(
                    Refusal::Forbidden,
                    format!(
                        "the chat filter's lists are managed from {}'s least group up",
                        Capability::ManageFilter.key()
                    ),
                );
            }
            let version = word_lists::bump(c, kind)?;
            let list = word_lists::words(c, kind)?;
            let ch = check(c, &list)?;
            word_lists::change_of_user(
                c,
                0,
                kind,
                &ch.removed,
                &ch.added,
                Some(staff.name()),
                None,
                Some(staff.user_id()),
                &[("session", staff.session()), ("peer", staff.peer())],
            )?;
            let m = word_lists::order(FilterWordsChanged {
                kind,
                removed: ch.removed,
                added: ch.added,
                version,
                world: 0,
            })?;
            if !self.deployment.bus().announce_within(c, &m)? {
                after.push(m);
            }
            Ok(word_lists::words(c, kind)?)
        })?;
        for m in after {
            self.deployment.bus().announce(m)?;
        }
        Ok(out)
    }
}

/// A word as the lists hold it: lower-cased, three characters or more, on one line.
fn word_of(word: &str) -> Result<String, Error> {
    let w = jstr::strip(word);
    let n = jstr::length(w);
    if !(3..=MAX_WORD).contains(&n) {
        return refuse(Refusal::Rules, format!("a word is 3 to {MAX_WORD} characters long"));
    }
    if w.contains('\n') || w.contains('\r') {
        return refuse(Refusal::Rules, "a word is on one line");
    }
    Ok(jstr::to_lower_case(w))
}
