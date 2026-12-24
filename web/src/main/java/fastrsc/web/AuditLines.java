package fastrsc.web;

import fastrsc.backbone.admin.StaffReads;
import fastrsc.backbone.importer.ImportPolicy;
import fastrsc.world.quests.Quest;
import fastrsc.world.quests.QuestList;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;

/**
 * How the staff pages word a staff row (docs/staff-pages.md, Audit): its action's label, who did it, and what it did on
 * one plain line. Each reads the row as the reader may see it (its detail through {@code StaffView}), so a line holds
 * nothing the detail does not; a field an older row lacks is left out of its line.
 */
final class AuditLines {

    private AuditLines() {}

    /** The issuer of what the operator's tools on the box do. */
    static final String OPERATOR = "Operator (box CLI)";
    /** Who a player's own action is by. */
    static final String PLAYER = "the player";
    /** The issuer of what the server does of itself. */
    static final String SYSTEM = "System";

    private static final Map<String, String> LABELS = Map.ofEntries(
            Map.entry("staff_read", "Viewed"),
            Map.entry("user_lookup", "User lookup"),
            Map.entry("map_session", "Website session"),
            Map.entry("operator_session", "Operator session"),
            Map.entry("view_as", "View as"),
            Map.entry("staff_edit", "Character edit"),
            Map.entry("setgroup", "Group change"),
            Map.entry("ban", "Ban"),
            Map.entry("unban", "Unban"),
            Map.entry("mute", "Mute"),
            Map.entry("kick", "Kick"),
            Map.entry("logout", "Logout"),
            Map.entry("rename", "Rename"),
            Map.entry("password", "Password set"),
            Map.entry("copy password", "Password copied"),
            Map.entry("in play", "In-game change"),
            Map.entry("ip unmute", "IP unmute"),
            Map.entry("unmute by IP", "Unmute by IP"),
            Map.entry("account", "Account change"),
            Map.entry("ipban", "IP ban"),
            Map.entry("ipmute", "IP mute"),
            Map.entry("filter_words", "Filter words"),
            Map.entry("auction_delete", "Auction removed"),
            Map.entry("staff_command", "Staff command"),
            Map.entry("user_made", "User made"),
            Map.entry("account_made", "Account made"),
            Map.entry("user_deleted", "User deleted"),
            Map.entry("user_account_moved", "Account moved"),
            Map.entry("user_sanctions_merged", "Sanctions merged"),
            Map.entry("user_login_linked", "Login linked"),
            Map.entry("user_login_unlinked", "Login unlinked"),
            Map.entry("user_login_moved", "Login moved"),
            Map.entry("user_online_limit", "Online limit"),
            Map.entry("signup_policy", "Sign-up policy"));

    /** Upstream's staff_logs actions by number (StaffLog.java:13-35). */
    private static final List<String> STAFF_LOGS = List.of("Mute", "Unmute", "Summon", "Goto", "Take", "Put", "Kick", "Update",
            "Stop event", "Set event", "Blink", "Temporary ban", "Fatigue", "Say", "Invisible", "Teleport", "Send", "Town", "Check",
            "Unban", "Permanent ban", "Global drop", "Wipe items");

    private static final String LOG_PREFIX = "staff_log ";

    /** An action as the pages name it: its label, or the action itself with its underscores as spaces, capitalised. */
    static String label(String action) {
        String known = LABELS.get(action);
        if (known != null) {
            return known;
        }
        if (action.startsWith(LOG_PREFIX)) {
            String code = action.substring(LOG_PREFIX.length());
            Long n = number(code);
            String name = n != null && n >= 0 && n < STAFF_LOGS.size() ? STAFF_LOGS.get(n.intValue()) : code;
            return "Staff log: " + name;
        }
        String words = action.replace('_', ' ').strip();
        return words.isEmpty() ? action : Character.toUpperCase(words.charAt(0)) + words.substring(1);
    }

    /** Whether the audit leaves rows of {@code action} out until they are asked for ({@link StaffReads#ROUTINE}). */
    static boolean routine(String action) {
        return StaffReads.ROUTINE.contains(action);
    }

