//! The rows `GameDatabase` answers with (database/struct): plain objects, their fields as content reads and writes
//! them.

// The fields no ported content reads are kept with those it does, as the Java object holds them.
#![allow(dead_code)]

pub mod linked_player;
pub mod player_data;
pub mod player_friend;
pub mod player_ips;
pub mod player_login_data;

use std::cell::RefCell;

/// `LinkedPlayer`'s fields.
#[derive(Clone, Debug, Default)]
pub(crate) struct LinkedPlayerObj {
    pub id: i32,
    pub username: Option<String>,
    pub banned: i64,
    pub mute_expires: i64,
    pub global_mute: i64,
    pub group_id: i32,
}

/// `PlayerData`'s fields.
#[derive(Clone, Debug, Default)]
pub(crate) struct PlayerDataObj {
    pub player_id: i32,
    pub group_id: i32,
    pub total_level: i32,
    pub login_date: i64,
    pub creation_date: i64,
    pub username: Option<String>,
    pub former_name: Option<String>,
}

/// `PlayerFriend`'s fields.
#[derive(Clone, Debug, Default)]
pub(crate) struct PlayerFriendObj {
    pub player_name: Option<String>,
    pub player_hash: i64,
    pub former_name: Option<String>,
    pub group_id: i32,
}

/// `PlayerIps`'s fields, which content writes.
#[derive(Debug, Default)]
pub(crate) struct PlayerIpsObj {
    pub login_ip: RefCell<Option<String>>,
    pub creation_ip: RefCell<Option<String>>,
}

/// `PlayerLoginData`'s fields.
#[derive(Clone, Debug, Default)]
pub(crate) struct PlayerLoginDataObj {
    pub password: Option<String>,
    pub salt: Option<String>,
}
