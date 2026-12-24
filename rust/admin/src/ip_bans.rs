//! `fastrsc.backbone.admin.IpBans`: the deployment's IP bans and IP mutes for the staff pages (`ip_sanctions`,
//! D-ip-sanctions-shared): those held read, and a host banned or muted, or its ban or mute lifted, as `::ipban` and
//! `::ipmute` do (SuperModerator.java:499-594, :601-677), for a staff member whose group holds
//! [`Capability::IpSanctions`] under the deployment's rules; below it refused ([`Refusal::Forbidden`]). A read is a
//! staff read (`StaffReads::ip_sanctions`). A change is the store's as a world's is ([`ip_sanctions::set`]): the
//! kind's version bumped, a staff row by the staff member with the session and the address, and an order every running
//! world applies at its next tick boundary.

use std::sync::{Arc, LazyLock, Weak};

use fastrsc_addresses::client_addresses;
use fastrsc_backbone::database::Database;
use fastrsc_backbone::sql::{Conn, P, SqlError, get};
use fastrsc_backbone::store::{account_rows, ip_sanctions};
use fastrsc_java::regex::Pattern;
use fastrsc_server::fault::Fault;
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::persist::character_store::{AccountChange, Flag, FlagChange, FlagMode};
use fastrsc_server::social::staff_order::StaffOrder;
use fastrsc_server::staff::sanction_reach::{self, Kind};
use fastrsc_server::staff::staff_rules::{ADMIN, Capability, OWNER, USER};

use crate::accounts::{self, Accounts, Clock, Error, Refusal, refuse};
use crate::json::{self, Value};
use crate::staff_actor::StaffActor;
use crate::staff_rule_rows;
use crate::users;

/// `IpBans.Held`: a host held, none to those who may not see addresses: -1 for good, else its end in wall ms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub host: Option<String>,
    pub until: i64,
}

/// `IpBans.Lists`: the hosts banned and muted, each in host order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lists {
    pub bans: Vec<Held>,
    pub mutes: Vec<Held>,
}

/// `IpBans.Sanctioned`: a host banned or muted: the host, its end (-1 for good, 0 lifted, else wall ms), the account
/// it was found by (or none), and whether the staff member may see the host, an address ([`Capability::SeePrivate`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sanctioned {
    pub host: String,
    pub until: i64,
    pub account: Option<String>,
    pub shown: bool,
}

/// StringUtil.java:234-248, as `::ipban` tests its argument (SuperModerator.java:510).
static IPV4: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::compile(r"^(([01]?\d\d?|2[0-4]\d|25[0-5])\.){3}([01]?\d\d?|2[0-4]\d|25[0-5])$")
        .expect("the IPv4 pattern compiles")
});
static IPV6: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::compile(r"^(?:[0-9a-fA-F]{1,4}:){7}[0-9a-fA-F]{1,4}$").expect("the IPv6 pattern compiles")
});
static IPV6_COMPRESSED: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::compile(r"^((?:[0-9A-Fa-f]{1,4}(?::[0-9A-Fa-f]{1,4})*)?)::((?:[0-9A-Fa-f]{1,4}(?::[0-9A-Fa-f]{1,4})*)?)$")
        .expect("the compressed IPv6 pattern compiles")
});
const MAX_FIELD: usize = 128;

fn matches(p: &Pattern, t: &str) -> Result<bool, Error> {
    p.matches(t).map_err(|e| Error::Thrown(Fault::illegal_state(format!("{e:?}"))))
}

pub struct IpBans {
    accounts: Weak<Accounts>,
    db: Database,
    clock: Clock,
}

impl IpBans {
    pub(crate) fn new(accounts: Weak<Accounts>, db: Database, clock: Clock) -> IpBans {
        IpBans { accounts, db, clock }
    }

    fn accounts(&self) -> Arc<Accounts> {
        self.accounts.upgrade().expect("the IP bans' accounts outlive them")
    }

    /// The hosts held now, for `staff`.
    pub fn lists(&self, staff: &StaffActor) -> Result<Lists, Error> {
        self.accounts().staff_reads().ip_sanctions(staff, (self.clock)())
    }