    /**
     * Who did it: a person by name, or {@link #OPERATOR}, {@link #PLAYER} or {@link #SYSTEM}. The operator's tools write
     * the issuer {@code operator} with no user; a player's own account writes {@code self}; a logout its own user asked
     * for elsewhere is the player's, whatever its issuer says of how.
     */
    static String by(StaffReads.StaffRow r) {
        String issuer = r.issuer();
        if (issuer == null || issuer.isBlank()) {
            return SYSTEM;
        }
        if (operator(r)) {
            return OPERATOR;
        }
        if (issuer.equals("self") || r.action().equals("logout")) {
            return PLAYER;
        }
        return issuer;
    }

    private static boolean operator(StaffReads.StaffRow r) {
        return "operator".equals(r.issuer()) && r.issuerUserId() == null && r.world() == 0;
    }

    /** What the row did, on one line: empty where it holds nothing to say. */
    static String line(StaffReads.StaffRow r) {
        Map<String, Object> d = r.detail() == null ? Map.of() : r.detail();
        String action = r.action();
        if (action.startsWith(LOG_PREFIX)) {
            return staffLog(d);
        }
        return switch (action) {
            case "staff_edit" -> edit(d);
            case "setgroup" -> group(d);
            case "logout" -> logout(r, d);
            case "rename" -> join(" → ", text(d.get("from")), text(d.get("to")));
            case "user_account_moved" -> (r.account() == null ? "an account" : r.account()) + " moved from " + user(d.get("from_user")) + " to "
                    + user(d.get("to_user"));
            case "user_sanctions_merged" -> "sanctions of " + user(d.get("from_user")) + " merged"
                    + (text(d.get("account")) == null ? "" : " with " + text(d.get("account"))) + ban(d, r.atMs(), ", ");
            case "user_login_linked" -> "linked " + login(d);
            case "user_login_unlinked" -> "unlinked " + login(d);
            case "user_login_moved" -> "moved " + login(d) + " to " + user(d.get("to_user"));
            case "user_online_limit" -> "default".equals(d.get("online_limit")) ? "online limit back to the default"
                    : "online limit " + text(d.get("online_limit"));
            case "user_made" -> d.get("provider") != null ? "signed up with " + login(d)
                    : "made " + ("true".equals(text(d.get("test"))) ? "test login" : "user")
                            + (text(d.get("label")) == null ? "" : " " + text(d.get("label")));
            case "account_made" -> "made account" + (text(d.get("name")) == null ? "" : " " + text(d.get("name")));
            case "user_deleted" -> "deleted user" + (text(d.get("handle")) == null ? "" : " @" + text(d.get("handle")))
                    + (text(d.get("label")) == null ? "" : " (" + text(d.get("label")) + ")");
            case "signup_policy" -> policy(d);
            case "user_lookup" -> lookup(r, d);
            case "staff_read" -> read(r, d);
            case "map_session" -> session(d);
            case "operator_session" -> operatorSession(r, d);
            case "view_as" -> viewAs(r, d);
            case "ipban", "ipmute" -> ipSanction(action, r.atMs(), d);
            case "filter_words" -> words(d);
            case "auction_delete" -> auction(d);
            case "staff_command" -> command(d);
            case "password" -> "set the game password";
            case "copy password" -> "password copied from " + text(d.get("password_of"));
            default -> change(action, r.atMs(), d);
        };
    }

    // ---- account changes ----

    /** A group's change: the group it replaced where the row stored it, then the new one. */
    private static String group(Map<String, Object> d) {
        Object from = d.containsKey("from_rank") ? d.get("from_rank") : d.get("from");
        String to = groupName(d.get("rank"));
        if (to == null) {
            return "";
        }
        String was = groupName(from);
        return was == null ? "set to " + to : was + " → " + to;
    }

    private static @Nullable String groupName(@Nullable Object rank) {
        Long n = number(rank);
        if (n == null) {
            return null;
        }
        String name = ImportPolicy.GROUPS.get(n.intValue());
        return name == null ? "group " + n : name;
    }

