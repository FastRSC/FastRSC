package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.importer.ImportPolicy;
import fastrsc.backbone.importer.Importer;
import fastrsc.backbone.social.Wire;
import fastrsc.backbone.store.AccountRows;
import fastrsc.backbone.store.CacheKeys;
import fastrsc.backbone.store.LoginTokenRows;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.Logins;
import fastrsc.server.login.Passwords;
import fastrsc.server.net.ClientAddresses;
import fastrsc.server.staff.SanctionReach;
import fastrsc.server.staff.StaffRules;
import java.sql.Array;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.LongSupplier;

/**
 * The users who own accounts (docs/2026-11-27-users-and-accounts.md): a person, who signs in to the website with a
 * provider's login (Discord), owns accounts, may have up to their online limit's characters logged in at once, and
 * holds the one game password every account of theirs logs in with, beside the rank, the ban and the mutes ({@link
 * AccountRows#change}).
 *
 * <p>Three callers: the website's own pages for the user signed in ({@link #signIn}, {@link #user}, {@link #createAccount},
 * {@link #setGamePassword}, {@link #history}); staff with the {@link StaffRules.Capability#USERS} capability ({@link
 * #find}, {@link #look}, {@link #link}, {@link #unlink}, {@link #setGamePassword}, {@link #setOnlineLimit}), every call of
 * theirs a staff row; and the operator's tools ({@code UsersCli}), as the Owner. A change of what a game login reads
 * (the password, the rank) is an account change of each of the user's accounts, so every world learns of it as it
 * commits; a login and the policy are the website's alone, and the online limit each world's claim reads as it counts
 * ({@code online_admits}, V16__online_limit.sql).
 */
public final class Users {

    /** Upstream's Transfer iron man mode, which no hiscores list (IronmanMode.java:8, HiscoresController.php:156). */
    private static final int IRON_TRANSFER = 4;

    /** The authentic skills' count, a realm's while it has no character. */
    private static final int DEFAULT_SKILLS = 18;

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
    public record CharacterDetail(long id, String account, String realm, int[] skillCur, int[] skillMax, long[] skillXp,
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
     * How many of the user's characters are logged in, over every world of every realm, and how many may be at once: its
     * admin's {@code override}, else the policy's default.
     */
    public record OnlineLimit(int online, int limit, Integer override) {}

    /**
     * A user as its page and staff see it: its label, rank, ban and mute ends (0 none, -1 for good, else epoch ms), whether
     * a game password is set, its online limit, when it may make its next account on the website (epoch ms, 0 now), its
     * logins and its accounts; the reason the ban in force was given on the website, null for none.
     */
    public record User(long id, String label, int rank, String groupName, long bannedUntil, long muteExpires, long globalMute,
            boolean gamePassword, long createdMs, OnlineLimit onlineLimit, long nextCreateMs, List<Login> logins,
            List<OwnedAccount> accounts, String banReason) {}

    /** A user found by staff: enough to tell them apart. */
    public record Found(long id, String label, int rank, String groupName, List<Login> logins, List<String> accounts) {}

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

    User user(Connection c, long id) throws SQLException {
        String label;
        int rank;
        long banned;
        boolean password;
        long created;
        Integer override;
        long bucketFull;
        Map<String, Object> cache;
        try (PreparedStatement p = c.prepareStatement("SELECT label, rank, banned_until_ms, password <> '', created_ms, online_limit,"
                + " cache_key, cache_type, cache_value, create_bucket_full_ms FROM users WHERE id = ?")) {
            p.setLong(1, id);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no user #" + id);
                }
                label = rs.getString(1);
                rank = rs.getInt(2);
                banned = rs.getLong(3);
                password = rs.getBoolean(4);
                created = rs.getLong(5);
                override = (Integer) rs.getObject(6);
                cache = cache(c, rs, 7);
                bucketFull = rs.getLong(10);
            }
        }
        List<OwnedAccount> owned = owned(c, id);
        Policy policy = policy(c);
        int online = 0;
        for (OwnedAccount a : owned) {
            for (Character ch : a.characters()) {
                online += ch.online() != null ? 1 : 0;
            }
        }
        long next = policy.nextCreate(bucketFull);
        return new User(id, label, rank, group(rank), banned, longOf(cache.get("mute_expires")), longOf(cache.get("global_mute")), password,
                created, new OnlineLimit(online, override != null ? override : policy.defaultOnlineLimit(), override),
                next > clock.getAsLong() ? next : 0, logins(c, id), owned,
                banned == -1 || banned > clock.getAsLong() ? banReason(c, id, banned) : null);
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

