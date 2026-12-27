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
     * The sessions an account's characters hold, one a realm: the first is the one a change tells and makes only where
     * held, the rest are kicked with it, a deliberate deviation (design §2, D-session-per-realm).
     */
    private record Sessions(List<Held> held) {
        static final Sessions NONE = new Sessions(List.of());

        Held first() {
            return held.isEmpty() ? Held.NONE : held.getFirst();
        }

        /** The rest, which a kick reaches too; none without one. */
        List<StaffOrder.Held> rest(boolean kick) {
            return !kick || held.size() < 2 ? List.of()
                    : held.subList(1, held.size()).stream().map(h -> new StaffOrder.Held(h.world(), h.epoch())).toList();
        }
    }

    /**
     * The sessions of each account named, read under a share lock (which orders a change against claims), by account id,
     * each account's in the order {@link Sessions} keeps them: the realm of world {@code world} (the change's, 0 for none)
     * first, then by realm; an account no world holds is absent. Each character with no session row is given one first,
     * as a claim gives it ({@code PgCharacterStore.fullClaim}): with no row to lock, a first login's claim could read the
     * account before this change commits and be held where this change saw none to kick; with one, the claim's insert
     * waits on this one.
     */
    private static Map<Long, Sessions> sessions(Connection c, List<Long> accounts, int world) throws SQLException {
        Map<Long, List<Held>> out = new java.util.HashMap<>();
        if (accounts.isEmpty()) {
            return Map.of();
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters"
                + " WHERE account_id = ANY (?) ORDER BY account_id, realm ON CONFLICT DO NOTHING")) {
            p.setArray(1, c.createArrayOf("bigint", accounts.toArray()));
            p.executeUpdate();
        }
        try (PreparedStatement p = c.prepareStatement("SELECT s.account_id, s.world, s.epoch, ch.id FROM game_sessions s"
                + " LEFT JOIN characters ch ON ch.account_id = s.account_id AND ch.realm = s.realm WHERE s.account_id = ANY (?)"
                + " ORDER BY s.account_id, s.realm IS NOT DISTINCT FROM (SELECT realm FROM worlds WHERE number = ?) DESC, s.realm"
                + " FOR SHARE OF s")) {
            p.setArray(1, c.createArrayOf("bigint", accounts.toArray()));
            p.setInt(2, world);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    int w = rs.getInt(2);
                    if (!rs.wasNull()) {
                        out.computeIfAbsent(rs.getLong(1), k -> new ArrayList<>()).add(new Held(w, rs.getLong(3), rs.getLong(4)));
                    }
                }
            }
        }
        Map<Long, Sessions> sessions = new java.util.HashMap<>();
        out.forEach((account, held) -> sessions.put(account, new Sessions(List.copyOf(held))));
        return sessions;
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
    private static List<CharacterRows.Account> lockUser(Connection c, long user) throws SQLException {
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
                    out.add(CharacterRows.Account.read(c, rs, 1));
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
    public static CharacterStore.ChangeOutcome change(Connection c, CharacterStore.AccountChange change, int world,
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
                        logOutTokenLogins(c, rs.getLong(1), null, change.issuer(), world, post);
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
            Map<Long, Sessions> held = change.kick() || command != null ? sessions(c, siblings.contains(target) ? siblings
                    : concat(siblings, target), world) : Map.of();
            List<CharacterRows.Account> all = lockUser(c, user);
            CharacterRows.Account a = all == null ? null
                    : all.stream().filter(x -> x.id() == target && x.username().equalsIgnoreCase(change.username())).findFirst().orElse(null);
            if (a == null) {
                // Moved to another user, or renamed, between the read and the lock.
                if (attempt < 3 && accountAndUser(c, change.username()) != null) {
                    continue;
                }
                return new CharacterStore.ChangeOutcome(CharacterStore.Changed.NO_ACCOUNT, null, null, 0, 0);
            }
            return made(c, change, world, post, attempted, a, user, all, held, banKicks);
        }
    }

    private static List<Long> concat(List<Long> ids, long id) {
        List<Long> out = new ArrayList<>(ids);
        out.add(id);
        return out;
    }

    private static CharacterStore.ChangeOutcome made(Connection c, CharacterStore.AccountChange change, int world,
            Consumer<Message> post, Long attempted, CharacterRows.Account a, long user, List<CharacterRows.Account> all,
            Map<Long, Sessions> sessions, boolean banKicks) throws SQLException {
        CharacterStore.Command command = change.command();
        Sessions mine = sessions.getOrDefault(a.id(), Sessions.NONE);
        Held h = mine.first();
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
        CharacterStore.UserFlags flags = applied(a.flags(), change.flags());
        Map<Long, Long> versions = write(c, user, rank, banned, flags, post);
        String detail = detail(change, a.rank(), h.world());
        CharacterStore.AccountState state = null;
        for (CharacterRows.Account x : all) {
            long version = versions.get(x.id());
            CharacterStore.AccountState s = new CharacterStore.AccountState(x.id(), x.username(), x.formerName(), rank, version, banned, flags);
            if (x.id() == a.id()) {
                state = s;
                staffRow(c, world, x.id(), version, change.issuer(), change.action(), detail);
                // ::kick's alone of the kicks, not a ban's (GameDatabase.java:467-469).
                boolean later = change.kick() && "kick".equals(change.action());
                post.accept(notification(new StaffOrder.AccountChanged(s, null, h.world(), h.epoch(), change.kick(),
                        command == null ? List.of() : command.lines(), world, later, change.kick() && LOG_OUT.equals(change.action()),
                        mine.rest(change.kick()))));
            } else {
                Sessions others = sessions.getOrDefault(x.id(), Sessions.NONE);
                Held o = others.first();
                staffRow(c, world, x.id(), version, change.issuer(), change.action(),
                        detail.substring(0, detail.length() - 1) + (detail.length() > 2 ? ", " : "") + "\"user_of\": " + json(a.username()) + "}");
                post.accept(notification(new StaffOrder.AccountChanged(s, null, banKicks ? o.world() : 0, banKicks ? o.epoch() : 0, banKicks,
                        List.of(), world, false, false, others.rest(banKicks))));
            }
        }
        return new CharacterStore.ChangeOutcome(CharacterStore.Changed.MADE, was, state, h.world(), h.character());
    }

    /** The mutes a merge of two users' sanctions compares, each an end as the ban's is. */
    private static final List<CharacterStore.Flag> ENDS = List.of(CharacterStore.Flag.MUTE_EXPIRES, CharacterStore.Flag.GLOBAL_MUTE);

    /**
     * User {@code to}'s sanctions made the stricter of its own and user {@code from}'s, whose account {@code moving} is
     * moving to it ({@link #moveAccount}), both users locked: written, with every account of {@code to}'s changed and told,
     * only where that changes {@code to}'s.
     */
    private static void stricter(Connection c, long from, long to, long moving, String issuer, Long issuerUser, long nowMs,
            Map<Long, Sessions> held, Consumer<Message> post) throws SQLException {
        UserState f = userState(c, from);
        UserState t = userState(c, to);
        long banned = stricterEnd(t.banned(), f.banned(), nowMs) ? f.banned() : t.banned();
        CharacterStore.UserFlags flags = t.flags();
        for (CharacterStore.Flag k : ENDS) {
            long theirs = endOf((Long) f.flags().get(k));
            if (stricterEnd(endOf((Long) t.flags().get(k)), theirs, nowMs)) {
                flags = flags.with(k, theirs);
            }
        }
        // A shadow mute goes with a mute of the moving user's that still holds; with none it says nothing.
        boolean fromMuted = holds(endOf(f.flags().muteExpires()), nowMs) || holds(endOf(f.flags().globalMute()), nowMs);
        if (fromMuted && Boolean.TRUE.equals(f.flags().shadowMute()) && !Boolean.TRUE.equals(t.flags().shadowMute())) {
            flags = flags.with(CharacterStore.Flag.SHADOW_MUTE, true);
        }
        if (banned == t.banned() && flags.equals(t.flags())) {
            return;
        }
        boolean kicks = holds(banned, nowMs) && !holds(t.banned(), nowMs);
        Map<Long, Long> versions = write(c, to, t.rank(), banned, flags, post);
        String detail = "{\"from_user\": " + from + ", \"account\": " + moving + ", \"banned_until_ms\": " + banned + "}";
        if (versions.isEmpty()) {
            userRow(c, null, to, issuer, issuerUser, "user_sanctions_merged", detail);
        }
        for (CharacterRows.Account x : lockUser(c, to)) {
            long version = versions.get(x.id());
            userRow(c, x.id(), to, issuer, issuerUser, "user_sanctions_merged", detail, version);
            Sessions all = kicks ? held.getOrDefault(x.id(), Sessions.NONE) : Sessions.NONE;
            Held h = all.first();
            post.accept(notification(new StaffOrder.AccountChanged(new CharacterStore.AccountState(x.id(), x.username(), x.formerName(),
                    t.rank(), version, banned, flags), null, h.world(), h.epoch(), kicks, List.of(), 0, false, false, all.rest(kicks))));
        }
    }

    /** The user's label, rank, ban and flags as stored, not held; null for no such user. */
    public static UserState userState(Connection c, long user) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT u.rank, u.banned_until_ms, " + CharacterRows.USER_FLAGS + ", u.label"
                + " FROM users u WHERE u.id = ?")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return null;
                }
                return new UserState(rs.getString(7), rs.getInt(1), rs.getLong(2), CharacterRows.flags(rs, 3), false);
            }
        }
    }

    /** Whether the end {@code theirs} outlasts {@code ours} at {@code nowMs}: -1, for good, outlasts every end; one past, none. */
    private static boolean stricterEnd(long ours, long theirs, long nowMs) {
        return holds(theirs, nowMs) && ours != -1 && (theirs == -1 || theirs > ours);
    }

    /** A mute's end, 0 for none. */
    static long endOf(Long v) {
        return v == null ? 0 : v;
    }

    private static boolean holds(long banned, long nowMs) {
        return banned == -1 || banned > nowMs;
    }

    /** {@code before} with {@code changes} made to it, each by its {@link CharacterStore.FlagMode}. */
    private static CharacterStore.UserFlags applied(CharacterStore.UserFlags before, List<CharacterStore.FlagChange> changes) {
        CharacterStore.UserFlags flags = before;
        for (CharacterStore.FlagChange k : changes) {
            Object had = flags.get(k.flag());
            boolean writes = switch (k.mode()) {
                case SET -> true;
                case UPDATE -> had != null;
                case SET_IF -> java.util.Objects.equals(had, k.expected());
            };
            if (writes) {
                flags = flags.with(k.flag(), k.value());
            }
        }
        return flags;
    }

    /** A user's label and state as a sanction finds it locked, and whether any world holds a session of any of its accounts. */
    public record UserState(String label, int rank, long banned, CharacterStore.UserFlags flags, boolean held) {}

    /** What a sanction writes: the ban's end (null leaves it), the flags, whether it kicks, and its lines for a player. */
    public record Sanction(Long banned, List<CharacterStore.FlagChange> flags, boolean kick, List<String> lines, String detail) {}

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
            Consumer<Message> post) throws SQLException {
        for (int attempt = 0; ; attempt++) {
            List<Long> ids = accountsOf(c, user);
            Map<Long, Sessions> held = sessions(c, ids, 0);
            List<CharacterRows.Account> all = lockUser(c, user);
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
            try (PreparedStatement p = c.prepareStatement("SELECT u.rank, u.banned_until_ms, " + CharacterRows.USER_FLAGS + ","
                    + " u.label FROM users u WHERE u.id = ?")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    found = new UserState(rs.getString(7), rs.getInt(1), rs.getLong(2), CharacterRows.flags(rs, 3), !held.isEmpty());
                }
            }
            Sanction s = sanctioning.choose(found);
            long banned = s.banned() != null ? s.banned() : found.banned();
            CharacterStore.UserFlags flags = applied(found.flags(), s.flags());
            Map<Long, Long> versions = write(c, user, found.rank(), banned, flags, post);
            if (all.isEmpty()) {
                userRow(c, null, user, issuer, issuerUser, action, s.detail());
            }
            boolean tells = s.kick() || !s.lines().isEmpty();
            for (CharacterRows.Account x : all) {
                long version = versions.get(x.id());
                userRow(c, x.id(), user, issuer, issuerUser, action, s.detail(), version);
                Sessions sx = tells ? held.getOrDefault(x.id(), Sessions.NONE) : Sessions.NONE;
                Held h = sx.first();
                // ::kick's alone of the kicks, not a ban's (GameDatabase.java:467-469).
                boolean later = s.kick() && "kick".equals(action);
                post.accept(notification(new StaffOrder.AccountChanged(new CharacterStore.AccountState(x.id(), x.username(),
                        x.formerName(), found.rank(), version, banned, flags), null, h.world(), h.epoch(), s.kick(), s.lines(), 0, later,
                        false, sx.rest(s.kick()))));
            }
            return new Sanctioned(found, held.size());
        }
    }

    /**
     * The action of a logout a character's own user asked for elsewhere: a session of theirs ended or revoked, or their game
     * password written. Its world makes it an ordinary logout request and then closes the connection ({@code
     * StaffOrder.AccountChanged#logOut}), never a kick: a player cannot leave a fight or a duel by it any sooner than by
     * its client's own logout or going away.
     * A deliberate deviation (design §2, D-self-service-logout).
     */
    public static final String LOG_OUT = "logout";

    /**
     * Before a write of user {@code user}'s game password, which revokes every login token of theirs (V15's trigger): the
     * characters those tokens logged in logged out where they play ({@link #LOG_OUT}), as revoking a session on the
     * Sessions card logs them out ({@code Launchers.revoke}), each by {@code issuer} on world {@code world}'s behalf (0 for
     * none); the account named {@code except} kept, null for none.
     */
    public static void logOutTokenLogins(Connection c, long user, String except, String issuer, int world,
            Consumer<Message> post) throws SQLException {
        for (String name : SessionTokenRows.openedBy(c, "t.user_id = ?", p -> p.setLong(1, user))) {
            if (!name.equalsIgnoreCase(except == null ? "" : except)) {
                change(c, new CharacterStore.AccountChange(name, null, null, List.of(), true, issuer, LOG_OUT, null, null), world,
                        post, null);
            }
        }
    }

    private static CharacterStore.AccountState state(CharacterRows.Account a, long version) {
        return new CharacterStore.AccountState(a.id(), a.username(), a.formerName(), a.rank(), version, a.banned(), a.flags());
    }

    /**
     * A change of the user {@code user}'s own state outside a world, the operator's or an admin's: its game password
     * ({@code password} with its legacy {@code salt}; null leaves it), its rank ({@code rank}; null leaves it), as
     * {@link #change} makes one, every one of its accounts' versions moved on, its staff row ({@code action} by
     * {@code issuer}, {@code detail} a JSON object) and its notification; a user with no account has one staff row of its
     * own. False for no user.
     */
    public static boolean changeUser(Connection c, long user, String password, String salt, Integer rank, String issuer, Long issuerUser,
            String action, String detail, Consumer<Message> post) throws SQLException {
        List<CharacterRows.Account> all = lockUser(c, user);
        if (all == null) {
            return false;
        }
        if (password != null) {
            logOutTokenLogins(c, user, null, issuer, 0, post);
            try (PreparedStatement p = c.prepareStatement("UPDATE users SET password = ?, password_salt = ? WHERE id = ?")) {
                p.setString(1, password);
                p.setString(2, salt == null ? "" : salt);
                p.setLong(3, user);
                p.executeUpdate();
            }
        }
        int newRank;
        long banned;
        CharacterStore.UserFlags flags;
        try (PreparedStatement p = c.prepareStatement("SELECT u.rank, u.banned_until_ms, " + CharacterRows.USER_FLAGS
                + " FROM users u WHERE u.id = ?")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                newRank = rank != null ? rank : rs.getInt(1);
                banned = rs.getLong(2);
                flags = CharacterRows.flags(rs, 3);
            }
        }
        Map<Long, Long> versions = write(c, user, newRank, banned, flags, post);
        if (all.isEmpty()) {
            userRow(c, null, user, issuer, issuerUser, action, detail);
        }
        for (CharacterRows.Account x : all) {
            long version = versions.get(x.id());
            userRow(c, x.id(), user, issuer, issuerUser, action, detail, version);
            post.accept(notification(new StaffOrder.AccountChanged(new CharacterStore.AccountState(x.id(), x.username(), x.formerName(),
                    newRank, version, banned, flags), null, 0, 0, false, List.of(), 0, false)));
        }
        return true;
    }

    /**
     * The account {@code account} moved to the user {@code to}: both users' rows locked in id order, then the account's;
     * the account takes the new user's rank, flags and password, its version moved on, its staff row and its
     * notification, which kicks its player where it is held when the user's ban holds at {@code nowMs}. The sanctions
     * the account brings are the user's after it, the stricter of each kept,
     * a deliberate deviation (design §2, D-user-state):
     * the later ban's end and each mute's, for good the latest, and a shadow mute when either user had one; where that
     * changes the user's, every account of theirs is changed with it, a staff row each, and the ones held kicked where
     * the ban holds anew. False for no such account or user.
     */
    public static boolean moveAccount(Connection c, long account, long to, String issuer, Long issuerUser, long nowMs,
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
        Map<Long, Sessions> held = sessions(c, concat(accountsOf(c, to), account), 0);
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
            stricter(c, from, to, account, issuer, issuerUser, nowMs, held, post);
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
                a = CharacterRows.Account.read(c, rs, 1);
            }
        }
        userRow(c, account, to, issuer, issuerUser, "user_account_moved", "{\"from_user\": " + from + ", \"to_user\": " + to + "}",
                a.version());
        boolean kick = a.banned() == -1 || a.banned() > nowMs;
        Sessions mine = held.getOrDefault(account, Sessions.NONE);
        Held h = mine.first();
        post.accept(notification(new StaffOrder.AccountChanged(state(a, a.version()), null, kick ? h.world() : 0, kick ? h.epoch() : 0, kick,
                List.of(), 0, false, false, mine.rest(kick))));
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

    /**
     * The user's state written, and every one of its accounts' versions moved on by one; the new versions by account id.
     * A change of its rank or its ban is news for each of its website sessions' map links ({@link #mapSessionsChanged}).
     */
    private static Map<Long, Long> write(Connection c, long user, int rank, long banned, CharacterStore.UserFlags flags,
            Consumer<Message> post) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT rank, banned_until_ms FROM users WHERE id = ?")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                if (rs.next() && (rs.getInt(1) != rank || rs.getLong(2) != banned)) {
                    mapSessionsChanged(c, user, post);
                }
            }
        }
        try (PreparedStatement p = c.prepareStatement("UPDATE users SET rank = ?, banned_until_ms = ?, mute_until_ms = ?,"
                + " global_mute_until_ms = ?, shadow_mute = ?, map_hidden = ? WHERE id = ?")) {
            p.setInt(1, rank);
            p.setLong(2, banned);
            p.setObject(3, flags.muteExpires(), Types.BIGINT);
            p.setObject(4, flags.globalMute(), Types.BIGINT);
            p.setObject(5, flags.shadowMute(), Types.BOOLEAN);
            p.setBoolean(6, flags.mapHidden());
            p.setLong(7, user);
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

    /**
     * Every website session of the user {@code user} told the JVMs as changed: what their map tokens name (staff's group
     * and reads, which a rank and a ban decide) is no longer so, and their links end at once, so their pages ask for
     * tokens as the sessions stand (docs/2026-11-24-world-map.md §7.2). A session no longer staff's is ended by the website
     * as it asks.
     * A deliberate deviation (design §2, D-map-link).
     */
    static void mapSessionsChanged(Connection c, long user, Consumer<Message> post) throws SQLException {
        long now = System.currentTimeMillis();
        try (PreparedStatement p = c.prepareStatement("SELECT id FROM website_sessions WHERE user_id = ? ORDER BY id")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    post.accept(Wire.mapSession(new fastrsc.server.social.MapSession(
                            fastrsc.server.social.MapSession.key(rs.getString(1)), false, now)));
                }
            }
        }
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

    /** A change's staff row detail: a rank's change with the rank it replaced, {@code fromRank}. */
    private static String detail(CharacterStore.AccountChange change, int fromRank, int kickWorld) {
        StringBuilder b = new StringBuilder("{");
        List<String> fields = new ArrayList<>();
        if (change.rank() != null) {
            fields.add("\"rank\": " + change.rank());
            fields.add("\"from_rank\": " + fromRank);
        }
        if (change.banned() != null) {
            fields.add("\"banned_until_ms\": " + change.banned());
        }
        for (CharacterStore.FlagChange k : change.flags()) {
            fields.add(json(k.flag().key) + ": " + (k.value() == null ? "null" : json(String.valueOf(k.value()))));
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
    public static void rename(Connection c, long account, CharacterStore.Rename r, int world, Consumer<Message> post)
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
        if (newHash != oldHash) {
            // The account's changes to its socials that its stored ones do not hold, which a login reads by its name: under
            // the new one (D-socials-every-realm).
            try (PreparedStatement p = c.prepareStatement("UPDATE bus_messages SET body = int8send(?) || substring(body FROM 9)"
                    + " WHERE kind = 15 AND substring(body FROM 1 FOR 8) = int8send(?)")) {
                p.setLong(1, newHash);
                p.setLong(2, oldHash);
                p.executeUpdate();
            }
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
                a = CharacterRows.Account.read(c, rs, 1);
            }
        }
        staffRow(c, world, account, a.version(), r.whoChanged(), "rename", "{\"from\": " + json(r.oldName()) + ", \"to\": "
                + json(r.newName()) + ", \"change_type\": " + r.changeType() + "}");
        post.accept(notification(new StaffOrder.AccountChanged(new CharacterStore.AccountState(a.id(), a.username(), a.formerName(),
                a.rank(), a.version(), a.banned(), a.flags()), previous, 0, 0, false, List.of(), world, false)));
    }
}