    /**
     * An account change, a ban, a mute or a kick, the world's or the website's: the group, the ban, each mute and the kick
     * it made, in that order.
     */
    private static String change(String action, long atMs, Map<String, Object> d) {
        List<String> parts = new ArrayList<>();
        if (d.containsKey("rank")) {
            parts.add("group " + group(d));
        }
        String ban = ban(d, atMs, "");
        if (!ban.isEmpty()) {
            parts.add(ban);
        } else if (action.equals("unban")) {
            parts.add("unbanned");
        }
        if (d.containsKey("minutes") && action.equals("mute")) {
            parts.add(mute(Boolean.TRUE.equals(d.get("global")) ? "global mute" : "mute", minutes(d.get("minutes"))));
        }
        flagMute(parts, d, "mute_expires", "mute", atMs);
        flagMute(parts, d, "global_mute", "global mute", atMs);
        if ("true".equals(text(d.get("shadow_mute"))) || Boolean.TRUE.equals(d.get("shadow"))) {
            parts.add("shadow");
        }
        if (d.containsKey("map_hidden")) {
            parts.add("true".equals(text(d.get("map_hidden"))) ? "hidden on the map" : "shown on the map");
        }
        if (d.containsKey("kick_world")) {
            parts.add(kicked(d.get("kick_world"), "kicked from"));
        } else if (action.equals("kick")) {
            parts.add("kicked");
        }
        if (text(d.get("related_to")) != null) {
            parts.add("related to " + text(d.get("related_to")));
        }
        if (text(d.get("user_of")) != null) {
            parts.add("as a user of " + text(d.get("user_of")));
        }
        String line = String.join(", ", parts);
        String reason = text(d.get("reason"));
        return reason == null ? line : line + (line.isEmpty() ? "" : ": ") + "\"" + reason + "\"";
    }

    /** A ban's end ({@code banned_until_ms}) as a line after {@code lead}: empty where the row holds none. */
    private static String ban(Map<String, Object> d, long atMs, String lead) {
        if (!d.containsKey("banned_until_ms")) {
            return "";
        }
        Long until = number(d.get("banned_until_ms"));
        if (until == null) {
            return "";
        }
        return lead + (until == 0 ? "unbanned" : until == -1 ? "banned for good" : until <= atMs ? "ban ended" : "banned for " + span(until - atMs));
    }

    private static void flagMute(List<String> parts, Map<String, Object> d, String key, String what, long atMs) {
        if (!d.containsKey(key)) {
            return;
        }
        Long until = number(d.get(key));
        if (until == null || until == 0 || until != -1 && until <= atMs) {
            parts.add(what + " lifted");
        } else {
            parts.add(what + (until == -1 ? " for good" : " for " + span(until - atMs)));
        }
    }

    private static String mute(String what, @Nullable Long minutes) {
        if (minutes == null) {
            return what;
        }
        return minutes == 0 ? what + " lifted" : what + (minutes == -1 ? " for good" : " for " + span(minutes * 60_000));
    }

    private static String kicked(@Nullable Object world, String lead) {
        Long w = number(world);
        return w == null || w == 0 ? "not online" : lead + " world " + w;
    }

    /**
     * A logout the player's own user asked for elsewhere: where it took them from, and why, as the issuer records it (a
     * website sign-out, a revoked session, a password changed).
     */
    private static String logout(StaffReads.StaffRow r, Map<String, Object> d) {
        String where = kicked(d.get("kick_world"), "logged out of");
        if (where.equals("not online")) {
            where = "logged out (not online)";
        }
        String issuer = r.issuer() == null ? "" : r.issuer();
        String why = operator(r) ? "" : switch (issuer) {
            case "logout" -> "signed out on the website";
            case "session revoked" -> "session revoked";
            case "" -> "";
            default -> "game password changed";
        };
        return why.isEmpty() ? where : where + ": " + why;
    }

