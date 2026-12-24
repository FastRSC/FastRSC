//! `fastrsc.server.ops.OpsEvent` and `EventSink`: what a world tells its operators outside the game, as data: the
//! moments upstream hands its `DiscordService` (com/openrsc/server/net/DiscordService.java). A world gives each to its
//! [`EventSink`]; none reaches a player. `world` is the world's `server_name`, `at` the wall clock when it happened,
//! in epoch ms.

/// One event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpsEvent {
    /// A staff member's command, other than those upstream leaves out (CommandHandler.java:28-125): `::` and the
    /// command and its arguments, as typed; where the player stood.
    StaffCommand { at: i64, world: String, group: i32, player: String, x: i32, y: i32, command: String },
    /// What a staff command did, such as the accounts a mass ban reached (SuperModerator.java:429,
    /// PlayerModerator.java:675).
    StaffAction { at: i64, world: String, group: i32, player: String, text: String },
    /// An exception reported for operators (Admins.java:291): its `toString` and its stack as `Arrays.toString`
    /// prints it, `[]` for none.
    Failure { at: i64, world: String, error: String, trace: String },
    /// A tick that ran long or ticks skipped, the line the world logs (Server.java:938-980).
    ServerBehind { at: i64, world: String, line: String },
    /// A staff member's request for the world's profile (Development.java:205-213).
    Monitoring { at: i64, world: String, text: String },
    /// A line for the Discord bot's chat channel (RegularPlayer.java:1236-1247).
    CrossChat { at: i64, world: String, text: String },
    /// A message that tripped the word filter: what the player typed, what was sent instead (`"Cabbage"` when the
    /// filter failed), and the rules that matched (MessageFilter.java:264-276). `context` is where it was said,
    /// `"public chat"` and the rest.
    FilteredMessage {
        at: i64,
        world: String,
        player: String,
        x: i32,
        y: i32,
        context: String,
        typed: String,
        sent: String,
        problems: Vec<String>,
    },
    /// A message with alert words in it (MessageFilter.java:174-180).
    AlertWords {
        at: i64,
        world: String,
        player: String,
        x: i32,
        y: i32,
        context: String,
        typed: String,
        words: Vec<String>,
    },
    /// A public chat line baby mode kept from everyone but staff (ChatHandler.java:40-44).
    BabyModeFiltered { at: i64, world: String, player: String, x: i32, y: i32, context: String, typed: String },
    /// A word added to or taken from a filter list, `goodword`, `badword` or `alertword` (Moderator.java:258-413).
    FilterWordChanged { at: i64, world: String, player: String, list: String, word: String, added: bool },
    /// Space filtering turned on or off on a world that filters chat (Moderator.java:170-177).
    SpaceFilteringChanged { at: i64, world: String, player: String, on: bool },
    /// Baby mode's level threshold set, 0 for off, on a world that filters chat (Moderator.java:179-224).
    BabyModeChanged { at: i64, world: String, player: String, threshold: i32 },
}

impl OpsEvent {
    pub fn at(&self) -> i64 {
        match self {
            OpsEvent::StaffCommand { at, .. }
            | OpsEvent::StaffAction { at, .. }
            | OpsEvent::Failure { at, .. }
            | OpsEvent::ServerBehind { at, .. }
            | OpsEvent::Monitoring { at, .. }
            | OpsEvent::CrossChat { at, .. }
            | OpsEvent::FilteredMessage { at, .. }
            | OpsEvent::AlertWords { at, .. }
            | OpsEvent::BabyModeFiltered { at, .. }
            | OpsEvent::FilterWordChanged { at, .. }
            | OpsEvent::SpaceFilteringChanged { at, .. }
            | OpsEvent::BabyModeChanged { at, .. } => *at,
        }
    }
}

/// `EventSink`: where a world's events go. A world has one, none unless its conf wants Discord's webhooks
/// (`host::discord_webhooks`). [`EventSink::accept`] is called on the game thread and the live tick driver's, so it
/// hands the event on and returns: what it posts or writes, it does on a thread of its own.
pub trait EventSink: Send + Sync {
    fn accept(&self, event: OpsEvent);

    /// What is still waiting sent, as the world stops.
    fn close(&self) {}
}

/// `DiscordWebhooks.wanted` (Server.java:276-285): a conf that wants any of the webhooks or the bot, each of which
/// also needs its URL or channel.
pub fn wanted(d: &fastrsc_world::config::server_config::Discord) -> bool {
    d.want_discord_bot
        || d.want_discord_auction_updates
        || d.want_discord_monitoring_updates
        || d.want_discord_report_abuse_updates
        || d.want_discord_staff_commands
        || d.want_discord_naughty_words_updates
        || d.want_discord_downtime_reports
        || d.want_discord_general_logging
}

/// `EventSink.NONE`: a world whose conf wants no webhooks.
pub struct NoEvents;

impl EventSink for NoEvents {
    fn accept(&self, _event: OpsEvent) {}
}
