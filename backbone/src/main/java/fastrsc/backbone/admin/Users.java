package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.importer.ImportPolicy;
import fastrsc.backbone.importer.Importer;
import fastrsc.backbone.social.Wire;
import fastrsc.backbone.store.AccountRows;
import fastrsc.backbone.store.CacheKeys;
import fastrsc.backbone.store.SessionTokenRows;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.login.Logins;
import fastrsc.server.net.ClientAddresses;
import fastrsc.server.staff.SanctionReach;
import fastrsc.server.staff.StaffRules;
import java.sql.Array;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.LongSupplier;

/**
 * The users who own accounts (docs/2026-11-27-users-and-accounts.md): a person, who signs in to the website with a
 * provider's login (Discord), owns accounts, may have up to their online limit's characters logged in in each realm, and
 * holds the rank, the ban and the mutes ({@link AccountRows#change}), and upstream's game password, which the world's own
 * login, registration and password change keep and check and no page of the website sets or shows.
 *
 * <p>Three callers: the website's own pages for the user signed in ({@link #signIn}, {@link #user}, {@link #createAccount},
 * {@link #history}); staff with the {@link StaffRules.Capability#USERS} capability ({@link #find}, {@link #look}, {@link
 * #link}, {@link #unlink}, {@link #setOnlineLimit}), every call of theirs a staff row; and the operator's tools ({@code
 * UsersCli}), as the Owner. A change of what a game login reads (the rank, the ban) is an account change of each of the user's accounts, so every world learns of it as it
 * commits; a login and the policy are the website's alone, and the online limit each world's claim reads as it counts
 * ({@code online_admits}, V31__online_limit_per_realm.sql).
 */
public final class Users {

    /** Upstream's Transfer iron man mode, which no hiscores list (IronmanMode.java:8, HiscoresController.php:156). */
    private static final int IRON_TRANSFER = 4;

    /** How far back a session may have begun for {@link #realmStats} to count it: 30 days. */
    private static final long RECENT_LOOKBACK_MS = 30L * 86_400_000L;

    /** A stack of items: the item, how many, whether a bank note, and whether worn (wielded) where it lies. */
    public record Stack(int id, int amount, boolean noted, boolean worn) {}

    /**
     * A character as its last save left it ({@link #character}): its skills' current and maximum levels and whole
     * experience in the world's skill order, its combat level (the game's, {@link #combatLevel}), quest points and
     * fatigue (the client's percent), its inventory and bank in slot order, what it wears (the equipment tab's items,
     * then the inventory's worn ones), and its tile.
     */
    public record CharacterDetail(String account, String realm, int[] skillCur, int[] skillMax, long[] skillXp,
            int combatLevel, int questPoints, int fatigue, List<Stack> inventory, List<Stack> bank, List<Stack> worn, int x,
            int y) {}



    /** A provider's login of a user's, as the provider last named it. */
    public record Login(long id, String provider, String subject, String username, String displayName, String avatar, long linkedMs,
            long lastUsedMs) {}

    /** Where a character is online: its world's number and name. */
    public record Online(int world, String worldName) {}

    /**
     * A character of an account, in one realm: its total level (the sum of its skills' maxima), its combat level (the
     * game's, of its max levels under its realm's conf; 0 where the conf's is not modelled), its quest points, where it
     * is online now (null for nowhere), when it was last seen: now while online, else its last session's end, else
     * its last login (epoch ms; 0 for never), and the world it is on, else the one its last session was on (null for
     * none in the login history).
     */
    public record Character(String realm, long id, int totalLevel, int combatLevel, int questPoints, Online online, long lastSeenMs,
            Integer lastWorld) {}

    /** An account a user owns, with its character in each realm. */
    public record OwnedAccount(long id, String name, long createdMs, List<Character> characters) {}

    /**
     * How many of the user's characters are logged in in each realm they have one in, by the realm's name, and how many
     * may be in each realm: its admin's {@code override}, else the policy's default.
     */
    public record OnlineLimit(Map<String, Integer> online, int limit, Integer override) {}

    /**
     * A user as its page and staff see it: its handle, label, rank, ban and mute ends (0 none, -1 for good, else epoch ms), its
     * online limit, when it may make its next account on the website (epoch ms, 0 now), its
     * logins and its accounts; the reason the ban in force was given on the website, null for none; and whether it is a
     * test login ({@link #createTest}).
     */
    public record User(long id, String handle, String label, int rank, String groupName, long bannedUntil, long muteExpires, long globalMute,
            long createdMs, OnlineLimit onlineLimit, long nextCreateMs, List<Login> logins,
            List<OwnedAccount> accounts, String banReason, boolean test) {}

    /** A user found by staff: enough to tell them apart. */
    public record Found(long id, String handle, String label, int rank, String groupName, List<Login> logins, List<String> accounts,
            boolean test) {}

    /**
     * The sign-up rules ({@code signup_policy}): the online limit of a user with none set, whether making an account on
     * the website needs a linked login, and its pace: at most {@code createBurst} accounts at once, then one more each
     * {@code createRefillSeconds}.
     */
    public record Policy(int defaultOnlineLimit, boolean accountsNeedLogin, int createBurst, int createRefillSeconds) {

        /**
         * When a user whose creation bucket is full again at {@code bucketFullMs} may make their next account: {@code
         * now} or before when one is free.
         */
        long nextCreate(long bucketFullMs) {
            return bucketFullMs - (createBurst - 1L) * createRefillSeconds * 1000L;
        }
    }

    /** What a provider's grant proved of a person: the provider, its subject id, and the names and avatar it gave. */
    public record Proved(String provider, String subject, String username, String displayName, String avatar) {}

    /** A sign-in: the user, its login, and whether this sign-in made the user. */
    public record SignedIn(long user, long login, boolean made) {}

    /** A game session of one of the user's accounts, from the login history. */
    public record GameSession(long loginMs, long logoutMs, String ended, String account, String realm, int world, String ip,
            String client) {}

    private static final int MAX_LABEL = 64;
    private static final int MAX_FIELD = 128;
    private static final int MAX_FOUND = 50;

    private final Accounts accounts;
    private final Database db;
    private final CacheKeys keys;
    private final LongSupplier clock;

    Users(Accounts accounts, Database db, CacheKeys keys, LongSupplier clock) {
        this.accounts = accounts;
        this.db = db;
        this.keys = keys;
        this.clock = clock;
    }

    // ---- signing in ----

    /**
     * The user whose login {@code p} names, its names and avatar brought up to date and its last use now; a user made
     * with that login when none has it, its label the login's display name. Two first sign-ins of one subject at once make
     * one user: the second finds the first's login.
     */
    public SignedIn signIn(Proved p) {
        return java.util.Objects.requireNonNull(signIn(p, true));
    }

    /**
     * As {@link #signIn(Proved)}, but with {@code make} false a login no user has makes none: null, and nothing written.
     */
    public SignedIn signIn(Proved p, boolean make) {
        String provider = field("provider", p.provider(), 32);
        String subject = field("subject", p.subject(), MAX_FIELD);
        String username = clip(p.username());
        String display = clip(p.displayName());
        String avatar = clip(p.avatar());
        long now = clock.getAsLong();
        for (int attempt = 0; ; attempt++) {
            SignedIn in;
            boolean raced = false;
            try {
                in = db.tx(c -> {
                try (PreparedStatement q = c.prepareStatement("UPDATE user_logins SET username = ?, display_name = ?, avatar = ?,"
                        + " last_used_ms = ? WHERE provider = ? AND subject = ? RETURNING id, user_id")) {
                    q.setString(1, username);
                    q.setString(2, display);
                    q.setString(3, avatar);
                    q.setLong(4, now);
                    q.setString(5, provider);
                    q.setString(6, subject);
                    try (ResultSet rs = q.executeQuery()) {
                        if (rs.next()) {
                            return new SignedIn(rs.getLong(2), rs.getLong(1), false);
                        }
                    }
                }
                if (!make) {
                    return null;
                }
                long user;
                try (PreparedStatement q = c.prepareStatement("INSERT INTO users (label, created_ms) VALUES (?, ?) RETURNING id")) {
                    q.setString(1, label(display.isEmpty() ? username.isEmpty() ? provider + " " + subject : username : display));
                    q.setLong(2, now);
                    try (ResultSet rs = q.executeQuery()) {
                        rs.next();
                        user = rs.getLong(1);
                    }
                }
                try (PreparedStatement q = c.prepareStatement("INSERT INTO user_logins (user_id, provider, subject, username, display_name,"
                        + " avatar, linked_ms, last_used_ms) VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (provider, subject) DO NOTHING"
                        + " RETURNING id")) {
                    q.setLong(1, user);
                    q.setString(2, provider);
                    q.setString(3, subject);
                    q.setString(4, username);
                    q.setString(5, display);
                    q.setString(6, avatar);
                    q.setLong(7, now);
                    q.setLong(8, now);
                    try (ResultSet rs = q.executeQuery()) {
                        if (!rs.next()) {
                            // Another sign-in of the subject made its user first: this one's is rolled back, and theirs found.
                            throw new Raced();
                        }
                        AccountRows.userRow(c, null, user, label(display), user, "user_made", "{\"provider\": " + Json.write(provider)
                                + ", \"subject\": " + Json.write(subject) + "}");
                        return new SignedIn(user, rs.getLong(1), true);
                    }
                }
            });
            } catch (Raced e) {
                in = null;
                raced = true;
            }
            if (!raced) {
                return in;
            }
            if (attempt > 3) {
                throw new IllegalStateException("the sign-in of " + provider + " " + subject + " raced too often");
            }
        }
    }

    /** A sign-in that lost the race to make a subject's user; the transaction rolls back and the sign-in reads again. */
    private static final class Raced extends RuntimeException {
        Raced() {
            super(null, null, false, false);
        }
    }

    // ---- reads ----

    /** The user {@code id} as its page shows it. */
    public User user(long id) {
        return db.snapshot(c -> user(c, id));
    }