    /** A user by handle; {@link StaffReads#DELETED} for one deleted since. */
    private static String user(@Nullable Object handle) {
        String h = text(handle);
        return h == null || h.equals(StaffReads.DELETED) ? "a deleted user" : "@" + h;
    }

    /** A provider login: the provider, capitalised, and its username where the row names it. */
    private static String login(Map<String, Object> d) {
        String provider = text(d.get("provider"));
        String p = provider == null ? "a login" : Character.toUpperCase(provider.charAt(0)) + provider.substring(1);
        String name = text(d.get("login"));
        return name == null ? p : p + " (" + name + ")";
    }

    private static String policy(Map<String, Object> d) {
        List<String> parts = new ArrayList<>();
        if (d.containsKey("default_online_limit")) {
            parts.add("default online limit " + text(d.get("default_online_limit")));
        }
        if (d.containsKey("accounts_need_login")) {
            parts.add(Boolean.TRUE.equals(d.get("accounts_need_login")) ? "accounts need a login" : "accounts need no login");
        }
        if (d.get("create_burst") != null) {
            parts.add("create burst " + text(d.get("create_burst")));
        }
        Long refill = number(d.get("create_refill_seconds"));
        if (refill != null) {
            parts.add("refill every " + span(refill * 1000));
        }
        return String.join(", ", parts);
    }

    // ---- looking ----

    private static String lookup(StaffReads.StaffRow r, Map<String, Object> d) {
        String read = text(d.get("read"));
        if ("not_found".equals(d.get("error"))) {
            return "looked for " + (text(d.get("by_handle")) == null ? "a user" : "@" + text(d.get("by_handle"))) + ": not found";
        }
        if ("users".equals(read)) {
            String by = text(d.get("by"));
            String q = text(d.get("q"));
            String how = by == null ? "" : switch (by) {
                case "subject" -> " by provider id";
                case "handle" -> " by handle";
                default -> " by " + by;
            };
            int found = d.get("found") instanceof List<?> l ? l.size() : 0;
            return "searched users" + how + (q == null ? "" : " \"" + q + "\"") + ": " + found + " found";
        }
        return "looked at " + (r.user() == null ? "a user" : user(r.user()));
    }

    /** What the staff read operations look at, by operation. */
    private static final Map<String, String> READS = Map.ofEntries(
            Map.entry("account", "an account"),
            Map.entry("action_kinds", "the audit's actions"),
            Map.entry("actions", "the audit"),
            Map.entry("character", "a character"),
            Map.entry("character_live", "a character live"),
            Map.entry("character_page", "a character"),
            Map.entry("characters", "the characters"),
            Map.entry("character_sessions", "a character's sessions"),
            Map.entry("check", "a check"),
            Map.entry("filter_words", "the filter words"),
            Map.entry("handovers", "a character's hand-overs"),
            Map.entry("history", "an account's staff rows"),
            Map.entry("ip_sanctions", "the IP sanctions"),
            Map.entry("login_accounts", "the accounts of an address"),
            Map.entry("login_addresses", "an account's addresses"),
            Map.entry("login_refusals", "the refused logins"),
            Map.entry("logins", "the login history"),
            Map.entry("logins_online", "who was online"),
            Map.entry("player", "a player"),
            Map.entry("player_activity", "a player's activity"),
            Map.entry("player_sessions", "a player's sessions"),
            Map.entry("report", "a report"),
            Map.entry("reports", "the reports"),
            Map.entry("user_logins", "the logins"),
            Map.entry("logs", "the game log"));

    /** The read arguments a line names, each by its value. */
    private static final List<String> READ_ARGS = List.of("q", "name", "by_handle", "realm", "issuer", "account");

