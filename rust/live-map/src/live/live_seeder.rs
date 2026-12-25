//! `LiveSeeder`: sends a viewer everything the live stream's deltas build on, in this order: the bots (`snapshot`),
//! the [`SeedHistory`]'s events, the server's clock (`serverTime`), each [`LiveOverlay`]'s events, and the merged world
//! (`world`).

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;

use crate::live::live_feed::{self, LiveFeed};
use crate::live::{BotLiveStore, Frame, LiveOverlay, LiveRoster, SeedHistory};
use crate::obj::{Obj, ToObj};
use crate::stream::topic_hub::now_ms;
use crate::stream::{StreamClient, StreamRegistry};

pub struct LiveSeeder {
    feed: Arc<LiveFeed>,
    roster: Arc<dyn LiveRoster>,
    store: Arc<BotLiveStore>,
    registry: Arc<StreamRegistry>,
    history: Option<Arc<dyn SeedHistory>>,
    overlays: Vec<Arc<dyn LiveOverlay>>,
}

impl LiveSeeder {
    pub fn new(
        feed: Arc<LiveFeed>,
        roster: Arc<dyn LiveRoster>,
        store: Arc<BotLiveStore>,
        registry: Arc<StreamRegistry>,
        history: Option<Arc<dyn SeedHistory>>,
        overlays: Vec<Arc<dyn LiveOverlay>>,
    ) -> LiveSeeder {
        LiveSeeder { feed, roster, store, registry, history, overlays }
    }

    /// Seeds `client`. The bases are taken under the stream lock with the viewer's frames held back, and serialized
    /// after it is let go, so a seed costs other viewers no flush time.
    pub fn seed(&self, client: &Arc<StreamClient>, authed: bool) {
        let usernames = self.roster.usernames(authed);
        let before = match &self.history {
            Some(past) => past.hold_and_take(client, authed),
            None => {
                client.hold();
                Vec::new()
            }
        };
        let built = catch_unwind(AssertUnwindSafe(|| {
            let mut after: Vec<Frame> = Vec::new();
            let (sent, world) = {
                let s = self.feed.stream_lock();
                let sent: Vec<_> = usernames.iter().map(|u| LiveFeed::sent_bot(&s, authed, u)).collect();
                for o in &self.overlays {
                    after.extend(o.seed(authed));
                }
                (sent, self.feed.world_seed(authed))
            };
            let mut all = Vec::with_capacity(usernames.len());
            for (i, base) in sent.into_iter().enumerate() {
                if let Some(base) = base {
                    all.push(Obj::Tree(base));
                    continue;
                }
                let bot = self.store.get(&usernames[i]).or_else(|| self.roster.unparked(&usernames[i]));
                if let Some(bot) = bot {
                    all.push(live_feed::shared(&bot).to_obj());
                }
            }
            let mut out = vec![self.registry.envelope("snapshot", &Obj::List(all))];
            for f in &before {
                out.push(self.registry.envelope(&f.event, &f.data));
            }
            out.push(self.registry.envelope("serverTime", &Obj::Long(now_ms())));
            for f in &after {
                out.push(self.registry.envelope(&f.event, &f.data));
            }
            out.push(self.registry.envelope("world", &world));
            out
        }));
        match built {
            Ok(out) => client.release(out),
            Err(panic) => {
                client.release(Vec::new());
                resume_unwind(panic);
            }
        }
    }
}
