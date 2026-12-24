//! A world's socials (`fastrsc.server.social`): the accounts and who is online where ([`backbone`]), who lists
//! whom ([`friend_index`]), what one player's socials do to others as data ([`notice`]), the clans
//! ([`clan_book`], [`clan_state`], [`clan_op`]), and what a world sends the deployment's other worlds
//! ([`staff_order`], [`map_session`]). The single-world implementations are here; the bus between worlds is a seam
//! ([`backbone::Backbone`]).

pub mod backbone;
pub mod clan_book;
pub mod clan_op;
pub mod clan_state;
pub mod friend_index;
pub mod map_session;
pub mod notice;
pub mod peer;
pub mod staff_order;

use crate::model::{GameWorld, PlayerId};
use crate::persist::game_log_row::{GameLogRow, Table, Value};
use crate::player::global_chat::GlobalMessage;
use crate::player::word_filter::WordFilter;
use backbone::{Backbone, LocalBackbone};
use fastrsc_world::config::ServerConfig;
use friend_index::FriendIndex;
use std::collections::VecDeque;

/// What the socials keep for a world.
pub struct Social {
    /// The deployment's socials this world reads and reaches through.
    pub backbone: Box<dyn Backbone>,
    /// `Friends.index`.
    pub friend_index: FriendIndex,
    /// Whether each notice's listers are checked against the walk of the world list they stand for: test
    /// capability.
    pub check_index: bool,
    /// `GameWorld.wordFilter`.
    pub word_filter: WordFilter,
    /// `GlobalChat.queue`: the lines queued for the tick's global-message phase.
    pub global_chat: VecDeque<GlobalMessage>,
    /// `GameWorld.gameLogs`: where the game log's rows go; none keeps none (`GameLogWriter.none()`).
    pub game_logs: Option<Box<dyn GameLogs>>,
    /// `BABY_MODE_LEVEL_THRESHOLD`, `GLOBAL_MESSAGE_COOLDOWN` and `GLOBAL_MESSAGE_TOTAL_LEVEL_REQ` as they stand:
    /// fields of upstream's config that its commands set in play, so content sets its own here; none reads the
    /// config's.
    pub baby_mode_level_threshold: Option<i32>,
    pub global_message_cooldown: Option<i32>,
    pub global_message_total_level_req: Option<i32>,
    /// `GameWorld.saveSocials`: a player's friends, ignores and privacy settings written at once; none writes them
    /// with the player's next save.
    pub save_socials: Option<SaveSocials>,
    /// The socials a server's `save_socials` took, each as it stood then, for the logins to hand the store before
    /// any save asked after it.
    pub socials_to_save: Vec<SocialsSave>,
    /// `Packets.clans`: the clans as this world's players hold them.
    pub clans: crate::player::clans::Clans,
}

/// A player's friends, ignores and four stored privacy settings as they stood when they were to be written.
pub struct SocialsSave {
    pub player: PlayerId,
    pub id: i64,
    pub friends: Vec<crate::persist::Friend>,
    pub ignores: Vec<crate::persist::Ignore>,
    pub privacy: [i32; 4],
}

/// A player's socials written at once.
pub type SaveSocials = Box<dyn FnMut(&mut GameWorld, PlayerId)>;

/// `GameLogWriter`: where a world's game log rows go.
pub trait GameLogs {
    fn add(&mut self, row: GameLogRow);

    /// Waits until every row added so far is written or dropped.
    fn flush(&mut self) {}

    /// Writes what is queued, then stops.
    fn close(&mut self) {}
}

impl Social {
    pub fn baby_mode_level_threshold(&self, config: &ServerConfig) -> i32 {
        self.baby_mode_level_threshold.unwrap_or(config.game.baby_mode_level_threshold)
    }

    pub fn global_message_cooldown(&self, config: &ServerConfig) -> i32 {
        self.global_message_cooldown.unwrap_or(config.game.global_message_cooldown)
    }

    pub fn global_message_total_level_req(&self, config: &ServerConfig) -> i32 {
        self.global_message_total_level_req.unwrap_or(config.game.global_message_total_level_req)
    }
}

impl GameWorld {
    /// `GameWorld.gameLog`: a row of the game log stamped now, by `actor` on `target`, either none for no
    /// character, its columns all text.
    pub fn game_log(&mut self, table: Table, actor: Option<PlayerId>, target: Option<PlayerId>, values: &[&str]) {
        let values = values.iter().map(|v| Value::Text(v.to_string())).collect();
        self.game_log_row(table, actor, target, values);
    }

    /// `GameWorld.gameLog` with the columns as upstream's queries bind them. A row whose columns are not the
    /// table's is a programming bug.
    pub fn game_log_row(
        &mut self,
        table: Table,
        actor: Option<PlayerId>,
        target: Option<PlayerId>,
        values: Vec<Value>,
    ) {
        let time = self.wall_time().wrapping_div(1000);
        let actor = actor.map_or(0, |p| self.player(p).database_id());
        let target = target.map_or(0, |p| self.player(p).database_id());
        let row = GameLogRow::of(table, time, actor, target, values).expect("a game log row has its table's columns");
        // The world feed sees every row as it is added, whatever `game_logs` keeps (`GameLogWriter.tap`).
        if let Some(mut feed) = self.feed.take() {
            feed.logged(self, &row);
            self.feed = Some(feed);
        }
        if let Some(logs) = self.social.game_logs.as_mut() {
            logs.add(row);
        }
    }
}

impl Default for Social {
    fn default() -> Social {
        Social {
            backbone: Box::new(LocalBackbone::default()),
            friend_index: FriendIndex::default(),
            check_index: false,
            word_filter: WordFilter::default(),
            global_chat: VecDeque::new(),
            game_logs: None,
            baby_mode_level_threshold: None,
            global_message_cooldown: None,
            global_message_total_level_req: None,
            save_socials: None,
            socials_to_save: Vec::new(),
            clans: crate::player::clans::Clans::default(),
        }
    }
}
