//! The admin module's records as the website's Jackson writes them when an endpoint answers one: each record's
//! components in their declared order (a record's canonical constructor is its creator, whose properties Jackson
//! writes first, in order), a null written as `null`, a `Map` in its own order, an array as a list.
//!
//! The values the admin module reads as `Json` (`Map<String, Object>`, a staff row's detail, an edit's op) are
//! written by Jackson too, never by `Json.write`: [`admin`] makes them a [`Value`].

use fastrsc_admin::accounts::{self, UserSession};
use fastrsc_admin::hosted_bots::Bot;
use fastrsc_admin::ip_bans;
use fastrsc_admin::json::Value as Json;
use fastrsc_admin::launchers;
use fastrsc_admin::script_files;
use fastrsc_admin::staff_reads::{
    self, CharacterIdentity, CharacterState, Equipped, Former, Handover, ListedCharacter, ListedLogin, LoginView,
    Player, PlayerAccount, PlayerCharacter, Slot, StoredCharacter,
};
use fastrsc_admin::users::{self, CharacterDetail, GameSession, OnlineLimit, Stack};
use fastrsc_map::json::Value;
use fastrsc_server::persist::character_row::Appearance;

/// A value the admin module read as `Json`, as Jackson writes it.
pub fn admin(v: &Json) -> Value {
    match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Long(n) => Value::Int(*n),
        Json::Double(d) => Value::Double(*d),
        Json::Str(s) => Value::str(s.as_str()),
        Json::Map(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), admin(v))).collect()),
        Json::List(l) => Value::Array(l.iter().map(admin).collect()),
    }
}

pub fn opt_str(s: Option<&str>) -> Value {
    s.map_or(Value::Null, Value::str)
}

pub fn opt_int<T: Into<i64> + Copy>(n: Option<T>) -> Value {
    n.map_or(Value::Null, |n| Value::Int(n.into()))
}

pub fn strings(items: &[String]) -> Value {
    Value::Array(items.iter().map(|s| Value::str(s.as_str())).collect())
}

fn list<T>(items: &[T], each: impl Fn(&T) -> Value) -> Value {
    Value::Array(items.iter().map(each).collect())
}

/// `Users.Online` and `StaffReads.Online`.
fn online(world: i32, world_name: Option<&str>) -> Value {
    Value::object(vec![("world", Value::Int(world.into())), ("worldName", opt_str(world_name))])
}