    private static String read(StaffReads.StaffRow r, Map<String, Object> d) {
        String op = text(d.get("op"));
        String what = op == null ? "a staff page" : READS.getOrDefault(op, op.replace('_', ' '));
        List<String> named = new ArrayList<>();
        if (d.get("args") instanceof Map<?, ?> args) {
            for (String k : READ_ARGS) {
                String v = text(args.get(k));
                if (v != null) {
                    named.add(k.equals("by_handle") ? "@" + v : k.equals("q") ? "\"" + v + "\"" : v);
                }
            }
        }
        StringBuilder b = new StringBuilder("viewed ").append(what);
        if (!named.isEmpty()) {
            b.append(" (").append(String.join(", ", named)).append(')');
        }
        if (d.get("refused") != null) {
            b.append(": refused");
        } else if (text(d.get("error")) != null) {
            b.append(": ").append(text(d.get("error")).replace('_', ' '));
        } else if (d.get("failed") != null) {
            b.append(": failed");
        }
        return b.toString();
    }

    /** A website session's opening or end; an address only where the reader sees addresses, in the row's detail. */
    private static String session(Map<String, Object> d) {
        String event = text(d.get("event"));
        if ("login".equals(event)) {
            return "signed in";
        }
        if (!"end".equals(event)) {
            return "";
        }
        String reason = text(d.get("reason"));
        if (reason == null || reason.equals("logout")) {
            return "signed out";
        }
        if (reason.equals("expired")) {
            return "session expired";
        }
        return "session ended: " + (reason.startsWith("revoked: ") ? reason.substring("revoked: ".length()) : reason);
    }

    private static String operatorSession(StaffReads.StaffRow r, Map<String, Object> d) {
        Long until = number(d.get("until_ms"));
        String target = r.user() == null ? "" : " for " + user(r.user());
        String label = text(d.get("label"));
        return "opened a website session" + (label == null || label.isEmpty() ? "" : " \"" + label + "\"") + target
                + (until == null || until <= r.atMs() ? "" : " lasting " + span(until - r.atMs()));
    }

    /** A View as session's start, for how long, or its end and why. */
    private static String viewAs(StaffReads.StaffRow r, Map<String, Object> d) {
        String as = " " + (r.user() == null ? user(d.get("as")) : user(r.user()));
        String event = text(d.get("event"));
        if ("start".equals(event)) {
            Long until = number(d.get("until_ms"));
            return "viewing as" + as + (until == null || until <= r.atMs() ? "" : " for " + span(until - r.atMs()));
        }
        if (!"end".equals(event)) {
            return "";
        }
        String reason = text(d.get("reason"));
        if (reason == null || reason.equals("logout")) {
            return "ended viewing as" + as;
        }
        if (reason.equals("expired")) {
            return "viewing as" + as + " expired";
        }
        return "viewing as" + as + " ended: " + (reason.startsWith("revoked: ") ? reason.substring("revoked: ".length()) : reason);
    }

    // ---- the rest ----

    private static String ipSanction(String action, long atMs, Map<String, Object> d) {
        String what = action.equals("ipban") ? "IP ban" : "IP mute";
        String ip = text(d.get("ip"));
        String on = ip == null ? "" : " on " + ip;
        Long minutes = number(d.get("minutes"));
        String line = minutes != null && minutes == 0 ? what + " lifted" + on
                : (action.equals("ipban") ? "banned " : "muted ") + (ip == null ? "an address" : ip)
                        + (minutes == null ? "" : minutes == -1 ? " for good" : " for " + span(minutes * 60_000));
        String reason = text(d.get("reason"));
        return reason == null ? line : line + ": \"" + reason + "\"";
    }

    private static String words(Map<String, Object> d) {
        List<String> parts = new ArrayList<>();
        String list = text(d.get("list"));
        if (d.get("added") instanceof List<?> l && !l.isEmpty()) {
            parts.add("added " + quoted(l));
        }
        if (d.get("removed") instanceof List<?> l && !l.isEmpty()) {
            parts.add("removed " + quoted(l));
        }
        return (list == null ? "" : list.replace('_', ' ') + ": ") + (parts.isEmpty() ? "no change" : String.join(", ", parts));
    }

    private static String quoted(List<?> l) {
        List<String> out = new ArrayList<>();
        for (Object x : l) {
            out.add("\"" + x + "\"");
        }
        return String.join(", ", out);
    }

