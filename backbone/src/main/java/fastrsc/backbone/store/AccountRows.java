package fastrsc.backbone.store;

import fastrsc.backbone.bus.Message;
import fastrsc.backbone.social.Wire;
import fastrsc.server.login.Logins;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.social.StaffOrder;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Types;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.TreeMap;
import java.util.function.Consumer;

/**
 * An account change's rows (docs/account-changes.md §4.2), the same whether a world makes it ({@link PgCharacterStore})
 * or the operator's tools do ({@code fastrsc.backbone.admin.Accounts}): the account's row locked, its state and version
 * written, its staff row, and the notification every other world takes, each in the caller's transaction. The rank, the
 * ban and the mute keys are the account's in every realm, with no realm-scoped ban or mute, where upstream's group and
 * mutes are the player row's and its save's (MySqlQueries.java:122-127, PlayerService.java:431-441):
 * a deliberate deviation (design §2, D-account-state).
 */
public final class AccountRows {

    private AccountRows() {}

    /** The world holding an account's session, the session's epoch and the account's character there; world 0 for none. */
    private record Held(int world, long epoch, long character) {
        static final Held NONE = new Held(0, 0, 0);
    }

    /**
     * The session of each account named, read under a share lock (which orders a change against claims), by account id;
     * an account no world holds is absent. An account with no session row is given one first, as a claim gives it
     * ({@code PgCharacterStore.fullClaim}): with no row to lock, a first login's claim could read the account before this
     * change commits and be held where this change saw none to kick; with one, the claim's insert waits on this one.
     */
    private static Map<Long, Held> sessions(Connection c, List<Long> accounts) throws SQLException {
        Map<Long, Held> out = new java.util.HashMap<>();
        if (accounts.isEmpty()) {
            return out;
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO sessions (account_id) SELECT unnest(?::bigint[]) ORDER BY 1"
                + " ON CONFLICT DO NOTHING")) {
            p.setArray(1, c.createArrayOf("bigint", accounts.toArray()));
            p.executeUpdate();
        }
        try (PreparedStatement p = c.prepareStatement("SELECT s.account_id, s.world, s.epoch, ch.id FROM sessions s"
                + " LEFT JOIN worlds w ON w.number = s.world LEFT JOIN characters ch ON ch.account_id = s.account_id AND ch.realm = w.realm"
                + " WHERE s.account_id = ANY (?) ORDER BY s.account_id FOR SHARE OF s")) {
            p.setArray(1, c.createArrayOf("bigint", accounts.toArray()));
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    int w = rs.getInt(2);
                    if (!rs.wasNull()) {
                        out.put(rs.getLong(1), new Held(w, rs.getLong(3), rs.getLong(4)));
                    }
                }
            }
        }
        return out;
    }

    /** The ids of the user's accounts, in id order, read without a lock. */
    private static List<Long> accountsOf(Connection c, long user) throws SQLException {
        List<Long> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT id FROM accounts WHERE user_id = ? ORDER BY id")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.add(rs.getLong(1));
                }
            }
        }
        return out;
    }

    /**
     * The user's row locked {@code FOR UPDATE}, then each of its accounts' rows in id order, each as a read sees it (the
     * user's state in every one); empty for no user. Every change of a user's state takes the locks in this order,
     * after any session's, as creating an account under the user and moving one between users lock the user's row
     * first.
     */
    private static List<CharacterRows.Account> lockUser(Connection c, long user, CacheKeys keys) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM users WHERE id = ? FOR UPDATE")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return null;
                }
            }
        }
        List<CharacterRows.Account> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT " + CharacterRows.ACCOUNT_COLUMNS + " FROM " + CharacterRows.ACCOUNTS
                + " WHERE a.user_id = ? ORDER BY a.id FOR UPDATE OF a")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.add(CharacterRows.Account.read(c, rs, 1, keys));
                }
            }
        }
        return out;
    }

    /** The account named {@code username} (its case aside) and its user, read without a lock; null for none. */
    private static long[] accountAndUser(Connection c, String username) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT id, user_id FROM accounts WHERE lower(username) = lower(?)")) {
            p.setString(1, username);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? new long[] {rs.getLong(1), rs.getLong(2)} : null;
            }
        }
    }

    /**
     * The change {@code change} in {@code c}'s transaction. The rank, the ban and the account-level keys are the user's
     * who owns the account (docs/2026-11-27-users-and-accounts.md), so the change is every one of the user's accounts':
     * the sessions it must read first under a share lock (the account's when it kicks, tells the target or is made only
     * where held; each other account's when a ban kicks), which orders the change against claims; then the user's row
     * and its accounts' rows locked; the command's rank test made on the user's rank; the user's state written and
     * every one of its accounts' versions moved on, a staff row by {@code world} for each, and a notification each
     * handed to {@code post}: the named account's with the command's kick and lines, the others' kicked by a ban alone.
     * A user owning one account, as every account a registration makes, changes as that account did; one owning several
     * changes them all,
     * a deliberate deviation (design §2, D-user-state).
     *
     * <p>{@code attempted} is the version an earlier attempt of the change by this world wrote before its answer was lost
     * (null for none): when the account's staff rows hold that version from this world, the attempt landed, and nothing
     * is written again; the state is the account's as it stands, told again.
     */
    public static CharacterStore.ChangeOutcome change(Connection c, CharacterStore.AccountChange change, int world, CacheKeys keys,
            Consumer<Message> post, Long attempted) throws SQLException {
        CharacterStore.Command command = change.command();
        boolean banKicks = change.kick() && change.banned() != null;
        if (change.passwordOf() != null && attempted == null) {
            // The password written below revokes the user's tokens (V15's trigger); what they logged in goes first, as on
            // the other two paths that write it.
            try (PreparedStatement p = c.prepareStatement("SELECT user_id FROM accounts WHERE username = ?")) {
                p.setString(1, change.username());
                try (ResultSet rs = p.executeQuery()) {
                    if (rs.next()) {
                        kickTokenLogins(c, rs.getLong(1), null, change.issuer(), world, keys, post);
                    }
                }
            }
        }
        for (int attempt = 0; ; attempt++) {
            long[] found = accountAndUser(c, change.username());
            if (found == null) {
                return new CharacterStore.ChangeOutcome(CharacterStore.Changed.NO_ACCOUNT, null, null, 0, 0);
            }
            long target = found[0];
            long user = found[1];
            List<Long> siblings = banKicks ? accountsOf(c, user) : List.of(target);
            Map<Long, Held> held = change.kick() || command != null ? sessions(c, siblings.contains(target) ? siblings
                    : concat(siblings, target)) : Map.of();
            List<CharacterRows.Account> all = lockUser(c, user, keys);
            CharacterRows.Account a = all == null ? null
                    : all.stream().filter(x -> x.id() == target && x.username().equalsIgnoreCase(change.username())).findFirst().orElse(null);
            if (a == null) {
                // Moved to another user, or renamed, between the read and the lock.
                if (attempt < 3 && accountAndUser(c, change.username()) != null) {
                    continue;
                }
                return new CharacterStore.ChangeOutcome(CharacterStore.Changed.NO_ACCOUNT, null, null, 0, 0);
            }
            return made(c, change, world, keys, post, attempted, a, user, all, held, banKicks);
        }
    }

    private static List<Long> concat(List<Long> ids, long id) {
        List<Long> out = new ArrayList<>(ids);
        out.add(id);
        return out;
    }

    private static CharacterStore.ChangeOutcome made(Connection c, CharacterStore.AccountChange change, int world, CacheKeys keys,
            Consumer<Message> post, Long attempted, CharacterRows.Account a, long user, List<CharacterRows.Account> all,
            Map<Long, Held> sessions, boolean banKicks) throws SQLException {
        CharacterStore.Command command = change.command();
        Held h = sessions.getOrDefault(a.id(), Held.NONE);
        // copyPassword's target is named exactly (MySqlQueries.java:82), as the reference's SQLite compares it.
        if (change.passwordOf() != null && !a.username().equals(change.username())) {
            return new CharacterStore.ChangeOutcome(CharacterStore.Changed.NO_ACCOUNT, null, null, 0, 0);
        }
        CharacterStore.AccountState was = state(a, a.version());
        if (attempted != null && landed(c, a.id(), world, attempted)) {
            for (CharacterRows.Account x : all) {
                post.accept(notification(new StaffOrder.AccountChanged(state(x, x.version()), null, 0, 0, false, List.of(), world, false)));
            }
            return new CharacterStore.ChangeOutcome(CharacterStore.Changed.MADE, was, was, h.world(), h.character());
        }
        if (command != null && command.issuerGroup() != null && a.rank() != 10 && !a.username().equalsIgnoreCase(change.issuer())
                && command.issuerGroup() >= a.rank()) {
            return new CharacterStore.ChangeOutcome(CharacterStore.Changed.REFUSED, was, was, h.world(), h.character());
        }
        if (command != null && command.heldOnly() && h.world() == 0) {
            return new CharacterStore.ChangeOutcome(CharacterStore.Changed.NOT_HELD, was, was, 0, 0);
        }
        if (change.passwordOf() != null) {
            try (PreparedStatement p = c.prepareStatement("UPDATE users t SET password = f.password, password_salt = f.password_salt"
                    + " FROM accounts fa JOIN users f ON f.id = fa.user_id WHERE lower(fa.username) = lower(?) AND t.id = ?")) {
                p.setString(1, change.passwordOf());
                p.setLong(2, user);
                p.executeUpdate();
            }
        }
        int rank = change.rank() != null ? change.rank() : a.rank();
        long banned = change.banned() != null ? change.banned() : a.banned();
        Map<String, Object> cache = applied(a.cache(), change.keys());
        Map<Long, Long> versions = write(c, user, rank, banned, cache, keys);
        String detail = detail(change, h.world());
        CharacterStore.AccountState state = null;
        for (CharacterRows.Account x : all) {
            long version = versions.get(x.id());
            CharacterStore.AccountState s = new CharacterStore.AccountState(x.id(), x.username(), x.formerName(), rank, version, banned, cache);
            if (x.id() == a.id()) {
                state = s;
                staffRow(c, world, x.id(), version, change.issuer(), change.action(), detail);
                // ::kick's alone of the kicks, not a ban's (GameDatabase.java:467-469).
                boolean later = change.kick() && "kick".equals(change.action());
                post.accept(notification(new StaffOrder.AccountChanged(s, null, h.world(), h.epoch(), change.kick(),
                        command == null ? List.of() : command.lines(), world, later)));
            } else {
                Held o = sessions.getOrDefault(x.id(), Held.NONE);
                staffRow(c, world, x.id(), version, change.issuer(), change.action(),
                        detail.substring(0, detail.length() - 1) + (detail.length() > 2 ? ", " : "") + "\"user_of\": " + json(a.username()) + "}");
                post.accept(notification(new StaffOrder.AccountChanged(s, null, banKicks ? o.world() : 0, banKicks ? o.epoch() : 0, banKicks,
                        List.of(), world, false)));
            }
        }
        return new CharacterStore.ChangeOutcome(CharacterStore.Changed.MADE, was, state, h.world(), h.character());
    }

    /** The mute keys a merge of two users' sanctions compares, each an end as the ban's is. */
    private static final List<String> ENDS = List.of("mute_expires", "global_mute");

    /**
     * User {@code to}'s sanctions made the stricter of its own and user {@code from}'s, whose account {@code moving} is
     * moving to it ({@link #moveAccount}), both users locked: written, with every account of {@code to}'s changed and told,
     * only where that changes {@code to}'s.
     */
    private static void stricter(Connection c, long from, long to, long moving, String issuer, Long issuerUser, long nowMs, CacheKeys keys,
            Map<Long, Held> held, Consumer<Message> post) throws SQLException {
        UserState f = userState(c, from, keys);
        UserState t = userState(c, to, keys);
        long banned = stricterEnd(t.banned(), f.banned(), nowMs) ? f.banned() : t.banned();
        Map<String, Object> cache = new java.util.LinkedHashMap<>(t.cache());
        for (String k : ENDS) {
            if (stricterEnd(endOf(t.cache().get(k)), endOf(f.cache().get(k)), nowMs)) {
                cache.put(k, endOf(f.cache().get(k)));
            }
        }
        // A shadow mute goes with a mute of the moving user's that still holds; with none it says nothing.
        boolean fromMuted = holds(endOf(f.cache().get("mute_expires")), nowMs) || holds(endOf(f.cache().get("global_mute")), nowMs);
        if (fromMuted && Boolean.TRUE.equals(f.cache().get("shadow_mute")) && !Boolean.TRUE.equals(t.cache().get("shadow_mute"))) {
            cache.put("shadow_mute", true);
        }
        if (banned == t.banned() && cache.equals(t.cache())) {
            return;
        }
        boolean kicks = holds(banned, nowMs) && !holds(t.banned(), nowMs);
        Map<Long, Long> versions = write(c, to, t.rank(), banned, cache, keys);
        String detail = "{\"from_user\": " + from + ", \"account\": " + moving + ", \"banned_until_ms\": " + banned + "}";
        if (versions.isEmpty()) {
            userRow(c, null, to, issuer, issuerUser, "user_sanctions_merged", detail);
        }
        for (CharacterRows.Account x : lockUser(c, to, keys)) {
            long version = versions.get(x.id());
            userRow(c, x.id(), to, issuer, issuerUser, "user_sanctions_merged", detail, version);
            Held h = kicks ? held.getOrDefault(x.id(), Held.NONE) : Held.NONE;
            post.accept(notification(new StaffOrder.AccountChanged(new CharacterStore.AccountState(x.id(), x.username(), x.formerName(),
                    t.rank(), version, banned, cache), null, h.world(), h.epoch(), kicks, List.of(), 0, false)));
        }
    }

    /** The user's label, rank, ban and cache as stored, not held; null for no such user. */
    public static UserState userState(Connection c, long user, CacheKeys keys) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT u.rank, u.banned_until_ms, u.cache_key, u.cache_type, u.cache_value, u.label"
                + " FROM users u WHERE u.id = ?")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return null;
                }
                return new UserState(rs.getString(6), rs.getInt(1), rs.getLong(2), CharacterRows.cache(c, rs, 3, keys), false);
            }
        }
    }

    /** Whether the end {@code theirs} outlasts {@code ours} at {@code nowMs}: -1, for good, outlasts every end; one past, none. */
    private static boolean stricterEnd(long ours, long theirs, long nowMs) {
        return holds(theirs, nowMs) && ours != -1 && (theirs == -1 || theirs > ours);
    }

    static long endOf(Object v) {
        if (v == null) {
            return 0;
        }
        try {
            return v instanceof Number n ? n.longValue() : Long.parseLong(String.valueOf(v).trim());
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    private static boolean holds(long banned, long nowMs) {
        return banned == -1 || banned > nowMs;
    }

    /** {@code before} with {@code changes} made to it, each by its {@link CharacterStore.KeyMode}. */
    private static Map<String, Object> applied(Map<String, Object> before, List<CharacterStore.KeyChange> changes) {
        Map<String, Object> cache = new TreeMap<>(before);
        for (CharacterStore.KeyChange k : changes) {
            Object had = cache.get(k.key());
            switch (k.mode()) {
                case SET -> {
                    if (k.value() == null) {
                        cache.remove(k.key());
                    } else {
                        cache.put(k.key(), k.value());
                    }
                }
                case UPSERT_KEEPING_TYPE -> cache.put(k.key(), had == null ? k.value() : retyped(CharacterRows.type(had), k.value()));
                case UPDATE_KEEPING_TYPE -> {
                    if (had != null) {
                        cache.put(k.key(), retyped(CharacterRows.type(had), k.value()));
                    }
                }
                case SET_IF -> {
                    if (java.util.Objects.equals(had, k.expected())) {
                        if (k.value() == null) {
                            cache.remove(k.key());
                        } else {
                            cache.put(k.key(), k.value());
                        }
                    }
                }
            }
        }
        return cache;
    }

    /** A user's label and state as a sanction finds it locked, and whether any world holds a session of any of its accounts. */
    public record UserState(String label, int rank, long banned, Map<String, Object> cache, boolean held) {}

    /** What a sanction writes: the ban's end (null leaves it), the keys, whether it kicks, and its lines for a player. */
    public record Sanction(Long banned, List<CharacterStore.KeyChange> keys, boolean kick, List<String> lines, String detail) {}

    /** A sanction chosen on the user's state as locked; it may refuse by throwing. */
    @FunctionalInterface
    public interface Sanctioning {
        Sanction choose(UserState found) throws SQLException;
    }

    /** What a sanction found and how many of the user's accounts a world held. */
    public record Sanctioned(UserState before, int held) {}

    /**
     * A ban or mute of the user {@code user} as a whole, the website's: every one of its accounts' sessions read under a
     * share lock first, as {@link #change} reads the sessions a ban kicks, then the user's row and its accounts' rows
     * locked; {@code sanctioning} chooses the change on that state (and may refuse); the user's state written, every
     * account's version moved on, a staff row for each by {@code issuer} (its user {@code issuerUser}) about the user, and
     * a notification each, which the world holding that account's session takes with the kick and the lines, as a
     * staff command's change of a target online on another world is taken (docs/account-changes.md §4.9). A user owning
     * one account changes as {@code ::ban} or {@code ::mute} of that account changes it; one owning several has every
     * online character kicked or told, a deliberate deviation (design §2, D-user-state). Null for no user.
     */
    public static Sanctioned sanctionUser(Connection c, long user, String issuer, Long issuerUser, String action, Sanctioning sanctioning,
            CacheKeys keys, Consumer<Message> post) throws SQLException {
        for (int attempt = 0; ; attempt++) {
            List<Long> ids = accountsOf(c, user);
            Map<Long, Held> held = sessions(c, ids);
            List<CharacterRows.Account> all = lockUser(c, user, keys);
            if (all == null) {
                return null;
            }
            // An account given to or taken from the user between the read and the lock: read again under the user's lock,
            // which every such move takes.
            if (!all.stream().map(CharacterRows.Account::id).toList().equals(ids)) {
                if (attempt < 2) {
                    continue;
                }
                throw new IllegalStateException("user #" + user + "'s accounts changed while it was locked");
            }
            UserState found;
            try (PreparedStatement p = c.prepareStatement("SELECT u.rank, u.banned_until_ms, u.cache_key, u.cache_type, u.cache_value,"
                    + " u.label FROM users u WHERE u.id = ?")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    found = new UserState(rs.getString(6), rs.getInt(1), rs.getLong(2), CharacterRows.cache(c, rs, 3, keys), !held.isEmpty());
                }
            }
            Sanction s = sanctioning.choose(found);
            long banned = s.banned() != null ? s.banned() : found.banned();
            Map<String, Object> cache = applied(found.cache(), s.keys());
            Map<Long, Long> versions = write(c, user, found.rank(), banned, cache, keys);
            if (all.isEmpty()) {
                userRow(c, null, user, issuer, issuerUser, action, s.detail());
            }
            boolean tells = s.kick() || !s.lines().isEmpty();
            for (CharacterRows.Account x : all) {
                long version = versions.get(x.id());
                userRow(c, x.id(), user, issuer, issuerUser, action, s.detail(), version);
                Held h = tells ? held.getOrDefault(x.id(), Held.NONE) : Held.NONE;
                // ::kick's alone of the kicks, not a ban's (GameDatabase.java:467-469).
                boolean later = s.kick() && "kick".equals(action);
                post.accept(notification(new StaffOrder.AccountChanged(new CharacterStore.AccountState(x.id(), x.username(),
                        x.formerName(), found.rank(), version, banned, cache), null, h.world(), h.epoch(), s.kick(), s.lines(), 0, later)));
            }
            return new Sanctioned(found, held.size());
        }
    }

    /**
     * Before a write of user {@code user}'s game password, which revokes every login token of theirs (V15's trigger): the
     * characters those tokens logged in kicked where they play, as revoking a session on the Sessions card kicks them
     * ({@code Launchers.revoke}), each a kick by {@code issuer} on world {@code world}'s behalf (0 for none); the account
     * named {@code except} kept, null for none.
     */
    public static void kickTokenLogins(Connection c, long user, String except, String issuer, int world, CacheKeys keys,
            Consumer<Message> post) throws SQLException {
        for (String name : LoginTokenRows.openedBy(c, "t.user_id = ?", p -> p.setLong(1, user))) {
            if (!name.equalsIgnoreCase(except == null ? "" : except)) {
                change(c, new CharacterStore.AccountChange(name, null, null, List.of(), true, issuer, "kick", null, null), world, keys,
                        post, null);
            }
        }
    }

    private static CharacterStore.AccountState state(CharacterRows.Account a, long version) {
        return new CharacterStore.AccountState(a.id(), a.username(), a.formerName(), a.rank(), version, a.banned(), a.cache());
    }

    /**
     * A change of the user {@code user}'s own state outside a world, the operator's or an admin's: its game password
     * ({@code password} with its legacy {@code salt}; null leaves it), its rank ({@code rank}; null leaves it), as
     * {@link #change} makes one, every one of its accounts' versions moved on, its staff row ({@code action} by
     * {@code issuer}, {@code detail} a JSON object) and its notification; a user with no account has one staff row of its
     * own. False for no user.
     */
    public static boolean changeUser(Connection c, long user, String password, String salt, Integer rank, String issuer, Long issuerUser,
            String action, String detail, CacheKeys keys, Consumer<Message> post) throws SQLException {
        List<CharacterRows.Account> all = lockUser(c, user, keys);
        if (all == null) {
            return false;
        }
        if (password != null) {
            kickTokenLogins(c, user, null, issuer, 0, keys, post);
            try (PreparedStatement p = c.prepareStatement("UPDATE users SET password = ?, password_salt = ? WHERE id = ?")) {
                p.setString(1, password);
                p.setString(2, salt == null ? "" : salt);
                p.setLong(3, user);
                p.executeUpdate();
            }
        }
        int newRank;
        long banned;
        Map<String, Object> cache;
        try (PreparedStatement p = c.prepareStatement("SELECT u.rank, u.banned_until_ms, u.cache_key, u.cache_type, u.cache_value"
                + " FROM users u WHERE u.id = ?")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                newRank = rank != null ? rank : rs.getInt(1);
                banned = rs.getLong(2);
                cache = CharacterRows.cache(c, rs, 3, keys);
            }
        }
        Map<Long, Long> versions = write(c, user, newRank, banned, cache, keys);
        if (all.isEmpty()) {
            userRow(c, null, user, issuer, issuerUser, action, detail);
        }
        for (CharacterRows.Account x : all) {
            long version = versions.get(x.id());
            userRow(c, x.id(), user, issuer, issuerUser, action, detail, version);
            post.accept(notification(new StaffOrder.AccountChanged(new CharacterStore.AccountState(x.id(), x.username(), x.formerName(),
                    newRank, version, banned, cache), null, 0, 0, false, List.of(), 0, false)));
        }
        return true;
    }

    /**
     * The account {@code account} moved to the user {@code to}: both users' rows locked in id order, then the account's;
     * the account takes the new user's rank, keys and password, its version moved on, its staff row and its
     * notification, which kicks its player where it is held when the user's ban holds at {@code nowMs}. The sanctions
     * the account brings are the user's after it, the stricter of each kept,
     * a deliberate deviation (design §2, D-user-state):
     * the later ban's end and each mute's, for good the latest, and a shadow mute when either user had one; where that
     * changes the user's, every account of theirs is changed with it, a staff row each, and the ones held kicked where
     * the ban holds anew. False for no such account or user.
     */
    public static boolean moveAccount(Connection c, long account, long to, String issuer, Long issuerUser, long nowMs, CacheKeys keys,
            Consumer<Message> post) throws SQLException {
        long from;
        try (PreparedStatement p = c.prepareStatement("SELECT user_id FROM accounts WHERE id = ?")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return false;
                }
                from = rs.getLong(1);
            }
        }
        Map<Long, Held> held = sessions(c, concat(accountsOf(c, to), account));
        try (PreparedStatement p = c.prepareStatement("SELECT id FROM users WHERE id IN (?, ?) ORDER BY id FOR UPDATE")) {
            p.setLong(1, from);
            p.setLong(2, to);
            int n = 0;
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    n++;
                }
            }
            if (n != (from == to ? 1 : 2)) {
                return false;
            }
        }
        if (from != to) {
            stricter(c, from, to, account, issuer, issuerUser, nowMs, keys, held, post);
        }
        try (PreparedStatement p = c.prepareStatement("UPDATE accounts SET user_id = ?, version = version + 1 WHERE id = ? AND user_id = ?")) {
            p.setLong(1, to);
            p.setLong(2, account);
            p.setLong(3, from);
            if (p.executeUpdate() != 1) {
                return false;
            }
        }
        CharacterRows.Account a;
        try (PreparedStatement p = c.prepareStatement("SELECT " + CharacterRows.ACCOUNT_COLUMNS + " FROM " + CharacterRows.ACCOUNTS
                + " WHERE a.id = ?")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                a = CharacterRows.Account.read(c, rs, 1, keys);
            }
        }
        userRow(c, account, to, issuer, issuerUser, "user_account_moved", "{\"from_user\": " + from + ", \"to_user\": " + to + "}",
                a.version());
        boolean kick = a.banned() == -1 || a.banned() > nowMs;
        Held h = held.getOrDefault(account, Held.NONE);
        post.accept(notification(new StaffOrder.AccountChanged(state(a, a.version()), null, kick ? h.world() : 0, kick ? h.epoch() : 0, kick,
                List.of(), 0, false)));
        return true;
    }

    /**
     * A staff row about the user {@code user} by the operator's tools or the website (world 0): of its account
     * {@code account} where one is named, with the version that account's change made.
     */
    public static void userRow(Connection c, Long account, long user, String issuer, Long issuerUser, String action, String detail)
            throws SQLException {
        userRow(c, account, user, issuer, issuerUser, action, detail, null);
    }

    private static void userRow(Connection c, Long account, long user, String issuer, Long issuerUser, String action, String detail,
            Long version) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO staff_actions (world, account_id, version, issuer, issuer_user_id,"
                + " user_id, action, detail) VALUES (0, ?, ?, ?, ?, ?, ?, ?::jsonb)")) {
            p.setObject(1, account, Types.BIGINT);
            p.setObject(2, version, Types.BIGINT);
            p.setString(3, issuer);
            p.setObject(4, issuerUser, Types.BIGINT);
            p.setLong(5, user);
            p.setString(6, action);
            p.setString(7, detail);
            p.executeUpdate();
        }
    }

    /** {@code value}'s text as a value of the cache's {@code type}, a key's kept type; as text where it is not one. */
    private static Object retyped(int type, Object value) {
        try {
            return CharacterRows.value(type, String.valueOf(value));
        } catch (NumberFormatException e) {
            return String.valueOf(value);
        }
    }

    /**
     * The user's state written, and every one of its accounts' versions moved on by one; the new versions by account id.
     */
    private static Map<Long, Long> write(Connection c, long user, int rank, long banned, Map<String, Object> cache, CacheKeys keys)
            throws SQLException {
        keys.add(cache.keySet());
        try (PreparedStatement p = c.prepareStatement("UPDATE users SET rank = ?, banned_until_ms = ?, cache_key = ?, cache_type = ?,"
                + " cache_value = ? WHERE id = ?")) {
            p.setInt(1, rank);
            p.setLong(2, banned);
            bindCache(c, p, 3, cache, keys);
            p.setLong(6, user);
            p.executeUpdate();
        }
        Map<Long, Long> out = new java.util.HashMap<>();
        try (PreparedStatement p = c.prepareStatement("UPDATE accounts SET version = version + 1 WHERE user_id = ? RETURNING id, version")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.put(rs.getLong(1), rs.getLong(2));
                }
            }
        }
        return out;
    }

    /** An account's keys as its three columns from {@code at}, each null for none. */
    static void bindCache(Connection c, PreparedStatement p, int at, Map<String, Object> cache, CacheKeys keys) throws SQLException {
        if (cache.isEmpty()) {
            p.setNull(at, Types.ARRAY);
            p.setNull(at + 1, Types.ARRAY);
            p.setNull(at + 2, Types.ARRAY);
            return;
        }
        short[] k = new short[cache.size()];
        short[] t = new short[cache.size()];
        String[] v = new String[cache.size()];
        int i = 0;
        for (Map.Entry<String, Object> e : cache.entrySet()) {
            k[i] = keys.id(e.getKey());
            t[i] = (short) CharacterRows.type(e.getValue());
            v[i++] = String.valueOf(e.getValue());
        }
        p.setObject(at, k);
        p.setObject(at + 1, t);
        p.setArray(at + 2, c.createArrayOf("text", v));
    }

    /**
     * Whether the account's staff rows hold {@code version} written by {@code world}: one world's account changes run one
     * at a time on its account lane, so that row is the earlier attempt's.
     */
    public static boolean landed(Connection c, long account, int world, long version) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM staff_actions WHERE account_id = ? AND world = ? AND version = ?")) {
            p.setLong(1, account);
            p.setInt(2, world);
            p.setLong(3, version);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next();
            }
        }
    }

    /**
     * The bus message of an account change, for every world, the one that made it included: a kick of a session its own
     * claim took after the change was asked is its own to apply (docs/account-changes.md §4.3).
     */
    static Message notification(StaffOrder.AccountChanged o) {
        return Message.of(Message.ALL_WORLDS, Wire.STAFF, Wire.staff(new Wire.Staff("", o)));
    }

    /** The bus message of a rename parked with the world that holds the session, for every world as an account change's. */
    public static Message parked(StaffOrder.RenameParked o) {
        return Message.of(Message.ALL_WORLDS, Wire.STAFF, Wire.staff(new Wire.Staff("", o)));
    }

    /**
     * A staff row ({@code staff_actions}): the account change's, with the version it made, or upstream's
     * {@code staff_logs} action with what it names in {@code detail}, a JSON object.
     */
    public static void staffRow(Connection c, int world, Long account, Long version, String issuer, String action, String detail)
            throws SQLException {
        // A world's change names its staff member, an account by that name; the operator's tools (world 0) name none.
        try (PreparedStatement p = c.prepareStatement("INSERT INTO staff_actions (world, account_id, version, issuer, issuer_id,"
                + " issuer_user_id, action, detail) SELECT ?, ?, ?, ?, i.id, i.user_id, ?, ?::jsonb FROM (SELECT NULL) x"
                + " LEFT JOIN accounts i ON ? <> 0 AND lower(i.username) = lower(?)")) {
            p.setInt(1, world);
            p.setObject(2, account, Types.BIGINT);
            p.setObject(3, version, Types.BIGINT);
            p.setString(4, issuer);
            p.setString(5, action == null ? "account" : action);
            p.setString(6, detail);
            p.setInt(7, world);
            p.setString(8, issuer);
            p.executeUpdate();
        }
    }

    /**
     * A staff row whose issuer is the account {@code issuerId}, named {@code issuer}: a map session's, a staff read's. Its
     * id and its time in epoch microseconds, which together are its key.
     */
    public static long[] staffRow(Connection c, int world, Long account, String issuer, Long issuerId, String action, String detail)
            throws SQLException {
        Long user = null;
        if (issuerId != null) {
            try (PreparedStatement p = c.prepareStatement("SELECT user_id FROM accounts WHERE id = ?")) {
                p.setLong(1, issuerId);
                try (ResultSet rs = p.executeQuery()) {
                    user = rs.next() ? rs.getLong(1) : null;
                }
            }
        }
        return staffRow(c, world, account, issuer, issuerId, user, null, action, detail);
    }

    /**
     * A staff row whose issuer is the user {@code issuerUser} (by its account {@code issuerId} where one is known), named
     * {@code issuer}, about the account {@code account} or the user {@code user}, each null for none. Its id and its time
     * in epoch microseconds, which together are its key.
     */
    public static long[] staffRow(Connection c, int world, Long account, String issuer, Long issuerId, Long issuerUser, Long user,
            String action, String detail) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO staff_actions (world, account_id, issuer, issuer_id, issuer_user_id,"
                + " user_id, action, detail) VALUES (?, ?, ?, ?, ?, ?, ?, ?::jsonb) RETURNING id, (extract(epoch FROM at) * 1000000)::bigint")) {
            p.setInt(1, world);
            p.setObject(2, account, Types.BIGINT);
            p.setString(3, issuer);
            p.setObject(4, issuerId, Types.BIGINT);
            p.setObject(5, issuerUser, Types.BIGINT);
            p.setObject(6, user, Types.BIGINT);
            p.setString(7, action);
            p.setString(8, detail);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return new long[] {rs.getLong(1), rs.getLong(2)};
            }
        }
    }

    private static String detail(CharacterStore.AccountChange change, int kickWorld) {
        StringBuilder b = new StringBuilder("{");
        List<String> fields = new ArrayList<>();
        if (change.rank() != null) {
            fields.add("\"rank\": " + change.rank());
        }
        if (change.banned() != null) {
            fields.add("\"banned_until_ms\": " + change.banned());
        }
        for (CharacterStore.KeyChange k : change.keys()) {
            fields.add(json(k.key()) + ": " + (k.value() == null ? "null" : json(String.valueOf(k.value()))));
        }
        if (change.kick()) {
            fields.add("\"kick_world\": " + kickWorld);
        }
        if (change.passwordOf() != null) {
            fields.add("\"password_of\": " + json(change.passwordOf()));
        }
        b.append(String.join(", ", fields));
        return b.append('}').toString();
    }

    /** {@code s} as a JSON string. */
    static String json(String s) {
        StringBuilder b = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {
            char ch = s.charAt(i);
            switch (ch) {
                case '"' -> b.append("\\\"");
                case '\\' -> b.append("\\\\");
                // jsonb refuses U+0000 even escaped.
                case '\u0000' -> b.append('\uFFFD');
                default -> {
                    if (ch < 0x20) {
                        b.append(String.format("\\u%04x", (int) ch));
                    } else {
                        b.append(ch);
                    }
                }
            }
        }
        return b.append('"').toString();
    }

    /**
     * {@code renamePlayer} then {@code insertFormerName} (MySqlGameDatabase.java:179-221, :2838-2852): the account's name,
     * hash and former name, every friend entry of the old name (its case aside) and every ignore of its hash moved to the
     * new name, and the old name among the account's former names; with the account's version, its staff row and the
     * notification. {@code r}'s character id is not read. A friend entry a lister already has of the new name gives way to
     * the moved one, as a friend is keyed by its hash; an ignore list that names both keeps both, as upstream's does.
     */
    public static void rename(Connection c, long account, CharacterStore.Rename r, int world, CacheKeys keys, Consumer<Message> post)
            throws SQLException {
        long newHash = Logins.usernameToHash(r.newName());
        long oldHash = Logins.usernameToHash(r.oldName());
        String previous = null;
        try (PreparedStatement p = c.prepareStatement("SELECT username FROM accounts WHERE id = ? FOR UPDATE")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                if (rs.next()) {
                    previous = rs.getString(1);
                }
            }
        }
        try (PreparedStatement p = c.prepareStatement(
                "UPDATE accounts SET username = ?, username_hash = ?, former_name = ?, version = version + 1 WHERE id = ?")) {
            p.setString(1, r.newName());
            p.setLong(2, newHash);
            p.setString(3, r.formerName());
            p.setLong(4, account);
            p.executeUpdate();
        }
        if (newHash != oldHash) {
            try (PreparedStatement p = c.prepareStatement("DELETE FROM account_friends f USING account_friends o WHERE lower(o.name) = lower(?)"
                    + " AND f.account_id = o.account_id AND f.hash = ?")) {
                p.setString(1, r.oldName());
                p.setLong(2, newHash);
                p.executeUpdate();
            }
        }
        try (PreparedStatement p = c.prepareStatement(
                "UPDATE account_friends SET name = ?, former_name = ?, hash = ? WHERE lower(name) = lower(?)")) {
            p.setString(1, r.newName());
            p.setString(2, r.formerName());
            p.setLong(3, newHash);
            p.setString(4, r.oldName());
            p.executeUpdate();
        }
        // Each ignore of the old hash takes the new one where it stands, its ord kept, and a lister's entries of the new
        // hash, those it already had among them, are numbered again in ord's order: first to negative numbers, which no
        // stored entry has, then back, so no two entries ever hold one key.
        // A list already naming the new name so keeps its copies in their stored order, not in the order a lister's memory adds them: a deliberate deviation (design §2, D-ignores-by-entry).
        try (PreparedStatement p = c.prepareStatement("UPDATE account_ignores g SET hash = ?, nth = -1 - r.n,"
                + " former_hash = CASE WHEN g.hash = ? THEN ? ELSE g.former_hash END"
                + " FROM (SELECT account_id, hash, nth, row_number() OVER (PARTITION BY account_id ORDER BY ord, nth) - 1 n"
                + " FROM account_ignores WHERE hash IN (?, ?) AND account_id IN (SELECT account_id FROM account_ignores WHERE hash = ?)) r"
                + " WHERE g.account_id = r.account_id AND g.hash = r.hash AND g.nth = r.nth")) {
            p.setLong(1, newHash);
            p.setLong(2, oldHash);
            p.setLong(3, r.formerHash());
            p.setLong(4, oldHash);
            p.setLong(5, newHash);
            p.setLong(6, oldHash);
            p.executeUpdate();
        }
        try (PreparedStatement p = c.prepareStatement("UPDATE account_ignores SET nth = -1 - nth WHERE hash = ? AND nth < 0")) {
            p.setLong(1, newHash);
            p.executeUpdate();
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO account_former_names (account_id, ord, former_name, change_type,"
                + " changed_ws, changed_by, reason) VALUES (?, (SELECT coalesce(max(ord) + 1, 0) FROM account_former_names"
                + " WHERE account_id = ?), ?, ?, ?, ?, ?)")) {
            p.setLong(1, account);
            p.setLong(2, account);
            p.setString(3, r.oldName());
            p.setInt(4, r.changeType());
            p.setLong(5, r.timeSec());
            p.setString(6, r.whoChanged());
            p.setString(7, r.reason());
            p.executeUpdate();
        }
        CharacterRows.Account a;
        try (PreparedStatement p = c.prepareStatement("SELECT " + CharacterRows.ACCOUNT_COLUMNS + " FROM " + CharacterRows.ACCOUNTS
                + " WHERE a.id = ?")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                a = CharacterRows.Account.read(c, rs, 1, keys);
            }
        }
        staffRow(c, world, account, a.version(), r.whoChanged(), "rename", "{\"from\": " + json(r.oldName()) + ", \"to\": "
                + json(r.newName()) + ", \"change_type\": " + r.changeType() + "}");
        post.accept(notification(new StaffOrder.AccountChanged(new CharacterStore.AccountState(a.id(), a.username(), a.formerName(),
                a.rank(), a.version(), a.banned(), a.cache()), previous, 0, 0, false, List.of(), world, false)));
    }
}