    /// `target`, an IP address or an account's name, banned (`mute` false) or muted for `asked` minutes, -1 for good,
    /// 0 lifting it, by `staff`, with the commands' rules: below Admin, where the rules give the capability, no lift,
    /// none for good and none past a day (SuperModerator.java:540-553, :644-655). An account's name stands for the
    /// address its most recent character last logged in from, or was made from as `resolveIpFromUsername` chooses
    /// (:287-309): none for no such account or character, nor a webclient-only one. A staff member of a rank at or
    /// above the staff member's is refused, online or not (:555-558, :657-660); a ban kicks the account named where it
    /// plays, as the command kicks its target online (:561-575). 127.0.0.1 is never held, nor, as on the worlds, an
    /// address that names no host (0.0.0.0) or, under `public_clients_only`, one not public
    /// ([`client_addresses::relatable`]),
    /// a deliberate deviation (design §2, D-related-addresses).
    /// A host is held by its key ([`client_addresses::sanction_key`]), an IPv6 one by its /56,
    /// a deliberate deviation (design §2, D-ipv6-sanction-prefix).
    /// Below Admin a host held past what they may give is neither lifted nor shortened ([`sanction_reach`]), and a
    /// ban for good needs a fresh sign-in, as a user's does; an address found by an account's name is answered only to
    /// those who see addresses. A lifted mute lifts every mute of the accounts last logged in from the host
    /// (`unmutePlayersByLoginIp`, :669), and each world lifts its players online from it (U109).
    pub fn set(
        &self,
        staff: &StaffActor,
        mute: bool,
        target: Option<&str>,
        asked: i64,
        reason: Option<&str>,
    ) -> Result<Sanctioned, Error> {
        let noun = if mute { "mute" } else { "ban" };
        let t = fastrsc_java::string::strip(target.unwrap_or(""));
        if t.is_empty() {
            return refuse(Refusal::Rules, format!("You must enter an IP address or username to {noun}."));
        }
        let minutes = users::length(asked, &format!("IP {noun}"))?;
        let why = fastrsc_java::string::strip(reason.unwrap_or(""));
        if fastrsc_java::string::length(why) > MAX_FIELD {
            return refuse(Refusal::Rules, format!("a reason is at most {MAX_FIELD} characters"));
        }
        let now = (self.clock)();
        let accounts = self.accounts();
        let mut after = Vec::new();
        let out = accounts::tx(&self.db, |c| {
            after.clear();
            let needs = Capability::IpSanctions;
            let rules = staff_rule_rows::read_in(c)?;
            if !rules.allows(staff.group(), needs) {
                return refuse(
                    Refusal::Forbidden,
                    format!("{}'s group ({}) may not {}", staff.name(), staff.group(), needs.key()),
                );
            }
            if !is_admin(staff.group()) {
                if minutes == 0 {
                    return refuse(Refusal::Forbidden, format!("You are not allowed to un{noun} users."));
                }
                if minutes == -1 {
                    return refuse(Refusal::Forbidden, format!("You are not allowed to permanently {noun} users."));
                }
                if minutes > 1440 {
                    return refuse(Refusal::Forbidden, format!("You are not allowed to {noun} for more than a day."));
                }
            }
            let mut host: String;
            let mut found: Option<Found> = None;
            if matches(&IPV4, t)? || matches(&IPV6, t)? || matches(&IPV6_COMPRESSED, t)? {
                host = t.to_string();
            } else if t.contains('/') || t.contains(':') {
                // An address in another form, no account's name (D-ipv6-sanction-prefix): a prefix at most the /56 a
                // hold covers.
                host = address(t, noun)?;
            } else {
                let f = found_by(c, &t.replace('.', " "), accounts.public_only())?;
                host = f.host.clone();
                // Tested on the stored rank whether or not the account is online, where the command tests a target
                // online on its world alone (SuperModerator.java:555-558, :657-660).
                if f.rank != USER && staff.group() >= f.rank {
                    return refuse(
                        Refusal::Forbidden,
                        format!("You can not {noun} a staff member of equal or greater rank."),
                    );
                }
                found = Some(f);
            }
            if client_addresses::canonical(&host).is_some_and(|h| h == "127.0.0.1") {
                return refuse(
                    Refusal::Rules,
                    format!("127.0.0.1 is never IP {}", if mute { "muted" } else { "banned" }),
                );
            }
            if !client_addresses::relatable(&host, accounts.public_only()) {
                return refuse(
                    Refusal::Rules,
                    format!(
                        "{host} is never IP {}: {}",
                        if mute { "muted" } else { "banned" },
                        if client_addresses::relatable(&host, false) {
                            "not a public address"
                        } else {
                            "it names no host"
                        }
                    ),
                );
            }
            host = client_addresses::sanction_key(&host).ok_or_else(Fault::null_pointer)?;
            if !mute && minutes == -1 {
                users::stepped_up(staff, now)?;
            }
            let until = if minutes == -1 || minutes == 0 { minutes } else { users::plus(now, minutes)? };
            let shown = found.is_none() || rules.allows(staff.group(), Capability::SeePrivate);
            let kind = if mute { Kind::IpMute } else { Kind::IpBan };
            if sanction_reach::refused(
                kind,
                staff.group(),
                stored(c, mute, &host)?,
                if until == 0 { now } else { until },
                now,
            ) {
                let who = match &found {
                    Some(f) if !shown => format!("{}'s last address", f.name),
                    _ => format!("IP {host}"),
                };
                return refuse(Refusal::InForce, sanction_reach::line(&who, kind));
            }
            let o = ip_sanctions::set(c, mute, &host, until, 0)?;
            accounts.within(c, &mut after, ip_sanctions::order(StaffOrder::IpSanctioned(o))?)?;
            let mut d = Value::map();
            d.put("ip", host.as_str());
            d.put("minutes", minutes);
            d.put("until_ms", until);
            if !why.is_empty() {
                d.put("reason", why);
            }
            d.put("session", staff.session());
            d.put("peer", staff.peer());
            account_rows::staff_row_of_user(
                c,
                0,
                found.as_ref().map(|f| f.account),
                Some(staff.name()),
                None,
                Some(staff.user_id()),
                found.as_ref().map(|f| f.user),
                Some(if mute { "ipmute" } else { "ipban" }),
                &json::write(&d),
            )?;
            if let Some(f) = found.as_ref().filter(|f| !mute && minutes != 0 && f.online) {
                let change = AccountChange {
                    username: f.name.clone(),
                    rank: None,
                    banned: None,
                    flags: Vec::new(),
                    kick: true,
                    issuer: Some(staff.name().to_string()),
                    action: "kick".to_string(),
                    password_of: None,
                    command: None,
                };
                account_rows::change(c, &change, 0, &mut |c, m| accounts.within(c, &mut after, m), None)?;
            }
            if mute && minutes == 0 {
                for name in last_logged_in_from(c, &host)? {
                    let change = AccountChange {
                        username: name,
                        rank: None,
                        banned: None,
                        flags: vec![
                            FlagChange {
                                flag: Flag::MuteExpires,
                                value: CacheValue::Long(0),
                                mode: FlagMode::Update,
                                expected: CacheValue::Null,
                            },
                            FlagChange {
                                flag: Flag::GlobalMute,
                                value: CacheValue::Long(0),
                                mode: FlagMode::Update,
                                expected: CacheValue::Null,
                            },
                        ],
                        kick: false,
                        issuer: Some(staff.name().to_string()),
                        action: "unmute by IP".to_string(),
                        password_of: None,
                        command: None,
                    };
                    account_rows::change(c, &change, 0, &mut |c, m| accounts.within(c, &mut after, m), None)?;
                }
            }
            Ok(Sanctioned { host, until, account: found.map(|f| f.name), shown })
        })?;
        accounts.flush(after)?;
        Ok(out)
    }
}