    private static String auction(Map<String, Object> d) {
        String seller = text(d.get("seller"));
        Long amount = number(d.get("amount"));
        Long item = number(d.get("item"));
        Long price = number(d.get("price"));
        StringBuilder b = new StringBuilder("removed ").append(seller == null ? "an" : seller + "'s").append(" auction");
        if (item != null) {
            b.append(" of ").append(amount == null ? "" : grouped(amount) + " × ").append("item ").append(item);
        }
        if (price != null) {
            b.append(" at ").append(grouped(price)).append(" gp");
        }
        return b.toString();
    }

    /** A staff command as typed, and how it ended where it did not run to its end. */
    private static String command(Map<String, Object> d) {
        String what = text(d.get("command"));
        String args = text(d.get("arguments"));
        String result = text(d.get("result"));
        String line = (what == null ? "" : what) + (args == null ? "" : " " + args);
        return result == null || result.equals("ran") ? line.strip() : line.strip() + " (" + result + ")";
    }

    /** An upstream staff log row: the player it names and its text. */
    private static String staffLog(Map<String, Object> d) {
        return join(": ", text(d.get("affected_player")), text(d.get("extra")));
    }

    // ---- edits ----

    /** {@code set <name> to <current>/<max>}, the line a stat's edit answers with (LiveEdits, StoredEdits). */
    private static final Pattern STAT = Pattern.compile("set (.+) to -?\\d+/-?\\d+");
    /** {@code set <name> experience to <whole> at <current>/<max>}, the line an experience edit answers with. */
    private static final Pattern XP = Pattern.compile("set (.+) experience to [\\d,]+ at -?\\d+/-?\\d+");

    /**
     * A character edit made: what it set or moved, from what it read to what it left. An item's op names each place its
     * count changed; an equip or unequip its own line alone, as its counts are kept by item id.
     */
    static String edit(Map<String, Object> d) {
        Map<String, Object> batch = map(d.get("op"));
        if (batch != null && "batch".equals(text(batch.get("kind"))) && batch.get("edits") instanceof List<?> ops
                && d.get("before") instanceof List<?> before && d.get("after") instanceof List<?> after) {
            // Each edit as its own, its line the result's line of the same place, after the closed interfaces' where there is one.
            String result = text(d.get("result"));
            List<String> lines = result == null ? List.of() : List.of(result.split("\n", -1));
            int skip = Math.max(0, lines.size() - ops.size());
            List<String> out = new ArrayList<>(lines.subList(0, skip));
            for (int i = 0; i < ops.size(); i++) {
                Map<String, Object> one = new java.util.LinkedHashMap<>();
                one.put("op", ops.get(i));
                one.put("before", i < before.size() ? before.get(i) : null);
                one.put("after", i < after.size() ? after.get(i) : null);
                one.put("result", skip + i < lines.size() ? lines.get(skip + i) : null);
                out.add(edit(one));
            }
            return String.join("; ", out);
        }
        Map<String, Object> op = map(d.get("op"));
        Map<String, Object> before = map(d.get("before"));
        Map<String, Object> after = map(d.get("after"));
        String result = text(d.get("result"));
        String kind = op == null ? null : text(op.get("kind"));
        if (kind == null || before == null || after == null) {
            return result == null ? "" : result;
        }
        return switch (kind) {
            case "stat" -> {
                Matcher m = result == null ? null : STAT.matcher(result);
                String name = m != null && m.matches() ? m.group(1) : "skill " + text(op.get("skill"));
                yield "set " + name + " " + level(before) + " → " + level(after);
            }
            case "xp" -> {
                Matcher m = result == null ? null : XP.matcher(result);
                String name = m != null && m.matches() ? m.group(1) : "skill " + text(op.get("skill"));
                Long was = number(before.get("xp"));
                Long now = number(after.get("xp"));
                String levels = level(before).equals(level(after)) ? "" : " (" + level(before) + " → " + level(after) + ")";
                yield "set " + name + " experience " + grouped(was == null ? 0 : was / 4) + " → " + grouped(now == null ? 0 : now / 4) + levels;
            }
            case "location" -> "moved from " + tile(before) + " to " + tile(after);
            case "quest" -> {
                Long id = number(op.get("quest"));
                String quest = id == null ? "a quest" : QuestList.plugins().stream().filter(q -> q.id() == id).map(Quest::name).findFirst()
                        .orElse("quest " + id);
                yield "set " + quest + " " + stage(before.get("stage")) + " → " + stage(after.get("stage"));
            }
            case "fatigue" -> "set fatigue " + fatigue(before) + " → " + fatigue(after);
            case "cache" -> {
                String key = text(op.get("key"));
                yield (after.get("value") == null ? "removed" : "set") + " cache key " + key + " " + cacheValue(before) + " → "
                        + cacheValue(after);
            }
            case "remove", "spawn", "move", "drop" -> {
                List<String> moved = new ArrayList<>();
                for (String box : List.of("inventory", "bank", "equipment", "ground")) {
                    Long was = number(before.get(box));
                    Long now = number(after.get(box));
                    if (!java.util.Objects.equals(was, now)) {
                        moved.add(box + " " + grouped(was == null ? 0 : was) + " → " + grouped(now == null ? 0 : now));
                    }
                }
                String line = result == null ? kind : result;
                yield moved.isEmpty() ? line : line + " (" + String.join(", ", moved) + ")";
            }
            default -> result == null ? kind : result;
        };
    }

