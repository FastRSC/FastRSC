package fastrsc.server.staff;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.GameLogRow;
import fastrsc.server.persist.StaffIndex;
import fastrsc.server.protocol.Outbound;

/**
 * Every use of a staff power, a deliberate deviation (design §2, D-staff-audit): one {@code staff_commands} row for the
 * staff rows ({@code staff_actions}, action {@code staff_command}), queued for the game log's writer, and from the same
 * use the Discord staff line where the world posts one. Upstream writes a staff row for some commands alone and posts
 * every command of a player moderator but those on its ignore list (CommandHandler.java:29-124).
 *
 * <p>A row holds the staff member (character, name, group), what was used and its arguments as typed, the character the
 * first argument names where it names one of the realm (a number names none), where the staff member stood, the result, and the text the use
 * answered the staff member with while it ran. No staff command takes a password or a hash as an argument, so none is
 * held.
 */
public final class StaffAudit {

    private StaffAudit() {}

    /** The most of a use's answer a row keeps. */
    static final int ANSWER = 2000;

    /** A use that ran to its end. */
    public static final String RAN = "ran";
    /** A command the deployment turns off ({@link StaffCommands}). */
    public static final String OFF = "off";
    /** A command this server does not support. */
    public static final String UNSUPPORTED = "unsupported";

    /**
     * The use of {@code what} by {@code staff}, its row queued and its Discord line handed to the world's sinks.
     *
     * @param what the command as {@code ::name}, or a staff item's use
     * @param args its arguments as typed
     * @param result {@link #RAN}, {@link #OFF}, {@link #UNSUPPORTED}, or what it ended on
     * @param answer the text it answered the staff member with; empty for none
     */
    public static void used(GameWorld world, Player staff, String what, String[] args, String result, String answer) {
        StaffIndex.Entry target = args.length == 0 || args[0].matches("-?\\d+") ? null : named(world, args[0]);
        row(world, staff, what, args, target == null ? 0 : target.id, target == null ? null : target.username, result, answer);
    }

    /**
     * A staff item's use by {@code staff} on {@code target}, a player's name or null for none.
     *
     * @param what the item, as {@code item <name>}
     * @param args what was done and to what, each a word
     */
    public static void usedOn(GameWorld world, Player staff, String what, String target, String[] args) {
        StaffIndex.Entry e = target == null ? null : named(world, target);
        row(world, staff, what, args, e == null ? 0 : e.id, e == null ? target : e.username, RAN, "");
    }

    private static void row(GameWorld world, Player staff, String what, String[] args, long targetId, String targetName, String result,
            String answer) {
        String arguments = String.join(" ", args);
        world.gameLogs.add(GameLogRow.of(GameLogRow.Table.STAFF_COMMANDS, world.wallTime() / 1000, staff.databaseId, targetId,
                staff.username, staff.groupId, what, arguments, targetName, staff.x, staff.y, result,
                answer.length() > ANSWER ? answer.substring(0, ANSWER) : answer));
        world.opsEvents.accept(new fastrsc.server.ops.OpsEvent.StaffCommand(java.time.Instant.ofEpochMilli(world.wallTime()),
                world.config.game().serverName(), staff.groupId, staff.username, staff.x, staff.y,
                what + (arguments.isEmpty() ? "" : " " + arguments) + (result.equals(RAN) ? "" : " (" + result + ")")));
    }

    /** The realm's character a typed name names: as typed, else with its dots and underscores as spaces. */
    private static StaffIndex.Entry named(GameWorld world, String typed) {
        StaffIndex.Entry e = world.staffIndex.lowerEquals(typed);
        return e != null ? e : world.staffIndex.lowerEquals(typed.replace('.', ' ').replace('_', ' '));
    }

    /**
     * {@code out}'s text, when it is a server line or a box, added to the answer being kept; a line with a sender (chat,
     * a private message) is no command's answer. Kept from the script's start to its end, so a line the world sends the
     * staff member while the script waits is kept too.
     */
    public static void answered(StringBuilder answer, Outbound out) {
        String text = switch (out) {
            case Outbound.ServerMessage m -> m.message();
            case Outbound.ServerMessageColoured m when m.sender() == null -> m.message();
            case Outbound.Box b -> b.message();
            default -> null;
        };
        if (text != null && answer.length() < ANSWER) {
            answer.append(answer.isEmpty() ? "" : "\n").append(text);
        }
    }
}
