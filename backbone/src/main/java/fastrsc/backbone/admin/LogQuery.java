package fastrsc.backbone.admin;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * A search of the game log ({@link StaffReads#logs}): the wall seconds from {@code fromWs} up to but not including
 * {@code toWs}, newest first, of the characters of the accounts named, as actor, target or either ({@code party}), of
 * the kinds and worlds given (empty for all), in one realm or all (null), whose message holds {@code text} ignoring
 * case (null for any), after {@code cursor} (a line's {@link StaffReads.LogLine#cursor}, null from the newest), at most
 * {@code limit} lines.
 *
 * <p>Kinds are the log's ({@code chat}, {@code private}, {@code trade}, {@code generic}, {@code live_feed},
 * {@code drop}) with {@code global} for global chat, which the log holds as private messages to {@code Global$}: a
 * search for {@code private} is of the other private messages.
 */
public record LogQuery(long fromWs, long toWs, String actor, String target, String party, Set<String> kinds, Set<Integer> worlds,
        String realm, String text, String cursor, int limit) {

    public static final Set<String> KINDS = Set.of("chat", "global", "private", "trade", "generic", "live_feed", "drop");
    public static final int MAX_LIMIT = 10_000;
    public static final long MAX_DAYS = 400;

    public LogQuery {
        kinds = kinds == null ? Set.of() : Set.copyOf(kinds);
        worlds = worlds == null ? Set.of() : Set.copyOf(worlds);
        if (toWs <= fromWs) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a log search's end is after its start");
        }
        if (toWs - fromWs > MAX_DAYS * 86_400) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a log search spans at most " + MAX_DAYS + " days");
        }
        if (limit < 1 || limit > MAX_LIMIT) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a log search's limit is 1 to " + MAX_LIMIT);
        }
        for (String k : kinds) {
            if (!KINDS.contains(k)) {
                throw new Accounts.Refused(Accounts.Refusal.RULES, "no log kind is named " + k + " (one of " + new java.util.TreeSet<>(KINDS) + ")");
            }
        }
        if (text != null && (text.isEmpty() || text.length() > 200)) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a log search's text is 1 to 200 characters");
        }
    }

    /** The day's lines and the last day's: the default search. */
    public static LogQuery lastDay(long nowWs, int limit) {
        return new LogQuery(nowWs - 86_400, nowWs + 1, null, null, null, Set.of(), Set.of(), null, null, null, limit);
    }

    /** What the staff row records of it. */
    Map<String, Object> args() {
        Map<String, Object> m = new LinkedHashMap<>();
        m.put("from_ws", fromWs);
        m.put("to_ws", toWs);
        put(m, "actor", actor);
        put(m, "target", target);
        put(m, "party", party);
        if (!kinds.isEmpty()) {
            m.put("kinds", List.copyOf(new java.util.TreeSet<>(kinds)));
        }
        if (!worlds.isEmpty()) {
            m.put("worlds", List.copyOf(new java.util.TreeSet<>(worlds)));
        }
        put(m, "realm", realm);
        put(m, "text", text);
        put(m, "cursor", cursor);
        m.put("limit", limit);
        return m;
    }

    private static void put(Map<String, Object> m, String k, Object v) {
        if (v != null) {
            m.put(k, v);
        }
    }
}