    /**
     * The user whose handle is {@code handle}, for a staff route ({@code op}) that needs {@code capability}: refused
     * ({@link Accounts.Refusal#FORBIDDEN}) below it before the handle is looked up, so that a caller below it is answered
     * alike whether or not the handle names a user. A handle that names none is a staff row ({@code user_lookup}) and
     * refused ({@link Accounts.Refusal#NOT_FOUND}).
     */
    public long userOf(StaffActor staff, StaffRules.Capability capability, String op, String handle) {
        Long id = db.tx(c -> {
            if (!StaffRuleRows.read(c).allows(staff.group(), capability)) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, staff.name() + "'s group (" + staff.group() + ") may not "
                        + capability.key());
            }
            Long found = handle == null ? null : one(c, "SELECT id FROM users WHERE handle = ?", handle);
            if (found == null) {
                Map<String, Object> d = new LinkedHashMap<>();
                d.put("read", op);
                d.put("by_handle", handle);
                d.put("error", "not_found");
                d.put("session", staff.session());
                d.put("peer", staff.peer());
                AccountRows.staffRow(c, 0, null, staff.name(), null, staff.userId(), null, "user_lookup", Json.write(d));
            }
            return found;
        });
        if (id == null) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such user");
        }
        return id;
    }

    /** User {@code id}'s handle. */
    static String handleOf(Connection c, long id) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT handle FROM users WHERE id = ?")) {
            p.setLong(1, id);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such user");
                }
                return rs.getString(1);
            }
        }
    }

    User user(Connection c, long id) throws SQLException {
        String label;
        int rank;
        long banned;
        long created;
        Integer override;
        long bucketFull;
        long muteExpires;
        long globalMute;
        String handle;
        boolean test;
        try (PreparedStatement p = c.prepareStatement("SELECT label, rank, banned_until_ms, created_ms, online_limit, mute_until_ms,"
                + " global_mute_until_ms, create_bucket_full_ms, handle, test FROM users WHERE id = ?")) {
            p.setLong(1, id);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such user");
                }
                handle = rs.getString(9);
                test = rs.getBoolean(10);
                label = rs.getString(1);
                rank = rs.getInt(2);
                banned = rs.getLong(3);
                created = rs.getLong(4);
                override = (Integer) rs.getObject(5);
                muteExpires = rs.getLong(6);
                globalMute = rs.getLong(7);
                bucketFull = rs.getLong(8);
            }
        }
        List<OwnedAccount> owned = owned(c, id);
        Policy policy = policy(c);
        Map<String, Integer> online = new TreeMap<>();
        for (OwnedAccount a : owned) {
            for (Character ch : a.characters()) {
                online.merge(ch.realm(), ch.online() != null ? 1 : 0, Integer::sum);
            }
        }
        long next = policy.nextCreate(bucketFull);
        return new User(id, handle, label, rank, group(rank), banned, muteExpires, globalMute,
                created, new OnlineLimit(Collections.unmodifiableMap(online), override != null ? override : policy.defaultOnlineLimit(), override),
                next > clock.getAsLong() ? next : 0, logins(c, id), owned,
                banned == -1 || banned > clock.getAsLong() ? banReason(c, id, banned) : null, test);
    }

    /** The reason the ban that set {@code banned} was given on the website ({@link #ban}); null for none or for a ban in game. */
    private static String banReason(Connection c, long user, long banned) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT detail ->> 'reason' FROM staff_actions WHERE user_id = ? AND action = 'ban'"
                + " AND detail ->> 'banned_until_ms' = ? ORDER BY at DESC, id DESC LIMIT 1")) {
            p.setLong(1, user);
            p.setString(2, Long.toString(banned));
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? rs.getString(1) : null;
            }
        }
    }

    static List<Login> logins(Connection c, long user) throws SQLException {
        List<Login> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT id, provider, subject, username, display_name, avatar, linked_ms, last_used_ms"
                + " FROM user_logins WHERE user_id = ? ORDER BY provider")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.add(new Login(rs.getLong(1), rs.getString(2), rs.getString(3), rs.getString(4), rs.getString(5), rs.getString(6),
                            rs.getLong(7), rs.getLong(8)));
                }
            }
        }
        return out;
    }

    /** The user's accounts by name, each with its characters by realm. */
    private List<OwnedAccount> owned(Connection c, long user) throws SQLException {
        Map<Long, OwnedAccount> out = new LinkedHashMap<>();
        try (PreparedStatement p = c.prepareStatement("SELECT id, username, created_ws FROM accounts WHERE user_id = ? ORDER BY lower(username)")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.put(rs.getLong(1), new OwnedAccount(rs.getLong(1), rs.getString(2), rs.getLong(3) * 1000, new ArrayList<>()));
                }
            }
        }
        if (out.isEmpty()) {
            return List.of();
        }
        long now = clock.getAsLong();
        // A character is online where the account's session is held by a live world of its realm.
        try (PreparedStatement p = c.prepareStatement("SELECT ch.account_id, r.name, ch.id, (SELECT coalesce(sum(m), 0) FROM unnest(ch.skill_max) m),"
                + " ch.quest_points, ch.last_login_ws, w.number, w.name, ch.skill_max, l.seen, l.world"
                + " FROM characters ch JOIN realms r ON r.id = ch.realm"
                + " LEFT JOIN game_sessions s ON s.account_id = ch.account_id AND s.realm = ch.realm"
                + " LEFT JOIN worlds w ON w.number = s.world AND w.realm = ch.realm AND w.up AND w.instance = s.instance"
                + " AND w.heartbeat > now() - make_interval(secs => ?) AND ch.holder <> 0"
                + " LEFT JOIN LATERAL (SELECT coalesce(h.logout_ms, h.login_ms) seen, h.world"
                + " FROM game_session_log h WHERE h.character_id = ch.id ORDER BY h.login_ms DESC LIMIT 1) l ON true"
                + " WHERE ch.account_id = ANY (?) ORDER BY ch.account_id, r.name")) {
            p.setDouble(1, accounts.expiry().toMillis() / 1000.0);
            p.setArray(2, c.createArrayOf("bigint", out.keySet().toArray()));
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    int world = rs.getInt(7);
                    Online online = rs.wasNull() ? null : new Online(world, rs.getString(8));
                    long seen = online != null ? now : rs.getObject(10) != null ? rs.getLong(10) : rs.getLong(6) * 1000;
                    String realm = rs.getString(2);
                    int last = rs.getInt(11);
                    Integer lastWorld = online != null ? Integer.valueOf(online.world()) : rs.wasNull() ? null : Integer.valueOf(last);
                    out.get(rs.getLong(1)).characters().add(new Character(realm, rs.getLong(3), rs.getInt(4),
                            combatLevel(realm, ints(rs.getArray(9))), rs.getInt(5), online, seen, lastWorld));
                }
            }
        }
        List<OwnedAccount> list = new ArrayList<>();
        for (OwnedAccount a : out.values()) {
            list.add(new OwnedAccount(a.id(), a.name(), a.createdMs(), List.copyOf(a.characters())));
        }
        return list;
    }

    /** The newest {@code limit} game sessions of the user's accounts, those that began before {@code beforeMs} (0: any). */
    public List<GameSession> history(long user, long beforeMs, int limit) {
        int n = Math.clamp(limit, 1, 200);
        return db.snapshot(c -> {
            List<GameSession> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT l.login_ms, coalesce(l.logout_ms, 0), coalesce(l.logout_reason::text, ''),"
                    + " l.username, coalesce(r.name, ''), l.world, l.ip, coalesce(l.client_family, '') || CASE WHEN l.client_version IS NULL"
                    + " THEN '' ELSE ' ' || l.client_version END FROM game_session_log l LEFT JOIN realms r ON r.id = l.realm"
                    + " WHERE l.user_id = ? AND (? = 0 OR l.login_ms < ?) ORDER BY l.login_ms DESC LIMIT ?")) {
                p.setLong(1, user);
                p.setLong(2, beforeMs);
                p.setLong(3, beforeMs);
                p.setInt(4, n);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(new GameSession(rs.getLong(1), rs.getLong(2), rs.getString(3), rs.getString(4), rs.getString(5), rs.getInt(6),
                                rs.getString(7), rs.getString(8).strip()));
                    }
                }
            }
            return out;
        });
    }

    /**
     * One of the user's characters in full, as its last save left it: each skill's current and maximum level and its
     * experience, in the world's skill order; the items it wears (the equipment's worn ones, then the inventory's); and
     * where it stood. The character is account {@code account}'s (its name in any case) in realm {@code realm}. Null for
     * none of the user's.
     */
    public CharacterDetail character(long user, String realm, String account) {
        return db.snapshot(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT a.username, r.name, ch.skill_cur, ch.skill_max, ch.skill_xp,"
                    + " ch.eq_item, ch.eq_amount, ch.eq_noted, ch.eq_worn, ch.inv_item, ch.inv_amount, ch.inv_noted, ch.inv_worn,"
                    + " ch.x, ch.y, ch.quest_points, ch.fatigue, b.item, b.amount, b.noted"
                    + " FROM characters ch JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = ch.realm"
                    + " LEFT JOIN character_banks b ON b.character_id = ch.id"
                    + " WHERE lower(a.username) = lower(?) AND r.name = ? AND a.user_id = ?")) {
                p.setString(1, account);
                p.setString(2, realm);
                p.setLong(3, user);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        return null;
                    }
                    int[] max = ints(rs.getArray(4));
                    long[] xp = longs(rs.getArray(5));
                    for (int i = 0; i < xp.length; i++) {
                        xp[i] /= 4;
                    }
                    int[] eqItem = ints(rs.getArray(6));
                    int[] eqAmount = ints(rs.getArray(7));
                    Boolean[] eqNoted = (Boolean[]) rs.getArray(8).getArray();
                    Array eqWornArray = rs.getArray(9);
                    Boolean[] eqWorn = eqWornArray == null ? null : (Boolean[]) eqWornArray.getArray();
                    int[] invItem = ints(rs.getArray(10));
                    int[] invAmount = ints(rs.getArray(11));
                    Boolean[] invNoted = (Boolean[]) rs.getArray(12).getArray();
                    Boolean[] invWorn = (Boolean[]) rs.getArray(13).getArray();
                    List<Stack> worn = new ArrayList<>();
                    for (int i = 0; i < eqItem.length; i++) {
                        if (eqWorn == null || Boolean.TRUE.equals(eqWorn[i])) {
                            worn.add(new Stack(eqItem[i], eqAmount[i], Boolean.TRUE.equals(eqNoted[i]), true));
                        }
                    }
                    List<Stack> inventory = new ArrayList<>();
                    for (int i = 0; i < invItem.length; i++) {
                        Stack st = new Stack(invItem[i], invAmount[i], Boolean.TRUE.equals(invNoted[i]), Boolean.TRUE.equals(invWorn[i]));
                        inventory.add(st);
                        if (st.worn()) {
                            worn.add(st);
                        }
                    }
                    List<Stack> bank = new ArrayList<>();
                    Array bankItems = rs.getArray(18);
                    if (bankItems != null) {
                        int[] bItem = ints(bankItems);
                        int[] bAmount = ints(rs.getArray(19));
                        Boolean[] bNoted = (Boolean[]) rs.getArray(20).getArray();
                        for (int i = 0; i < bItem.length; i++) {
                            bank.add(new Stack(bItem[i], bAmount[i], Boolean.TRUE.equals(bNoted[i]), false));
                        }
                    }
                    return new CharacterDetail(rs.getString(1), realm, ints(rs.getArray(3)), max, xp,
                            combatLevel(realm, max), rs.getInt(16), fatiguePercent(rs.getInt(17)), List.copyOf(inventory),
                            List.copyOf(bank), List.copyOf(worn), rs.getInt(14), rs.getInt(15));
                }
            }
        });
    }

    /** {@code Player.MAX_FATIGUE}, the whole of fatigue, which the client shows as 100% (Player.java:109). */
    private static final int MAX_FATIGUE = 150000;

    private static int fatiguePercent(int fatigue) {
        return (int) ((long) Math.clamp(fatigue, 0, MAX_FATIGUE) * 100 / MAX_FATIGUE);
    }

    /** A hiscores table ({@link #hiscores}): a realm's characters ranked one way. */
    public sealed interface HiscoreTable {
        /** By total level, then total experience. */
        record Overall() implements HiscoreTable {}

        /**
         * By one skill (its index in the world's skill order): whoever reached the experience limit first, then by
         * experience; level 30 and over only.
         */
        record Skill(int index) implements HiscoreTable {}

        /** By the kills of one NPC (its id). */
        record Npc(int id) implements HiscoreTable {}

        /** By every NPC's kills. */
        record NpcOverall() implements HiscoreTable {}
    }

    /** A row of a hiscores table: its rank, the account's name, its level (0 for a kills table), and its experience or kills. */
    public record HiscoreRow(int rank, String account, int level, long value, int ironMode) {}

    /**
     * A page of a hiscores table: its rows, how many rows the table has (those whose name holds the search, with one),
     * the page shown (1 up), how many there are and the rows a page, and the rank of the name searched for when a row is it exactly
     * (null otherwise).
     */
    public record HiscorePage(List<HiscoreRow> rows, int total, int page, int pages, int perPage, Integer found) {}

    /** A hiscores page's rows at the fewest (rsc.vet's, HiscoresController.php:161, paginate(21)). */
    public static final int HISCORE_PAGE = 21;

    /** A hiscores page's rows at the most: a tall window's table filled. */
    public static final int HISCORE_PAGE_MAX = 100;

    /**
     * A hiscores table's terms over the eligible characters {@code e}: its level, value and cap, who is in it, and how it
     * orders its rows ({@link #order}).
     */
    private record TableSql(String level, String value, String cap, String where, Order by) {

        enum Order {
            /** By value, then level, the highest first. */
            VALUE_LEVEL,
            /** By the cap, the earliest first and none last, then value, the highest first. */
            CAP,
            /** By value, the highest first. */
            VALUE
        }

        /**
         * The table's order as terms ascending over the columns named {@code level}, {@code value} and {@code cap}; ties
         * are the caller's (by the character made first).
         */
        List<String> order(String level, String value, String cap) {
            return switch (by) {
                case VALUE_LEVEL -> List.of("-" + value, "-" + level);
                case CAP -> List.of("coalesce(" + cap + ", 9223372036854775807)", "-" + value);
                case VALUE -> List.of("-" + value);
            };
        }
    }

    private static TableSql tableSql(HiscoreTable table) {
        return switch (table) {
            case HiscoreTable.Overall _ -> new TableSql("(SELECT coalesce(sum(m), 0) FROM unnest(e.skill_max) m)",
                    "(SELECT least(div(coalesce(sum(v), 0), 4), 9223372036854775807)::bigint FROM unnest(e.skill_xp) v)",
                    "NULL::bigint", "true", TableSql.Order.VALUE_LEVEL);
            case HiscoreTable.Skill k -> {
                int i = k.index() + 1;
                yield new TableSql("coalesce(e.skill_max[" + i + "], 0)", "coalesce(e.skill_xp[" + i + "], 0) / 4",
                        "CASE WHEN coalesce(e.exp_capped[" + i + "], 0) > 0 THEN e.exp_capped[" + i + "] END",
                        "(e.skill_xp[" + i + "] >= 53452 OR coalesce(e.exp_capped[" + i + "], 0) > 0)", TableSql.Order.CAP);
            }
            case HiscoreTable.Npc n -> {
                String value = "coalesce(e.kill_count[array_position(e.kill_npc, " + n.id() + ")], 0)";
                yield new TableSql("0", value, "NULL::bigint", value + " > 0", TableSql.Order.VALUE);
            }
            case HiscoreTable.NpcOverall _ -> new TableSql("0", "e.npc_kills", "NULL::bigint", "e.npc_kills > 0", TableSql.Order.VALUE);
        };
    }

    /**
     * The characters a realm's hiscores list, as {@code e} (bound: the realm, now, the mode twice): those that have
     * logged in, whose user's ban is not in force and who has not hidden their account from the map, of no Transfer
     * iron man mode, of iron man mode {@code ?} unless it is 0 ({@link #hiscores}).
     */
    private static final String ELIGIBLE = "WITH e AS (SELECT ch.*, a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id"
            + " JOIN users u ON u.id = a.user_id JOIN realms r ON r.id = ch.realm"
            + " WHERE r.name = ? AND ch.last_login_ws > 0 AND (u.banned_until_ms = 0 OR u.banned_until_ms BETWEEN 1 AND ?)"
            + " AND coalesce(ch.iron_mode, 0) <> " + IRON_TRANSFER + " AND (? = 0 OR ch.iron_mode = ?)"
            + " AND NOT u.map_hidden)";

    /**
     * A page of the realm's hiscores {@code table}, for iron man {@code mode} (0 for every character), as rsc.vet's
     * hiscores rank them (Website-Portal, app/Http/HiscoresController.php):
     * <ul>
     *   <li>characters that have logged in, which a character made with its account has not;</li>
     *   <li>every user's, staff too (rsc.vet's take players only, group id 8 and up, :157), whose ban is not in force,
     *       and who has not hidden their account from the public map ({@code ::mapoptout}, the user's
     *       {@code map_hidden}); no character of upstream's Transfer iron man mode (4, :156);</li>
     *   <li>Overall by total experience, then total level (rsc.vet's by total level first, :159-160);</li>
     *   <li>a skill by whoever reached the experience limit first ({@code exp_capped}, upstream's
     *       {@code capped_experience}), then experience, level 30 and over (53452 quarter points, :263-273);</li>
     *   <li>an NPC by its kills (:648-651), every NPC by the character's NPC kills (:604-614), more than none;</li>
     *   <li>ties by the character made first.</li>
     * </ul>
     * Experience is whole points, the stored quarter points over 4. With {@code name}, only the rows whose name holds it
     * (any case), each keeping its rank in the whole table. {@code per} rows a page, held to {@link #HISCORE_PAGE} to
     * {@link #HISCORE_PAGE_MAX}: page {@code page} the rows after {@code (page - 1) * per}.
     */
    public HiscorePage hiscores(String realm, HiscoreTable table, int mode, int page, int per, String name) {
        TableSql t = tableSql(table);
        int size = Math.clamp(per, HISCORE_PAGE, HISCORE_PAGE_MAX);
        String ranked = ELIGIBLE + ","
                + " s AS (SELECT e.id, e.username, coalesce(e.iron_mode, 0) iron, " + t.level() + " level, " + t.value() + " value, "
                + t.cap() + " cap FROM e WHERE " + t.where() + "),"
                + " ranked AS (SELECT s.*, row_number() OVER (ORDER BY " + String.join(", ", t.order("level", "value", "cap"))
                + ", s.id) rank FROM s),"
                + " shown AS (SELECT ranked.*, row_number() OVER (ORDER BY rank) at, count(*) OVER () total FROM ranked"
                + " WHERE ?::text IS NULL OR strpos(lower(username), lower(?::text)) > 0) ";
        String held = name == null || name.isBlank() ? null : name.strip();
        long now = clock.getAsLong();
        return db.snapshot(c -> {
            Integer found = null;
            int at = Math.max(1, page);
            List<HiscoreRow> rows = new ArrayList<>();
            int total = 0;
            try (PreparedStatement p = c.prepareStatement(ranked + "SELECT rank, username, level, value, iron, total FROM shown"
                    + " WHERE at > ? AND at <= ? ORDER BY at")) {
                int n = bind(p, realm, now, mode, held);
                p.setLong(n, (long) (at - 1) * size);
                p.setLong(n + 1, (long) at * size);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        HiscoreRow row = new HiscoreRow((int) rs.getLong(1), rs.getString(2), (int) rs.getLong(3), rs.getLong(4), rs.getInt(5));
                        rows.add(row);
                        total = (int) rs.getLong(6);
                        if (held != null && row.account().equalsIgnoreCase(held)) {
                            found = row.rank();
                        }
                    }
                }
            }
            if (rows.isEmpty()) {
                try (PreparedStatement p = c.prepareStatement(ranked + "SELECT count(*) FROM shown")) {
                    bind(p, realm, now, mode, held);
                    try (ResultSet rs = p.executeQuery()) {
                        rs.next();
                        total = (int) rs.getLong(1);
                    }
                }
            }
            int pages = Math.max(1, (total + size - 1) / size);
            return new HiscorePage(List.copyOf(rows), total, at, pages, size, found);
        });
    }

    private static int bind(PreparedStatement p, String realm, long now, int mode, String name) throws SQLException {
        int n = bindEligible(p, realm, now, mode);
        p.setString(n, name);
        p.setString(n + 1, name);
        return n + 2;
    }

    private static int bindEligible(PreparedStatement p, String realm, long now, int mode) throws SQLException {
        p.setString(1, realm);
        p.setLong(2, now);
        p.setInt(3, mode);
        p.setInt(4, mode);
        return 5;
    }

    /** A character's place in one hiscores table: its rank (null while the table does not list it), level and value. */
    public record HiscoreStanding(Integer rank, int level, long value) {}

    /**
     * A character on the hiscores ({@link #hiscoreCharacter}): its account's name, its iron man mode, its place in
     * Overall, in each skill's table in the world's skill order, in every NPC's kills' (level 0), and in the table of
     * each NPC it has killed, by NPC id, the lowest first.
     */
    public record HiscoreCharacter(String account, int ironMode, HiscoreStanding overall, List<HiscoreStanding> skills,
            HiscoreStanding npcs, List<NpcStanding> kills) {}

    /** A character's place in one NPC's table ({@link HiscoreTable.Npc}): the NPC's id, its rank and its kills. */
    public record NpcStanding(int npc, int rank, long kills) {}

    /**
     * The realm's character of account {@code name} (any case) as the hiscores of every mode list it ({@link
     * #hiscores}, mode 0): its rank, level and experience in Overall and in each skill's table, and its rank and NPC
     * kills in every NPC's table and in each NPC's it has killed, the rank each table's row for it would have; null for
     * a character the hiscores do not list, or none.
     */
    public HiscoreCharacter hiscoreCharacter(String realm, String name) {
        long now = clock.getAsLong();
        return db.snapshot(c -> {
            long id;
            String account;
            int iron;
            int skills;
            try (PreparedStatement p = c.prepareStatement(ELIGIBLE + " SELECT e.id, e.username, coalesce(e.iron_mode, 0),"
                    + " coalesce(cardinality(e.skill_xp), 0) FROM e WHERE lower(e.username) = lower(?)")) {
                int n = bindEligible(p, realm, now, 0);
                p.setString(n, name);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        return null;
                    }
                    id = rs.getLong(1);
                    account = rs.getString(2);
                    iron = rs.getInt(3);
                    skills = rs.getInt(4);
                }
            }
            List<TableSql> tables = new ArrayList<>();
            tables.add(tableSql(new HiscoreTable.Overall()));
            for (int i = 0; i < skills; i++) {
                tables.add(tableSql(new HiscoreTable.Skill(i)));
            }
            tables.add(tableSql(new HiscoreTable.NpcOverall()));
            // Each table's rank of the character: one more than the rows its order puts first, as #hiscores ranks them.
            List<String> terms = new ArrayList<>();
            List<String> counts = new ArrayList<>();
            List<String> shown = new ArrayList<>();
            for (int k = 0; k < tables.size(); k++) {
                TableSql t = tables.get(k);
                terms.add(t.level() + " l" + k + ", " + t.value() + " v" + k + ", " + t.cap() + " c" + k + ", " + t.where() + " in" + k);
                String before = "(" + String.join(", ", t.order("s.l" + k, "s.v" + k, "s.c" + k)) + ", s.id) < ("
                        + String.join(", ", t.order("m.l" + k, "m.v" + k, "m.c" + k)) + ", m.id)";
                counts.add("count(*) FILTER (WHERE s.in" + k + " AND " + before + ") r" + k);
                shown.add("CASE WHEN m.in" + k + " THEN n.r" + k + " + 1 END, m.l" + k + ", m.v" + k);
            }
            String sql = ELIGIBLE + ", s AS (SELECT e.id, " + String.join(", ", terms) + " FROM e), m AS (SELECT * FROM s WHERE id = ?),"
                    + " n AS (SELECT " + String.join(", ", counts) + " FROM s, m) SELECT " + String.join(", ", shown) + " FROM m, n";
            List<HiscoreStanding> standings = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement(sql)) {
                int n = bindEligible(p, realm, now, 0);
                p.setLong(n, id);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        return null;
                    }
                    for (int k = 0; k < tables.size(); k++) {
                        long rank = rs.getLong(3 * k + 1);
                        Integer ranked = rs.wasNull() ? null : (int) rank;
                        standings.add(new HiscoreStanding(ranked, (int) rs.getLong(3 * k + 2), rs.getLong(3 * k + 3)));
                    }
                }
            }
            // Each NPC's table's rank of the character, as #hiscores ranks it: by kills, then the character made first.
            List<NpcStanding> kills = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement(ELIGIBLE + ", m AS (SELECT k.npc, k.n FROM e,"
                    + " unnest(e.kill_npc, e.kill_count) WITH ORDINALITY k(npc, n, at)"
                    + " WHERE e.id = ? AND k.n > 0 AND k.at = array_position(e.kill_npc, k.npc)),"
                    + " o AS (SELECT e.id, k.npc, k.n FROM e, unnest(e.kill_npc, e.kill_count) WITH ORDINALITY k(npc, n, at)"
                    + " WHERE k.npc IN (SELECT npc FROM m) AND k.n > 0 AND k.at = array_position(e.kill_npc, k.npc))"
                    + " SELECT m.npc, 1 + count(o.id) FILTER (WHERE o.n > m.n OR (o.n = m.n AND o.id < ?)), m.n"
                    + " FROM m LEFT JOIN o ON o.npc = m.npc GROUP BY m.npc, m.n ORDER BY m.npc")) {
                int n = bindEligible(p, realm, now, 0);
                p.setLong(n, id);
                p.setLong(n + 1, id);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        kills.add(new NpcStanding(rs.getInt(1), (int) rs.getLong(2), rs.getLong(3)));
                    }
                }
            }
            return new HiscoreCharacter(account, iron, standings.getFirst(),
                    List.copyOf(standings.subList(1, standings.size() - 1)), standings.getLast(), List.copyOf(kills));
        });
    }

    /**
     * A realm in figures ({@link #realmStats}): its characters that played in the window, its characters, when its
     * longest-running live world started (null while none is up), and its experience rates (its conf's).
     */
    public record RealmStats(int recent, int characters, Long upSinceMs, double combatXpRate, double skillingXpRate) {}

    /**
     * Each realm (by name) in figures: how many of its characters played in the {@code windowMs} before now (a game
     * session of theirs in the login history began or ended in it, or has not ended; a session begun more than {@code
     * RECENT_LOOKBACK_MS} before is not looked at, so the read stays within the history's last partitions), how many
     * characters it has, and since when its longest-running live world (up, its heartbeat fresh) has run.
     */
    public Map<String, RealmStats> realmStats(long windowMs) {
        long now = clock.getAsLong();
        return db.snapshot(c -> {
            Map<String, int[]> counts = new java.util.LinkedHashMap<>();
            Map<String, Long> up = new java.util.HashMap<>();
            try (PreparedStatement p = c.prepareStatement("SELECT r.name, (SELECT count(*) FROM characters ch WHERE ch.realm = r.id),"
                    + " (SELECT count(DISTINCT l.character_id) FROM game_session_log l WHERE l.realm = r.id AND l.login_ms >= ?"
                    + " AND (l.login_ms >= ? OR l.logout_ms IS NULL OR l.logout_ms >= ?)),"
                    + " (SELECT (extract(epoch FROM min(w.booted_at)) * 1000)::bigint FROM worlds w WHERE w.realm = r.id AND w.up"
                    + " AND w.heartbeat > now() - make_interval(secs => ?))"
                    + " FROM realms r ORDER BY r.name")) {
                p.setLong(1, now - RECENT_LOOKBACK_MS);
                p.setLong(2, now - windowMs);
                p.setLong(3, now - windowMs);
                p.setDouble(4, accounts.expiry().toMillis() / 1000.0);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        counts.put(rs.getString(1), new int[] {(int) rs.getLong(3), (int) rs.getLong(2)});
                        long since = rs.getLong(4);
                        if (!rs.wasNull()) {
                            up.put(rs.getString(1), since);
                        }
                    }
                }
            }
            Map<String, RealmStats> out = new java.util.LinkedHashMap<>();
            counts.forEach((realm, n) -> {
                Accounts.RealmRules r = accounts.rules(realm);
                out.put(realm, new RealmStats(n[0], n[1], up.get(realm), r.combatXpRate(), r.skillingXpRate()));
            });
            return out;
        });
    }

    /**
     * The combat level of max levels {@code max} in {@code realm}, as its worlds count it (ViewUpdater.combatLevel); in
     * SQL, {@link #combatLevelSql}, which must give the same.
     */
    int combatLevel(String realm, int[] max) {
        return combatLevel(max, accounts.rules(realm).combatMask());
    }

    /** {@link #combatLevel(String, int[])} under a realm's mask: 0 where it is negative (no combat level) or the levels are too few. */
    static int combatLevel(int[] max, int mask) {
        return mask < 0 || max.length < 7 ? 0 : fastrsc.server.view.ViewUpdater.combatLevel(max, mask);
    }

    /**
     * {@link #combatLevel(int[], int)} as a SQL expression over the {@code integer[]} of max levels {@code skillMax}, under
     * the realm's {@code mask}, for an order by combat level. ViewUpdater.combatLevel's arithmetic in eighths, every
     * figure there a whole number of eighths, so its doubles are exact and these integers equal them. {@code
     * CombatLevelSqlTest} holds the two equal.
     */
    static String combatLevelSql(String skillMax, int mask) {
        if (mask < 0) {
            return "0";
        }
        String attack = "(" + skillMax + "[1] + " + skillMax + "[3])";
        String defense = "(" + skillMax + "[2] + " + skillMax + "[4])";
        String range = (mask & 1) == 0 ? "0" : skillMax + "[5]";
        String mage = "(" + ((mask & 4) == 0 ? "0" : skillMax + "[6]") + " + " + ((mask & 2) == 0 ? "0" : skillMax + "[7]") + ")";
        return "CASE WHEN cardinality(" + skillMax + ") < 7 THEN 0 ELSE floor((CASE WHEN 2 * " + attack + " < 3 * " + range
                + " THEN 2 * " + defense + " + 3 * " + range + " ELSE 2 * (" + attack + " + " + defense + ") END + " + mage
                + ") / 8.0)::integer END";
    }

    static int[] ints(Array a) throws SQLException {
        Integer[] v = (Integer[]) a.getArray();
        int[] out = new int[v.length];
        for (int i = 0; i < v.length; i++) {
            out[i] = v[i];
        }
        return out;
    }

    private static long[] longs(Array a) throws SQLException {
        Object[] v = (Object[]) a.getArray();
        long[] out = new long[v.length];
        for (int i = 0; i < v.length; i++) {
            out[i] = ((Number) v[i]).longValue();
        }
        return out;
    }

    // ---- names and accounts ----

    /**
     * Whether a user may take {@code name} for a new account: registration's rules under every realm's conf, a name only an
     * Admin gives refused ({@link Accounts#nameRule}), and the name free across the deployment, as an account's name or
     * its hash, and as any account's former name, which a login by it still finds (LoginRequest's former-name path).
     * The refusal's {@code code} is the rule's ({@link Accounts#nameRuleCode}), {@link #TAKEN} or {@link #KEPT}.
     */
    public NameAnswer nameCheck(String name) {
        if (name == null) {
            return new NameAnswer("", false, Importer.CHARACTERS, "no name");
        }
        String code = accounts.nameRuleCode(name, false);
        if (code != null) {
            return new NameAnswer(name, false, code, accounts.nameRule(name, false));
        }
        if (accounts.operatorLocal(name)) {
            return new NameAnswer(name, false, Importer.NOT_ALLOWED, operatorLocalWhy(name));
        }
        String taken = db.snapshot(c -> unavailable(c, name));
        return taken == null ? new NameAnswer(name, true, null, null) : new NameAnswer(name, false, taken, takenWhy(name, taken));
    }

    /**
     * A name of {@code operator_local_accounts}, which the operator's tools make and a session from no public address
     * may play: no user takes one, as no world's registration does. A deliberate deviation (design §2, D-public-clients).
     */
    private static String operatorLocalWhy(String name) {
        return name + " is kept for the operator's own accounts";
    }

    private static String takenWhy(String name, String code) {
        return code.equals(TAKEN) ? name + " is taken" : name + " was another account's name, and is kept for it";
    }

    /** A name check's answer: whether the name is free, else why, as a code and as a sentence. */
    public record NameAnswer(String name, boolean available, String code, String reason) {}

    /** A name another account has. */
    public static final String TAKEN = "taken";
    /** A name another account had, kept for it. */
    public static final String KEPT = "kept";

    private static String unavailable(Connection c, String name) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM accounts WHERE lower(username) = lower(?) OR username_hash = ?")) {
            p.setString(1, name);
            p.setLong(2, Logins.usernameToHash(name));
            try (ResultSet rs = p.executeQuery()) {
                if (rs.next()) {
                    return TAKEN;
                }
            }
        }
        try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM accounts WHERE lower(former_name) = lower(?) AND former_name <> ''"
                + " UNION ALL SELECT 1 FROM account_former_names WHERE lower(former_name) = lower(?) LIMIT 1")) {
            p.setString(1, name);
            p.setString(2, name);
            try (ResultSet rs = p.executeQuery()) {
                if (rs.next()) {
                    return KEPT;
                }
            }
        }
        return null;
    }

    /**
     * The user's next account on the website refused until {@code atMs} (epoch ms): their creation bucket is empty.
     */
    public static final class TooSoon extends Accounts.Refused {
        private final long atMs;

        TooSoon(long atMs, Policy policy) {
            super(Accounts.Refusal.FORBIDDEN, "accounts are made " + policy.createBurst() + " at once, then one every "
                    + policy.createRefillSeconds() + " s");
            this.atMs = atMs;
        }

        public long atMs() {
            return atMs;
        }
    }

    /**
     * A new account of the user's, named {@code name}, which claims the name in every realm; each realm makes its
     * character at its first login there, as today. Refused when the name is not free ({@link #nameCheck}; {@link
     * Accounts.Refusal#TAKEN} or {@link Accounts.Refusal#RULES}), while the user's creation bucket is empty ({@link
     * TooSoon}), and, while the policy says so, when the user has no provider login and is no test login. The bucket holds the policy's burst
     * and gains one back each refill; it is read and moved on under the user's row lock, so two creates at once never
     * take its last together, and kept in the user's row, so a restart leaves it as it was. How many accounts a user owns
     * is not limited. The website's alone: the operator's tools make accounts outside it ({@link Accounts#create}). Every
     * world's account index learns of the account as it commits.
     */
    public OwnedAccount createAccount(long user, String name, String creationIp) {
        String n = name == null ? "" : name;
        String rule = accounts.nameRule(n, false);
        if (rule == null && accounts.operatorLocal(n)) {
            rule = operatorLocalWhy(n);
        }
        if (rule != null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, rule);
        }
        String ip = creationIp == null || creationIp.isBlank() ? "0.0.0.0" : clip(creationIp);
        long now = clock.getAsLong();
        long created = now / 1000;
        List<Message> after = new ArrayList<>();
        long id = db.tx(c -> {
            after.clear();
            int rank;
            long bucketFull;
            boolean test;
            try (PreparedStatement p = c.prepareStatement("SELECT rank, create_bucket_full_ms, test FROM users WHERE id = ? FOR UPDATE")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such user");
                    }
                    rank = rs.getInt(1);
                    bucketFull = rs.getLong(2);
                    test = rs.getBoolean(3);
                }
            }
            Policy policy = policy(c);
            // A test login never has one: View as is its only way in.
            if (policy.accountsNeedLogin() && !test && logins(c, user).isEmpty()) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "link a login (Discord) before making an account");
            }
            long full = Math.max(bucketFull, now);
            long next = policy.nextCreate(full);
            if (next > now) {
                throw new TooSoon(next, policy);
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE users SET create_bucket_full_ms = ? WHERE id = ?")) {
                p.setLong(1, full + policy.createRefillSeconds() * 1000L);
                p.setLong(2, user);
                p.executeUpdate();
            }
            String why = unavailable(c, n);
            if (why != null) {
                throw new Accounts.Refused(Accounts.Refusal.TAKEN, takenWhy(n, why));
            }
            long account;
            try {
                account = PgCharacterStore.insertAccount(c, user, n, Logins.usernameToHash(n), created, ip);
            } catch (PgCharacterStore.NameTaken e) {
                throw new Accounts.Refused(Accounts.Refusal.TAKEN, n + " is taken");
            }
            accounts.within(c, after, Message.of(Message.EVERY_WORLD, Wire.ACCOUNT, Wire.account(new Wire.Account("", n, "", rank))));
            for (Message m : PgCharacterStore.newCharacters(c, account, keys)) {
                accounts.within(c, after, m);
            }
            AccountRows.userRow(c, account, user, "self", user, "account_made", "{\"name\": " + Json.write(n) + ", \"ip\": " + Json.write(ip) + "}");
            return account;
        });
        accounts.flush(after);
        return db.snapshot(c -> owned(c, user)).stream().filter(a -> a.id() == id).findFirst().orElseThrow();
    }

    // ---- the browser client's login ----

    /** A browser login token minted: the account it opens, which the client logs in as, and the token, its password. */
    public record PlayToken(String account, String token) {}

    /**
     * A browser login token for the user's character of account {@code account} (its name in any case) in world {@code
     * world}'s realm, to log in to that world ({@link SessionTokenRows#mintBrowser}): bound to the website session {@code
     * session}, whose end revokes it, opening a login for {@code unusedMs} and {@code idleMs} after each use. Refused to a
     * banned user ({@link Accounts.Refusal#FORBIDDEN}), and for a world the deployment has not or a character not the
     * user's there ({@link Accounts.Refusal#NOT_FOUND}).
     */
    public PlayToken playToken(long user, String session, String account, int world, long unusedMs, long idleMs) {
        long now = clock.getAsLong();
        return db.tx(c -> {
            Playable p = playable(c, user, account, world, now);
            return new PlayToken(p.name(), SessionTokenRows.mintBrowser(c, user, p.account(), p.realm(), session, unusedMs, idleMs));
        });
    }

    /** The account a login token for a character opens, its name, and the realm it opens it in. */
    record Playable(long account, String name, short realm) {}

    /**
     * User {@code user}'s character of account {@code account} in world {@code world}'s realm as a login token to that
     * world opens it, at {@code now}: refused to a banned user ({@link Accounts.Refusal#FORBIDDEN}), and for a world the
     * deployment has not or a character not the user's there ({@link Accounts.Refusal#NOT_FOUND}).
     */
    static Playable playable(Connection c, long user, String account, int world, long now) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT banned_until_ms FROM users WHERE id = ?")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such user");
                }
                if (Accounts.bannedAt(rs.getLong(1), now)) {
                    throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "a banned user plays no character");
                }
            }
        }
        short realm;
        try (PreparedStatement p = c.prepareStatement("SELECT realm FROM worlds WHERE number = ?")) {
            p.setInt(1, world);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no world " + world);
                }
                realm = rs.getShort(1);
            }
        }
        try (PreparedStatement p = c.prepareStatement("SELECT a.id, a.username FROM characters ch"
                + " JOIN accounts a ON a.id = ch.account_id WHERE lower(a.username) = lower(?) AND ch.realm = ? AND a.user_id = ?")) {
            p.setString(1, account);
            p.setShort(2, realm);
            p.setLong(3, user);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such character of yours");
                }
                return new Playable(rs.getLong(1), rs.getString(2), realm);
            }
        }
    }

    // ---- staff ----

    /**
     * Refused when the user {@code user} is as senior as the staff member or more, and is not the staff member: a staff
     * rank other than a player's at or above the staff member's, as a staff command refuses its target
     * (Moderator.java:1240-1245, Event.java:1037). A login or an unlink of such a user is the operator's
     * ({@code UsersCli}), so an Admin cannot take an Owner's or another Admin's user.
     */
    private static void outranks(Connection c, StaffActor staff, long user) throws SQLException {
        int rank = rank(c, user);
        if (user != staff.userId() && rank != StaffRules.USER && staff.group() >= rank) {
            throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "user " + handleOf(c, user) + "'s group (" + rank + ") is not below "
                    + staff.name() + "'s (" + staff.group() + "): the operator's tools change it");
        }
    }

    /** Refused unless the staff member's group holds {@link StaffRules.Capability#USERS} under the deployment's rules. */
    private static void require(Connection c, StaffActor staff) throws SQLException {
        if (!StaffRuleRows.read(c).held(staff.group()).contains(StaffRules.Capability.USERS)) {
            throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, staff.name() + "'s group (" + staff.group() + ") may not "
                    + StaffRules.Capability.USERS.key());
        }
    }

    /** How staff find a user. */
    public enum By {
        /** A provider's subject id, exactly (a Discord user id). */
        SUBJECT,
        /** A provider login's username or display name, or the user's label, ignoring case, by its start. */
        LOGIN,
        /** An account's name or former name, ignoring case, exactly. */
        ACCOUNT,
        /** The user's handle. */
        HANDLE
    }

    /** The users {@code q} names {@code by} way of, at most {@value #MAX_FOUND}; a staff row of the lookup. */
    public List<Found> find(StaffActor staff, By by, String q) {
        String query = field("q", q, MAX_FIELD).strip();
        return db.tx(c -> {
            require(c, staff);
            String where = switch (by) {
                case SUBJECT -> "u.id IN (SELECT user_id FROM user_logins WHERE subject = ?)";
                case LOGIN -> "u.id IN (SELECT user_id FROM user_logins WHERE lower(username) LIKE ? ESCAPE '\\' OR lower(display_name) LIKE ?"
                        + " ESCAPE '\\') OR lower(u.label) LIKE ? ESCAPE '\\'";
                case ACCOUNT -> "u.id IN (SELECT user_id FROM accounts WHERE lower(username) = lower(?) OR lower(former_name) = lower(?)"
                        + " UNION SELECT a.user_id FROM account_former_names f JOIN accounts a ON a.id = f.account_id"
                        + " WHERE lower(f.former_name) = lower(?))";
                case HANDLE -> "u.handle = ?";
            };
            List<Found> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT u.id, u.label, u.rank, ARRAY(SELECT username FROM accounts WHERE"
                    + " user_id = u.id ORDER BY lower(username)), u.handle, u.test FROM users u WHERE " + where + " ORDER BY u.id LIMIT " + MAX_FOUND)) {
                switch (by) {
                    case SUBJECT -> p.setString(1, query);
                    case LOGIN -> {
                        String like = like(query.toLowerCase(Locale.ROOT)) + "%";
                        p.setString(1, like);
                        p.setString(2, like);
                        p.setString(3, like);
                    }
                    case ACCOUNT -> {
                        p.setString(1, query);
                        p.setString(2, query);
                        p.setString(3, query);
                    }
                    case HANDLE -> p.setString(1, query);
                }
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(new Found(rs.getLong(1), rs.getString(5), rs.getString(2), rs.getInt(3), group(rs.getInt(3)), logins(c, rs.getLong(1)),
                                List.of((String[]) rs.getArray(4).getArray()), rs.getBoolean(6)));
                    }
                }
            }
            Map<String, Object> d = new LinkedHashMap<>();
            d.put("read", "users");
            d.put("by", by.name().toLowerCase(Locale.ROOT));
            d.put("q", query);
            d.put("found", out.stream().map(Found::id).toList());
            d.put("session", staff.session());
            d.put("peer", staff.peer());
            AccountRows.staffRow(c, 0, null, staff.name(), null, staff.userId(), null, "user_lookup", Json.write(d));
            return out;
        });
    }

    /** The user {@code id} as staff see it; a staff row of the lookup. */
    public User look(StaffActor staff, long id) {
        return db.tx(c -> {
            require(c, staff);
            User u = user(c, id);
            AccountRows.staffRow(c, 0, null, staff.name(), null, staff.userId(), id, "user_lookup",
                    "{\"read\": \"user\", \"session\": " + Json.write(staff.session()) + ", \"peer\": " + Json.write(staff.peer()) + "}");
            return u;
        });
    }

    /**
     * The user's login of {@code provider} taken off, and the website sessions it started ended: the person signs in with
     * it no more (an admin's recovery: a lost or taken provider account). Refused for a user with no such login.
     */
    public void unlink(StaffActor staff, long user, String provider) {
        String pr = field("provider", provider, 32);
        List<Message> after = new ArrayList<>();
        db.tx(c -> {
            after.clear();
            if (staff != null) {
                require(c, staff);
                steppedUp(staff);
            }
            lockUser(c, user);
            if (staff != null) {
                outranks(c, staff, user);
            }
            Login l = logins(c, user).stream().filter(x -> x.provider().equals(pr)).findFirst().orElse(null);
            if (l == null) {
                throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "user " + handleOf(c, user) + " has no " + pr + " login");
            }
            accounts.endLoginSessions(c, user, l.id(), "revoked: login unlinked", after);
            try (PreparedStatement p = c.prepareStatement("DELETE FROM user_logins WHERE id = ?")) {
                p.setLong(1, l.id());
                p.executeUpdate();
            }
            audit(c, staff, user, "user_login_unlinked", login(pr, l.subject(), l.username()));
            return null;
        });
        accounts.flush(after);
    }

    /**
     * The provider's subject {@code subject} linked to the user as its login of {@code provider}, which signs in to it
     * from then on: an admin's recovery (the person's new provider account), or the operator linking their own. Refused
     * when the user has a login of that provider (unlink it first), and when the subject is another user's login, unless
     * {@code move} says to take it from that user and that user owns no account and has no other login: a user a first
     * sign-in made by mistake, which is then removed. A user owning accounts never loses its login so; that is an unlink
     * first.
     */
    public void link(StaffActor staff, long user, String provider, String subject, boolean move) {
        String pr = field("provider", provider, 32);
        String sub = field("subject", subject, MAX_FIELD).strip();
        long now = clock.getAsLong();
        List<Message> after = new ArrayList<>();
        db.tx(c -> {
            after.clear();
            if (staff != null) {
                require(c, staff);
                steppedUp(staff);
            }
            Long other;
            try (PreparedStatement p = c.prepareStatement("SELECT user_id FROM user_logins WHERE provider = ? AND subject = ?")) {
                p.setString(1, pr);
                p.setString(2, sub);
                try (ResultSet rs = p.executeQuery()) {
                    other = rs.next() ? rs.getLong(1) : null;
                }
            }
            // Both users' rows locked in id order, as moving an account locks them.
            for (long u : other == null || other == user ? List.of(user) : List.of(Math.min(user, other), Math.max(user, other))) {
                lockUser(c, u);
            }
            if (staff != null) {
                outranks(c, staff, user);
            }
            if (test(c, user)) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "user " + handleOf(c, user) + " is a test login: View as is its only way in");
            }
            if (other != null && other == user) {
                return null;
            }
            if (logins(c, user).stream().anyMatch(x -> x.provider().equals(pr))) {
                throw new Accounts.Refused(Accounts.Refusal.TAKEN, "user " + handleOf(c, user) + " has a " + pr + " login: unlink it first");
            }
            if (other != null) {
                if (!move) {
                    throw new Accounts.Refused(Accounts.Refusal.TAKEN, pr + " " + sub + " is user " + handleOf(c, other) + "'s login");
                }
                if (!owned(c, other).isEmpty() || logins(c, other).size() > 1 || rank(c, other) != StaffRules.USER) {
                    throw new Accounts.Refused(Accounts.Refusal.TAKEN, pr + " " + sub + " is user " + handleOf(c, other)
                            + "'s login, a user with accounts, another login or a rank: unlink it from them first");
                }
                Login l = logins(c, other).getFirst();
                accounts.endLoginSessions(c, other, l.id(), "revoked: login moved", after);
                try (PreparedStatement p = c.prepareStatement("UPDATE user_logins SET user_id = ?, linked_ms = ? WHERE id = ?")) {
                    p.setLong(1, user);
                    p.setLong(2, now);
                    p.setLong(3, l.id());
                    p.executeUpdate();
                }
                Map<String, String> moved = new java.util.HashMap<>(login(pr, sub, l.username()));
                moved.put("to_user", String.valueOf(user));
                audit(c, staff, other, "user_login_moved", moved);
                try (PreparedStatement p = c.prepareStatement("DELETE FROM users WHERE id = ?")) {
                    p.setLong(1, other);
                    p.executeUpdate();
                }
            } else {
                try (PreparedStatement p = c.prepareStatement("INSERT INTO user_logins (user_id, provider, subject, linked_ms) VALUES (?, ?, ?, ?)")) {
                    p.setLong(1, user);
                    p.setString(2, pr);
                    p.setString(3, sub);
                    p.setLong(4, now);
                    p.executeUpdate();
                }
            }
            audit(c, staff, user, "user_login_linked", Map.of("provider", pr, "subject", sub));
            return null;
        });
        accounts.flush(after);
    }

    /**
     * How many characters the user may have logged in in each realm: {@code limit}, or the policy's default for null.
     * Characters logged in past a smaller limit stay; the next login in their realm is refused until fewer are.
     */
    public void setOnlineLimit(StaffActor staff, long user, Integer limit) {
        if (limit != null && (limit < 0 || limit > 100_000)) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "an online limit is 0 to 100000 characters, or the default");
        }
        db.tx(c -> {
            if (staff != null) {
                require(c, staff);
            }
            lockUser(c, user);
            try (PreparedStatement p = c.prepareStatement("UPDATE users SET online_limit = ? WHERE id = ?")) {
                p.setObject(1, limit, java.sql.Types.INTEGER);
                p.setLong(2, user);
                p.executeUpdate();
            }
            audit(c, staff, user, "user_online_limit", Map.of("online_limit", limit == null ? "default" : String.valueOf(limit)));
            return null;
        });
    }

    /**
     * A test login (docs/staff-pages.md, New login) labelled {@code label}, made by a staff member holding {@link
     * StaffRules.Capability#USERS}: a user with no login, whom no login may ever be linked to ({@link #link}), so the only
     * way in is View as ({@link Accounts#viewAs}); otherwise an ordinary user, of a player's group, with the policy's
     * limits. A staff row ({@code user_made}, {@code test}). Its handle.
     */
    public String createTest(StaffActor staff, String label) {
        String l = field("name", label == null ? null : label.strip(), MAX_LABEL);
        long now = clock.getAsLong();
        return db.tx(c -> {
            require(c, staff);
            try (PreparedStatement p = c.prepareStatement("INSERT INTO users (label, created_ms, test) VALUES (?, ?, true) RETURNING id, handle")) {
                p.setString(1, label(l));
                p.setLong(2, now);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    audit(c, staff, rs.getLong(1), "user_made", Map.of("label", label(l), "test", "true"));
                    return rs.getString(2);
                }
            }
        });
    }

    /**
     * The test login {@code user} deleted by a staff member holding {@link StaffRules.Capability#USERS}, as the operator's
     * {@link #delete} deletes a user: refused while it owns an account, and for a user who is not a test login.
     */
    public void deleteTest(StaffActor staff, long user) {
        db.tx(c -> {
            require(c, staff);
            lockUser(c, user);
            if (!test(c, user)) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "user " + handleOf(c, user) + " is not a test login");
            }
            delete(c, user, staff);
            return null;
        });
    }

    private static boolean test(Connection c, long user) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT test FROM users WHERE id = ?")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() && rs.getBoolean(1);
            }
        }
    }

    private static void lockUser(Connection c, long user) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM users WHERE id = ? FOR UPDATE")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such user");
                }
            }
        }
    }

    private static int rank(Connection c, long user) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT rank FROM users WHERE id = ?")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return rs.getInt(1);
            }
        }
    }

    /** A staff row's detail of a provider login: its provider, its subject and its username where it has one. */
    private static Map<String, String> login(String provider, String subject, String username) {
        return username == null || username.isEmpty() ? Map.of("provider", provider, "subject", subject)
                : Map.of("provider", provider, "subject", subject, "login", username);
    }

    /** A staff row of a change to the user: by the staff member, or the operator's tools for null. */
    private static void audit(Connection c, StaffActor staff, long user, String action, Map<String, String> fields) throws SQLException {
        Map<String, Object> d = new LinkedHashMap<>(new java.util.TreeMap<>(fields));
        if (staff != null) {
            d.put("session", staff.session());
            d.put("peer", staff.peer());
        }
        AccountRows.staffRow(c, 0, null, staff == null ? "operator" : staff.name(), null,
                staff == null ? null : staff.userId(), user, action, Json.write(d));
    }

    // ---- the operator's ----

    /** A user with no login and no account, labelled {@code label}: the operator's, before its provider login is linked. */
    public long create(String label) {
        return create(label, false);
    }

    /**
     * A user with no login and no account, labelled {@code label}, made by the operator: with {@code test}, a test login
     * as {@link #createTest} makes one (the admin API's {@code POST /v1/users}), whose ways in are View as and operator
     * sessions ({@link Accounts#operatorSession}).
     */
    public long create(String label, boolean test) {
        long now = clock.getAsLong();
        return db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO users (label, created_ms, test) VALUES (?, ?, ?) RETURNING id")) {
                p.setString(1, label(field("label", label, MAX_LABEL)));
                p.setLong(2, now);
                p.setBoolean(3, test);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    long id = rs.getLong(1);
                    audit(c, null, id, "user_made", test ? Map.of("label", label, "test", "true") : Map.of("label", label));
                    return id;
                }
            }
        });
    }

    /**
     * The user's rank, by {@code ::setgroup}'s groups (by id or name), with the operator as the Owner: making an Owner, or
     * changing an Owner's rank, only with {@code owner}. An account change of each of its accounts, so every world
     * applies it to a player of theirs online, as the tools' group of an account does.
     */
    public int setRank(long user, String group, boolean owner) {
        int to = Accounts.group(group);
        List<Message> after = new ArrayList<>();
        int before = db.tx(c -> {
            after.clear();
            lockUser(c, user);
            int was = rank(c, user);
            if (!owner && (to <= 0 || was <= 0)) {
                throw new Accounts.Refused(Accounts.Refusal.RULES, to <= 0 ? "no one is made an Owner without --owner"
                        : "user #" + user + " is an Owner: their group changes only with --owner");
            }
            AccountRows.changeUser(c, user, null, null, to, "operator", null, "setgroup", "{\"rank\": " + to + ", \"from\": " + was + "}",
                    m -> accounts.within(c, after, m));
            return was;
        });
        accounts.flush(after);
        return before;
    }

    /** A rank change: the user, its label, and its group before and after. */
    public record RankChange(long user, String label, int before, int after) {}

    /**
     * The user {@code user}'s rank set to {@code to} by a staff member holding {@link StaffRules.Capability#MANAGE_RANKS}:
     * refused, as {@code ::setgroup} refuses it, unless the staff member's group is below (senior to) both the group
     * given and the user's own (Event.java:1037-1042), so never their own rank or above, nor their own user. An account
     * change of each of the user's accounts with its staff row ({@code setgroup}, the staff member its issuer), so every
     * world applies it to a player of theirs online.
     */
    public RankChange setRank(StaffActor staff, long user, int to) {
        if (!ImportPolicy.GROUPS.containsKey(to)) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "no group " + to);
        }
        List<Message> after = new ArrayList<>();
        RankChange change = db.tx(c -> {
            after.clear();
            if (!StaffRuleRows.read(c).allows(staff.group(), StaffRules.Capability.MANAGE_RANKS)) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, staff.name() + "'s group (" + staff.group() + ") may not "
                        + StaffRules.Capability.MANAGE_RANKS.key());
            }
            steppedUp(staff);
            lockUser(c, user);
            int was = rank(c, user);
            if (staff.group() >= to || staff.group() >= was) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, staff.name() + " (group " + staff.group() + ") cannot set user "
                        + handleOf(c, user) + " (group " + was + ") to group " + to + ": both must be below their own");
            }
            String label;
            try (PreparedStatement p = c.prepareStatement("SELECT label FROM users WHERE id = ?")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    label = rs.getString(1);
                }
            }
            Map<String, Object> d = new LinkedHashMap<>();
            d.put("rank", to);
            d.put("from", was);
            d.put("session", staff.session());
            d.put("peer", staff.peer());
            AccountRows.changeUser(c, user, null, null, to, staff.name(), staff.userId(), "setgroup", Json.write(d),
                    m -> accounts.within(c, after, m));
            return new RankChange(user, label, was, to);
        });
        accounts.flush(after);
        return change;
    }

    /** {@code ServerConfiguration.MESSAGE_PREFIX} (ServerConfiguration.java:34), which no conf changes. */
    static final String MESSAGE_PREFIX = "@gre@System message:@whi@ ";

    /** The most minutes a staff member below Moderator bans or mutes for (Moderator.java:1235-1238, PlayerModerator.java:449-452). */
    public static final long WEEK_MINUTES = 10_080;

    /** A length past ten years is for good: a ban of it needs a reason and a fresh sign-in, as one for good does. */
    public static final long FOR_GOOD_PAST = 10L * 365 * 1440;

    /** {@code asked} minutes of a {@code what}: -1 for good, 0 lifts it, else minutes, any past {@link #FOR_GOOD_PAST} for good. */
    public static long length(long asked, String what) {
        if (asked < -1) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a " + what + " is -1 minutes (for good), 0 (lifted) or more");
        }
        return asked > FOR_GOOD_PAST ? -1 : asked;
    }

    /** {@code minutes} after {@code now} (ms); refused where it overflows. */
    static long plus(long now, long minutes) {
        try {
            return Math.addExact(now, Math.multiplyExact(minutes, 60_000L));
        } catch (ArithmeticException e) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a length too long");
        }
    }

    /** The user's mute ending last of its regular and global ones: -1 for good, 0 for none. */
    private static long longestMute(AccountRows.UserState found) {
        return SanctionReach.later(endOf(found.flags().muteExpires()), endOf(found.flags().globalMute()));
    }

    /** A mute's end, 0 for none. */
    private static long endOf(Long v) {
        return v == null ? 0 : v;
    }

    /** A mute's end for {@code minutes}: -1 for good, {@code now} for a lift. */
    private static long muteEnd(long minutes, long now) {
        return minutes == -1 ? -1 : minutes == 0 ? now : plus(now, minutes);
    }

    /** Refused unless the staff member's group holds {@code capability} under the deployment's rules. */
    private void requireCapability(StaffActor staff, StaffRules.Capability capability) {
        db.snapshot(c -> {
            if (!StaffRuleRows.read(c).allows(staff.group(), capability)) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, staff.name() + "'s group (" + staff.group() + ") may not "
                        + capability.key());
            }
            return null;
        });
    }

    /**
     * A ban or a mute made: the user, its label, the end now stored (-1 for good, 0 or a past time for none), and how many
     * of its characters were online, each kicked or told where it plays.
     */
    public record Sanctioned(long user, String label, long until, int online) {}

    /**
     * The user {@code user} banned for {@code minutes} (-1 for good), or its ban lifted for 0, by a staff member holding
     * {@link StaffRules.Capability#BAN}, with {@code ::ban}'s rules (Moderator.java:1199-1249): never their own user (:1209-1212);
     * below Moderator, no lift, none for good and none past a week (:1226-1239); a user of a staff rank at or above the
     * staff member's refused on its stored rank wherever it is, a deliberate deviation (design §2, U165). The ban's end is
     * {@code banPlayer}'s (GameDatabase.java:464-482): -1, else now plus the minutes; a lift writes 0, as the tools' unban
     * does. Every character of the user's online is kicked where it plays, as a ban of a target online on another world
     * kicks it (docs/account-changes.md §4.4); a lift leaves them playing (U43).
     */
    public Sanctioned ban(StaffActor staff, long user, long asked, String reason) {
        requireCapability(staff, StaffRules.Capability.BAN);
        long minutes = length(asked, "ban");
        String why = reason(reason);
        if (user == staff.userId()) {
            throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You can't ban or unban yourself");
        }
        if (!isMod(staff.group())) {
            if (minutes == 0) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You are not allowed to unban users.");
            }
            if (minutes == -1) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You are not allowed to permanently ban users.");
            }
            if (minutes > WEEK_MINUTES) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You are not allowed to ban for more than a week (10,080 minutes).");
            }
        }
        if (minutes == -1 && why.isEmpty()) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a permanent ban needs a reason");
        }
        long now = clock.getAsLong();
        long until = minutes == -1 || minutes == 0 ? minutes : plus(now, minutes);
        return sanction(staff, user, StaffRules.Capability.BAN, minutes == 0 ? "unban" : "ban", found -> {
            if (minutes == -1) {
                steppedUp(staff);
            }
            outranked(staff, found, "You can not ban a staff member of equal or greater rank.");
            if (SanctionReach.refused(SanctionReach.Kind.BAN, staff.group(), found.banned(), until == 0 ? now : until, now)) {
                throw new Accounts.Refused(Accounts.Refusal.IN_FORCE, SanctionReach.line(found.label(), SanctionReach.Kind.BAN));
            }
            Map<String, Object> d = new LinkedHashMap<>();
            d.put("minutes", minutes);
            d.put("banned_until_ms", until);
            if (!why.isEmpty()) {
                d.put("reason", why);
            }
            return new AccountRows.Sanction(until, List.of(), minutes != 0, List.of(), detail(d, staff));
        }, until);
    }

    /**
     * The user {@code user} muted for {@code minutes} (-1 for good), or its mute lifted for 0, by a staff member holding
     * {@link StaffRules.Capability#MUTE}, with {@code ::mute}'s rules ({@code ::gmute}'s for {@code globalOnly},
     * PlayerModerator.java:397-509): never their own user (:405-408); below Moderator none for good and none past a week
     * (:442-452); a user of a staff rank at or above the staff member's refused on its stored rank wherever it is,
     * a deliberate deviation (design §2, U165);
     * a mute shorter than the one stored refused ({@link Accounts.Refusal#IN_FORCE}) unless {@code force} (:474-501), as
     * the stored global mute says it.
     *
     * <p>Where a world holds any of the user's accounts, the online path (:317-343): the keys set, the lift's end now,
     * {@code shadow_mute} set by a mute, and each character online told upstream's line unless {@code shadow}. Where none
     * does, the offline path (:299-316): the keys upserted keeping their type, a regular mute's into the global mute too, a
     * lift's 0.
     */
    public Sanctioned mute(StaffActor staff, long user, long asked, boolean globalOnly, boolean shadow, String reason, boolean force) {
        requireCapability(staff, StaffRules.Capability.MUTE);
        long minutes = length(asked, "mute");
        String why = reason(reason);
        if (user == staff.userId()) {
            throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You can't mute or unmute yourself");
        }
        if (!isMod(staff.group())) {
            if (minutes == -1) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You are not allowed to mute indefinitely.");
            }
            if (minutes > WEEK_MINUTES) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN,
                        "You are not allowed to mute that user for more than a week (10,080 minutes).");
            }
        }
        long now = clock.getAsLong();
        long[] stored = new long[1];
        Sanctioned s = sanction(staff, user, StaffRules.Capability.MUTE, "mute", found -> {
            outranked(staff, found, "You can not mute a staff member of equal or greater rank.");
            if (!force) {
                inForce(found, minutes, now);
            }
            if (SanctionReach.refused(SanctionReach.Kind.MUTE, staff.group(), longestMute(found), muteEnd(minutes, now), now)) {
                throw new Accounts.Refused(Accounts.Refusal.IN_FORCE, SanctionReach.line(found.label(), SanctionReach.Kind.MUTE));
            }
            return muted(staff, found, minutes, globalOnly, shadow, why, now, stored, new LinkedHashMap<>());
        }, 0);
        return new Sanctioned(s.user(), s.label(), stored[0], s.online());
    }

    /** Refused for a mute shorter than the stored global mute (PlayerModerator.java:474-501). */
    private static void inForce(AccountRows.UserState found, long minutes, long now) {
        if (minutes != -1 && minutes != 0) {
            long current = endOf(found.flags().globalMute());
            if (current != 0) {
                long remaining = (current - now) / 60_000L;
                if (remaining > minutes || current == -1) {
                    // PlayerModerator.java:493-495.
                    throw new Accounts.Refused(Accounts.Refusal.IN_FORCE, found.label() + (current == -1 ? " has already been permanently muted"
                            : " has already been muted and has " + remaining + " minutes remaining"));
                }
            }
        }
    }

    /**
     * The mute {@link #mute} writes for the user as found, its end into {@code stored}, {@code d} the staff row's detail
     * so far.
     */
    private AccountRows.Sanction muted(StaffActor staff, AccountRows.UserState found, long minutes, boolean globalOnly, boolean shadow,
            String why, long now, long[] stored, Map<String, Object> d) {
        String muteText = globalOnly ? " global chat " : " ";
        String minuteText = minutes == -1 ? "permanent" : minutes + " minute";
        List<CharacterStore.FlagChange> keys = new ArrayList<>();
        List<String> lines = new ArrayList<>();
        long end;
        var mode = CharacterStore.FlagMode.SET;
        if (found.held()) {
            end = minutes == 0 ? now : minutes == -1 ? -1 : plus(now, minutes);
            if (!globalOnly) {
                keys.add(new CharacterStore.FlagChange(CharacterStore.Flag.MUTE_EXPIRES, end, mode));
            }
            keys.add(new CharacterStore.FlagChange(CharacterStore.Flag.GLOBAL_MUTE, end, mode));
            if (minutes != 0) {
                keys.add(new CharacterStore.FlagChange(CharacterStore.Flag.SHADOW_MUTE, shadow, mode));
            }
            if (!shadow) {
                lines.add(minutes == 0 ? "Your " + muteText + "mute has been lifted. Happy Classic Scaping!"
                        : MESSAGE_PREFIX + "You have received a " + minuteText + muteText + "mute.");
            }
        } else {
            end = minutes == -1 || minutes == 0 ? minutes : plus(now, minutes);
            for (CharacterStore.Flag f : globalOnly ? List.of(CharacterStore.Flag.GLOBAL_MUTE)
                    : List.of(CharacterStore.Flag.MUTE_EXPIRES, CharacterStore.Flag.GLOBAL_MUTE)) {
                keys.add(new CharacterStore.FlagChange(f, end, mode));
            }
        }
        stored[0] = end;
        d.put("minutes", minutes);
        d.put("global", globalOnly);
        if (shadow) {
            d.put("shadow", true);
        }
        if (!why.isEmpty()) {
            d.put("reason", why);
        }
        return new AccountRows.Sanction(null, keys, false, lines, detail(d, staff));
    }

    /**
     * Every character of the user {@code user}'s online kicked where it plays, by a staff member holding
     * {@link StaffRules.Capability#KICK}, as {@code ::kick} kicks a player (Moderator.java:1032-1070): no rank test and
     * their own user too, as upstream's are left out (:1042-1051); unregistered again a second later should it still be
     * there (:1057-1068). A user with none online is a staff row alone.
     */
    public Sanctioned kick(StaffActor staff, long user) {
        return sanction(staff, user, StaffRules.Capability.KICK, "kick",
                found -> new AccountRows.Sanction(null, List.of(), true, List.of(), detail(new LinkedHashMap<>(), staff)), 0);
    }

    /**
     * A ban or mute of the users related to one by address ({@code ::banall}, {@code ::muteall}), or its preview: the user
     * named, its label, whether its characters gave no address but local ones; the handles of the related users acted on
     * or passed over, which a confirmation of a preview names; the labels of the users changed (or, previewed, to be
     * changed); the labels of those passed over as already so, as staff ({@link #passOver}), and as held
     * longer than the staff member may change ({@link SanctionReach}); and, confirming a preview, the handles of the users
     * previewed that are related no longer and the labels of those related now that were not previewed, neither changed.
     */
    public record Related(long user, String label, boolean webclientOnly, List<String> users, List<String> affected,
            List<String> skipped, List<String> staff, List<String> longer, List<String> gone, List<String> unpreviewed) {}

    /** Why a related user was passed over. */
    private enum Passed { ALREADY, STAFF, LONGER }

    /** A related user passed over, and why. */
    private static final class PassedOver extends RuntimeException {
        final Passed why;
        final String label;

        PassedOver(Passed why, String label) {
            super(null, null, false, false);
            this.why = why;
            this.label = label;
        }
    }

    /**
     * The user named and the users related to it by address, theirs in the order of their first character, and each one's
     * handle, the named user's among them.
     */
    private record RelatedFound(String label, boolean webclientOnly, List<Long> users, Map<Long, String> handles) {}

    /** What a related ban or mute does to one user it acts on: passes over it, or changes it and gives its label. */
    @FunctionalInterface
    private interface RelatedChange {
        String apply(long user);
    }

    /**
     * {@code f}'s users acted on: each passed over or changed by {@code change}, or tested alone by {@code test} for a
     * preview ({@code previewed} null); confirming one, only the users it named that are related still.
     */
    private Related acted(long user, RelatedFound f, java.util.Set<String> previewed, java.util.function.LongConsumer test,
            RelatedChange change) {
        List<String> handles = new ArrayList<>();
        List<String> affected = new ArrayList<>();
        Map<Passed, List<String>> passed = new java.util.EnumMap<>(Passed.class);
        for (Passed p : Passed.values()) {
            passed.put(p, new ArrayList<>());
        }
        List<String> unpreviewed = new ArrayList<>();
        for (long u : f.users()) {
            String handle = f.handles().get(u);
            if (previewed != null && !previewed.contains(handle)) {
                unpreviewed.add(labelOf(u, handle));
                continue;
            }
            handles.add(handle);
            try {
                if (previewed == null) {
                    test.accept(u);
                    affected.add(labelOf(u, handle));
                } else {
                    affected.add(change.apply(u));
                }
            } catch (PassedOver p) {
                passed.get(p.why).add(p.label);
            }
        }
        // By handle alone: a confirmation names any handles it likes, and a label is read only for a user related now.
        List<String> gone = new ArrayList<>();
        if (previewed != null) {
            java.util.Collection<String> related = f.handles().values();
            for (String h : previewed) {
                if (!related.contains(h)) {
                    gone.add(h);
                }
            }
            java.util.Collections.sort(gone);
        }
        return new Related(user, f.label(), false, handles, affected, passed.get(Passed.ALREADY), passed.get(Passed.STAFF), passed.get(Passed.LONGER),
                gone, unpreviewed);
    }

    /** The most users a confirmation names. */
    public static final int MAX_CONFIRMED = 1_000;

    /** The users a confirmation names, null for a preview; refused for neither, and for more than {@value #MAX_CONFIRMED}. */
    private static java.util.Set<String> confirmed(boolean preview, java.util.Collection<String> users) {
        if (preview) {
            return null;
        }
        if (users == null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "users is the handles a preview answered");
        }
        if (users.size() > MAX_CONFIRMED) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "users is at most " + MAX_CONFIRMED + " handles");
        }
        return java.util.Set.copyOf(users);
    }

    /** The user's label, or its handle {@code handle} for no such user. */
    private String labelOf(long user, String handle) {
        return db.snapshot(c -> {
            AccountRows.UserState u = AccountRows.userState(c, user);
            return u == null ? handle : u.label();
        });
    }

    /**
     * Every user related to {@code user} by address banned for {@code minutes} (-1 for good), or their bans lifted for 0,
     * by a staff member holding {@link StaffRules.Capability#BAN_RELATED}, as {@code ::banall} and {@code ::unbanall} ban
     * the players related to one (SuperModerator.java:310-482): below Super Moderator, where the rules give it the
     * capability, no lift, none for good and none past a day (:337-352). The related users are those {@link #related}
     * finds, the user named among them; none for a webclient-only user (:360-369). The staff member's own user and a staff
     * rank at or above theirs are passed over ({@link #passOver}), as is a user whose ban already covers this one
     * (:400-404, :271-283). Each is banned as {@link #ban} bans, in a transaction of its own, its staff rows naming the
     * user related to. A ban for good needs a reason and a fresh sign-in, as {@link #ban}'s. With {@code preview} nothing
     * is written: the answer is who would be banned and passed over as things stand. Otherwise {@code users} is the handles
     * a preview answered, and only those of them related still are acted on.
     */
    public Related banRelated(StaffActor staff, long user, long asked, String reason, boolean preview, java.util.Collection<String> users) {
        requireCapability(staff, StaffRules.Capability.BAN_RELATED);
        java.util.Set<String> previewed = confirmed(preview, users);
        long minutes = length(asked, "ban");
        String why = reason(reason);
        RelatedFound f = related(staff, user, StaffRules.Capability.BAN_RELATED);
        if (!isSuperMod(staff.group())) {
            if (minutes == 0) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You are not allowed to unban users.");
            }
            if (minutes == -1) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You are not allowed to permanently ban users.");
            }
            if (minutes > 1440) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You are not allowed to ban for more than a day.");
            }
        }
        if (minutes == -1 && why.isEmpty()) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a permanent ban needs a reason");
        }
        if (minutes == -1) {
            steppedUp(staff);
        }
        if (f.webclientOnly()) {
            return new Related(user, f.label(), true, List.of(), List.of(), List.of(), List.of(), List.of(), List.of(), List.of());
        }
        long now = clock.getAsLong();
        long until = minutes == -1 || minutes == 0 ? minutes : plus(now, minutes);
        long covers = minutes == -1 ? -1 : plus(now, minutes);
        java.util.function.BiConsumer<Long, AccountRows.UserState> passes = (u, found) -> {
            passOver(staff, u, found);
            if (redundant(found.banned(), covers, now, minutes == 0)) {
                throw new PassedOver(Passed.ALREADY, found.label());
            }
        };
        return acted(user, f, previewed, u -> passes.accept(u, db.snapshot(c -> heldState(c, u))),
                u -> sanction(staff, u, StaffRules.Capability.BAN_RELATED, minutes == 0 ? "unban" : "ban", found -> {
                    passes.accept(u, found);
                    Map<String, Object> d = new LinkedHashMap<>();
                    d.put("minutes", minutes);
                    d.put("banned_until_ms", until);
                    d.put("related_to", f.label());
                    if (!why.isEmpty()) {
                        d.put("reason", why);
                    }
                    return new AccountRows.Sanction(until, List.of(), minutes != 0, List.of(), detail(d, staff));
                }, until).label());
    }

    /**
     * Every user related to {@code user} by address muted for {@code minutes} (-1 for good), or their mutes lifted for 0,
     * by a staff member holding {@link StaffRules.Capability#MUTE}, as {@code ::muteall} and {@code ::unmuteall} mute the
     * players related to one (PlayerModerator.java:397-700, :763-782): a regular mute, with {@link #mute}'s rules and its
     * test of a longer mute in force on the user named alone (:474-501). A webclient-only user is muted alone (:530-540).
     * Otherwise the related users ({@link #related}), the user named among them: the staff member's own user and a staff
     * rank at or above theirs passed over ({@link #passOver}), as is one already so ({@link #muteCovered}) and one whose
     * mute is longer than the staff member may change ({@link SanctionReach}). Each is muted as {@link #mute} mutes, in a
     * transaction of its own, its characters online told unless {@code shadow}, its staff rows naming the user related to.
     * {@code preview} and {@code users} as {@link #banRelated}'s.
     */
    public Related muteRelated(StaffActor staff, long user, long asked, boolean shadow, String reason, boolean force,
            boolean preview, java.util.Collection<String> users) {
        requireCapability(staff, StaffRules.Capability.MUTE);
        java.util.Set<String> previewed = confirmed(preview, users);
        long minutes = length(asked, "mute");
        String why = reason(reason);
        if (user == staff.userId()) {
            throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You can't mute or unmute yourself");
        }
        if (!isMod(staff.group())) {
            if (minutes == -1) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "You are not allowed to mute indefinitely.");
            }
            if (minutes > WEEK_MINUTES) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN,
                        "You are not allowed to mute that user for more than a week (10,080 minutes).");
            }
        }
        RelatedFound f = related(staff, user, StaffRules.Capability.MUTE);
        if (f.webclientOnly()) {
            List<String> none = List.of();
            String handle = f.handles().get(user);
            if (previewed == null) {
                return new Related(user, f.label(), true, List.of(handle), List.of(f.label()), none, none, none, none, none);
            }
            if (!previewed.contains(handle)) {
                return new Related(user, f.label(), true, none, none, none, none, none, none, List.of(f.label()));
            }
            Sanctioned s = mute(staff, user, minutes, false, shadow, why, force);
            return new Related(user, s.label(), true, List.of(handle), List.of(s.label()), none, none, none, none, none);
        }
        long now = clock.getAsLong();
        AccountRows.UserState named = db.snapshot(c -> userState(c, user));
        outranked(staff, named, "You can not mute a staff member of equal or greater rank.");
        if (!force) {
            inForce(named, minutes, now);
        }
        long covers = minutes == -1 ? -1 : plus(now, minutes);
        long end = muteEnd(minutes, now);
        long[] stored = new long[1];
        java.util.function.BiConsumer<Long, AccountRows.UserState> passes = (u, found) -> {
            passOver(staff, u, found);
            muteCovered(found, covers, now, minutes);
            if (SanctionReach.refused(SanctionReach.Kind.MUTE, staff.group(), longestMute(found), end, now)) {
                throw new PassedOver(Passed.LONGER, found.label());
            }
        };
        return acted(user, f, previewed, u -> passes.accept(u, db.snapshot(c -> heldState(c, u))),
                u -> sanction(staff, u, StaffRules.Capability.MUTE, "mute", found -> {
                    passes.accept(u, found);
                    Map<String, Object> d = new LinkedHashMap<>();
                    d.put("related_to", f.label());
                    return muted(staff, found, minutes, false, shadow, why, now, stored, d);
                }, 0).label());
    }

    /**
     * A related user passed over as staff: the staff member's own user, and a staff rank at or above theirs, as the game's
     * {@code ::banall} and {@code ::muteall} pass them over (D-staff-rank-checks).
     */
    private static void passOver(StaffActor staff, long user, AccountRows.UserState found) {
        if (user == staff.userId() || SanctionReach.protects(staff.group(), found.rank())) {
            throw new PassedOver(Passed.STAFF, found.label());
        }
    }

    /**
     * A related user passed over by {@code ::muteall} as already so: online, its mute covering this one (PlayerModerator.java:576-588);
     * offline, its stored mute covering it, or for a lift none stored (:600-618).
     */
    private static void muteCovered(AccountRows.UserState found, long covers, long now, long minutes) {
        Long v = found.flags().muteExpires();
        boolean passed = found.held() ? redundant(endOf(v), covers, now, minutes == 0)
                : minutes == 0 ? v == null : v != null && redundant(v, covers, now, false);
        if (passed) {
            throw new PassedOver(Passed.ALREADY, found.label());
        }
    }

    /** The user as stored, held where a world holds any of its accounts; refused for no such user. */
    private AccountRows.UserState heldState(Connection c, long user) throws SQLException {
        AccountRows.UserState u = userState(c, user);
        try (PreparedStatement p = c.prepareStatement("SELECT EXISTS (SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                + " WHERE a.user_id = ? AND s.world IS NOT NULL)")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return new AccountRows.UserState(u.label(), u.rank(), u.banned(), u.flags(), rs.getBoolean(1));
            }
        }
    }

    /**
     * {@code isRestrictionRedundant} (SuperModerator.java:271-283, PlayerModerator.java:384-396): a lift where there is
     * none, or a ban or mute where one for good, or one lasting at least as long, holds.
     */
    private static boolean redundant(long existing, long newExpiry, long now, boolean lifting) {
        if (lifting) {
            return existing == 0;
        }
        if (existing == -1) {
            return true;
        }
        if (newExpiry == -1) {
            return false;
        }
        return existing > now && existing >= newExpiry;
    }

    /** The user as stored, not held; refused for no such user. */
    private AccountRows.UserState userState(Connection c, long user) throws SQLException {
        AccountRows.UserState u = AccountRows.userState(c, user);
        if (u == null) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such user");
        }
        return u;
    }

    /**
     * The users related to {@code user} by address, as {@code ::banall} and {@code ::muteall} find the players related to
     * one, after the staff member's capability is tested. Each of the user's characters, in every realm, gives its
     * addresses ({@link #addresses}); a user whose characters give none is webclient-only. The related users are those
     * one of whose characters, in any realm, has one of them for its login or creation IP, as the worlds' commands find
     * them. An address matches only itself, never one that holds it as text:
     * a deliberate deviation (design §2, D-related-addresses).
     */
    private RelatedFound related(StaffActor staff, long user, StaffRules.Capability capability) {
        return db.snapshot(c -> {
            if (!StaffRuleRows.read(c).allows(staff.group(), capability)) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, staff.name() + "'s group (" + staff.group() + ") may not "
                        + capability.key());
            }
            String label = userState(c, user).label();
            Map<Long, String> handles = new java.util.HashMap<>();
            handles.put(user, handleOf(c, user));
            java.util.Set<String> ips = new java.util.LinkedHashSet<>();
            try (PreparedStatement p = c.prepareStatement("SELECT c.last_ip, a.creation_ip FROM characters c JOIN accounts a"
                    + " ON a.id = c.account_id WHERE a.user_id = ? ORDER BY c.id")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        ips.addAll(addresses(rs.getString(1), rs.getString(2), accounts.publicOnly()));
                    }
                }
            }
            if (ips.isEmpty()) {
                return new RelatedFound(label, true, List.of(), handles);
            }
            Array patterns = c.createArrayOf("text", ips.toArray());
            List<Long> users = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT a.user_id, u.handle FROM characters c JOIN accounts a ON a.id = c.account_id"
                    + " JOIN users u ON u.id = a.user_id WHERE c.last_ip = ANY (?) OR a.creation_ip = ANY (?) GROUP BY a.user_id, u.handle"
                    + " ORDER BY min(c.id)")) {
                p.setArray(1, patterns);
                p.setArray(2, patterns);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        users.add(rs.getLong(1));
                        handles.put(rs.getLong(1), rs.getString(2));
                    }
                }
            }
            return new RelatedFound(label, false, users, handles);
        });
    }

    /**
     * A character's addresses as {@code ::banall} takes them: its login and creation IPs, each as the worlds write it
     * ({@link ClientAddresses#canonical}, which takes the port off); none where neither relates anyone; else one that
     * relates no one stands for the other. One relates no one where {@link ClientAddresses#relatable} says so:
     * 127.0.0.1, a login IP never set, an address that names no host or does not read, and under
     * {@code public_clients_only} any not public, as on the worlds:
     * a deliberate deviation (design §2, D-related-addresses).
     */
    static List<String> addresses(String loginIp, String creationIp, boolean publicOnly) {
        String login = ClientAddresses.relatable(loginIp, publicOnly) ? ClientAddresses.canonical(loginIp) : null;
        String creation = ClientAddresses.relatable(creationIp, publicOnly) ? ClientAddresses.canonical(creationIp) : null;
        if (login == null && creation == null) {
            return List.of();
        }
        return List.of(login == null ? creation : login, creation == null ? login : creation);
    }

    /** Upstream's {@code isSuperMod}: Super Moderator and every group senior to it (Player.java:2002-2004). */
    private static boolean isSuperMod(int group) {
        return group == StaffRules.OWNER || group == StaffRules.ADMIN || group == StaffRules.SUPER_MOD;
    }

    /** A sanction's reason for its staff row: none, or at most {@value #MAX_FIELD} characters. */
    private static String reason(String reason) {
        String why = reason == null ? "" : reason.strip();
        if (why.length() > MAX_FIELD) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a reason is at most " + MAX_FIELD + " characters");
        }
        return why;
    }

    /**
     * How recent a staff member's provider sign-in must be for a rank change, a login linked or unlinked or a ban for
     * good (docs/staff-pages.md, Step-up).
     */
    public static final long STEP_UP_MS = 10 * 60_000L;

    /** Refuses {@code staff} unless their session was started by a provider's sign-in within {@link #STEP_UP_MS}. */
    private void steppedUp(StaffActor staff) {
        steppedUp(staff, clock.getAsLong());
    }

    /**
     * Refuses {@code staff} unless their session was started by a provider's sign-in within {@link #STEP_UP_MS} of {@code
     * now}: a View as session ({@link Accounts#viewAs}) never was.
     */
    static void steppedUp(StaffActor staff, long now) {
        if (staff.provider() == null || Accounts.VIEW_AS_VIA.equals(staff.provider()) || now - staff.signedInMs() > STEP_UP_MS) {
            throw new Accounts.Refused(Accounts.Refusal.STEP_UP, "sign in again to do this");
        }
    }

    /** Upstream's {@code isMod}: Moderator and every group senior to it (Player.java:2006-2008). */
    private static boolean isMod(int group) {
        return group == StaffRules.OWNER || group == StaffRules.ADMIN || group == StaffRules.SUPER_MOD || group == StaffRules.MOD;
    }

    /**
     * Refused with the line for a user of a staff rank at or above the staff member's, tested on the stored rank
     * wherever the user is: a deliberate deviation (design §2, U165).
     */
    private static void outranked(StaffActor staff, AccountRows.UserState found, String line) {
        if (SanctionReach.protects(staff.group(), found.rank())) {
            throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, line);
        }
    }

    private static String detail(Map<String, Object> d, StaffActor staff) {
        d.put("session", staff.session());
        d.put("peer", staff.peer());
        return Json.write(d);
    }

    /** {@code sanctioning} of the user by {@code staff}, who holds {@code capability}, in one transaction; every world told. */
    private Sanctioned sanction(StaffActor staff, long user, StaffRules.Capability capability, String action,
            AccountRows.Sanctioning sanctioning, long until) {
        List<Message> after = new ArrayList<>();
        Sanctioned s = db.tx(c -> {
            after.clear();
            if (!StaffRuleRows.read(c).allows(staff.group(), capability)) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, staff.name() + "'s group (" + staff.group() + ") may not "
                        + capability.key());
            }
            AccountRows.Sanctioned made = AccountRows.sanctionUser(c, user, staff.name(), staff.userId(), action, sanctioning,
                    m -> accounts.within(c, after, m));
            if (made == null) {
                throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such user");
            }
            return new Sanctioned(user, made.before().label(), until, made.held());
        });
        accounts.flush(after);
        return s;
    }

    /**
     * The account {@code account} given to the user {@code user}: it takes that user's game password, rank, ban and mutes
     * at once (every world told), and counts against that user's online limit from its next login. The operator's, to split bots
     * from the operator's user, or to hand an account over. A user who signs in (a provider's login) always keeps one
     * account: their last is refused ({@link Accounts.Refusal#RULES}). One with no login, as each account made before
     * users is, may give its last away, as gathering such accounts under their owner does.
     */
    public void give(String account, long user) {
        give(account, user, false);
    }

    /**
     * {@link #give(String, long)}, and with {@code last} a user who signs in may give their last account away too: the
     * operator's, to empty a user before {@link #delete}.
     */
    public void give(String account, long user, boolean last) {
        List<Message> after = new ArrayList<>();
        db.tx(c -> {
            after.clear();
            long id;
            try (PreparedStatement p = c.prepareStatement("SELECT id FROM accounts WHERE lower(username) = lower(?)")) {
                p.setString(1, account);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no account is named " + account);
                    }
                    id = rs.getLong(1);
                }
            }
            long from;
            try (PreparedStatement p = c.prepareStatement("SELECT user_id FROM accounts WHERE id = ?")) {
                p.setLong(1, id);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    from = rs.getLong(1);
                }
            }
            if (!AccountRows.moveAccount(c, id, user, "operator", null, clock.getAsLong(), m -> accounts.within(c, after, m))) {
                throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such user");
            }
            if (!last && from != user && !logins(c, from).isEmpty()) {
                try (PreparedStatement p = c.prepareStatement("SELECT EXISTS (SELECT 1 FROM accounts WHERE user_id = ?)")) {
                    p.setLong(1, from);
                    try (ResultSet rs = p.executeQuery()) {
                        rs.next();
                        if (!rs.getBoolean(1)) {
                            throw new Accounts.Refused(Accounts.Refusal.RULES, account + " is user #" + from
                                    + "'s last account, and a user who signs in always keeps one unless given with --last");
                        }
                    }
                }
            }
            return null;
        });
        accounts.flush(after);
    }

    /**
     * The user {@code user} deleted, the operator's: refused while they own an account, so while a character of theirs
     * is online (give each away first, the last with {@code last}), and for the deployment's last Owner. Their logins,
     * website sessions, session tokens and launcher approvals go with them (each table's {@code ON DELETE CASCADE}); the
     * staff rows and game sessions that name them stay, the staff pages showing them as deleted ({@link StaffReads}).
     * A staff row by "operator", {@code user_deleted}, keeps their handle and label.
     */
    public void delete(long user) {
        db.tx(c -> {
            lockUser(c, user);
            delete(c, user, null);
            return null;
        });
    }

    /** {@link #delete} in {@code c}'s transaction, the user's row locked; by the staff member, or the operator for null. */
    private static void delete(Connection c, long user, StaffActor staff) throws SQLException {
        Long owned = one(c, "SELECT count(*) FROM accounts WHERE user_id = ?", user);
        if (owned != null && owned > 0) {
            String who = staff == null ? "user #" + user : "user " + handleOf(c, user);
            throw new Accounts.Refused(Accounts.Refusal.RULES, who + " owns " + owned + " account" + (owned == 1 ? "" : "s")
                    + (staff == null ? ": give each away first, the last with give --last" : ": the operator gives each away first"));
        }
        if (rank(c, user) <= StaffRules.OWNER) {
            Long owners = one(c, "SELECT count(*) FROM users WHERE rank <= " + StaffRules.OWNER + " AND id <> ?", user);
            if (owners == null || owners == 0) {
                throw new Accounts.Refused(Accounts.Refusal.RULES, "user #" + user + " is the last Owner: make another first");
            }
        }
        Map<String, String> d = new LinkedHashMap<>();
        try (PreparedStatement p = c.prepareStatement("SELECT handle, label FROM users WHERE id = ?")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                d.put("handle", rs.getString(1));
                d.put("label", rs.getString(2));
            }
        }
        audit(c, staff, user, "user_deleted", d);
        try (PreparedStatement p = c.prepareStatement("DELETE FROM users WHERE id = ?")) {
            p.setLong(1, user);
            p.executeUpdate();
        }
    }

    /** Whether the user owns an account: none until their first is made, and never none again once it is. */
    public boolean hasAccount(long user) {
        return db.snapshot(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT EXISTS (SELECT 1 FROM accounts WHERE user_id = ?)")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    return rs.getBoolean(1);
                }
            }
        });
    }

    /** The sign-up policy as it stands. */
    public Policy policy() {
        return db.snapshot(Users::policy);
    }

    private static Policy policy(Connection c) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT default_online_limit, accounts_need_login, create_burst, create_refill_seconds"
                + " FROM signup_policy");
                ResultSet rs = p.executeQuery()) {
            return rs.next() ? new Policy(rs.getInt(1), rs.getBoolean(2), rs.getInt(3), rs.getInt(4)) : new Policy(300, true, 100, 600);
        }
    }

    /** The sign-up policy changed: each field null to leave it. */
    public Policy setPolicy(Integer defaultOnlineLimit, Boolean accountsNeedLogin, Integer createBurst, Integer createRefillSeconds) {
        if (defaultOnlineLimit != null && (defaultOnlineLimit < 0 || defaultOnlineLimit > 100_000)) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "an online limit is 0 to 100000 characters");
        }
        if (createBurst != null && (createBurst < 1 || createBurst > 100_000)) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a burst is 1 to 100000 accounts");
        }
        if (createRefillSeconds != null && (createRefillSeconds < 1 || createRefillSeconds > 86_400 * 365)) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a refill is 1 s to a year");
        }
        return db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE signup_policy SET default_online_limit = coalesce(?, default_online_limit),"
                    + " accounts_need_login = coalesce(?, accounts_need_login), create_burst = coalesce(?, create_burst),"
                    + " create_refill_seconds = coalesce(?, create_refill_seconds)")) {
                p.setObject(1, defaultOnlineLimit, java.sql.Types.INTEGER);
                p.setObject(2, accountsNeedLogin, java.sql.Types.BOOLEAN);
                p.setObject(3, createBurst, java.sql.Types.INTEGER);
                p.setObject(4, createRefillSeconds, java.sql.Types.INTEGER);
                p.executeUpdate();
            }
            Policy now = policy(c);
            AccountRows.staffRow(c, 0, null, "operator", null, null, null, "signup_policy", "{\"default_online_limit\": "
                    + now.defaultOnlineLimit() + ", \"accounts_need_login\": " + now.accountsNeedLogin() + ", \"create_burst\": "
                    + now.createBurst() + ", \"create_refill_seconds\": " + now.createRefillSeconds() + "}");
            return now;
        });
    }

    /**
     * The user a reference names, for the tools: {@code #<id>}, {@code handle:<handle>} (the staff pages' name for the
     * user), {@code account:<name>}, {@code label:<label>} (a label only one user has), {@code <provider>:<subject>}, or a
     * bare name, which is an account's name
     * or a label only one user has and is refused (null, with {@link Accounts.Refused}) when it is both, of two users;
     * null for none.
     */
    public Long resolve(String ref) {
        String r = ref == null ? "" : ref.strip();
        return db.snapshot(c -> {
            if (r.startsWith("#")) {
                try {
                    return one(c, "SELECT id FROM users WHERE id = ?", Long.parseLong(r.substring(1)));
                } catch (NumberFormatException e) {
                    return null;
                }
            }
            if (r.startsWith("handle:")) {
                return one(c, "SELECT id FROM users WHERE handle = ?", r.substring(7));
            }
            if (r.startsWith("account:")) {
                return one(c, "SELECT user_id FROM accounts WHERE lower(username) = lower(?)", r.substring(8));
            }
            if (r.startsWith("label:")) {
                return byLabel(c, r.substring(6));
            }
            int colon = r.indexOf(':');
            if (colon > 0) {
                try (PreparedStatement p = c.prepareStatement("SELECT user_id FROM user_logins WHERE provider = ? AND subject = ?")) {
                    p.setString(1, r.substring(0, colon));
                    p.setString(2, r.substring(colon + 1));
                    try (ResultSet rs = p.executeQuery()) {
                        return rs.next() ? Long.valueOf(rs.getLong(1)) : null;
                    }
                }
            }
            Long account = one(c, "SELECT user_id FROM accounts WHERE lower(username) = lower(?)", r);
            Long label = byLabel(c, r);
            if (account != null && label != null && !account.equals(label)) {
                throw new Accounts.Refused(Accounts.Refusal.RULES, r + " is user #" + account + "'s account and user #" + label
                        + "'s label: say account:" + r + " or label:" + r);
            }
            return account != null ? account : label;
        });
    }

    private static Long one(Connection c, String sql, Object arg) throws SQLException {
        try (PreparedStatement p = c.prepareStatement(sql)) {
            p.setObject(1, arg);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? Long.valueOf(rs.getLong(1)) : null;
            }
        }
    }

    /** The one user labelled {@code label}; null for none, refused for two or more. */
    private static Long byLabel(Connection c, String label) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT id FROM users WHERE label = ? ORDER BY id LIMIT 2")) {
            p.setString(1, label);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return null;
                }
                long id = rs.getLong(1);
                if (rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.RULES, "two users or more are labelled " + label + ": name one by #<id>");
                }
                return id;
            }
        }
    }

    // ---- helpers ----

    private static String group(int rank) {
        return ImportPolicy.GROUPS.getOrDefault(rank, "unknown");
    }

    private static String field(String name, String value, int max) {
        if (value == null || value.isBlank() || value.length() > max) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, name + " is 1 to " + max + " characters");
        }
        return value;
    }

    private static String clip(String s) {
        if (s == null) {
            return "";
        }
        String t = s.replace('\u0000', ' ');
        return t.length() > MAX_FIELD ? t.substring(0, MAX_FIELD) : t;
    }

    private static String label(String s) {
        String t = clip(s).strip();
        return t.isEmpty() ? "user" : t.length() > MAX_LABEL ? t.substring(0, MAX_LABEL) : t;
    }

    private static String like(String s) {
        return s.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_");
    }
}