    private Map<String, Object> cache(Connection c, ResultSet rs, int at) throws SQLException {
        Map<String, Object> out = new LinkedHashMap<>();
        java.sql.Array k = rs.getArray(at);
        java.sql.Array v = rs.getArray(at + 2);
        if (k == null || v == null) {
            return out;
        }
        Object[] ids = (Object[]) k.getArray();
        Object[] values = (Object[]) v.getArray();
        Map<Integer, String> names = new java.util.HashMap<>();
        try (PreparedStatement p = c.prepareStatement("SELECT id, name FROM cache_keys");
                ResultSet n = p.executeQuery()) {
            while (n.next()) {
                names.put(n.getInt(1), n.getString(2));
            }
        }
        for (int i = 0; i < ids.length; i++) {
            out.put(names.get(((Number) ids[i]).intValue()), values[i]);
        }
        return out;
    }

    private static long longOf(Object v) {
        if (v == null) {
            return 0;
        }
        try {
            return Long.parseLong(String.valueOf(v).trim());
        } catch (NumberFormatException e) {
            return 0;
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
                + " LEFT JOIN sessions s ON s.account_id = ch.account_id"
                + " LEFT JOIN worlds w ON w.number = s.world AND w.realm = ch.realm AND w.up AND w.instance = s.instance"
                + " AND w.heartbeat > now() - make_interval(secs => ?) AND ch.holder <> 0"
                + " LEFT JOIN LATERAL (SELECT coalesce(h.logout_ms, h.login_ms) seen, h.world"
                + " FROM login_sessions h WHERE h.character_id = ch.id ORDER BY h.login_ms DESC LIMIT 1) l ON true"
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
                    + " THEN '' ELSE ' ' || l.client_version END FROM login_sessions l LEFT JOIN realms r ON r.id = l.realm"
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
     * where it stood. Null for a character that is not one of the user's.
     */
    public CharacterDetail character(long user, long characterId) {
        return db.snapshot(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT ch.id, a.username, r.name, ch.skill_cur, ch.skill_max, ch.skill_xp,"
                    + " ch.eq_item, ch.eq_amount, ch.eq_noted, ch.eq_worn, ch.inv_item, ch.inv_amount, ch.inv_noted, ch.inv_worn,"
                    + " ch.x, ch.y, ch.quest_points, ch.fatigue, b.item, b.amount, b.noted"
                    + " FROM characters ch JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = ch.realm"
                    + " LEFT JOIN character_banks b ON b.character_id = ch.id"
                    + " WHERE ch.id = ? AND a.user_id = ?")) {
                p.setLong(1, characterId);
                p.setLong(2, user);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        return null;
                    }
                    String realm = rs.getString(3);
                    int[] max = ints(rs.getArray(5));
                    long[] xp = longs(rs.getArray(6));
                    for (int i = 0; i < xp.length; i++) {
                        xp[i] /= 4;
                    }
                    int[] eqItem = ints(rs.getArray(7));
                    int[] eqAmount = ints(rs.getArray(8));
                    Boolean[] eqNoted = (Boolean[]) rs.getArray(9).getArray();
                    Array eqWornArray = rs.getArray(10);
                    Boolean[] eqWorn = eqWornArray == null ? null : (Boolean[]) eqWornArray.getArray();
                    int[] invItem = ints(rs.getArray(11));
                    int[] invAmount = ints(rs.getArray(12));
                    Boolean[] invNoted = (Boolean[]) rs.getArray(13).getArray();
                    Boolean[] invWorn = (Boolean[]) rs.getArray(14).getArray();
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
                    Array bankItems = rs.getArray(19);
                    if (bankItems != null) {
                        int[] bItem = ints(bankItems);
                        int[] bAmount = ints(rs.getArray(20));
                        Boolean[] bNoted = (Boolean[]) rs.getArray(21).getArray();
                        for (int i = 0; i < bItem.length; i++) {
                            bank.add(new Stack(bItem[i], bAmount[i], Boolean.TRUE.equals(bNoted[i]), false));
                        }
                    }
                    return new CharacterDetail(rs.getLong(1), rs.getString(2), realm, ints(rs.getArray(4)), max, xp,
                            combatLevel(realm, max), rs.getInt(17), fatiguePercent(rs.getInt(18)), List.copyOf(inventory),
                            List.copyOf(bank), List.copyOf(worn), rs.getInt(15), rs.getInt(16));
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
     * the page shown (1 up) and how many there are, and the rank of the name searched for when a row is it exactly
     * (null otherwise). {@code modes} are the iron man
     * modes the realm's characters play (1 Ironman, 2 Ultimate, 3 Hardcore), {@code skills} how many skills it counts.
     */
    public record HiscorePage(List<HiscoreRow> rows, int total, int page, int pages, Integer found, List<Integer> modes,
            int skills) {}

    /** A hiscores page's rows (rsc.vet's, HiscoresController.php:161, paginate(21)). */
    public static final int HISCORE_PAGE = 21;

    /**
     * A page of the realm's hiscores {@code table}, for iron man {@code mode} (0 for every character), as rsc.vet's
     * hiscores rank them (Website-Portal, app/Http/HiscoresController.php):
     * <ul>
     *   <li>characters that have logged in, which a character made with its account has not;</li>
     *   <li>every user's, staff too (rsc.vet's take players only, group id 8 and up, :157), whose ban is not in force,
     *       and who has not hidden their account from the public map ({@code ::mapoptout}, the account's
     *       {@code map_hidden}); no character of upstream's Transfer iron man mode (4, :156);</li>
     *   <li>Overall by total level, then total experience (:159-160);</li>
     *   <li>a skill by whoever reached the experience limit first ({@code exp_capped}, upstream's
     *       {@code capped_experience}), then experience, level 30 and over (53452 quarter points, :263-273);</li>
     *   <li>an NPC by its kills (:648-651), every NPC by the character's NPC kills (:604-614), more than none;</li>
     *   <li>ties by the character made first.</li>
     * </ul>
     * Experience is whole points, the stored quarter points over 4. With {@code name}, only the rows whose name holds it
     * (any case), each keeping its rank in the whole table, 21 a page.
     */
    public HiscorePage hiscores(String realm, HiscoreTable table, int mode, int page, String name) {
        String level;
        String value;
        String cap = "NULL::bigint";
        String where;
        String order;
        switch (table) {
            case HiscoreTable.Overall _ -> {
                level = "(SELECT coalesce(sum(m), 0) FROM unnest(e.skill_max) m)";
                value = "(SELECT least(div(coalesce(sum(v), 0), 4), 9223372036854775807)::bigint FROM unnest(e.skill_xp) v)";
                where = "true";
                order = "level DESC, value DESC";
            }
            case HiscoreTable.Skill k -> {
                int i = k.index() + 1;
                level = "coalesce(e.skill_max[" + i + "], 0)";
                value = "coalesce(e.skill_xp[" + i + "], 0) / 4";
                where = "(e.skill_xp[" + i + "] >= 53452 OR coalesce(e.exp_capped[" + i + "], 0) > 0)";
                cap = "CASE WHEN coalesce(e.exp_capped[" + i + "], 0) > 0 THEN e.exp_capped[" + i + "] END";
                order = "cap ASC NULLS LAST, value DESC";
            }
            case HiscoreTable.Npc n -> {
                level = "0";
                value = "coalesce(e.kill_count[array_position(e.kill_npc, " + n.id() + ")], 0)";
                where = value + " > 0";
                order = "value DESC";
            }
            case HiscoreTable.NpcOverall _ -> {
                level = "0";
                value = "e.npc_kills";
                where = "e.npc_kills > 0";
                order = "value DESC";
            }
        }
        String ranked = "WITH e AS (SELECT ch.*, a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                + " JOIN users u ON u.id = a.user_id JOIN realms r ON r.id = ch.realm"
                + " WHERE r.name = ? AND ch.last_login_ws > 0 AND (u.banned_until_ms = 0 OR u.banned_until_ms BETWEEN 1 AND ?)"
                + " AND coalesce(ch.iron_mode, 0) <> " + IRON_TRANSFER + " AND (? = 0 OR ch.iron_mode = ?)"
                + " AND NOT EXISTS (SELECT 1 FROM unnest(u.cache_key, u.cache_value) h (k, v) JOIN cache_keys n ON n.id = h.k"
                + " WHERE n.name = 'map_hidden' AND h.v IN ('true', '1'))),"
                + " s AS (SELECT e.id, e.username, coalesce(e.iron_mode, 0) iron, " + level + " level, " + value + " value, " + cap + " cap"
                + " FROM e WHERE " + where + "),"
                + " ranked AS (SELECT s.*, row_number() OVER (ORDER BY " + order + ", s.id) rank FROM s),"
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
                p.setLong(n, (long) (at - 1) * HISCORE_PAGE);
                p.setLong(n + 1, (long) at * HISCORE_PAGE);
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
            List<Integer> modes = new ArrayList<>();
            int skills = DEFAULT_SKILLS;
            try (PreparedStatement p = c.prepareStatement("SELECT coalesce(max(cardinality(ch.skill_xp)), ?),"
                    + " coalesce(array_agg(DISTINCT ch.iron_mode ORDER BY ch.iron_mode) FILTER (WHERE ch.iron_mode IN (1, 2, 3)), '{}')"
                    + " FROM characters ch JOIN realms r ON r.id = ch.realm WHERE r.name = ?")) {
                p.setInt(1, DEFAULT_SKILLS);
                p.setString(2, realm);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    skills = rs.getInt(1);
                    for (Integer m : (Integer[]) rs.getArray(2).getArray()) {
                        modes.add(m);
                    }
                }
            }
            int pages = Math.max(1, (total + HISCORE_PAGE - 1) / HISCORE_PAGE);
            return new HiscorePage(List.copyOf(rows), total, at, pages, found, List.copyOf(modes), skills);
        });
    }

    private static int bind(PreparedStatement p, String realm, long now, int mode, String name) throws SQLException {
        p.setString(1, realm);
        p.setLong(2, now);
        p.setInt(3, mode);
        p.setInt(4, mode);
        p.setString(5, name);
        p.setString(6, name);
        return 7;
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
                    + " (SELECT count(DISTINCT l.character_id) FROM login_sessions l WHERE l.realm = r.id AND l.login_ms >= ?"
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

    /** The combat level of max levels {@code max} in {@code realm}, as its worlds count it (ViewUpdater.combatLevel). */
    private int combatLevel(String realm, int[] max) {
        int mask = accounts.rules(realm).combatMask();
        return mask < 0 || max.length < 7 ? 0 : fastrsc.server.view.ViewUpdater.combatLevel(max, mask);
    }

    private static int[] ints(Array a) throws SQLException {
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
     * TooSoon}), and, while the policy says so, when the user has no provider login. The bucket holds the policy's burst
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
            try (PreparedStatement p = c.prepareStatement("SELECT rank, create_bucket_full_ms FROM users WHERE id = ? FOR UPDATE")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no user #" + user);
                    }
                    rank = rs.getInt(1);
                    bucketFull = rs.getLong(2);
                }
            }
            Policy policy = policy(c);
            if (policy.accountsNeedLogin() && logins(c, user).isEmpty()) {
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
     * A browser login token for the user's character {@code character}, to log in to world {@code world}, which must be of
     * the character's realm ({@link LoginTokenRows#mintBrowser}): bound to the website session {@code session}, whose end
     * revokes it, opening a login for {@code unusedMs} and {@code idleMs} after each use. Refused to a banned user ({@link
     * Accounts.Refusal#FORBIDDEN}), for a character not the user's or a world the deployment has not ({@link
     * Accounts.Refusal#NOT_FOUND}), and for a world of another realm ({@link Accounts.Refusal#RULES}).
     */
    public PlayToken playToken(long user, String session, long character, int world, long unusedMs, long idleMs) {
        long now = clock.getAsLong();
        return db.tx(c -> {
            Playable p = playable(c, user, character, world, now);
            return new PlayToken(p.name(), LoginTokenRows.mintBrowser(c, user, p.account(), p.realm(), session, unusedMs, idleMs));
        });
    }

    /** The account a login token for a character opens, its name, and the realm it opens it in. */
    record Playable(long account, String name, short realm) {}

    /**
     * User {@code user}'s character {@code character} as a login token to world {@code world} opens it, at {@code now}:
     * refused to a banned user ({@link Accounts.Refusal#FORBIDDEN}), for a character not the user's or a world the
     * deployment has not ({@link Accounts.Refusal#NOT_FOUND}), and for a world of another realm ({@link
     * Accounts.Refusal#RULES}).
     */
    static Playable playable(Connection c, long user, long character, int world, long now) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT banned_until_ms FROM users WHERE id = ?")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no user #" + user);
                }
                long banned = rs.getLong(1);
                if (banned == -1 || banned > now) {
                    throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "a banned user plays no character");
                }
            }
        }
        long account;
        String name;
        short realm;
        try (PreparedStatement p = c.prepareStatement("SELECT a.id, a.username, ch.realm FROM characters ch"
                + " JOIN accounts a ON a.id = ch.account_id WHERE ch.id = ? AND a.user_id = ?")) {
            p.setLong(1, character);
            p.setLong(2, user);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such character of yours");
                }
                account = rs.getLong(1);
                name = rs.getString(2);
                realm = rs.getShort(3);
            }
        }
        try (PreparedStatement p = c.prepareStatement("SELECT realm FROM worlds WHERE number = ?")) {
            p.setInt(1, world);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no world " + world);
                }
                if (rs.getShort(1) != realm) {
                    throw new Accounts.Refused(Accounts.Refusal.RULES, "world " + world + " is not of the character's realm");
                }
            }
        }
        return new Playable(account, name, realm);
    }

    // ---- the game password ----

    /**
     * The user's game password, which every account of theirs logs in with from the next login on, hashed as a game
     * password change hashes it under the user's legacy salt: by the user themself on the website ({@code staff} null),
     * whose provider login is the proof, or by staff with the {@link StaffRules.Capability#USERS} capability. Registration's
     * rules ({@link Accounts#passwordRule}). An account change of each of the user's accounts; a password login's website
     * sessions of the user end at their next resolve, as the password they proved has changed.
     */
    public void setGamePassword(long user, String password, StaffActor staff) {
        String bad = Accounts.passwordRule(password);
        if (bad != null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, bad);
        }
        String salt = db.snapshot(c -> {
            if (staff != null) {
                require(c, staff);
                steppedUp(staff);
            }
            try (PreparedStatement p = c.prepareStatement("SELECT password_salt FROM users WHERE id = ?")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no user #" + user);
                    }
                    String found = rs.getString(1);
                    if (staff != null) {
                        outranks(c, staff, user);
                    }
                    return found;
                }
            }
        });
        String hash = Passwords.hash("user " + user, password, salt);
        List<Message> after = new ArrayList<>();
        db.tx(c -> {
            after.clear();
            String issuer = staff == null ? "self" : staff.name();
            Long issuerUser = staff == null ? user : staff.userId();
            if (staff != null) {
                lockUser(c, user);
                outranks(c, staff, user);
            }
            if (!AccountRows.changeUser(c, user, hash, salt, null, issuer, issuerUser, "game_password", by(staff), keys,
                    m -> accounts.within(c, after, m))) {
                throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no user #" + user);
            }
            return null;
        });
        accounts.flush(after);
    }

    /** The detail of a staff row: the staff session and address, or the user's own. */
    private static String by(StaffActor staff) {
        return staff == null ? "{\"by\": \"self\"}" : "{\"session\": " + Json.write(staff.session()) + ", \"peer\": " + Json.write(staff.peer())
                + "}";
    }

    // ---- staff ----

    /**
     * Refused when the user {@code user} is as senior as the staff member or more, and is not the staff member: a staff
     * rank other than a player's at or above the staff member's, as a staff command refuses its target
     * (Moderator.java:1240-1245, Event.java:1037). A login, an unlink or a game password of such a user is the operator's
     * ({@code UsersCli}), so an Admin cannot take an Owner's or another Admin's user.
     */
    private static void outranks(Connection c, StaffActor staff, long user) throws SQLException {
        int rank = rank(c, user);
        if (user != staff.userId() && rank != StaffRules.USER && staff.group() >= rank) {
            throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "user #" + user + "'s group (" + rank + ") is not below "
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
        /** The user's id. */
        ID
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
                case ID -> "u.id = ?";
            };
            List<Found> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT u.id, u.label, u.rank, ARRAY(SELECT username FROM accounts WHERE"
                    + " user_id = u.id ORDER BY lower(username)) FROM users u WHERE " + where + " ORDER BY u.id LIMIT " + MAX_FOUND)) {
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
                    case ID -> {
                        try {
                            p.setLong(1, Long.parseLong(query.startsWith("#") ? query.substring(1) : query));
                        } catch (NumberFormatException e) {
                            throw new Accounts.Refused(Accounts.Refusal.RULES, "a user id is a number");
                        }
                    }
                }
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(new Found(rs.getLong(1), rs.getString(2), rs.getInt(3), group(rs.getInt(3)), logins(c, rs.getLong(1)),
                                List.of((String[]) rs.getArray(4).getArray())));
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
            AccountRows.staffRow(c, 0, null, staff.name(), staff.issuerAccount(), staff.userId(), null, "user_lookup", Json.write(d));
            return out;
        });
    }

    /** The user {@code id} as staff see it; a staff row of the lookup. */
    public User look(StaffActor staff, long id) {
        return db.tx(c -> {
            require(c, staff);
            User u = user(c, id);
            AccountRows.staffRow(c, 0, null, staff.name(), staff.issuerAccount(), staff.userId(), id, "user_lookup",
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
        db.tx(c -> {
            if (staff != null) {
                require(c, staff);
                steppedUp(staff);
            }
            lockUser(c, user);
            if (staff != null) {
                outranks(c, staff, user);
            }
            Login l = logins(c, user).stream().filter(x -> x.provider().equals(pr)).findFirst()
                    .orElseThrow(() -> new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "user #" + user + " has no " + pr + " login"));
            Accounts.endLoginSessions(c, user, l.id(), "revoked: login unlinked");
            try (PreparedStatement p = c.prepareStatement("DELETE FROM user_logins WHERE id = ?")) {
                p.setLong(1, l.id());
                p.executeUpdate();
            }
            audit(c, staff, user, "user_login_unlinked", Map.of("provider", pr, "subject", l.subject()));
            return null;
        });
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
        db.tx(c -> {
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
            if (other != null && other == user) {
                return null;
            }
            if (logins(c, user).stream().anyMatch(x -> x.provider().equals(pr))) {
                throw new Accounts.Refused(Accounts.Refusal.TAKEN, "user #" + user + " has a " + pr + " login: unlink it first");
            }
            if (other != null) {
                if (!move) {
                    throw new Accounts.Refused(Accounts.Refusal.TAKEN, pr + " " + sub + " is user #" + other + "'s login");
                }
                if (!owned(c, other).isEmpty() || logins(c, other).size() > 1 || rank(c, other) != StaffRules.USER) {
                    throw new Accounts.Refused(Accounts.Refusal.TAKEN, pr + " " + sub + " is user #" + other
                            + "'s login, a user with accounts, another login or a rank: unlink it from them first");
                }
                Login l = logins(c, other).getFirst();
                Accounts.endLoginSessions(c, other, l.id(), "revoked: login moved");
                try (PreparedStatement p = c.prepareStatement("UPDATE user_logins SET user_id = ?, linked_ms = ? WHERE id = ?")) {
                    p.setLong(1, user);
                    p.setLong(2, now);
                    p.setLong(3, l.id());
                    p.executeUpdate();
                }
                audit(c, staff, other, "user_login_moved", Map.of("provider", pr, "subject", sub, "to_user", String.valueOf(user)));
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
    }

    /**
     * How many characters the user may have logged in at once, over every world of every realm: {@code limit}, or the
     * policy's default for null. Characters logged in past a smaller limit stay; the next login is refused until fewer
     * are.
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

    private static void lockUser(Connection c, long user) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM users WHERE id = ? FOR UPDATE")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no user #" + user);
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

    /** A staff row of a change to the user: by the staff member, or the operator's tools for null. */
    private static void audit(Connection c, StaffActor staff, long user, String action, Map<String, String> fields) throws SQLException {
        Map<String, Object> d = new LinkedHashMap<>(new java.util.TreeMap<>(fields));
        if (staff != null) {
            d.put("session", staff.session());
            d.put("peer", staff.peer());
        }
        AccountRows.staffRow(c, 0, null, staff == null ? "operator" : staff.name(), staff == null ? null : staff.issuerAccount(),
                staff == null ? null : staff.userId(), user, action, Json.write(d));
    }

    // ---- the operator's ----

    /** A user with no login and no account, labelled {@code label}: the operator's, before its provider login is linked. */
    public long create(String label) {
        long now = clock.getAsLong();
        return db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO users (label, created_ms) VALUES (?, ?) RETURNING id")) {
                p.setString(1, label(field("label", label, MAX_LABEL)));
                p.setLong(2, now);
                try (ResultSet rs = p.executeQuery()) {
                    rs.next();
                    long id = rs.getLong(1);
                    audit(c, null, id, "user_made", Map.of("label", label));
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
            AccountRows.changeUser(c, user, null, null, to, "operator", null, "setgroup", "{\"rank\": " + to + "}", keys,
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
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, staff.name() + " (group " + staff.group() + ") cannot set user #"
                        + user + " (group " + was + ") to group " + to + ": both must be below their own");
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
            AccountRows.changeUser(c, user, null, null, to, staff.name(), staff.userId(), "setgroup", Json.write(d), keys,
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
        long out = 0;
        for (String k : List.of("mute_expires", "global_mute")) {
            Object v = found.cache().get(k);
            out = SanctionReach.later(out, v == null ? 0 : Long.parseLong(String.valueOf(v)));
        }
        return out;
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
            Object g = found.cache().get("global_mute");
            long current = g == null ? 0 : Long.parseLong(String.valueOf(g));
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
        List<fastrsc.server.persist.CharacterStore.KeyChange> keys = new ArrayList<>();
        List<String> lines = new ArrayList<>();
        long end;
        if (found.held()) {
            end = minutes == 0 ? now : minutes == -1 ? -1 : plus(now, minutes);
            var mode = fastrsc.server.persist.CharacterStore.KeyMode.SET;
            if (!globalOnly) {
                keys.add(new fastrsc.server.persist.CharacterStore.KeyChange("mute_expires", end, mode, null));
            }
            keys.add(new fastrsc.server.persist.CharacterStore.KeyChange("global_mute", end, mode, null));
            if (minutes != 0) {
                keys.add(new fastrsc.server.persist.CharacterStore.KeyChange("shadow_mute", shadow, mode, null));
            }
            if (!shadow) {
                lines.add(minutes == 0 ? "Your " + muteText + "mute has been lifted. Happy Classic Scaping!"
                        : MESSAGE_PREFIX + "You have received a " + minuteText + muteText + "mute.");
            }
        } else {
            end = minutes == -1 || minutes == 0 ? minutes : plus(now, minutes);
            var mode = fastrsc.server.persist.CharacterStore.KeyMode.UPSERT_KEEPING_TYPE;
            for (String key : globalOnly ? List.of("global_mute") : List.of("mute_expires", "global_mute")) {
                keys.add(new fastrsc.server.persist.CharacterStore.KeyChange(key, end, mode, null));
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
     * named, its label, whether its characters gave no address but local ones; the ids of the related users acted on or
     * passed over, which a confirmation of a preview names; the labels of the users changed (or, previewed, to be
     * changed); the labels of those passed over as already so, as staff ({@link #passOver}), and as held
     * longer than the staff member may change ({@link SanctionReach}); and, confirming a preview, the ids of the users
     * previewed that are related no longer and the labels of those related now that were not previewed, neither changed.
     */
    public record Related(long user, String label, boolean webclientOnly, List<Long> ids, List<String> affected, List<String> skipped,
            List<String> staff, List<String> longer, List<Long> gone, List<String> unpreviewed) {}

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

    /** The user named and the users related to it by address, theirs in the order of their first character. */
    private record RelatedFound(String label, boolean webclientOnly, List<Long> users) {}

    /** What a related ban or mute does to one user it acts on: passes over it, or changes it and gives its label. */
    @FunctionalInterface
    private interface RelatedChange {
        String apply(long user);
    }

    /**
     * {@code f}'s users acted on: each passed over or changed by {@code change}, or tested alone by {@code test} for a
     * preview ({@code previewed} null); confirming one, only the users it named that are related still.
     */
    private Related acted(long user, RelatedFound f, java.util.Set<Long> previewed, java.util.function.LongConsumer test, RelatedChange change) {
        List<Long> ids = new ArrayList<>();
        List<String> affected = new ArrayList<>();
        Map<Passed, List<String>> passed = new java.util.EnumMap<>(Passed.class);
        for (Passed p : Passed.values()) {
            passed.put(p, new ArrayList<>());
        }
        List<String> unpreviewed = new ArrayList<>();
        for (long u : f.users()) {
            if (previewed != null && !previewed.contains(u)) {
                unpreviewed.add(labelOf(u));
                continue;
            }
            ids.add(u);
            try {
                if (previewed == null) {
                    test.accept(u);
                    affected.add(labelOf(u));
                } else {
                    affected.add(change.apply(u));
                }
            } catch (PassedOver p) {
                passed.get(p.why).add(p.label);
            }
        }
        // By id alone: a confirmation names any ids it likes, and a label is read only for a user related now.
        List<Long> gone = new ArrayList<>();
        if (previewed != null) {
            for (long u : previewed) {
                if (!f.users().contains(u)) {
                    gone.add(u);
                }
            }
            java.util.Collections.sort(gone);
        }
        return new Related(user, f.label(), false, ids, affected, passed.get(Passed.ALREADY), passed.get(Passed.STAFF), passed.get(Passed.LONGER),
                gone, unpreviewed);
    }

    /** The most users a confirmation names. */
    public static final int MAX_CONFIRMED = 1_000;

    /** The users a confirmation names, null for a preview; refused for neither, and for more than {@value #MAX_CONFIRMED}. */
    private static java.util.Set<Long> confirmed(boolean preview, java.util.Collection<Long> users) {
        if (preview) {
            return null;
        }
        if (users == null) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "users is the ids a preview answered");
        }
        if (users.size() > MAX_CONFIRMED) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "users is at most " + MAX_CONFIRMED + " ids");
        }
        return java.util.Set.copyOf(users);
    }

    /** The user's label, or its id for no such user. */
    private String labelOf(long user) {
        return db.snapshot(c -> {
            AccountRows.UserState u = AccountRows.userState(c, user, keys);
            return u == null ? "#" + user : u.label();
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
     * is written: the answer is who would be banned and passed over as things stand. Otherwise {@code users} is the ids a
     * preview answered, and only those of them related still are acted on.
     */
    public Related banRelated(StaffActor staff, long user, long asked, String reason, boolean preview, java.util.Collection<Long> users) {
        requireCapability(staff, StaffRules.Capability.BAN_RELATED);
        java.util.Set<Long> previewed = confirmed(preview, users);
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
            boolean preview, java.util.Collection<Long> users) {
        requireCapability(staff, StaffRules.Capability.MUTE);
        java.util.Set<Long> previewed = confirmed(preview, users);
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
            if (previewed == null) {
                return new Related(user, f.label(), true, List.of(user), List.of(f.label()), none, none, none, List.of(), none);
            }
            if (!previewed.contains(user)) {
                return new Related(user, f.label(), true, List.of(), none, none, none, none, List.of(), List.of(f.label()));
            }
            Sanctioned s = mute(staff, user, minutes, false, shadow, why, force);
            return new Related(user, s.label(), true, List.of(user), List.of(s.label()), none, none, none, List.of(), none);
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
     * {@code ::banall} and {@code ::muteall} pass them over (D-staff-rank-checks), where upstream's pass over only a rank
     * above (SuperModerator.java:396-399, PlayerModerator.java:560-563).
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
        Object v = found.cache().get("mute_expires");
        boolean passed = found.held() ? redundant(v == null ? 0 : Long.parseLong(String.valueOf(v)), covers, now, minutes == 0)
                : minutes == 0 ? v == null : v != null && redundant(Long.parseLong(String.valueOf(v)), covers, now, false);
        if (passed) {
            throw new PassedOver(Passed.ALREADY, found.label());
        }
    }

    /** The user as stored, held where a world holds any of its accounts; refused for no such user. */
    private AccountRows.UserState heldState(Connection c, long user) throws SQLException {
        AccountRows.UserState u = userState(c, user);
        try (PreparedStatement p = c.prepareStatement("SELECT EXISTS (SELECT 1 FROM sessions s JOIN accounts a ON a.id = s.account_id"
                + " WHERE a.user_id = ? AND s.world IS NOT NULL)")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return new AccountRows.UserState(u.label(), u.rank(), u.banned(), u.cache(), rs.getBoolean(1));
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
        AccountRows.UserState u = AccountRows.userState(c, user, keys);
        if (u == null) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no user #" + user);
        }
        return u;
    }

    /**
     * The users related to {@code user} by address, as {@code ::banall} and {@code ::muteall} find the players related to
     * one, after the staff member's capability is tested. Each of the user's characters, in every realm, gives its
     * addresses ({@link #addresses}); a user whose characters give none is webclient-only. The related users are those
     * one of whose characters, in any realm, has one of them for its login or creation IP, as the worlds' commands find
     * them. Upstream's {@code LIKE '%ip%'} (MySqlGameDatabase.java:2394-2435) also takes every IP holding one:
     * a deliberate deviation (design §2, D-related-addresses).
     */
    private RelatedFound related(StaffActor staff, long user, StaffRules.Capability capability) {
        return db.snapshot(c -> {
            if (!StaffRuleRows.read(c).allows(staff.group(), capability)) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, staff.name() + "'s group (" + staff.group() + ") may not "
                        + capability.key());
            }
            String label = userState(c, user).label();
            java.util.Set<String> ips = new java.util.LinkedHashSet<>();
            try (PreparedStatement p = c.prepareStatement("SELECT c.last_ip, c.creation_ip FROM characters c JOIN accounts a"
                    + " ON a.id = c.account_id WHERE a.user_id = ? ORDER BY c.id")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        ips.addAll(addresses(rs.getString(1), rs.getString(2), accounts.publicOnly()));
                    }
                }
            }
            if (ips.isEmpty()) {
                return new RelatedFound(label, true, List.of());
            }
            Array patterns = c.createArrayOf("text", ips.toArray());
            List<Long> users = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT a.user_id FROM characters c JOIN accounts a ON a.id = c.account_id"
                    + " WHERE c.last_ip = ANY (?) OR c.creation_ip = ANY (?) GROUP BY a.user_id ORDER BY min(c.id)")) {
                p.setArray(1, patterns);
                p.setArray(2, patterns);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        users.add(rs.getLong(1));
                    }
                }
            }
            return new RelatedFound(label, false, users);
        });
    }

    /**
     * A character's addresses as {@code ::banall} takes them (SuperModerator.java:355-376): its login and creation IPs,
     * each as the worlds write it ({@link ClientAddresses#canonical}, which takes the port off as :256-269 does); none
     * where neither relates anyone; else one that relates no one stands for the other. One relates no one where
     * {@link ClientAddresses#relatable} says so: upstream's 127.0.0.1 and a login IP never set, and here also an address
     * that names no host or does not read, and under {@code public_clients_only} any not public, as on the worlds:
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
     * How recent a staff member's provider sign-in must be for a rank change, a login linked or unlinked, a game password
     * set or a ban for good (docs/staff-pages.md, Step-up).
     */
    public static final long STEP_UP_MS = 10 * 60_000L;

    /** Refuses {@code staff} unless their session was started by a provider's sign-in within {@link #STEP_UP_MS}. */
    private void steppedUp(StaffActor staff) {
        steppedUp(staff, clock.getAsLong());
    }

    /** Refuses {@code staff} unless their session was started by a provider's sign-in within {@link #STEP_UP_MS} of {@code now}. */
    static void steppedUp(StaffActor staff, long now) {
        if (staff.provider() == null || now - staff.signedInMs() > STEP_UP_MS) {
            throw new Accounts.Refused(Accounts.Refusal.STEP_UP, "sign in again to do this");
        }
    }

    /** Upstream's {@code isMod}: Moderator and every group senior to it (Player.java:2006-2008). */
    private static boolean isMod(int group) {
        return group == StaffRules.OWNER || group == StaffRules.ADMIN || group == StaffRules.SUPER_MOD || group == StaffRules.MOD;
    }

    /**
     * Refused with upstream's {@code line} for a user of a staff rank at or above the staff member's, as
     * {@code ::ban} and {@code ::mute} refuse a target online on their world (Moderator.java:1240-1245,
     * PlayerModerator.java:409-412), tested on the stored rank wherever the user is:
     * a deliberate deviation (design §2, U165).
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
            AccountRows.Sanctioned made = AccountRows.sanctionUser(c, user, staff.name(), staff.userId(), action, sanctioning, keys,
                    m -> accounts.within(c, after, m));
            if (made == null) {
                throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no user #" + user);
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
            if (!AccountRows.moveAccount(c, id, user, "operator", null, clock.getAsLong(), keys, m -> accounts.within(c, after, m))) {
                throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no user #" + user);
            }
            if (from != user && !logins(c, from).isEmpty()) {
                try (PreparedStatement p = c.prepareStatement("SELECT EXISTS (SELECT 1 FROM accounts WHERE user_id = ?)")) {
                    p.setLong(1, from);
                    try (ResultSet rs = p.executeQuery()) {
                        rs.next();
                        if (!rs.getBoolean(1)) {
                            throw new Accounts.Refused(Accounts.Refusal.RULES, account + " is user #" + from
                                    + "'s last account, and a user who signs in always keeps one");
                        }
                    }
                }
            }
            return null;
        });
        accounts.flush(after);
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
            return rs.next() ? new Policy(rs.getInt(1), rs.getBoolean(2), rs.getInt(3), rs.getInt(4)) : new Policy(100, true, 100, 600);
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
     * The user a reference names, for the tools: {@code #<id>}, {@code account:<name>}, {@code label:<label>} (a label
     * only one user has), {@code <provider>:<subject>}, or a bare name, which is an account's name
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