/// `t`, an address with a port, in brackets, or with a prefix: an IPv6 prefix of /56 or longer, which the /56 a hold
/// covers takes in; anything else refused, saying why.
fn address(t: &str, noun: &str) -> Result<String, Error> {
    if let Some(slash) = t.rfind('/') {
        let bits = &t[slash + 1..];
        if !t.contains(':') {
            return refuse(Refusal::Rules, format!("An IPv4 {noun} holds one address: {t} names a range."));
        }
        let digits = !bits.is_empty() && bits.len() <= 3 && bits.bytes().all(|b| b.is_ascii_digit());
        // `bits` is one to three digits where it is parsed, which always parse.
        if !digits || !(56..=128).contains(&bits.parse::<i32>().unwrap_or(0)) {
            return refuse(
                Refusal::Rules,
                format!("An IPv6 {noun} holds the /56 an address is in: {t} names a wider range, or no prefix."),
            );
        }
    }
    if client_addresses::canonical(t).is_none() {
        return refuse(Refusal::Rules, format!("{t} is not an IP address or a username."));
    }
    Ok(t.to_string())
}

/// The host's stored end of the kind: -1 for good, 0 for none.
fn stored(c: &mut Conn, mute: bool, host: &str) -> Result<i64, SqlError> {
    let rows = c.query(
        "SELECT coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = ? AND host = ?",
        &[P::str(if mute { "mute" } else { "ban" }), P::str(host)],
    )?;
    match rows.first() {
        Some(rs) => get::long(rs, 1),
        None => Ok(0),
    }
}

