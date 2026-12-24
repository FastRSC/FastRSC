//! `fastrsc.server.staff.StaffCommands`: the staff commands a deployment turns off, a deliberate deviation (design
//! §2, D-staff-commands).
//!
//! A key `staff_command_<name>: on|off` names a command by its name in the deployment's list, and switches the whole
//! branch that takes it: its aliases follow it. Each key is on unless set. A key that names no command, an alias, or
//! a value other than `on` or `off` is refused as the world boots. The table holds every branch of the six plugins'
//! `onCommand` chains, in their order, but `Admins`'s `::follow`, a test command of this server's; `::possess`'s
//! branch is split so that `::possessnpc` and its two aliases have a key of their own, and the `Event` plugin's
//! branch for one account follows `::bank`. A name two branches of a plugin take is the first's.
//!
//! `staff_auction_delete: on|off` is the auction house's staff delete, and an admin's cancel of another's listing,
//! which is one (D-auction-staff-cancel); off answered as a non-moderator's.

use super::staff_rules::{Capability, StaffRules};
use crate::fault::Fault;
use fastrsc_java::string as jstr;
use fastrsc_world::config::{ConfSettings, ConfigException};
use std::collections::BTreeSet;

/// The keys' prefix.
pub const PREFIX: &str = "staff_command_";
/// The auction house's staff delete.
pub const AUCTION_DELETE: &str = "staff_auction_delete";
/// The staff items' keys' prefix.
pub const ITEM_PREFIX: &str = "staff_item_";

/// The staff powers of items and of what staff use them on, each switched by `staff_item_<name>: on|off`, a
/// deliberate deviation (design §2, D-staff-items): off, the staff member is answered as a player is. Sorted.
pub const ITEMS: [&str; 5] = ["biggum", "fluffs", "partychest", "resetcrystal", "superchisel"];

/// The upstream package of the staff command plugins.
pub const PLUGINS: &str = "com.openrsc.server.plugins.authentic.commands.";
const PLAYER_MOD: &str = "PlayerModerator";
const MOD: &str = "Moderator";
const SUPER_MOD: &str = "SuperModerator";
const ADMIN: &str = "Admins";
const EVENT: &str = "Event";
const DEV: &str = "Development";

/// A branch of a plugin's chain, or the part of it a key switches: the plugin class's simple name, the names it
/// takes, lower-case as the command trigger gives them, the key's first unless it is another plugin's, and whether
/// each name is a prefix (`command.toLowerCase().startsWith`) rather than the whole name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Branch {
    pub plugin: &'static str,
    pub names: &'static [&'static str],
    pub prefix: bool,
}

impl Branch {
    /// The command's name in the keys.
    pub fn key(&self) -> &'static str {
        self.names[0]
    }
}

