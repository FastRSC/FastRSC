package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.social.Wire;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.backbone.store.StaffEditRows;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.staff.StaffEdit;
import fastrsc.server.staff.StaffRules;
import fastrsc.server.staff.StoredEdits;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.function.Function;

/**
 * A staff member's edits of characters from the website (docs/staff-edits.md): each one transaction that checks the
 * issuer's capability and the target's rank on locked rows, records the edit, and makes it where the character is. A
 * character no world holds is written there and then, under its session's and its row's locks; one a world holds is
 * posted to that world on the bus, inside the transaction, for its player at the session's epoch alone, and the world
 * marks it made in the save that stores it. An edit whose world found no such player, or whose epoch has ended unanswered
 * (a world gone down), is picked again under the same locks: made once, never lost.
 * A deliberate deviation (design §2, D-staff-edits).
 */
public final class StaffEdits {

    /** How long a missed edit waits before it is picked again where its character's session is still held. */
    static final long RETRY_MS = 2_000;
    /** How long a posted edit goes unanswered, its session unmoved, before it is posted again (the post may be lost). */
    static final long REPOST_MS = 15_000;

    /**
     * An edit and where it stands: pending until made or refused (a world's miss is pending too, picked again), its line,
     * what it read and left (JSON objects, null until made), the world it was posted to (null for none), and its op.
     */
    public record Outcome(String requestId, String status, String line, String before, String after, Integer world, String realm,
            String character, String op, String issuer, long atMs) {

        public boolean done() {
            return status.equals("applied") || status.equals("refused");
        }

        /** What the edit read, as an object; null until made. */
        public Object beforeObject() {
            return before == null ? null : Json.read(before);
        }

        /** What the edit left, as an object; null until made. */
        public Object afterObject() {
            return after == null ? null : Json.read(after);
        }

        /** The edit asked for, as an object. */
        public Object opObject() {
            return Json.read(op);
        }
    }

    /** An outcome the staff channel is owed: the edit made by {@code issuer} of {@code group}. */
    public record Posted(String issuer, int group, String text) {}

    private final Accounts accounts;
    private final Database db;
    private final Function<String, StoredEdits> realms;

    /** @param realms each realm's rules for an edit of a stored character, its first world's conf and definitions */
    StaffEdits(Accounts accounts, Function<String, StoredEdits> realms) {
        this.accounts = accounts;
        this.db = accounts.deployment().db();
        this.realms = realms;
    }

    Database database() {
        return db;
    }

