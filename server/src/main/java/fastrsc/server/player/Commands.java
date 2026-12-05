package fastrsc.server.player;

import fastrsc.server.Settings;
import fastrsc.server.action.Content;
import fastrsc.server.action.Triggers;
import fastrsc.server.action.Triggers.Trigger;
import fastrsc.server.model.player.Player;

/**
 * {@code CommandHandler} (handlers/CommandHandler.java): the command and its arguments, handed to the
 * {@code CommandTrigger} plugins through {@link Triggers}. The reference's test fixture commands are
 * {@code TestSetup}'s, a plugin class the engine implements ({@link #testSetup}).
 */
public final class Commands {

    /** The commands a staff member's use of goes unreported (CommandHandler.java:29-120). */
    private static final java.util.Set<String> UNREPORTED = java.util.Set.of("gang", "c", "clanaccept", "partyaccept", "claninvite",
            "clankick", "gameinfo", "event", "g", "pk", "p", "online", "uniqueonline", "leaveparty", "joinclan", "shareloot", "shareexp",
            "onlinelist", "onlinelistlocs", "groups", "ranks", "time", "date", "datetime", "pair", "d", "commands", "b", "qoloptout",
            "qoloptoutconfirm", "certoptout", "certoptoutconfirm", "toggleglobalchat", "getholidaydrop", "checkholidaydrop",
            "checkholidayevent", "drop", "toggleblockchat", "toggleblockprivate", "toggleblocktrade", "toggleblockduel",
            "clientlimitations", "setversion", "skiptutorial", "oldtrade", "notradeconfirm", "coords", "setlanguage", "language",
            "togglereceipts", "getpidlesscatching", "tellpidlesscatching", "pidless", "maxplayersperip", "mppi", "setglobalmessagecolor",
            "globalquest", "gq", "globalprivate", "gp", "set_icon", "redhat", "rhel", "robe", "setrobe", "setrobes", "become", "becomenpc",
            "morph", "morphnpc", "becomegod", "speaktongues", "restorehumanity", "resetappearance", "check", "pr", "pn", "pos", "lain",
            "leapaboutinstantnavigator", "hellonavi", "navi", "becomelain", "weird", "weirdplayer", "stay", "reset", "uptime",
            "enable_protocol_extensions", "kc", "kills");

    private final fastrsc.server.model.GameWorld world;
    private final Settings settings;
    private final TestSetup testSetup;
    private Triggers triggers;

    Commands(fastrsc.server.model.GameWorld world, Settings settings, TestSetup testSetup) {
        this.world = world;
        this.settings = settings;
        this.testSetup = testSetup;
    }

    void triggers(Triggers t) {
        this.triggers = t;
    }

    public void handle(Player p, String s) {
        // The one-second delay never applies: nothing sets lastCommand (CommandHandler.java:13, Player.java:641-643).
        int firstSpace = s.indexOf(' ');
        String cmd = s;
        String[] args = new String[0];
        if (firstSpace != -1) {
            cmd = s.substring(0, firstSpace).trim();
            args = s.substring(firstSpace + 1).trim().split(" ");
        }
        // CommandHandler.java:121-124: reported before the command runs, as typed. A staff command the player's rank
        // reaches is reported with its staff row once it has run, whatever its name and whoever's rank:
        // a deliberate deviation (design §2, D-staff-audit). Upstream leaves out those on its list.
        if (p.isPlayerMod() && !UNREPORTED.contains(cmd.toLowerCase())
                && !fastrsc.server.staff.StaffCommands.reached(world.staffRules, p.groupId, cmd.toLowerCase(), args.length)) {
            world.opsEvents.accept(new fastrsc.server.ops.OpsEvent.StaffCommand(java.time.Instant.now(), world.config.game().serverName(),
                    p.groupId, p.username, p.x, p.y, "::" + cmd + " " + String.join(" ", args)));
        }
        triggers.handle(Trigger.COMMAND, p, cmd.toLowerCase(), args);
    }

    /**
     * The reference's {@code TestSetup}: it blocks its two commands for an admin of an embedded server
     * (reference TestSetup.java:87-92), the test capability here, and runs them as its plugin event.
     */
    Content.Native testSetup() {
        return new Content.Native() {
            @Override
            public boolean block(Trigger trigger, Player p, Object... data) {
                return trigger == Trigger.COMMAND && settings.testCapability() && p.isAdmin()
                        && (data[0].equals("testreset") || data[0].equals("setcachekey"));
            }

            @Override
            public void run(Trigger trigger, Player p, Object... data) {
                String[] a = (String[]) data[1];
                if (data[0].equals("setcachekey")) {
                    testSetup.setCacheKey(p, a);
                } else {
                    testSetup.testReset(p, a);
                }
            }
        };
    }
}
