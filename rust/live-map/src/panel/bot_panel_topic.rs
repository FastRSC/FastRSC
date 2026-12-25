//! `BotPanelTopic`: the `bot` topic (`user`): the panel record of the bot the viewer selected, read from the
//! application's [`BotPanels`], its skills one record each. What the map's stream already sends of the bot is left
//! out. Nothing is registered when the application has no panels.

use std::sync::Arc;

use crate::obj::Obj;
use crate::stream::parts::Parts;
use crate::stream::topic_hub::{Access, BACKSTOP_MS};
use crate::stream::{TopicException, TopicHub};

const TOPIC: &str = "bot";

/// Each bot's panel record, as the application builds it, such as a [`super::BotPanelDto`]'s.
pub trait BotPanels: Send + Sync {
    /// The bot's panel; none when there is no such bot, or a viewer of that kind may not see it.
    fn panel(&self, username: &str, authed: bool) -> Option<Obj>;
}

pub struct BotPanelTopic {
    topics: Arc<TopicHub>,
}

impl BotPanelTopic {
    pub fn new(panels: Option<Arc<dyn BotPanels>>, topics: Arc<TopicHub>) -> BotPanelTopic {
        if let Some(source) = panels {
            topics.polled_with(TOPIC, Access::Anyone, BACKSTOP_MS, &["user"], move |q| {
                let Some(dto) = source.panel(q.require("user")?, q.authed) else {
                    return Err(TopicException::new(404, None).into());
                };
                Ok(Parts::of(&dto)
                    .drop(&[
                        "username",
                        "description",
                        "serverTick",
                        "position",
                        "fatiguePercent",
                        "sleeping",
                        "inCombat",
                        "bankScreenOpen",
                        "shopScreenOpen",
                        "counts",
                        "cache",
                    ])
                    .map("skills")
                    .to_map())
            });
        }
        BotPanelTopic { topics }
    }

    /// Reads the bot's panel again for the viewers who have it open; cheap enough for every tick of its session.
    pub fn touch(&self, username: &str) {
        self.topics.touch(TOPIC, |q| q.arg("user") == Some(username));
    }
}