const fn named(plugin: &'static str, names: &'static [&'static str]) -> Branch {
    Branch { plugin, names, prefix: false }
}

const fn prefix(plugin: &'static str, names: &'static [&'static str]) -> Branch {
    Branch { plugin, names, prefix: true }
}

/// Every branch, by plugin in upstream's order of the files' chains.
pub const BRANCHES: &[Branch] = &[
    named(PLAYER_MOD, &["gmute"]),
    named(PLAYER_MOD, &["ungmute"]),
    named(PLAYER_MOD, &["mute"]),
    named(PLAYER_MOD, &["unmute"]),
    named(PLAYER_MOD, &["muteall"]),
    named(PLAYER_MOD, &["unmuteall"]),
    named(PLAYER_MOD, &["alert"]),
    named(PLAYER_MOD, &["set_icon"]),
    named(PLAYER_MOD, &["redhat", "rhel"]),
    named(PLAYER_MOD, &["robe", "setrobe", "setrobes"]),
    named(PLAYER_MOD, &["becomenpc", "morph", "morphnpc"]),
    named(PLAYER_MOD, &["becomegod"]),
    named(PLAYER_MOD, &["speaktongues"]),
    named(PLAYER_MOD, &["restorehumanity", "resetappearance"]),
    named(PLAYER_MOD, &["become"]),
    named(PLAYER_MOD, &["check"]),
    named(PLAYER_MOD, &["uptime"]),
    named(MOD, &["say"]),
    named(MOD, &["summon"]),
    named(MOD, &["info", "about"]),
    named(MOD, &["inventory"]),
    named(MOD, &["bank"]),
    named(MOD, &["announcement", "announce", "anouncement", "anounce"]),
    named(MOD, &["systemmessage", "sysmes"]),
    named(MOD, &["kick"]),
    named(MOD, &["stayin"]),
    named(MOD, &["wilderness"]),
    named(MOD, &["queuesleepword", "qs", "queuesleepwordspecial", "qss"]),
    named(MOD, &["listspecialsleepwords", "qssls", "lsqss"]),
    named(MOD, &["forcesleep"]),
    prefix(MOD, &["defineslot"]),
    prefix(MOD, &["tpnpc"]),
    named(MOD, &["ban"]),
    named(MOD, &["unban"]),
    named(MOD, &["renameplayer", "rename", "rp", "rn", "ren", "renameuser", "renamechar"]),
    named(MOD, &["badname", "offensivename", "inappropriatename"]),
    named(MOD, &["freename", "releasename", "freeusername"]),
    named(MOD, &["quest", "getquest", "checkquest"]),
    named(MOD, &["getcache", "gcache", "checkcache"]),
    named(MOD, &["fatigue"]),
    named(MOD, &["removeformername"]),
    named(MOD, &["appearance", "changeappearance"]),
    named(MOD, &["summonall"]),
    named(MOD, &["returnall"]),
    named(MOD, &["jail"]),
    named(MOD, &["release"]),
    named(MOD, &["addbadword"]),
    named(MOD, &["removebadword"]),
    named(MOD, &["addgoodword"]),
    named(MOD, &["removegoodword"]),
    named(MOD, &["syncgoodwordsbadwords", "sgb"]),
    named(MOD, &["addalertword"]),
    named(MOD, &["removealertword"]),
    named(MOD, &["togglespacefiltering"]),
    named(MOD, &["gettutorial"]),
    named(MOD, &["toggletutorial"]),
    named(MOD, &["babymode"]),
    named(MOD, &["reloadsslcert", "refreshsslcert"]),
    named(SUPER_MOD, &["setcache", "scache", "storecache"]),
    named(SUPER_MOD, &["deletecache", "dcache", "removecache", "rcache"]),
    named(SUPER_MOD, &["setquest", "queststage", "setqueststage", "resetquest", "resetq"]),
    named(SUPER_MOD, &["questcomplete", "questcom"]),
    named(SUPER_MOD, &["completeallquests"]),
    named(SUPER_MOD, &["viewipbans"]),
    named(SUPER_MOD, &["unbanall"]),
    named(SUPER_MOD, &["banall"]),
    named(SUPER_MOD, &["ipban", "banip"]),
    named(SUPER_MOD, &["syncipbans", "sip"]),
    named(SUPER_MOD, &["viewipmutes"]),
    named(SUPER_MOD, &["ipmute", "muteip"]),
    named(SUPER_MOD, &["syncipmutes", "sipm"]),
    named(SUPER_MOD, &["ipcount"]),
    named(SUPER_MOD, &["simlogin"]),
    named(SUPER_MOD, &["simregister"]),
    named(SUPER_MOD, &["cleanidle", "cleanidleconns", "cleanidleconnections"]),
    named(ADMIN, &["saveall"]),
    named(ADMIN, &["holidaydrop"]),
    named(ADMIN, &["stopholidaydrop", "cancelholidaydrop", "christmasiscancelled"]),
    named(ADMIN, &["cabbagehalloweendrop"]),
    named(ADMIN, &["restart"]),
    named(ADMIN, &["grounditem", "gi", "gitem"]),
    named(ADMIN, &["removegrounditem", "rgi", "rgitem", "rgrounditem", "removegi", "removegitem"]),
    named(ADMIN, &["shutdown"]),
    named(ADMIN, &["update"]),
    named(ADMIN, &["clearipbans"]),
    named(ADMIN, &["viewipban", "checkipban"]),
    named(ADMIN, &["viewipbanslist", "viewipbanlist", "checkipbanslist", "checkipbanlist"]),
    named(ADMIN, &["clearipmutes"]),
    named(ADMIN, &["viewipmute", "checkipmute"]),
    named(ADMIN, &["viewipmuteslist", "viewipmutelist", "checkipmuteslist", "checkipmutelist"]),
    named(ADMIN, &["fixloggedincount"]),
    named(ADMIN, &["getloggedincount"]),
    named(ADMIN, &["item"]),
    named(ADMIN, &["ritem"]),
    named(ADMIN, &["rbitem"]),
    named(ADMIN, &["swapitem"]),
    named(ADMIN, &["certeditem", "noteditem"]),
    named(ADMIN, &["bankitem", "bitem", "addbank"]),
    named(ADMIN, &["fillbank"]),
    named(ADMIN, &["unfillbank"]),
    named(ADMIN, &["quickauction"]),
    named(ADMIN, &["quickbank"]),
    named(ADMIN, &["beastmode"]),
    named(ADMIN, &["heal"]),
    named(ADMIN, &["recharge", "healprayer", "healp"]),
    named(ADMIN, &["hp", "sethp", "hits", "sethits"]),
    named(ADMIN, &["prayer", "setprayer"]),
    named(ADMIN, &["kill"]),
    named(ADMIN, &["damage", "dmg"]),
    named(ADMIN, &["wipeinventory", "wipeinv"]),
    named(ADMIN, &["wipebank"]),
    named(ADMIN, &["massitem"]),
    named(ADMIN, &["massnpc"]),
    named(ADMIN, &["playertalk"]),
    named(ADMIN, &["smitenpc", "damagenpc", "dmgnpc"]),
    named(ADMIN, &["npcevent"]),
    named(ADMIN, &["chickenevent"]),
    named(ADMIN, &["stopnpcevent", "cancelnpcevent", "stopchickenevent"]),
    named(ADMIN, &["getnpcevent", "checknpcevent"]),
    named(ADMIN, &["wildrule"]),
    named(ADMIN, &["freezexp", "freezeexp", "freezeexperience"]),
    named(ADMIN, &["shootme"]),
    named(ADMIN, &["npcrangeevent"]),
    named(ADMIN, &["npcfightevent"]),
    named(ADMIN, &["npcrangedlvl"]),
    named(ADMIN, &["getnpcstats"]),
    named(ADMIN, &["strpotnpc"]),
    named(ADMIN, &["combatstylenpc"]),
    named(ADMIN, &["combatstyle"]),
    named(ADMIN, &["setnpcstats"]),
    named(ADMIN, &["skull", "unskull", "rskull"]),
    named(ADMIN, &["npcrangeevent2"]),
    named(ADMIN, &["ip"]),
    named(ADMIN, &["yoptin"]),
    named(ADMIN, &["spawnnpc"]),
    named(ADMIN, &["winterholidayevent", "toggleholiday"]),
    named(ADMIN, &["santaclausiscomingtotown"]),
    named(ADMIN, &["resetevent"]),
    named(ADMIN, &["stopresetevent", "cancelresetevent"]),
    named(ADMIN, &["givemodtools"]),
    named(ADMIN, &["givetools"]),
    named(ADMIN, &["lemons", "lemon"]),
    named(ADMIN, &["setmaxplayersperip", "smppi"]),
    named(ADMIN, &["setmaxconnectionsperip", "smcpi"]),
    named(ADMIN, &["setmaxconnectionspersecond", "smcps"]),
    named(ADMIN, &["stockgroup"]),
    named(ADMIN, &["setpidshuffleinterval"]),
    named(ADMIN, &["unhash"]),
    named(ADMIN, &["hash"]),
    named(ADMIN, &["setglobalcooldown"]),
    named(ADMIN, &["setgloballevelreq"]),
    named(ADMIN, &["xpstat", "xpstats", "setxpstat", "setxpstats", "setxp"]),
    named(ADMIN, &["stat", "stats", "setstat", "setstats"]),
    named(ADMIN, &["reloadworld", "reloadland"]),
    named(ADMIN, &["copypassword", "copypass", "copypw"]),
    named(ADMIN, &["setdowntimereportmillis", "sddrmdbr"]),
    named(ADMIN, &["setmonitortimeoutmillis", "smtm"]),
    named(ADMIN, &["sqlerrorreportingtest"]),
    named(ADMIN, &["setmonitorip", "mip", "smip", "monitorip"]),
    named(ADMIN, &["setmonitorautomaticshutdown", "mas", "smas", "monitorautomaticshutdown"]),
    named(EVENT, &["teleport", "tp", "tele", "town", "goto", "tpto", "teleportto", "tpat"]),
    named(EVENT, &["rftele", "rtele", "ftele"]),
    named(EVENT, &["return"]),
    named(EVENT, &["blink"]),
    named(EVENT, &["invisible", "invis"]),
    named(EVENT, &["norender", "renderself"]),
    named(EVENT, &["invulnerable", "invul"]),
    named(EVENT, &["seers", "toggleseers", "partyhall", "togglepartyhall"]),
    named(EVENT, &["eventchest"]),
    named(EVENT, &["stoppvpevent"]),
    named(EVENT, &["setpvpevent", "startpvpevent"]),
    named(EVENT, &["setgroup", "setrank", "group", "rank"]),
    named(EVENT, &["bank", "quickbank"]),
    named(
        EVENT,
        &[
            "currentstat",
            "currentstats",
            "setcurrentstat",
            "setcurrentstats",
            "curstat",
            "curstats",
            "setcurstat",
            "setcurstats",
        ],
    ),
    named(EVENT, &["possess", "pos", "pr", "possessrandom", "possessnext", "pn"]),
    named(EVENT, &["possessnpc", "pnpc", "posnpc"]),
    named(EVENT, &["lain", "leapaboutinstantnavigator", "hellonavi", "becomelain", "navi"]),
    named(EVENT, &["npctalk", "npcsay"]),
    named(EVENT, &["setpidless", "setpidlesscatching"]),
    named(EVENT, &["groupteleport", "grouptele", "grouptp", "groupteleportto", "groupteleto", "grouptpto"]),
    named(EVENT, &["returngroup"]),
    named(EVENT, &["shufflepid", "pidshuffle"]),
    named(EVENT, &["npckills"]),
    named(EVENT, &["reset"]),
    named(EVENT, &["weird", "weirdplayer", "stay"]),
    named(DEV, &["createnpc", "radiusnpc", "cnpc", "cpc"]),
    named(DEV, &["removenpc", "rpc", "rnpc"]),
    named(DEV, &["removescenery", "removeobject", "robject", "rscenery"]),
    named(
        DEV,
        &["createscenery", "createobject", "cobject", "addobject", "aobject", "cscenery", "addscenery", "ascenery"],
    ),
    named(
        DEV,
        &[
            "createboundary",
            "createwallobject",
            "cwallobject",
            "addwallobject",
            "awallobject",
            "cboundary",
            "addboundary",
            "aboundary",
        ],
    ),
    named(DEV, &["rotatescenery", "rotateobject"]),
    named(DEV, &["tile"]),
    named(DEV, &["debugregion"]),
    named(DEV, &["coords"]),
    named(DEV, &["serverstats"]),
    named(DEV, &["error"]),
    named(DEV, &["droptest"]),
    named(DEV, &["fishingrate"]),
    named(DEV, &["setcombatstyle"]),
    named(DEV, &["protodarts"]),
    named(DEV, &["lograte"]),
    named(DEV, &["points"]),
    named(DEV, &["sound"]),
    named(DEV, &["cyclescenery"]),
    named(DEV, &["cycleclothing"]),
    named(DEV, &["abort"]),
    named(DEV, &["getappearance"]),
    named(DEV, &["boundarydemo"]),
    named(DEV, &["scenerydemo"]),
    named(DEV, &["filtertest"]),
];

/// The simple name of a staff plugin's upstream class name, when it is in [`PLUGINS`].
fn simple(plugin: &str) -> Option<&str> {
    plugin.strip_prefix(PLUGINS)
}

/// Whether `name` is a command's key.
pub fn is_key(name: &str) -> bool {
    BRANCHES.iter().any(|b| b.key() == name)
}

/// Every command's key name, in the table's order, each once.
pub fn keys() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for b in BRANCHES {
        if !out.contains(&b.key()) {
            out.push(b.key());
        }
    }
    out
}

/// The key of the command an alias names: the last branch's that takes the name, of a name that is no key.
fn alias(name: &str) -> Option<&'static str> {
    if is_key(name) {
        return None;
    }
    BRANCHES.iter().rev().find(|b| b.names.contains(&name)).map(|b| b.key())
}

