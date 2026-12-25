//! The login's answers and the codes the clients of 204 and below are sent (prelogin `LoginCodes`).

pub const RECONNECT_SUCCESSFUL: i32 = 1;
pub const INVALID_CREDENTIALS: i32 = 3;
pub const ACCOUNT_LOGGEDIN: i32 = 4;
pub const CLIENT_UPDATED: i32 = 5;
pub const IP_IN_USE: i32 = 6;
pub const LOGIN_ATTEMPTS_EXCEEDED: i32 = 7;
pub const SERVER_REJECT: i32 = 8;
pub const USERNAME_ALREADY_IN_USE: i32 = 10;
pub const ACCOUNT_TEMP_DISABLED: i32 = 11;
pub const ACCOUNT_PERM_DISABLED: i32 = 12;
pub const WORLD_IS_FULL: i32 = 14;
pub const NEED_MEMBERS_ACCOUNT: i32 = 15;
pub const LOGINSERVER_OFFLINE: i32 = 16;
pub const WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS: i32 = 24;
pub const REGISTER_SUCCESSFUL: i32 = 2;
pub const REGISTER_UNSUCCESSFUL: i32 = 100;
const LOGIN_SUCCESSFUL: [i32; 12] = [87, 86, 83, 82, 89, 89, 88, 88, 85, 84, 64, 89];

/// The code a client of `version` is sent for `response`.
pub fn for_version(version: i32, response: i32) -> i32 {
    if version > 204 {
        response
    } else if version < 93 {
        retro(response)
    } else {
        legacy(response)
    }
}

pub fn legacy(response: i32) -> i32 {
    if LOGIN_SUCCESSFUL.contains(&response) {
        return 0;
    }
    match response {
        -1
        | RECONNECT_SUCCESSFUL
        | INVALID_CREDENTIALS
        | ACCOUNT_LOGGEDIN
        | CLIENT_UPDATED
        | IP_IN_USE
        | LOGIN_ATTEMPTS_EXCEEDED
        | ACCOUNT_TEMP_DISABLED
        | ACCOUNT_PERM_DISABLED
        | WORLD_IS_FULL
        | NEED_MEMBERS_ACCOUNT => response,
        _ => REGISTER_UNSUCCESSFUL,
    }
}

pub fn retro(response: i32) -> i32 {
    if LOGIN_SUCCESSFUL.contains(&response) {
        return 0;
    }
    match response {
        RECONNECT_SUCCESSFUL | REGISTER_SUCCESSFUL => 0,
        CLIENT_UPDATED => CLIENT_UPDATED,
        INVALID_CREDENTIALS => INVALID_CREDENTIALS,
        ACCOUNT_LOGGEDIN | IP_IN_USE | USERNAME_ALREADY_IN_USE => ACCOUNT_LOGGEDIN,
        WORLD_IS_FULL => 2,
        _ => REGISTER_UNSUCCESSFUL,
    }
}
