package fastrsc.web.map;

import java.util.Collections;
import java.util.Locale;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * A line of a world's chat as its feed sent it, or as an audience is sent it ({@link WorldHub}).
 *
 * @param seq counts the world's lines from 1 since the service started
 * @param at when the service read it, epoch ms
 * @param kind {@code public}, {@code private}, {@code clan} or {@code global}
 * @param fromIndex the sender's player key: the feed's index as the feed sent it, the key the audience holds the
 *     sender's row by as an audience is sent it; -1 for none
 * @param to the recipient of a private line, the clan of a clan line; else null
 * @param hearers the players whose game clients were sent the line, by their names as {@link #name} gives them
 *     ({@link FeedWorld}'s reading of the feed)
 * @param invisibleGroup the sender's group when the sender was invisible staff as the line was said ({@link
 *     FeedWorld#HIDDEN_STAFF} on its row), whom the game shows a public line of to no junior group ({@link StaffScope});
 *     -1 otherwise
 */
public record ChatLine(
        long seq,
        long tick,
        long at,
        String kind,
        String from,
        long fromIndex,
        @Nullable String to,
        String text,
        Set<String> hearers,
        long invisibleGroup) {

    public ChatLine {
        hearers = Set.copyOf(hearers);
    }

    /** A line of a sender who was not invisible staff. */
    public ChatLine(
            long seq,
            long tick,
            long at,
            String kind,
            String from,
            long fromIndex,
            @Nullable String to,
            String text,
            Set<String> hearers) {
        this(seq, tick, at, kind, from, fromIndex, to, text, hearers, -1);
    }

    /** A line no player is known to have been sent. */
    public ChatLine(
            long seq, long tick, long at, String kind, String from, long fromIndex, @Nullable String to, String text) {
        this(seq, tick, at, kind, from, fromIndex, to, text, Set.of(), -1);
    }

    /**
     * Whether the line is in the chat of a player of {@code names} ({@link #name}'s): one they sent, or one their game
     * client was sent ({@link #hearers}).
     */
    public boolean reaches(Set<String> names) {
        return names.contains(name(from)) || !Collections.disjoint(hearers, names);
    }

    /**
     * A player's name as lines and logins are matched by, folded as the game folds a name to its hash: lower case,
     * every character but a letter or a digit a space, trimmed, and cut to 12.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/util/rsc/DataConversions.java#L536-L551">DataConversions.usernameToHash</a>
     */
    public static String name(String name) {
        StringBuilder out = new StringBuilder(name.length());
        for (char c : name.toLowerCase(Locale.ROOT).toCharArray()) {
            out.append((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') ? c : ' ');
        }
        String folded = out.toString().strip();
        return folded.length() > 12 ? folded.substring(0, 12) : folded;
    }
}