/// The key of the branch of `plugin` that takes `command`, or none for a name it has no branch for.
///
/// `plugin` is the plugin's upstream class name; `command` the command as the trigger gives it, lower-case.
pub fn key_of(plugin: &str, command: &str) -> Option<&'static str> {
    let plugin = simple(plugin)?;
    let mut any = false;
    for b in BRANCHES.iter().filter(|b| b.plugin == plugin && !b.prefix) {
        any = true;
        if b.names.contains(&command) {
            return Some(b.key());
        }
    }
    // A plugin with prefix branches alone has no branch by name, and so none at all.
    if !any {
        return None;
    }
    BRANCHES
        .iter()
        .filter(|b| b.plugin == plugin && b.prefix)
        .find(|b| b.names.iter().any(|n| command.starts_with(n)))
        .map(|b| b.key())
}

/// Whether a player of `group` passes the rank test of `plugin`, a staff plugin's upstream class name:
/// `isPlayerMod`, `isMod`, `isSuperMod`, `isAdmin`, `isEvent` or `isDev` (Player.java:1998-2020;
/// PlayerModerator.java:40-42, Moderator.java:49-51, SuperModerator.java:37-39, Admins.java:86-88,
/// Event.java:124-126, Development.java:40-42).
pub fn plugin_reaches(plugin: &str, group: i32) -> bool {
    let admin = group == 0 || group == 1;
    let super_mod = admin || group == 2;
    let moderator = super_mod || group == 3;
    let dev = admin || group == 5;
    match plugin.rsplit('.').next().unwrap_or(plugin) {
        PLAYER_MOD => moderator || group == 8,
        MOD => moderator,
        SUPER_MOD => super_mod,
        ADMIN => admin,
        EVENT => moderator || dev || group == 7,
        DEV => dev,
        _ => false,
    }
}