    /**
     * {@code edit} of the character {@code name} in {@code realm}, by {@code staff}, its id {@code requestId} the page's:
     * made, refused or posted; asked again with the same id, the outcome it had.
     */
    public Outcome submit(StaffActor staff, String requestId, String name, String realm, StaffEdit edit) {
        String id = uuid(requestId);
        // A realm no world of this deployment's config plays has no rules to edit its stored characters by: refused here,
        // so no such edit is ever stored.
        var _ = realms.apply(realm);
        List<Message> after = new ArrayList<>();
        Outcome o = db.tx(c -> {
            after.clear();
            Outcome known = read(c, id);
            if (known != null) {
                return mine(c, staff, id, known);
            }
            Integer stored = groupNow(c, staff.userId());
            if (stored == null) {
                throw new Accounts.Refused(Accounts.Refusal.DENIED, "no such staff member");
            }
            // The stricter of the stored rank, a player's while banned, and the session's group.
            int rank = Math.max(stored, staff.group());
            String no = StaffEdit.notAllowed(StaffRuleRows.read(c), staff.name(), rank, edit);
            if (no != null) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, no);
            }
            long account;
            long character;
            long targetUser;
            int targetRank;
            try (PreparedStatement p = c.prepareStatement("SELECT a.id, ch.id, u.id, u.rank FROM accounts a JOIN characters ch ON ch.account_id = a.id"
                    + " JOIN realms r ON r.id = ch.realm JOIN users u ON u.id = a.user_id WHERE lower(a.username) = lower(?) AND r.name = ?"
                    + " FOR SHARE OF u")) {
                p.setString(1, name);
                p.setString(2, realm);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no character of " + name + " in " + realm);
                    }
                    account = rs.getLong(1);
                    character = rs.getLong(2);
                    targetUser = rs.getLong(3);
                    targetRank = rs.getInt(4);
                }
            }
            // The commands' rank test (Moderator.java:1289, SuperModerator.java:185, Admins.java:3263) on the stored rank,
            // the user standing for the player: a staff member's own characters are never out of reach.
            no = StaffEdit.outranked(rank, targetUser == staff.userId(), targetRank);
            if (no != null) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, no);
            }
            try (PreparedStatement p = c.prepareStatement("INSERT INTO staff_edits (request_id, character_id, account_id, issuer_user, issuer_name,"
                    + " issuer_group, op, status) VALUES (?::uuid, ?, ?, ?, ?, ?, ?::jsonb, 'pending') ON CONFLICT (request_id) DO NOTHING")) {
                p.setString(1, id);
                p.setLong(2, character);
                p.setLong(3, account);
                p.setLong(4, staff.userId());
                p.setString(5, staff.name());
                p.setInt(6, rank);
                p.setString(7, edit.json());
                if (p.executeUpdate() == 0) {
                    return mine(c, staff, id, read(c, id));
                }
            }
            pick(c, id, after);
            return read(c, id);
        });
        accounts.flush(after);
        return o;
    }

    /** {@code known}, an edit asked for again: the asker's alone. */
    private static Outcome mine(Connection c, StaffActor staff, String id, Outcome known) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT issuer_user FROM staff_edits WHERE request_id = ?::uuid")) {
            p.setString(1, id);
            try (ResultSet rs = p.executeQuery()) {
                if (rs.next() && rs.getLong(1) != staff.userId()) {
                    throw new Accounts.Refused(Accounts.Refusal.RULES, "that edit id is another staff member's");
                }
            }
        }
        return known;
    }

    /** The edit {@code requestId} as it stands, the asker's alone; null for none. */
    public Outcome outcome(StaffActor staff, String requestId) {
        String id = uuid(requestId);
        return db.snapshot(c -> {
            Outcome o = read(c, id);
            return o == null ? null : mine(c, staff, id, o);
        });
    }

    /** The edit {@code requestId} as it stands; null for none. */
    Outcome outcome(String requestId) {
        String id = uuid(requestId);
        return db.snapshot(c -> read(c, id));
    }

    private static final String OUTCOME = "SELECT e.request_id, e.status, e.result, e.before::text, e.after::text, e.world, r.name, a.username,"
            + " e.op::text, e.issuer_name, (extract(epoch FROM e.created_at) * 1000)::bigint FROM staff_edits e"
            + " JOIN characters ch ON ch.id = e.character_id JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = ch.realm"
            + " WHERE e.request_id = ?::uuid";

    private static Outcome read(Connection c, String id) throws SQLException {
        try (PreparedStatement p = c.prepareStatement(OUTCOME)) {
            p.setString(1, id);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return null;
                }
                String status = rs.getString(2);
                return new Outcome(rs.getString(1), status.equals("missed") ? "pending" : status, rs.getString(3), rs.getString(4),
                        rs.getString(5), (Integer) rs.getObject(6), rs.getString(7), rs.getString(8), rs.getString(9), rs.getString(10),
                        rs.getLong(11));
            }
        }
    }

    /**
     * The open edits due a look, each picked again where its character is ({@link #settle}): a miss past its wait, and a
     * post whose session has moved on since, or that has gone unanswered past {@link #REPOST_MS}; with {@code account}
     * not null that account's alone, whatever their times.
     *
     * @return how many were looked at
     */
    public int sweep(Long account) {
        return sweep(account, System.err::println);
    }

    /**
     * {@link #sweep(Long)}, each edit's look its own: one that fails is logged to {@code log} and refused when it fails on
     * its own data ({@link #permanent}), else looked at again after a wait that doubles with each failure in a row
     * ({@link #RETRY_MS} to {@link #MOST_BACKOFF_MS}). An edit failing waits behind none and holds up none: those that have
     * failed least come first. Thrown only when the database cannot be reached to record a failure.
     */
    public int sweep(Long account, java.util.function.Consumer<String> log) {
        List<String> due = db.snapshot(c -> {
            List<String> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT e.request_id FROM staff_edits e JOIN characters ch ON ch.id = e.character_id"
                    + " LEFT JOIN game_sessions s ON s.account_id = ch.account_id AND s.realm = ch.realm"
                    + " WHERE e.status IN ('pending', 'missed') AND (? OR e.account_id = ?)"
                    + " AND (e.failures = 0 OR coalesce(e.retry_at, now()) <= now()) AND (NOT ?"
                    + " OR e.status = 'missed' AND coalesce(e.retry_at, e.updated_at) <= now()"
                    + " OR e.status = 'pending' AND (s.world IS DISTINCT FROM e.world OR s.epoch IS DISTINCT FROM e.epoch OR ch.holder IS DISTINCT FROM e.epoch"
                    + " OR e.updated_at < now() - make_interval(secs => ?))) ORDER BY e.failures, e.created_at LIMIT 200")) {
                p.setBoolean(1, account == null);
                p.setLong(2, account == null ? 0 : account);
                p.setBoolean(3, account == null);
                p.setDouble(4, REPOST_MS / 1000.0);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(rs.getString(1));
                    }
                }
            }
            return out;
        });
        for (String id : due) {
            try {
                settle(id);
            } catch (RuntimeException e) {
                failed(id, e, log);
            }
        }
        return due.size();
    }

    /** The longest wait before a failing edit is looked at again. */
    static final long MOST_BACKOFF_MS = 300_000;

    /**
     * The look at the open edit {@code id} that threw {@code e}, recorded: refused with a terse reason when the failure is
     * its own data's and no world can have made it ({@link #refuseUnmade}), else its wait before the next look doubled.
     */
    private void failed(String id, RuntimeException e, java.util.function.Consumer<String> log) {
        boolean permanent = permanent(e);
        log.accept("staff edits: edit " + id + (permanent ? " refused: " : " to be tried again: ") + e);
        if (permanent) {
            try {
                if (db.tx(c -> refuseUnmade(c, id, "not made: " + terse(e)))) {
                    return;
                }
            } catch (RuntimeException again) {
                log.accept("staff edits: edit " + id + " could not be refused: " + again);
            }
        }
        db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE staff_edits SET failures = failures + 1,"
                    + " retry_at = now() + make_interval(secs => least(?, ? * power(2, least(failures, 16)))) WHERE request_id = ?::uuid"
                    + " AND status IN ('pending', 'missed')")) {
                p.setDouble(1, MOST_BACKOFF_MS / 1000.0);
                p.setDouble(2, RETRY_MS / 1000.0);
                p.setString(3, id);
                p.executeUpdate();
            }
            return null;
        });
    }

    /**
     * Whether {@code e} is a failure of the edit's own data, which no later look mends: a refusal, a value out of range or
     * malformed, a string too long for the bus, a statement the database refused for its data.
     */
    static boolean permanent(Throwable e) {
        for (Throwable t = e; t != null; t = t.getCause()) {
            if (t instanceof Accounts.Refused || t instanceof IllegalArgumentException || t instanceof Json.Malformed
                    || t instanceof java.io.UTFDataFormatException
                    || t instanceof SQLException s && s.getSQLState() != null && s.getSQLState().startsWith("22")) {
                return true;
            }
        }
        return false;
    }

    /** {@code e}'s reason in a few words: the innermost message, at most 200 characters. */
    private static String terse(Throwable e) {
        Throwable t = e;
        while (t.getCause() != null && t.getCause() != t) {
            t = t.getCause();
        }
        String m = t.getMessage() == null ? t.getClass().getSimpleName() : t.getMessage();
        return m.length() > 200 ? m.substring(0, 200) : m;
    }

    /**
     * The open edit {@code id} refused with {@code line}, under the locks in the deployment's order, unless its last post
     * went to the session that still holds the character at the epoch posted: that world may have made it, and its save
     * would store the edit with no mark to take. False, and nothing written, then.
     */
    private boolean refuseUnmade(Connection c, String id, String line) throws SQLException {
        long account;
        long character;
        try (PreparedStatement p = c.prepareStatement("SELECT account_id, character_id FROM staff_edits WHERE request_id = ?::uuid"
                + " AND status IN ('pending', 'missed')")) {
            p.setString(1, id);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return true;
                }
                account = rs.getLong(1);
                character = rs.getLong(2);
            }
        }
        Place at = place(c, account, character);
        try (PreparedStatement p = c.prepareStatement("SELECT status, world, epoch FROM staff_edits WHERE request_id = ?::uuid FOR UPDATE")) {
            p.setString(1, id);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                if (!rs.getString(1).equals("pending") && !rs.getString(1).equals("missed")) {
                    return true;
                }
                if (mayBeMade(c, at, (Integer) rs.getObject(2), rs.getLong(3))) {
                    return false;
                }
            }
        }
        refuse(c, id, line);
        return true;
    }

    /**
     * Whether a world may have made an edit last posted to {@code world} at {@code epoch} whose save has not yet stored it:
     * the session that holds the character is still that one, at that epoch, as its holder.
     */
    private boolean mayBeMade(Connection c, Place at, Integer world, long epoch) throws SQLException {
        return world != null && held(c, at) && at.world().equals(world) && at.epoch() == epoch && at.holder() == epoch;
    }

    /** Whether a session of a world of the character's realm, or of a world no longer known, holds the character. */
    private static boolean held(Connection c, Place at) throws SQLException {
        return at.world() != null && (at.worldRealm() == -1 || at.worldRealm() == realmId(c, at.realm()));
    }

    /** The open edit {@code id} looked at again under its session's and its character's locks ({@link #pick}). */
    public void settle(String id) {
        List<Message> after = new ArrayList<>();
        db.tx(c -> {
            after.clear();
            pick(c, id, after);
            return null;
        });
        accounts.flush(after);
    }

    /** Where a character is, as the locks taken found it. */
    private record Place(long account, long character, String realm, Integer world, long epoch, long holder, int worldRealm,
            boolean worldLive, boolean takesEdits) {}

    /**
     * The open edit {@code id} made where its character is, under the locks in the deployment's order: the issuer's and
     * the target's users', its session's, its character's, then the edit's own row. Still posted to a session that holds
     * the character at the epoch posted to, it waits for that world's answer, posted again past {@link #REPOST_MS}.
     * Otherwise it takes a new path or attempt, and the issuer's capability, rank and ban and the target's rank are checked
     * again as they stand: an edit they no longer allow is refused, or, where its last post's world may yet store it
     * ({@link #mayBeMade}), waits until that session ends. Then: with no world of the character's realm holding it, the
     * stored row is edited here; held by a live world of the realm at the epoch the character's holder names, the edit is
     * posted there at a new attempt, which no answer to an earlier attempt can mark; held while its holder is not that
     * epoch (a final save committed, its session not yet released) or by a world not answering, it waits
     * {@link #RETRY_MS} and is picked again. A world whose jar takes no staff edits has the edit refused.
     */
    private void pick(Connection c, String id, List<Message> after) throws SQLException {
        long account;
        long character;
        Long issuerUser;
        try (PreparedStatement p = c.prepareStatement("SELECT account_id, character_id, issuer_user FROM staff_edits WHERE request_id = ?::uuid"
                + " AND status IN ('pending', 'missed')")) {
            p.setString(1, id);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return;
                }
                account = rs.getLong(1);
                character = rs.getLong(2);
                issuerUser = (Long) rs.getObject(3);
            }
        }
        Ranks ranks = ranks(c, issuerUser, account);
        Place at = place(c, account, character);
        String status;
        Integer world;
        long epoch;
        int attempt;
        String op;
        String issuer;
        int group;
        long updatedAgoMs;
        try (PreparedStatement p = c.prepareStatement("SELECT status, world, epoch, attempt, op::text, issuer_name, issuer_group,"
                + " (extract(epoch FROM now() - updated_at) * 1000)::bigint FROM staff_edits WHERE request_id = ?::uuid FOR UPDATE")) {
            p.setString(1, id);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                status = rs.getString(1);
                world = (Integer) rs.getObject(2);
                epoch = rs.getLong(3);
                attempt = rs.getInt(4);
                op = rs.getString(5);
                issuer = rs.getString(6);
                group = rs.getInt(7);
                updatedAgoMs = rs.getLong(8);
            }
        }
        if (!status.equals("pending") && !status.equals("missed")) {
            return;
        }
        StaffEdit edit = StaffEdit.of(map(op));
        boolean mayBeMade = mayBeMade(c, at, world, epoch);
        if (status.equals("pending") && mayBeMade) {
            if (updatedAgoMs >= REPOST_MS) {
                post(c, id, attempt, at, issuer, group, issuerUser, edit, after);
            }
            return;
        }
        // The stricter of the group the edit was asked with and the issuer's stored rank now, a player's while banned.
        group = ranks.issuer() == null ? StaffRules.USER : Math.max(group, ranks.issuer());
        String no = ranks.issuer() == null ? issuer + "'s user is gone" : StaffEdit.notAllowed(StaffRuleRows.read(c), issuer, group, edit);
        if (no == null) {
            no = StaffEdit.outranked(group, issuerUser != null && ranks.targetUser() == issuerUser, ranks.target());
        }
        if (no != null) {
            if (mayBeMade) {
                waitAgain(c, id);
            } else {
                refuse(c, id, no);
            }
            return;
        }
        if (!held(c, at)) {
            stored(c, id, attempt + 1, at, edit);
        } else if (at.holder() == at.epoch() && at.worldLive()) {
            if (!at.takesEdits()) {
                refuse(c, id, "world " + at.world() + " takes no staff edits until it restarts");
                return;
            }
            post(c, id, attempt + 1, at, issuer, group, issuerUser, edit, after);
        } else {
            waitAgain(c, id);
        }
    }

    /** The open edit {@code id} missed, to be picked again after {@link #RETRY_MS}. */
    private static void waitAgain(Connection c, String id) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE staff_edits SET status = 'missed', retry_at = now() + make_interval(secs => ?),"
                + " failures = 0, updated_at = now() WHERE request_id = ?::uuid")) {
            p.setDouble(1, RETRY_MS / 1000.0);
            p.setString(2, id);
            p.executeUpdate();
        }
    }

    /**
     * The issuer's group now (their stored rank, a player's while banned; null once their user is deleted), and the
     * target's user and rank.
     */
    private record Ranks(Integer issuer, long targetUser, int target) {}

    /**
     * {@link Ranks} read on the issuer's and the target's user rows, locked {@code FOR SHARE} in id order, as
     * {@link #submit} reads them. Thrown, for a later look, when the account moved to another user meanwhile.
     */
    private Ranks ranks(Connection c, Long issuerUser, long account) throws SQLException {
        long targetUser = targetUser(c, account);
        Integer issuer = null;
        int target = StaffRules.USER;
        try (PreparedStatement p = c.prepareStatement("SELECT id, rank, banned_until_ms FROM users WHERE id = ? OR id = ? ORDER BY id FOR SHARE")) {
            p.setLong(1, issuerUser == null ? targetUser : issuerUser);
            p.setLong(2, targetUser);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    if (issuerUser != null && rs.getLong(1) == issuerUser) {
                        issuer = accounts.bannedNow(rs.getLong(3)) ? StaffRules.USER : rs.getInt(2);
                    }
                    if (rs.getLong(1) == targetUser) {
                        target = rs.getInt(2);
                    }
                }
            }
        }
        if (targetUser(c, account) != targetUser) {
            throw new IllegalStateException("account " + account + " moved to another user while its edit was looked at");
        }
        return new Ranks(issuer, targetUser, target);
    }

    private static long targetUser(Connection c, long account) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT user_id FROM accounts WHERE id = ?")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return rs.getLong(1);
            }
        }
    }

    /** The user's group as their row, locked {@code FOR SHARE}, stands: their rank, a player's while banned; null for none. */
    private Integer groupNow(Connection c, long user) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT rank, banned_until_ms FROM users WHERE id = ? FOR SHARE")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                return !rs.next() ? null : accounts.bannedNow(rs.getLong(2)) ? StaffRules.USER : rs.getInt(1);
            }
        }
    }

    /** The character's session (its realm's) and row locked, in that order, and where it is. */
    private Place place(Connection c, long account, long character) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters"
                + " WHERE id = ? ON CONFLICT DO NOTHING")) {
            p.setLong(1, character);
            p.executeUpdate();
        }
        Integer world;
        long instance;
        long epoch;
        try (PreparedStatement p = c.prepareStatement("SELECT s.world, s.instance, s.epoch FROM game_sessions s JOIN characters ch"
                + " ON ch.account_id = s.account_id AND ch.realm = s.realm WHERE ch.id = ? FOR UPDATE OF s")) {
            p.setLong(1, character);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                world = (Integer) rs.getObject(1);
                instance = rs.getLong(2);
                epoch = rs.getLong(3);
            }
        }
        long holder;
        String realm;
        try (PreparedStatement p = c.prepareStatement("SELECT ch.holder, r.name FROM characters ch JOIN realms r ON r.id = ch.realm WHERE ch.id = ?"
                + " FOR UPDATE OF ch")) {
            p.setLong(1, character);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                holder = rs.getLong(1);
                realm = rs.getString(2);
            }
        }
        int worldRealm = -1;
        boolean live = false;
        boolean takes = false;
        if (world != null) {
            try (PreparedStatement p = c.prepareStatement("SELECT realm, up AND instance = ? AND heartbeat > now() - make_interval(secs => ?),"
                    + " staff_edits IS NOT DISTINCT FROM instance FROM worlds WHERE number = ?")) {
                p.setLong(1, instance);
                p.setDouble(2, accounts.deployment().expiry().toMillis() / 1000.0);
                p.setInt(3, world);
                try (ResultSet rs = p.executeQuery()) {
                    if (rs.next()) {
                        worldRealm = rs.getShort(1);
                        live = rs.getBoolean(2);
                        takes = rs.getBoolean(3);
                    }
                }
            }
        }
        return new Place(account, character, realm, world, epoch, holder, worldRealm, live, takes);
    }

    private static short realmId(Connection c, String realm) throws SQLException {
        return PgCharacterStore.realmId(c, realm);
    }

    /**
     * The edit made to the stored row of a character no world of its realm holds, here, at {@code attempt}: only while the
     * character's row is held by no session (its holder 0). The save sequence moves on, so a login that read the
     * character before reads it again at its claim; and as a stored item's change outside a save moves it on
     * ({@code PgCharacterStore.unheld}), a session no world holds has its epoch moved on and its resume token dropped with
     * the write. A session a world of another realm holds is left as it is: that world holds its own character by it.
     */
    private void stored(Connection c, String id, int attempt, Place at, StaffEdit edit) throws SQLException {
        if (at.holder() != 0) {
            refuse(c, id, "the character's row is held by a session that is not live");
            return;
        }
        PgCharacterStore.StoredRow row = PgCharacterStore.readStored(c, at.character(), accounts.keys());
        if (row == null) {
            refuse(c, id, "the character's stored row could not be read");
            return;
        }
        StoredEdits.Result r = realms.apply(at.realm()).apply(row.row(), edit);
        if (!r.applied()) {
            refuse(c, id, r.refused());
            return;
        }
        PgCharacterStore.writeStored(c, accounts.keys(), row, r.next());
        try (PreparedStatement p = c.prepareStatement("UPDATE game_sessions s SET epoch = epoch + 1, token_hash = NULL FROM characters ch"
                + " WHERE ch.id = ? AND s.account_id = ch.account_id AND s.realm = ch.realm AND s.world IS NULL")) {
            p.setLong(1, at.character());
            p.executeUpdate();
        }
        try (PreparedStatement p = c.prepareStatement("UPDATE staff_edits SET status = 'pending', attempt = ?, world = NULL, epoch = NULL"
                + " WHERE request_id = ?::uuid")) {
            p.setInt(1, attempt);
            p.setString(2, id);
            p.executeUpdate();
        }
        if (!StaffEditRows.made(c, 0, id, r.before(), r.after(), r.line())) {
            throw new IllegalStateException("staff edit " + id + " moved while its row was locked");
        }
    }

    private static void refuse(Connection c, String id, String line) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE staff_edits SET status = 'refused', result = ?, retry_at = NULL, updated_at = now()"
                + " WHERE request_id = ?::uuid AND status IN ('pending', 'missed')")) {
            p.setString(1, line);
            p.setString(2, id);
            p.executeUpdate();
        }
    }

    /** The edit posted to the world holding the character, for its player at the session's epoch, at {@code attempt}. */
    private void post(Connection c, String id, int attempt, Place at, String issuer, int group, Long issuerUser, StaffEdit edit,
            List<Message> after) throws SQLException {
        String username;
        long targetUser;
        try (PreparedStatement p = c.prepareStatement("SELECT username, user_id FROM accounts WHERE id = ?")) {
            p.setLong(1, at.account());
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                username = rs.getString(1);
                targetUser = rs.getLong(2);
            }
        }
        try (PreparedStatement p = c.prepareStatement("UPDATE staff_edits SET status = 'pending', attempt = ?, world = ?, epoch = ?, retry_at = NULL,"
                + " failures = 0, updated_at = now() WHERE request_id = ?::uuid")) {
            p.setInt(1, attempt);
            p.setInt(2, at.world());
            p.setLong(3, at.epoch());
            p.setString(4, id);
            p.executeUpdate();
        }
        StaffOrder.CharacterEdit order = new StaffOrder.CharacterEdit(id, attempt, at.world(), at.epoch(), at.character(), username, issuer, group,
                issuerUser != null && targetUser == issuerUser, edit);
        accounts.within(c, after, Message.of(at.world(), Wire.STAFF, Wire.staff(new Wire.Staff("", order))));
    }

    /**
     * The outcomes the staff channel is owed, each claimed once: an edit made, as its line; one refused is claimed with
     * nothing to post.
     */
    public List<Posted> owed() {
        return db.tx(c -> {
            List<Posted> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("UPDATE staff_edits e SET posted = true FROM characters ch, accounts a, realms r"
                    + " WHERE e.request_id IN (SELECT request_id FROM staff_edits WHERE NOT posted AND status IN ('applied', 'refused')"
                    + " ORDER BY created_at LIMIT 50 FOR UPDATE SKIP LOCKED) AND ch.id = e.character_id AND a.id = ch.account_id AND r.id = ch.realm"
                    + " RETURNING e.status, e.issuer_name, e.issuer_group, e.result, a.username, r.name")) {
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        if (rs.getString(1).equals("applied")) {
                            out.add(new Posted(rs.getString(2), rs.getInt(3), rs.getString(5) + " (" + rs.getString(6) + "): " + rs.getString(4)));
                        }
                    }
                }
            }
            return out;
        });
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Object> map(String json) {
        if (!(Json.read(json) instanceof Map<?, ?> m)) {
            throw new IllegalArgumentException("an edit is an object");
        }
        return (Map<String, Object>) m;
    }

    /** An edit's id as the page drew it: a UUID, lower case. */
    static String uuid(String requestId) {
        try {
            return UUID.fromString(requestId).toString();
        } catch (IllegalArgumentException | NullPointerException e) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "an edit's id is a UUID");
        }
    }

    /** {@code json}, the page's edit, as an edit; refused when it is none. */
    public static StaffEdit edit(String json) {
        try {
            if (!(Json.read(json) instanceof Map<?, ?> m)) {
                throw new IllegalArgumentException("an edit is an object");
            }
            @SuppressWarnings("unchecked")
            Map<String, ?> o = (Map<String, ?>) m;
            return StaffEdit.of(o);
        } catch (IllegalArgumentException | Json.Malformed e) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, e.getMessage());
        }
    }
}
