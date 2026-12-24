//! `CommandHandler` (handlers/CommandHandler.java): the command and its arguments, handed to the `CommandTrigger`
//! plugins; `fastrsc.server.player.Commands`. The report of a staff member's command to the operator's channel is
//! stamped with the world's wall clock, which a live world keeps on the host's. The reference's test fixture commands are `TestSetup`'s, a plugin
//! class the engine implements ([`TestSetup`]).

use super::packets::Cx;
use super::test_setup;
use crate::action::{Native, Waiting};
use crate::content::{Datum, Trigger, TriggerKind};
use crate::fault::Fault;
use crate::model::{GameWorld, PlayerId};
use crate::ops::ops_event::OpsEvent;
use crate::staff::staff_commands;
use fastrsc_java::string as jstr;
use std::rc::Rc;

/// The commands a staff member's use of goes unreported (CommandHandler.java:29-120).
const UNREPORTED: [&str; 91] = [
    "gang",
    "c",
    "clanaccept",
    "partyaccept",
    "claninvite",
    "clankick",
    "gameinfo",
    "event",
    "g",
    "pk",
    "p",
    "online",
    "uniqueonline",
    "leaveparty",
    "joinclan",
    "shareloot",
    "shareexp",
    "onlinelist",
    "onlinelistlocs",
    "groups",
    "ranks",
    "time",
    "date",
    "datetime",
    "pair",
    "d",
    "commands",
    "b",
    "qoloptout",
    "qoloptoutconfirm",
    "certoptout",
    "certoptoutconfirm",
    "toggleglobalchat",
    "getholidaydrop",
    "checkholidaydrop",
    "checkholidayevent",
    "drop",
    "toggleblockchat",
    "toggleblockprivate",
    "toggleblocktrade",
    "toggleblockduel",
    "clientlimitations",
    "setversion",
    "skiptutorial",
    "oldtrade",
    "notradeconfirm",
    "coords",
    "setlanguage",
    "language",
    "togglereceipts",
    "getpidlesscatching",
    "tellpidlesscatching",
    "pidless",
    "maxplayersperip",
    "mppi",
    "setglobalmessagecolor",
    "globalquest",
    "gq",
    "globalprivate",
    "gp",
    "set_icon",
    "redhat",
    "rhel",
    "robe",
    "setrobe",
    "setrobes",
    "become",
    "becomenpc",
    "morph",
    "morphnpc",
    "becomegod",
    "speaktongues",
    "restorehumanity",
    "resetappearance",
    "check",
    "pr",
    "pn",
    "pos",
    "lain",
    "leapaboutinstantnavigator",
    "hellonavi",
    "navi",
    "becomelain",
    "weird",
    "weirdplayer",
    "stay",
    "reset",
    "uptime",
    "enable_protocol_extensions",
    "kc",
    "kills",
];

/// The binary name of the reference's class, which gives [`TestSetup`] its place among the plugins.
pub const TEST_SETUP: &str = "com.openrsc.server.plugins.authentic.commands.TestSetup";

/// The reference's `TestSetup`: it blocks its two commands for an admin of an embedded server (reference
/// TestSetup.java:87-92), the test capability here, and runs them as its plugin event.
pub struct TestSetup {
    /// `test_capability`.
    pub test_capability: bool,
}

impl Native for TestSetup {
    fn block(&self, world: &mut GameWorld, t: &Trigger<'_>) -> Result<bool, Fault> {
        Ok(t.kind == TriggerKind::Command
            && self.test_capability
            && world.player(t.player).is_admin()
            && matches!(t.text(0), Some("testreset" | "setcachekey")))
    }

    fn run(&self, world: &mut GameWorld, t: &Trigger<'_>) -> Result<(), Fault> {
        let args: &[String] = match t.data.get(1) {
            Some(Datum::Texts(a)) => a,
            _ => &[],
        };
        if t.text(0) == Some("setcachekey") {
            test_setup::set_cache_key(world, t.player, args)
        } else {
            test_setup::test_reset(world, t.player, args)
        }
    }

    fn start(&self, world: &mut GameWorld, t: &Trigger<'_>) -> Result<Option<Box<dyn Waiting>>, Fault> {
        if t.text(0) == Some("setcachekey") {
            return self.run(world, t).map(|()| None);
        }
        let args: &[String] = match t.data.get(1) {
            Some(Datum::Texts(a)) => a,
            _ => &[],
        };
        Ok(test_setup::test_reset_start(world, t.player, args)?.map(|reset| reset as Box<dyn Waiting>))
    }
}

/// The plugin classes the engine implements, by upstream class name (`Packets.natives`).
pub fn natives(test_capability: bool) -> Vec<(String, Rc<dyn Native>)> {
    vec![(TEST_SETUP.to_string(), Rc::new(TestSetup { test_capability }) as Rc<dyn Native>)]
}

/// `CommandHandler.process` (CommandHandler.java:13-130). The one-second delay never applies: nothing sets
/// `lastCommand` (CommandHandler.java:13, Player.java:641-643).
pub fn handle(world: &mut GameWorld, p: PlayerId, s: &str, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    let (cmd, args): (&str, Vec<String>) = match s.find(' ') {
        Some(first_space) => (
            jstr::trim(&s[..first_space]),
            jstr::split(jstr::trim(&s[first_space + 1..]), ' ').into_iter().map(str::to_string).collect(),
        ),
        None => (s, Vec::new()),
    };
    // CommandHandler.java:121-124: reported before the command runs, as typed. A staff command the player's rank
    // reaches is reported with its staff row once it has run, whatever its name and whoever's rank: a deliberate
    // deviation (design §2, D-staff-audit).
    let lower = jstr::to_lower_case(cmd);
    let player = world.player(p);
    if player.is_player_mod()
        && !UNREPORTED.contains(&lower.as_str())
        && !staff_commands::reached(&world.staff_rules, player.group_id, &lower, args.len())
    {
        let line = OpsEvent::StaffCommand {
            at: world.wall_time(),
            world: world.config.game.server_name.clone(),
            group: player.group_id,
            player: player.username.clone(),
            x: player.mob.x,
            y: player.mob.y,
            command: format!("::{cmd} {}", args.join(" ")),
        };
        world.ops_events.accept(line);
    }
    let data = [Datum::Text(lower), Datum::Texts(args)];
    world.dispatch(&Trigger { kind: TriggerKind::Command, player: p, data: &data })?;
    Ok(())
}