/// The commands that ask the staff capability the website asks for the same action ([`StaffRules`]), in place of
/// their plugin's rank test, by key; each default is that test's least group, so with no `staff_rules` row every
/// command runs for the groups its plugin's test lets through. A `staff_rules` row moves the command with the
/// website's button, a deliberate deviation (design §2, D-staff-rules-in-game). Every other branch keeps its
/// plugin's test.
pub const CAPABILITIES: &[(&str, Capability)] = &[
    ("ban", Capability::Ban),
    ("unban", Capability::Ban),
    ("mute", Capability::Mute),
    ("unmute", Capability::Mute),
    ("gmute", Capability::Mute),
    ("ungmute", Capability::Mute),
    ("muteall", Capability::Mute),
    ("unmuteall", Capability::Mute),
    ("kick", Capability::Kick),
    ("banall", Capability::BanRelated),
    ("unbanall", Capability::BanRelated),
    ("ipban", Capability::IpSanctions),
    ("ipmute", Capability::IpSanctions),
    ("viewipbans", Capability::IpSanctions),
    ("viewipmutes", Capability::IpSanctions),
    ("syncipbans", Capability::IpSanctions),
    ("syncipmutes", Capability::IpSanctions),
    ("addbadword", Capability::ManageFilter),
    ("removebadword", Capability::ManageFilter),
    ("addgoodword", Capability::ManageFilter),
    ("removegoodword", Capability::ManageFilter),
    ("addalertword", Capability::ManageFilter),
    ("removealertword", Capability::ManageFilter),
];