/// `Users.OnlineLimit`: its map a `TreeMap`'s order.
pub fn online_limit(l: &OnlineLimit) -> Value {
    Value::object(vec![
        ("online", Value::Object(l.online.iter().map(|(k, v)| (k.clone(), Value::Int((*v).into()))).collect())),
        ("limit", Value::Int(l.limit.into())),
        ("override", opt_int(l.r#override)),
    ])
}

fn stack(s: &Stack) -> Value {
    Value::object(vec![
        ("id", Value::Int(s.id.into())),
        ("amount", Value::Int(s.amount.into())),
        ("noted", Value::Bool(s.noted)),
        ("worn", Value::Bool(s.worn)),
    ])
}

/// `Users.CharacterDetail`.
pub fn character_detail(c: &CharacterDetail) -> Value {
    Value::object(vec![
        ("account", Value::str(c.account.as_str())),
        ("realm", Value::str(c.realm.as_str())),
        ("skillCur", list(&c.skill_cur, |n| Value::Int((*n).into()))),
        ("skillMax", list(&c.skill_max, |n| Value::Int((*n).into()))),
        ("skillXp", list(&c.skill_xp, |n| Value::Int(*n))),
        ("combatLevel", Value::Int(c.combat_level.into())),
        ("questPoints", Value::Int(c.quest_points.into())),
        ("fatigue", Value::Int(c.fatigue.into())),
        ("inventory", list(&c.inventory, stack)),
        ("bank", list(&c.bank, stack)),
        ("worn", list(&c.worn, stack)),
        ("x", Value::Int(c.x.into())),
        ("y", Value::Int(c.y.into())),
    ])
}

/// `Users.GameSession`.
pub fn game_session(s: &GameSession) -> Value {
    Value::object(vec![
        ("loginMs", Value::Int(s.login_ms)),
        ("logoutMs", Value::Int(s.logout_ms)),
        ("ended", Value::str(s.ended.as_str())),
        ("account", Value::str(s.account.as_str())),
        ("realm", Value::str(s.realm.as_str())),
        ("world", Value::Int(s.world.into())),
        ("ip", Value::str(s.ip.as_str())),
        ("client", Value::str(s.client.as_str())),
    ])
}

/// `Users.Online` of a character of a user's.
pub fn user_online(o: Option<&users::Online>) -> Value {
    o.map_or(Value::Null, |o| online(o.world, Some(&o.world_name)))
}

/// `Accounts.UserSession`.
pub fn user_session(s: &UserSession) -> Value {
    Value::object(vec![
        ("id", Value::str(s.id.as_str())),
        ("createdMs", Value::Int(s.created_ms)),
        ("lastSeenMs", Value::Int(s.last_seen_ms)),
        ("expiresMs", Value::Int(s.expires_ms)),
        ("peer", Value::str(s.peer.as_str())),
        ("userAgent", Value::str(s.user_agent.as_str())),
        ("via", Value::str(s.via.as_str())),
        ("label", opt_str(s.label.as_deref())),
    ])
}

/// `Launchers.Session`.
pub fn launcher_session(s: &launchers::Session) -> Value {
    Value::object(vec![
        ("id", Value::str(s.id.as_str())),
        ("kind", Value::str(s.kind.as_str())),
        ("label", Value::str(s.label.as_str())),
        ("createdMs", Value::Int(s.created_ms)),
        ("lastUsedMs", Value::Int(s.last_used_ms)),
        ("lastIp", Value::str(s.last_ip.as_str())),
    ])
}

/// `IpBans.Lists`.
pub fn ip_lists(l: &ip_bans::Lists) -> Value {
    let held =
        |h: &ip_bans::Held| Value::object(vec![("host", opt_str(h.host.as_deref())), ("until", Value::Int(h.until))]);
    Value::object(vec![("bans", list(&l.bans, held)), ("mutes", list(&l.mutes, held))])
}

fn login_view(l: &LoginView) -> Value {
    Value::object(vec![
        ("provider", Value::str(l.provider.as_str())),
        ("subject", opt_str(l.subject.as_deref())),
        ("username", Value::str(l.username.as_str())),
        ("displayName", Value::str(l.display_name.as_str())),
        ("linkedMs", Value::Int(l.linked_ms)),
        ("lastUsedMs", Value::Int(l.last_used_ms)),
    ])
}

fn former(f: &Former) -> Value {
    Value::object(vec![
        ("name", opt_str(f.name.as_deref())),
        ("changedMs", Value::Int(f.changed_ms)),
        ("changedBy", opt_str(f.changed_by.as_deref())),
        ("reason", opt_str(f.reason.as_deref())),
    ])
}

fn staff_online(o: Option<&staff_reads::Online>) -> Value {
    o.map_or(Value::Null, |o| online(o.world, o.world_name.as_deref()))
}

fn player_character(c: &PlayerCharacter) -> Value {
    Value::object(vec![
        ("realm", Value::str(c.realm.as_str())),
        ("totalLevel", Value::Int(c.total_level.into())),
        ("combatLevel", Value::Int(c.combat_level.into())),
        ("questPoints", Value::Int(c.quest_points.into())),
        ("online", staff_online(c.online.as_ref())),
        ("lastSeenMs", Value::Int(c.last_seen_ms)),
        ("lastWorld", opt_int(c.last_world)),
        ("x", opt_int(c.x)),
        ("y", opt_int(c.y)),
        ("lastIp", opt_str(c.last_ip.as_deref())),
    ])
}

fn player_account(a: &PlayerAccount) -> Value {
    Value::object(vec![
        ("name", Value::str(a.name.as_str())),
        ("createdMs", Value::Int(a.created_ms)),
        ("creationIp", opt_str(a.creation_ip.as_deref())),
        ("formerNames", list(&a.former_names, former)),
        ("characters", list(&a.characters, player_character)),
    ])
}

/// `StaffReads.Player`.
pub fn player(p: &Player) -> Value {
    Value::object(vec![
        ("handle", Value::str(p.handle.as_str())),
        ("label", Value::str(p.label.as_str())),
        ("rank", Value::Int(p.rank.into())),
        ("groupName", Value::str(p.group_name.as_str())),
        ("bannedUntil", Value::Int(p.banned_until)),
        ("muteExpires", Value::Int(p.mute_expires)),
        ("globalMute", Value::Int(p.global_mute)),
        ("createdMs", Value::Int(p.created_ms)),
        ("onlineLimit", online_limit(&p.online_limit)),
        ("logins", list(&p.logins, login_view)),
        ("accounts", list(&p.accounts, player_account)),
        ("test", Value::Bool(p.test)),
    ])
}

fn slot(s: &Slot) -> Value {
    let opt_bool = |b: Option<bool>| b.map_or(Value::Null, Value::Bool);
    Value::object(vec![
        ("item", Value::Int(s.item.into())),
        ("amount", Value::Int(s.amount)),
        ("noted", opt_bool(s.noted)),
        ("worn", opt_bool(s.worn)),
    ])
}

fn equipped(e: &Equipped) -> Value {
    Value::object(vec![
        ("slot", Value::Int(e.slot.into())),
        ("item", Value::Int(e.item.into())),
        ("amount", Value::Int(e.amount)),
        ("noted", Value::Bool(e.noted)),
    ])
}

fn skill(s: &staff_reads::Skill) -> Value {
    Value::object(vec![
        ("current", Value::Int(s.current.into())),
        ("max", Value::Int(s.max.into())),
        ("experience", Value::Int(s.experience)),
    ])
}

fn quest(q: &staff_reads::Quest) -> Value {
    Value::object(vec![("id", Value::Int(q.id.into())), ("stage", Value::Int(q.stage.into()))])
}

fn kills(k: &staff_reads::Kills) -> Value {
    Value::object(vec![("npc", Value::Int(k.npc.into())), ("count", Value::Int(k.count.into()))])
}

/// `StaffReads.StoredCharacter`.
pub fn stored_character(c: &StoredCharacter) -> Value {
    Value::object(vec![
        ("account", Value::str(c.account.as_str())),
        ("realm", Value::str(c.realm.as_str())),
        ("x", Value::Int(c.x.into())),
        ("y", Value::Int(c.y.into())),
        ("fatigue", Value::Int(c.fatigue.into())),
        ("questPoints", Value::Int(c.quest_points.into())),
        ("combatStyle", Value::Int(c.combat_style.into())),
        ("inventory", list(&c.inventory, slot)),
        ("equipment", list(&c.equipment, equipped)),
        ("bank", list(&c.bank, slot)),
        ("skills", list(&c.skills, skill)),
        ("quests", list(&c.quests, quest)),
        ("kills", list(&c.kills, kills)),
        ("savedAtMs", Value::Int(c.saved_at_ms)),
        ("lastLoginWs", Value::Int(c.last_login_ws)),
        ("lastIp", opt_str(c.last_ip.as_deref())),
    ])
}

/// `StaffReads.CharacterIdentity`.
pub fn character_identity(c: &CharacterIdentity) -> Value {
    Value::object(vec![
        ("account", Value::str(c.account.as_str())),
        ("realm", Value::str(c.realm.as_str())),
        ("user", opt_str(c.user.as_deref())),
        ("label", opt_str(c.label.as_deref())),
        ("rank", Value::Int(c.rank.into())),
        ("groupName", Value::str(c.group_name.as_str())),
        ("ironMode", opt_int(c.iron_mode)),
        ("ironRestriction", opt_int(c.iron_restriction)),
        ("ironHcDeath", opt_int(c.iron_hc_death)),
        ("createdMs", Value::Int(c.created_ms)),
        ("lastLoginMs", Value::Int(c.last_login_ms)),
        ("lastLogoutMs", Value::Int(c.last_logout_ms)),
        ("online", staff_online(c.online.as_ref())),
        ("lastWorld", opt_int(c.last_world)),
        ("combatLevel", Value::Int(c.combat_level.into())),
        ("totalLevel", Value::Int(c.total_level.into())),
        ("creationIp", opt_str(c.creation_ip.as_deref())),
        ("lastIp", opt_str(c.last_ip.as_deref())),
    ])
}

/// `CharacterRow.Appearance`.
fn appearance(a: &Appearance) -> Value {
    Value::object(vec![
        ("hairColour", Value::Int(a.hair_colour.into())),
        ("topColour", Value::Int(a.top_colour.into())),
        ("trouserColour", Value::Int(a.trouser_colour.into())),
        ("skinColour", Value::Int(a.skin_colour.into())),
        ("headSprite", Value::Int(a.head_sprite.into())),
        ("bodySprite", Value::Int(a.body_sprite.into())),
        ("male", Value::Bool(a.male)),
    ])
}

/// `StaffReads.CharacterState`.
pub fn character_state(s: &CharacterState) -> Value {
    let preset = |p: &staff_reads::Preset| {
        Value::object(vec![
            ("preset", Value::Int(p.preset.into())),
            ("inventory", list(&p.inventory, slot)),
            ("equipment", list(&p.equipment, equipped)),
        ])
    };
    let cache = |e: &staff_reads::CacheEntry| {
        Value::object(vec![
            ("key", Value::str(e.key.as_str())),
            ("type", Value::str(e.r#type.as_str())),
            ("value", opt_str(e.value.as_deref())),
        ])
    };
    let p = &s.privacy;
    Value::object(vec![
        ("x", Value::Int(s.x.into())),
        ("y", Value::Int(s.y.into())),
        ("fatigue", Value::Int(s.fatigue.into())),
        ("questPoints", Value::Int(s.quest_points.into())),
        ("combatStyle", Value::Int(s.combat_style.into())),
        ("inventory", list(&s.inventory, slot)),
        ("equipment", list(&s.equipment, equipped)),
        ("bank", list(&s.bank, slot)),
        ("presets", list(&s.presets, preset)),
        ("skills", list(&s.skills, skill)),
        ("quests", list(&s.quests, quest)),
        ("kills", list(&s.kills, kills)),
        ("pkKills", Value::Int(s.pk_kills.into())),
        ("pkDeaths", Value::Int(s.pk_deaths.into())),
        ("npcKills", Value::Int(s.npc_kills.into())),
        ("cache", list(&s.cache, cache)),
        (
            "privacy",
            Value::object(vec![
                ("blockChat", Value::Int(p.block_chat.into())),
                ("blockPrivate", Value::Int(p.block_private.into())),
                ("blockTrade", Value::Int(p.block_trade.into())),
                ("blockDuel", Value::Int(p.block_duel.into())),
            ]),
        ),
        ("savedAtMs", Value::Int(s.saved_at_ms)),
        ("appearance", appearance(&s.appearance)),
    ])
}

/// `StaffReads.ListedCharacter`.
pub fn listed_character(c: &ListedCharacter) -> Value {
    Value::object(vec![
        ("account", Value::str(c.account.as_str())),
        ("user", opt_str(c.user.as_deref())),
        ("label", opt_str(c.label.as_deref())),
        ("rank", Value::Int(c.rank.into())),
        ("groupName", Value::str(c.group_name.as_str())),
        ("combatLevel", Value::Int(c.combat_level.into())),
        ("createdMs", Value::Int(c.created_ms)),
        ("lastLoginMs", Value::Int(c.last_login_ms)),
        ("online", staff_online(c.online.as_ref())),
        ("lastWorld", opt_int(c.last_world)),
        ("lastIp", opt_str(c.last_ip.as_deref())),
        ("formerName", opt_str(c.former_name.as_deref())),
    ])
}

/// `StaffReads.ListedLogin`.
pub fn listed_login(l: &ListedLogin) -> Value {
    Value::object(vec![
        ("provider", opt_str(l.provider.as_deref())),
        ("username", opt_str(l.username.as_deref())),
        ("displayName", opt_str(l.display_name.as_deref())),
        ("user", opt_str(l.user.as_deref())),
        ("label", opt_str(l.label.as_deref())),
        ("linkedMs", Value::Int(l.linked_ms)),
        ("lastUsedMs", Value::Int(l.last_used_ms)),
        ("test", Value::Bool(l.test)),
    ])
}

/// `StaffReads.Handover`.
pub fn handover(h: &Handover) -> Value {
    Value::object(vec![
        ("atMs", Value::Int(h.at_ms)),
        ("world", Value::Int(h.world.into())),
        ("gave", Value::Bool(h.gave)),
        ("other", opt_str(h.other.as_deref())),
        ("item", Value::Int(h.item.into())),
        ("noted", Value::Bool(h.noted)),
        ("amount", Value::Int(h.amount)),
        ("cause", opt_str(h.cause.as_deref())),
    ])
}

/// `ScriptFiles.File`.
pub fn script_file(f: &script_files::File) -> Value {
    Value::object(vec![
        ("path", Value::str(f.path.as_str())),
        ("version", Value::Int(f.version)),
        ("bytes", Value::Int(f.bytes.into())),
        ("updatedMs", Value::Int(f.updated_ms)),
        ("api", Value::Int(f.api.into())),
        ("stuck", Value::str(f.stuck.as_str())),
    ])
}

/// `ScriptFiles.Text`.
pub fn script_text(t: &script_files::Text) -> Value {
    Value::object(vec![
        ("path", Value::str(t.path.as_str())),
        ("version", Value::Int(t.version)),
        ("text", Value::str(t.text.as_str())),
        ("api", Value::Int(t.api.into())),
        ("stuck", Value::str(t.stuck.as_str())),
        ("original", opt_str(t.original.as_deref())),
        ("originalApi", opt_int(t.original_api)),
    ])
}

/// `HostedBots.Bot`.
pub fn bot(b: &Bot) -> Value {
    Value::object(vec![
        ("realm", Value::str(b.realm.as_str())),
        ("character", Value::str(b.character.as_str())),
        ("world", Value::Int(b.world.into())),
        ("entry", Value::str(b.entry.as_str())),
        ("files", Value::Object(b.files.iter().map(|(k, v)| (k.clone(), Value::Int(*v))).collect())),
        ("program", Value::str(b.program.as_str())),
        ("running", Value::Bool(b.running)),
        ("generation", Value::Int(b.generation)),
        ("state", Value::str(b.state.as_str())),
        ("reason", Value::str(b.reason.as_str())),
        ("stateMs", Value::Int(b.state_ms)),
        ("api", Value::Int(b.api.into())),
        ("updateError", Value::str(b.update_error.as_str())),
        ("lastStatus", opt_str(b.last_status.as_deref())),
    ])
}

/// A `MapSession`'s capabilities' keys, sorted.
pub fn capability_keys(s: &accounts::MapSession) -> Value {
    let mut keys: Vec<&str> = s.capabilities.iter().map(|c| c.key()).collect();
    keys.sort();
    Value::Array(keys.into_iter().map(Value::str).collect())
}
