package fastrsc.server.ops;

import java.time.Instant;
import java.util.List;

/**
 * What a world tells its operators outside the game, as data: the moments upstream hands its {@code DiscordService}
 * (com/openrsc/server/net/DiscordService.java). A world gives each to its {@link EventSink}; none reaches a player.
 * {@code world} is the world's {@code server_name}, {@code at} the wall clock when it happened.
 */
public sealed interface OpsEvent {

    Instant at();

    String world();

    /**
     * A staff member's command, other than those upstream leaves out (CommandHandler.java:28-125): {@code ::} and the
     * command and its arguments, as typed; where the player stood.
     */
    record StaffCommand(Instant at, String world, int group, String player, int x, int y, String command) implements OpsEvent {}

    /** What a staff command did, such as the accounts a mass ban reached (SuperModerator.java:429, PlayerModerator.java:675). */
    record StaffAction(Instant at, String world, int group, String player, String text) implements OpsEvent {}

    /** An exception reported for operators (Admins.java:291). */
    record Failure(Instant at, String world, Throwable error) implements OpsEvent {}

    /** A tick that ran long or ticks skipped, the line the world logs (Server.java:938-980). */
    record ServerBehind(Instant at, String world, String line) implements OpsEvent {}

    /** A staff member's request for the world's profile (Development.java:205-213). */
    record Monitoring(Instant at, String world, String text) implements OpsEvent {}

    /** A line for the Discord bot's chat channel (RegularPlayer.java:1236-1247). */
    record CrossChat(Instant at, String world, String text) implements OpsEvent {}

    /**
     * A message that tripped the word filter: what the player typed, what was sent instead ({@code "Cabbage"} when the
     * filter failed), and the rules that matched (MessageFilter.java:264-276). {@code context} is where it was said,
     * {@code "public chat"} and the rest.
     */
    record FilteredMessage(Instant at, String world, String player, int x, int y, String context, String typed, String sent,
            List<String> problems) implements OpsEvent {}

    /** A message with alert words in it (MessageFilter.java:174-180). */
    record AlertWords(Instant at, String world, String player, int x, int y, String context, String typed, List<String> words)
            implements OpsEvent {}

    /** A public chat line baby mode kept from everyone but staff (ChatHandler.java:40-44). */
    record BabyModeFiltered(Instant at, String world, String player, int x, int y, String context, String typed) implements OpsEvent {}

    /** A word added to or taken from a filter list, {@code goodword}, {@code badword} or {@code alertword} (Moderator.java:258-413). */
    record FilterWordChanged(Instant at, String world, String player, String list, String word, boolean added) implements OpsEvent {}

    /** Space filtering turned on or off on a world that filters chat (Moderator.java:170-177). */
    record SpaceFilteringChanged(Instant at, String world, String player, boolean on) implements OpsEvent {}

    /** Baby mode's level threshold set, 0 for off, on a world that filters chat (Moderator.java:179-224). */
    record BabyModeChanged(Instant at, String world, String player, int threshold) implements OpsEvent {}
}
