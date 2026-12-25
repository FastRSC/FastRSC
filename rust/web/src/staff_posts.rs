//! `StaffPosts`: the staff Discord channel's lines of what staff change on the website, as the in-game staff commands
//! post theirs (`DiscordWebhooks`, the staff commands' webhook): each realm's first world's conf, where it wants the
//! staff commands' webhook, names one, each webhook posted to once. Only changes are posted, never a lookup. None
//! until the deployment is opened, and none where no conf wants the webhook.

use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use fastrsc_admin::operator::Operator;
use fastrsc_admin::staff_actor::StaffActor;
use fastrsc_server::host::discord_webhooks::{DiscordWebhooks, Log};
use fastrsc_server::ops::ops_event::{EventSink, OpsEvent};

/// The name a line gives as its world.
pub const WORLD: &str = "Website";

pub struct StaffPosts {
    log: Log,
    sinks: RwLock<Arc<Vec<DiscordWebhooks>>>,
    /// `opened` and `close`'s monitor.
    monitor: Mutex<()>,
}

impl StaffPosts {
    pub fn new(log: Log) -> StaffPosts {
        StaffPosts { log, sinks: RwLock::new(Arc::new(Vec::new())), monitor: Mutex::new(()) }
    }

    /// The webhooks of `op`'s realms' confs. A sink the host cannot make (`DiscordWebhooks`' thread or zone) is
    /// logged and left out, where the Java's constructor would have thrown.
    pub fn opened(&self, op: &Operator) {
        let _monitor = self.monitor.lock().unwrap_or_else(PoisonError::into_inner);
        let mut made = Vec::new();
        let log = self.log.clone();
        for (url, data_root) in op.staff_commands_webhooks(&|line| log(&format!("staff posts: {line}"))) {
            match DiscordWebhooks::staff_commands(&url, WORLD, &data_root, self.log.clone()) {
                Ok(d) => made.push(d),
                Err(e) => (self.log)(&format!("staff posts: {e}")),
            }
        }
        let old = std::mem::replace(&mut *self.sinks.write().unwrap_or_else(PoisonError::into_inner), Arc::new(made));
        old.iter().for_each(EventSink::close);
    }

    /// `text`, what `staff` changed, posted as a staff line.
    pub fn changed_by(&self, staff: &StaffActor, text: &str) {
        self.changed(staff.name(), staff.group(), text);
    }

    /// `text`, what the staff member `name` of `group` changed, posted as a staff line.
    pub fn changed(&self, name: &str, group: i32, text: &str) {
        let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let e = OpsEvent::StaffAction {
            at,
            world: WORLD.to_string(),
            group,
            player: name.to_string(),
            text: text.to_string(),
        };
        let sinks = self.sinks.read().unwrap_or_else(PoisonError::into_inner).clone();
        for s in sinks.iter() {
            s.accept(e.clone());
        }
    }

    pub fn close(&self) {
        let _monitor = self.monitor.lock().unwrap_or_else(PoisonError::into_inner);
        let old = std::mem::take(&mut *self.sinks.write().unwrap_or_else(PoisonError::into_inner));
        old.iter().for_each(EventSink::close);
    }
}
