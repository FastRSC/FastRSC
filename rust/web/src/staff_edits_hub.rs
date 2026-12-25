//! `StaffEditsHub`: the website's staff edits' doorbell ([`StaffEditBell`]), started once the deployment opens: it
//! wakes an edit's waiting request, picks open edits again, and posts each edit made to the staff channel
//! ([`StaffPosts`]).

use std::sync::{Arc, Mutex, PoisonError};

use fastrsc_admin::operator::Operator;
use fastrsc_admin::staff_edit_bell::{Log, StaffEditBell};

use crate::backend::Unavailable;
use crate::staff_posts::StaffPosts;

pub struct StaffEditsHub {
    posts: Arc<StaffPosts>,
    log: Log,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    bell: Option<Arc<StaffEditBell>>,
    closed: bool,
}

impl StaffEditsHub {
    pub fn new(posts: Arc<StaffPosts>, log: Log) -> StaffEditsHub {
        StaffEditsHub { posts, log, state: Mutex::new(State::default()) }
    }

    pub fn opened(&self, op: &Operator) {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if s.bell.is_none() && !s.closed {
            let posts = self.posts.clone();
            let bell = StaffEditBell::new(
                op.staff_edits(),
                op.staff_auctions(),
                Arc::new(move |p| {
                    posts.changed(&p.issuer, p.group, &p.text);
                    Ok(())
                }),
                self.log.clone(),
            );
            s.bell = Some(Arc::new(bell.start()));
        }
    }

    /// The doorbell; [`Unavailable`] until the deployment opens.
    pub fn bell(&self) -> Result<Arc<StaffEditBell>, Unavailable> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .bell
            .clone()
            .ok_or_else(|| Unavailable::new("the database has not answered since the website started", None))
    }

    pub fn close(&self) {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        s.closed = true;
        if let Some(b) = &s.bell {
            b.close();
        }
    }
}