    /** A level as an edit reads it: its maximum, with the current level first where they differ. */
    private static String level(Map<String, Object> l) {
        Long current = number(l.get("current"));
        Long max = number(l.get("max"));
        return current == null || current.equals(max) ? String.valueOf(max) : current + "/" + max;
    }

    private static String tile(Map<String, Object> t) {
        return "(" + text(t.get("x")) + ", " + text(t.get("y")) + ")";
    }

    private static String stage(@Nullable Object stage) {
        Long s = number(stage);
        return s == null || s == 0 ? "not started" : s == -1 ? "complete" : "stage " + s;
    }

    /** Fatigue as the game shows it: per cent of its 150,000 (Player.java:1286-1293's units, 1,500 a per cent). */
    private static String fatigue(Map<String, Object> f) {
        Long n = number(f.get("fatigue"));
        return n == null ? "?" : (n / 1500) + "%";
    }

    private static String cacheValue(Map<String, Object> v) {
        Object value = v.get("value");
        return value == null ? "(none)" : String.valueOf(value);
    }

    // ---- values ----

    @SuppressWarnings("unchecked")
    private static @Nullable Map<String, Object> map(@Nullable Object o) {
        return o instanceof Map<?, ?> m ? (Map<String, Object>) m : null;
    }

    /** A value as text; null for none or an empty one. */
    private static @Nullable String text(@Nullable Object o) {
        if (o == null) {
            return null;
        }
        String s = String.valueOf(o);
        return s.isBlank() ? null : s;
    }

    /** A whole number, or one's digits as text; null for anything else. */
    private static @Nullable Long number(@Nullable Object o) {
        if (o instanceof Number n) {
            return n.longValue();
        }
        if (o instanceof String s) {
            try {
                return Long.parseLong(s.strip());
            } catch (NumberFormatException e) {
                return null;
            }
        }
        return null;
    }

    private static @Nullable Long minutes(@Nullable Object o) {
        return number(o);
    }

    private static String grouped(long n) {
        return String.format(Locale.ROOT, "%,d", n);
    }

    /** A length of time, to the minute: in days, hours or minutes where it is whole in them; seconds below a minute. */
    static String span(long ms) {
        long s = Math.round(ms / 1000.0);
        if (s < 60) {
            return s + " s";
        }
        long m = Math.round(s / 60.0);
        if (m % 1440 == 0) {
            return m / 1440 + " d";
        }
        if (m % 60 == 0) {
            return m / 60 + " h";
        }
        return m > 60 ? m / 60 + " h " + m % 60 + " min" : m + " min";
    }

    private static String join(String between, @Nullable String a, @Nullable String b) {
        if (a == null) {
            return b == null ? "" : b;
        }
        return b == null ? a : a + between + b;
    }
}