/// An account found by its name: the address it stands for, its user's rank, and whether a world holds it.
struct Found {
    account: i64,
    user: i64,
    name: String,
    host: String,
    rank: i32,
    online: bool,
}

/// `found`.
fn found_by(c: &mut Conn, name: &str, public_only: bool) -> Result<Found, Error> {
    let rows = c.query(
        "SELECT a.id, a.user_id, a.username, u.rank, EXISTS (SELECT 1 FROM game_sessions s WHERE s.account_id = a.id AND s.world IS NOT NULL), ch.last_ip, a.creation_ip FROM accounts a JOIN users u ON u.id = a.user_id JOIN LATERAL (SELECT * FROM characters x WHERE x.account_id = a.id ORDER BY x.last_login_ws DESC, x.id LIMIT 1) ch ON true WHERE lower(a.username) = lower(?)",
        &[P::str(name)],
    )?;
    let Some(rs) = rows.first() else {
        return refuse(Refusal::NotFound, format!("No player found with the username {name}."));
    };
    let login = get::opt_string(rs, 6)?;
    let creation = get::opt_string(rs, 7)?;
    let Some(host) = resolve(login.as_deref(), creation.as_deref(), public_only) else {
        return refuse(Refusal::Rules, format!("{} was a webclient-only player.", get::string(rs, 3)?));
    };
    Ok(Found {
        account: get::long(rs, 1)?,
        user: get::long(rs, 2)?,
        name: get::string(rs, 3)?,
        host,
        rank: get::int(rs, 4)?,
        online: get::bool(rs, 5)?,
    })
}

/// `resolveIpFromUsername`'s choice (SuperModerator.java:287-309): none for a webclient-only character.
pub(crate) fn resolve(login_ip: Option<&str>, creation_ip: Option<&str>, public_only: bool) -> Option<String> {
    // A null address reads as none, as "" does (`ClientAddresses.canonical`): neither relates anyone.
    users::addresses(login_ip.unwrap_or(""), creation_ip.unwrap_or(""), public_only).into_iter().next()
}

/// The accounts one of whose characters, in any realm, last logged in from `host`, or from any address its hold held
/// ([`client_addresses::held`]), an IPv6 one's /56,
/// a deliberate deviation (design §2, D-ipv6-sanction-prefix).
fn last_logged_in_from(c: &mut Conn, host: &str) -> Result<Vec<String>, SqlError> {
    let mut out = Vec::new();
    for rs in c.query(
        "SELECT DISTINCT a.id, a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE ch.last_ip = ANY (?) ORDER BY a.id",
        &[P::Texts(client_addresses::held(host))],
    )? {
        out.push(get::string(&rs, 2)?);
    }
    Ok(out)
}

/// Upstream's `isAdmin`: Admin and Owner (Player.java:1998-2000).
fn is_admin(group: i32) -> bool {
    group == OWNER || group == ADMIN
}
