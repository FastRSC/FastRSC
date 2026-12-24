//! `fastrsc.backbone.admin.StaffView`: what one staff member may see of what a read found, decided here and nowhere
//! else: every value a `StaffReads` read returns that could hold an address or a private message passes through one
//! of these methods, so no page or route built on the reads can show one to a group the deployment's rules
//! (`StaffRuleRows`) keep it from.
//!
//! - An address field ([`StaffView::ip`]) is none below [`Capability::SeePrivate`].
//! - A record's detail ([`StaffView::detail`]) loses, below it, every key that names an address (`ip`, `peer`, any
//!   key ending `_ip`) at any depth, and every address written in its text is masked: upstream's staff rows write
//!   some into their `extra` (SuperModerator.java:664, :673).
//! - A game log line ([`StaffView::line`]) is seen by its kind's capability: public and global chat and the live feed
//!   by [`Capability::LogsChat`], private messages by [`Capability::SeePrivate`], trades, generic lines and drops by
//!   [`Capability::LogsPlay`]. Global chat is logged as a private message to `Global$` (World.java:1087).

use crate::accounts::{Refusal, Refused};
use crate::json::Value;
use crate::staff_actor::StaffActor;
use fastrsc_java::regex::Pattern;
use fastrsc_server::staff::staff_rules::{Capability, StaffRules};
use std::sync::LazyLock;

/// The receiver global chat's lines are logged to, which no character can be named (`$` is no name's).
pub const GLOBAL: &str = "Global$";
pub const MASK: &str = "[ip]";

/// Four dotted numbers, not inside a longer dotted run of digits: a period after the address ends a sentence.
static IPV4: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::compile(r"(?<![0-9]|[0-9]\.)(?:\d{1,3}\.){3}\d{1,3}(?![0-9]|\.[0-9])").expect("the IPv4 pattern compiles")
});

/// An IPv6 address written out (three to seven colons), compressed after at least one group, or compressed at its
/// start (`::1`, `::ffff:a09:909`).
static IPV6: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::compile(concat!(
        "(?i)(?<![0-9a-f:])(?:(?:[0-9a-f]{1,4}:){3,7}[0-9a-f]{1,4}",
        "|(?:[0-9a-f]{1,4}:){1,6}:(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,5})?|::[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,6})(?![0-9a-f:])"
    ))
    .expect("the IPv6 pattern compiles")
});

/// Keys that name an address or a device beside the `ip` ones: the login history's (`LoginHistoryReads::ADMIN_FIELDS`).
const DEVICE: [&str; 5] = ["port", "forwardedfor", "forwarded_for", "clientuid", "client_uid"];

pub struct StaffView<'a> {
    rules: StaffRules,
    actor: &'a StaffActor,
    ips: bool,
}

impl<'a> StaffView<'a> {
    pub fn new(rules: StaffRules, actor: &'a StaffActor) -> StaffView<'a> {
        let ips = rules.allows(actor.group(), Capability::SeePrivate);
        StaffView { rules, actor, ips }
    }

    pub fn rules(&self) -> &StaffRules {
        &self.rules
    }

    pub fn allows(&self, c: Capability) -> bool {
        self.rules.allows(self.actor.group(), c)
    }

    /// Whether addresses are shown.
    pub fn ips(&self) -> bool {
        self.ips
    }

    /// `ip` where addresses are shown, else none.
    pub fn ip(&self, ip: Option<String>) -> Option<String> {
        if self.ips { ip } else { None }
    }

    /// `text` with every address in it masked where addresses are not shown.
    pub fn text(&self, text: Option<String>) -> Option<String> {
        match text {
            Some(t) if !self.ips => Some(mask(&t)),
            other => other,
        }
    }

    /// A record's detail as this staff member may see it: a new map, the original untouched. A value that is no map
    /// is none, as Java's null.
    pub fn detail(&self, detail: Option<&Value>) -> Option<Value> {
        let entries = detail?.as_map()?;
        let mut out = Value::map();
        for (k, v) in entries {
            if !self.ips && address(k) {
                continue;
            }
            out.put(k.clone(), self.value(v));
        }
        Some(out)
    }

    fn value(&self, v: &Value) -> Value {
        match v {
            Value::Map(_) => self.detail(Some(v)).unwrap_or(Value::Null),
            Value::List(l) => Value::List(l.iter().map(|x| self.value(x)).collect()),
            Value::Str(s) => Value::Str(self.text(Some(s.clone())).unwrap_or_default()),
            other => other.clone(),
        }
    }

    /// Whether a game log line of `kind` with `detail` is this staff member's to see.
    pub fn line(&self, kind: &str, detail: Option<&Value>) -> bool {
        match kind {
            "chat" | "live_feed" => self.allows(Capability::LogsChat),
            "private" => {
                if global(detail) {
                    self.allows(Capability::LogsChat)
                } else {
                    self.allows(Capability::SeePrivate)
                }
            }
            "trade" | "generic" | "drop" => self.allows(Capability::LogsPlay),
            _ => false,
        }
    }

    /// Refuses ([`Refusal::Forbidden`]) unless this staff member holds `c`.
    pub fn require(&self, c: Capability) -> Result<(), Refused> {
        if !self.allows(c) {
            return Err(Refused::new(
                Refusal::Forbidden,
                format!("{}'s group ({}) may not {}", self.actor.name(), self.actor.group(), c.key()),
            ));
        }
        Ok(())
    }
}

/// Every address in `text` masked: the IPv4 ones, then the IPv6 ones of what is left.
pub fn mask(text: &str) -> String {
    let v4 = IPV4.replace_all(text, MASK).expect("the IPv4 pattern runs");
    IPV6.replace_all(&v4, MASK).expect("the IPv6 pattern runs")
}

/// Whether a detail's key names an address or a device.
pub fn address(key: &str) -> bool {
    let k = key.to_lowercase();
    k == "ip" || k == "peer" || k.ends_with("_ip") || k.ends_with("ip_address") || DEVICE.contains(&k.as_str())
}

pub fn global(detail: Option<&Value>) -> bool {
    detail.and_then(|d| d.get("receiver")).and_then(Value::as_str) == Some(GLOBAL)
}
