package fastrsc.content.runtime;

import java.util.Map;

/**
 * Staff commands this server does not support: a developer's drop table simulator (Development.java:995-1090), the
 * simulated login and registration against upstream's own login path (SuperModerator.java:728-762), and the hourly
 * scenery reset (Admins.java:3147-3182, HourlyResetEvent.java:33-73). Each is refused where its plugin would run: a
 * player whose rank the plugin's block accepts is told {@link #REPLY} once, the refusal is logged with the command and
 * the player, and the plugin's own handling does not run. A player below the rank gets what upstream gives them, as
 * the plugin does not block.
 */
final class UnsupportedCommands {

    private UnsupportedCommands() {}

    static final String REPLY = "That command is not supported on this server.";

    /** The command, lower-cased as the trigger gives it, to the simple name of the plugin class that handles it. */
    private static final Map<String, String> OWNERS = Map.of(
            "droptest", "Development",
            "simlogin", "SuperModerator",
            "simregister", "SuperModerator",
            "resetevent", "Admins");

    /** Whether {@code plugin}, a plugin class's simple name, is the one that would handle the unsupported {@code command}. */
    static boolean refuses(String plugin, String command) {
        return plugin.equals(OWNERS.get(command));
    }
}