/// `::setgroup`'s key: its change of a group asks [`Capability::ManageRanks`] (Event.java:1004-1007).
pub const SETGROUP: &str = "setgroup";

/// The capability `plugin`'s branch for `command` asks in place of the plugin's rank test, or none for one that
/// keeps it: a branch of [`CAPABILITIES`] in the plugin that is its home ([`home`]).
pub fn capability(plugin: &str, command: &str) -> Option<Capability> {
    let key = key_of(plugin, command)?;
    let c = CAPABILITIES.iter().find(|(k, _)| *k == key)?.1;
    (home(key).ok()? == plugin).then_some(c)
}

/// Whether a player of `group` passes the test of `plugin`'s branch for `command`, given `args` words after it:
/// the capability's ([`capability`]) under `rules`; for `::setgroup` with a group given, `upstream` or
/// [`Capability::ManageRanks`], which the branch then asks itself; else `upstream`, the plugin's own test. A
/// deliberate deviation (design §2, D-staff-rules-in-game).
pub fn reaches(rules: &StaffRules, plugin: &str, command: &str, args: usize, group: i32, upstream: bool) -> bool {
    if let Some(c) = capability(plugin, command) {
        return rules.allows(group, c);
    }
    if args >= 2 && key_of(plugin, command) == Some(SETGROUP) && home(SETGROUP).is_ok_and(|h| h == plugin) {
        return upstream || rules.allows(group, Capability::ManageRanks);
    }
    upstream
}

