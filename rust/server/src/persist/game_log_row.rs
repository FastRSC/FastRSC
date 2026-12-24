//! `fastrsc.server.persist.GameLogRow`.

use crate::fault::Fault;

/// Upstream's log tables and the columns its queries fill (queries/logging/*.java), each with the kind `game_logs`
/// names it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Table {
    ChatLogs,
    PrivateMessageLogs,
    TradeLogs,
    StaffLogs,
    GenericLogs,
    LiveFeeds,
    Droplogs,
    GameReports,
    /// Every staff command's use, a table of this server's, kept with upstream's staff rows under their kind.
    StaffCommands,
}

impl Table {
    pub const VALUES: [Table; 9] = [
        Table::ChatLogs,
        Table::PrivateMessageLogs,
        Table::TradeLogs,
        Table::StaffLogs,
        Table::GenericLogs,
        Table::LiveFeeds,
        Table::Droplogs,
        Table::GameReports,
        Table::StaffCommands,
    ];

    pub fn kind(self) -> &'static str {
        match self {
            Table::ChatLogs => "chat",
            Table::PrivateMessageLogs => "private_messages",
            Table::TradeLogs => "trades",
            Table::StaffLogs | Table::StaffCommands => "staff",
            Table::GenericLogs => "generic",
            Table::LiveFeeds => "live_feed",
            Table::Droplogs => "drops",
            Table::GameReports => "reports",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Table::ChatLogs => "chat_logs",
            Table::PrivateMessageLogs => "private_message_logs",
            Table::TradeLogs => "trade_logs",
            Table::StaffLogs => "staff_logs",
            Table::GenericLogs => "generic_logs",
            Table::LiveFeeds => "live_feeds",
            Table::Droplogs => "droplogs",
            Table::GameReports => "game_reports",
            Table::StaffCommands => "staff_commands",
        }
    }

    pub fn columns(self) -> &'static [&'static str] {
        match self {
            Table::ChatLogs => &["sender", "message"],
            Table::PrivateMessageLogs => &["sender", "message", "reciever"],
            Table::TradeLogs => &["player1", "player2", "player1_items", "player2_items", "player1_ip", "player2_ip"],
            Table::StaffLogs => &[
                "staff_username",
                "action",
                "affected_player",
                "staff_x",
                "staff_y",
                "affected_x",
                "affected_y",
                "staff_ip",
                "affected_ip",
                "extra",
            ],
            Table::GenericLogs => &["message"],
            Table::LiveFeeds => &["username", "message"],
            Table::Droplogs => &["itemID", "playerID", "dropAmount", "npcId"],
            Table::GameReports => &[
                "reporter",
                "reported",
                "reason",
                "chatlog",
                "reporter_x",
                "reporter_y",
                "reported_x",
                "reported_y",
                "suggests_or_mutes",
                "tried_apply_action",
            ],
            Table::StaffCommands => {
                &["staff_username", "group", "command", "arguments", "target", "staff_x", "staff_y", "result", "answer"]
            }
        }
    }

    /// The tables of a `game_logs` kind, none for no kind.
    pub fn of_kind(kind: &str) -> Vec<Table> {
        Table::VALUES.into_iter().filter(|t| t.kind() == kind).collect()
    }
}

/// A column's value as upstream's queries bind it.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Int(i32),
    Long(i64),
    Bool(bool),
    Text(String),
}

/// One row of upstream's game logs (mysql/core.sql), which upstream's logger thread inserts
/// (MySqlGameLogger.java:93-120): the table, the time upstream stamps as the query is made (Query.java:13-15,
/// seconds, on the wall clock), the characters it is about where the engine knows them (0 for none), and upstream's
/// columns in [`Table::columns`]' order.
#[derive(Clone, Debug, PartialEq)]
pub struct GameLogRow {
    pub table: Table,
    pub time: i64,
    pub actor: i64,
    pub target: i64,
    pub values: Vec<Value>,
}

impl GameLogRow {
    pub fn of(table: Table, time: i64, actor: i64, target: i64, values: Vec<Value>) -> Result<GameLogRow, Fault> {
        if values.len() != table.columns().len() {
            return Err(Fault::illegal_argument(format!(
                "{} takes {} values, not {}",
                table.name(),
                table.columns().len(),
                values.len()
            )));
        }
        Ok(GameLogRow { table, time, actor, target, values })
    }
}