/// Whether `command`, given `args` words after it, is a staff command a player of `group` reaches under `rules`: a
/// branch of a staff plugin whose test ([`reaches`]) the player passes.
pub fn reached(rules: &StaffRules, group: i32, command: &str, args: usize) -> bool {
    [PLAYER_MOD, MOD, SUPER_MOD, ADMIN, EVENT, DEV].iter().any(|simple| {
        let plugin = format!("{PLUGINS}{simple}");
        key_of(&plugin, command).is_some()
            && reaches(rules, &plugin, command, args, group, plugin_reaches(&plugin, group))
    })
}

/// The upstream class name of the plugin whose branch is `key`'s first in [`BRANCHES`]: the command's own.
pub fn home(key: &str) -> Result<String, Fault> {
    BRANCHES
        .iter()
        .find(|b| b.key() == key)
        .map(|b| format!("{PLUGINS}{}", b.plugin))
        .ok_or_else(|| Fault::illegal_argument(format!("no staff command {key}")))
}

/// The switches a deployment sets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffCommands {
    off: BTreeSet<String>,
    auction_delete: bool,
    items_off: BTreeSet<String>,
}

impl Default for StaffCommands {
    /// Every command on, and the auction house's staff delete (`StaffCommands.ALL_ON`).
    fn default() -> StaffCommands {
        StaffCommands { off: BTreeSet::new(), auction_delete: true, items_off: BTreeSet::new() }
    }
}

fn on_off(value: &str) -> Option<bool> {
    match jstr::to_lower_case(jstr::strip(value)).as_str() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

impl StaffCommands {
    /// The switches `raw` sets; refused naming every key that names no command or an alias, and every value not on
    /// or off.
    pub fn read(raw: &ConfSettings) -> Result<StaffCommands, ConfigException> {
        let mut off = BTreeSet::new();
        let mut refused: Vec<String> = Vec::new();
        // By key in a Java string's order, a `TreeMap`'s.
        let mut entries: Vec<(&String, &String)> = raw.values().iter().collect();
        entries.sort_by(|a, b| jstr::compare_to(a.0, b.0).cmp(&0));
        for (key, value) in &entries {
            let Some(name) = key.strip_prefix(PREFIX) else { continue };
            let on = on_off(value);
            if !is_key(name) {
                let lower = jstr::to_lower_case(name);
                refused.push(format!(
                    "{key} names {}",
                    match alias(&lower) {
                        Some(alias) => format!("::{lower}, an alias of ::{alias}: the key is {PREFIX}{alias}"),
                        None if is_key(&lower) => format!("a command in capitals: the key is {PREFIX}{lower}"),
                        None => "no staff command".to_string(),
                    }
                ));
            } else {
                match on {
                    None => refused.push(format!("{key} is on or off, not {value}")),
                    Some(false) => {
                        off.insert(name.to_string());
                    }
                    Some(true) => {}
                }
            }
        }
        let mut items_off = BTreeSet::new();
        for (key, value) in &entries {
            let Some(name) = key.strip_prefix(ITEM_PREFIX) else { continue };
            let on = on_off(value);
            if !ITEMS.contains(&name) {
                refused.push(format!("{key} names no staff item, which are {}", ITEMS.join(", ")));
            } else {
                match on {
                    None => refused.push(format!("{key} is on or off, not {value}")),
                    Some(false) => {
                        items_off.insert(name.to_string());
                    }
                    Some(true) => {}
                }
            }
        }
        let mut auction_delete = true;
        if let Some(auction) = raw.values().get(AUCTION_DELETE) {
            match on_off(auction) {
                None => refused.push(format!("{AUCTION_DELETE} is on or off, not {auction}")),
                Some(on) => auction_delete = on,
            }
        }
        if !refused.is_empty() {
            return Err(ConfigException::new(format!("{} (docs/deploy.md, Staff commands)", refused.join("; "))));
        }
        Ok(StaffCommands { off, auction_delete, items_off })
    }

    /// The key that turns `plugin`'s branch for `command` off, or none when that branch runs.
    pub fn off(&self, plugin: &str, command: &str) -> Option<&'static str> {
        if self.off.is_empty() {
            return None;
        }
        key_of(plugin, command).filter(|key| self.off.contains(*key))
    }

    /// The commands turned off, by key name, sorted.
    pub fn off_keys(&self) -> &BTreeSet<String> {
        &self.off
    }

    /// `staff_auction_delete`: whether the auction house's staff delete runs.
    pub fn auction_delete(&self) -> bool {
        self.auction_delete
    }

    /// `staff_item_<item>`: whether the staff item's power runs.
    pub fn item_on(&self, item: &str) -> Result<bool, Fault> {
        if !ITEMS.contains(&item) {
            return Err(Fault::illegal_argument(format!("no staff item {item}")));
        }
        Ok(!self.items_off.contains(item))
    }

    /// The staff items turned off, sorted.
    pub fn items_off(&self) -> &BTreeSet<String> {
        &self.items_off
    }

    /// The boot's line of what is off.
    pub fn describe(&self) -> String {
        let join = |set: &BTreeSet<String>, by: &str| set.iter().map(String::as_str).collect::<Vec<_>>().join(by);
        format!(
            "staff commands off: {}{}{}",
            if self.off.is_empty() { "none".to_string() } else { format!("::{}", join(&self.off, ", ::")) },
            if self.auction_delete { "" } else { "; the auction house's staff delete off" },
            if self.items_off.is_empty() {
                String::new()
            } else {
                format!("; staff items off: {}", join(&self.items_off, ", "))
            }
        )
    }
}
