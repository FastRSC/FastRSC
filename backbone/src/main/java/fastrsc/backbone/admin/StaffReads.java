package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.importer.ImportPolicy;
import fastrsc.backbone.store.AccountRows;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.staff.StaffRules;
import fastrsc.server.staff.StaffRules.Capability;
import java.sql.Array;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.function.LongSupplier;

/**
 * What staff look up, for the staff pages (the website's {@code /api/staff/*}), with no HTTP in it: each read takes the
 * {@link StaffActor} its session resolved to, refuses ({@link Accounts.Refusal#FORBIDDEN}) below the capability it
 * needs under the deployment's rules ({@link StaffRuleRows}, read at every call), and passes every address and private
 * message through {@link StaffView}, the one place that decides what a group sees.
 *
 * <p><b>Every call is audited:</b> one {@code staff_actions} row ({@link #ACTION}) a call, whatever its outcome, with
 * the issuer's account from the session, the account looked at where there is one, and in {@code detail} the read, its
 * arguments, its counts, the session and the request's address; a refusal and a failure are recorded too. A read's
 * answer is given only once its row is written. A log search, which streams, writes its row before its first line and
 * completes it with its counts at its end.
 *
 * <p>Log searches run on a pool of their own ({@code logs}: a replica's where the deployment has one), each day's
 * statement bounded by {@code logTimeout}, and never retried, since a retry would give lines twice. No read holds a
 * connection of one pool while it takes another's, so {@code logs} may be the deployment's own pool.
 *
 * <p>A log cursor is its line's second, chunk and place in the chunk. A day's chunks are packed again when it closes
 * ({@code Partitions}), which gives them new ids, so a search continued across its day's close may miss or repeat lines
 * of its cursor's second.
 */
public final class StaffReads {

    /** The staff row's action of every read. */
    public static final String ACTION = "staff_read";
    static final long DAY = 86_400;
    private static final int MAX_PAGE = 500;
    /**
     * The routine rows: staff looking (a read, a user lookup) and website sessions opened and ended. The audit leaves them
     * out unless they are asked for.
     */
    public static final List<String> ROUTINE = List.of(ACTION, "user_lookup", Accounts.MAP_SESSION, "operator_session");
    /** The most actions the audit is filtered by at once. */
    static final int MAX_ACTIONS = 100;
    /** How long either side of a report its two characters' lines are its evidence. */
    static final long EVIDENCE_WS = 300;
    /** How far before a report its two characters' trades with each other are looked for. */
    static final long EVIDENCE_TRADES_WS = 7 * DAY;
    private static final int EVIDENCE_LINES = 2_000;
    private static final int FETCH = 256;
    /** How long one day's log search runs at most, where the host names no other. */
    public static final Duration LOG_TIMEOUT = Duration.ofSeconds(30);

    private final Deployment deployment;
    private final Database db;
    private final Database logs;
    private final Accounts accounts;
    private final Duration logTimeout;
    private final LongSupplier clock;

    /**
     * @param logs the log searches' pool: a replica's, or a pool of their own on the deployment's database
     *     ({@link Database#reader})
     * @param logTimeout how long one day's search may run
     * @param clock epoch milliseconds
     */
    public StaffReads(Deployment deployment, Accounts accounts, Database logs, Duration logTimeout, LongSupplier clock) {
        this.deployment = deployment;
        this.db = deployment.db();
        this.logs = logs;
        this.accounts = accounts;
        this.logTimeout = logTimeout;
        this.clock = clock;
    }

    // ---- what the reads give ----

    /** The world a session is held by, while that world is up with a fresh heartbeat. */
    public record Online(int world, String worldName) {}

    /** A user's provider login as staff see it: its subject id only for those who hold {@link Capability#USERS}. */
    public record LoginView(String provider, String subject, String username, String displayName, long linkedMs, long lastUsedMs) {}

    /** A former name of an account: when it was changed (epoch ms), by whom and why. */
    public record Former(String name, long changedMs, String changedBy, String reason) {}

    /**
     * A character as the player page shows it: its levels, where it is online or when it was last seen and on which
     * world; its tile for those who hold {@link Capability#CHARACTER}, its last address for those who see addresses
     * (each null otherwise).
     */
    public record PlayerCharacter(String realm, int totalLevel, int combatLevel, int questPoints, Online online, long lastSeenMs,
            Integer lastWorld, Integer x, Integer y, String lastIp) {}

    /** An account of the player's: its names, creation (its address for those who see addresses) and characters. */
    public record PlayerAccount(String name, long createdMs, String creationIp, List<Former> formerNames,
            List<PlayerCharacter> characters) {}

    /**
     * A user as the player page shows it: its handle, rank, ban and mute ends (0 none, -1 for good, else epoch ms),
     * creation, online limit, logins and accounts, and whether it is a test login.
     */
    public record Player(String handle, String label, int rank, String groupName, long bannedUntil, long muteExpires, long globalMute,
            long createdMs, Users.OnlineLimit onlineLimit, List<LoginView> logins, List<PlayerAccount> accounts, boolean test) {}

    public record CharacterView(String realm, long id, long lastLoginWs, String lastIp) {}

    /**
     * An account's page: its rank, sanctions' ends (ms, -1 for good, 0 none), creation, the live worlds holding its
     * sessions (one a realm), names, imports, characters.
     */
    public record AccountView(long id, String name, int group, String groupName, long bannedUntilMs, long muteExpiresMs,
            long globalMuteMs, long createdWs, String creationIp, List<Online> online, List<CharacterView> characters,
            List<Accounts.FormerName> formerNames, List<Accounts.Import> imports) {}

    /** A container's slot; {@code noted} null where the record does not say. */
    public record Slot(int item, long amount, Boolean noted, Boolean worn) {}

    public record Equipped(int slot, int item, long amount, boolean noted) {}

    /** A skill's levels and its whole experience: the stored quarter points over 4. */
    public record Skill(int current, int max, long experience) {

        static Skill stored(int current, int max, long quarterPoints) {
            return new Skill(current, max, quarterPoints / 4);
        }
    }

    public record Quest(int id, int stage) {}

    public record Kills(int npc, int count) {}

    /** A character as its last save stored it, its save's time {@code savedAtMs} (0 never saved). */
    public record StoredCharacter(String account, String realm, int x, int y, int fatigue, int questPoints, int combatStyle,
            List<Slot> inventory, List<Equipped> equipment, List<Slot> bank, List<Skill> skills, List<Quest> quests, List<Kills> kills,
            long savedAtMs, long lastLoginWs, String lastIp) {}

    /**
     * Who a character is: its account, realm, user (handle, label, rank), iron man row (null where none is kept), when
     * made, last logged in and last logged out (epoch ms, 0 never), the world it is online on or null and the last it
     * was on, its levels, and its creation and last addresses for those who see addresses (null otherwise).
     */
    public record CharacterIdentity(String account, String realm, String user, String label, int rank, String groupName, Integer ironMode,
            Integer ironRestriction, Integer ironHcDeath, long createdMs, long lastLoginMs, long lastLogoutMs, Online online, Integer lastWorld,
            int combatLevel, int totalLevel, String creationIp, String lastIp) {}

    /** A cache key, its value's type ({@code int}, {@code string}, {@code boolean}, {@code long}) and its value as stored. */
    public record CacheEntry(String key, String type, String value) {}

    /** A bank preset: its inventory and its equipment. */
    public record Preset(int preset, List<Slot> inventory, List<Equipped> equipment) {}

    /** The four privacy settings as the client sends them (0 off). */
    public record Privacy(int blockChat, int blockPrivate, int blockTrade, int blockDuel) {}

    /** What a character's last save stored, at {@code savedAtMs} (0 never saved). */
    public record CharacterState(int x, int y, int fatigue, int questPoints, int combatStyle, List<Slot> inventory, List<Equipped> equipment,
            List<Slot> bank, List<Preset> presets, List<Skill> skills, List<Quest> quests, List<Kills> kills, int pkKills, int pkDeaths,
            int npcKills, List<CacheEntry> cache, Privacy privacy, long savedAtMs, CharacterRow.Appearance appearance) {}

    /** A character's page: who it is, and what it holds for those who read characters (null otherwise). */
    public record CharacterPage(CharacterIdentity identity, CharacterState state) {}

    /**
     * An item passed between two characters ({@code handovers}): when, on which world, whether this character gave it
     * or took it, the other character by its account's name, the item, and why ({@code trade}, {@code take} and so on).
     */
    public record Handover(long atMs, int world, boolean gave, String other, int item, boolean noted, long amount, String cause) {}

    /**
     * A staff row, the account it is about by its name now, its detail as the reader may see it, a user's id in it given
     * as the user's handle and a character's left out ({@link #named}), and the handles of the user it is about and of its
     * issuer's user.
     */
    public record StaffRow(long id, long atMs, int world, Long accountId, String account, Long version, String issuer, Long issuerId,
            String action, Map<String, Object> detail, String cursor, Long userId, Long issuerUserId, String user, String issuerUser) {}

    /** A page of rows, newest first, and the cursor of the next, null after the last. */
    public record Page<T>(List<T> rows, String next) {}

    /**
     * A character of a realm's list: its account, its user by handle and label and the user's rank, its combat level,
     * when it was made and last logged in (epoch ms; 0 never), the world it is online on, or null, the world of its last
     * session (null for none), its last address
     * for those who see addresses (null otherwise), and the former name the filter matched where its name did not (null
     * otherwise).
     */
    public record ListedCharacter(String account, String user, String label, int rank, String groupName, int combatLevel, long createdMs,
            long lastLoginMs, Online online, Integer lastWorld, String lastIp, String formerName) {}

    /**
     * A row of the logins' list: a provider login, its provider and names, its user by handle and label, when linked and
     * last used; or a test login, which has none of those, its provider and names empty, made for linked and never used.
     */
    public record ListedLogin(String provider, String username, String displayName, String user, String label, long linkedMs,
            long lastUsedMs, boolean test) {}

    /** Upstream's report row, with the two characters' accounts' names now. */
    public record Report(long id, long atWs, int world, Long reporter, String reporterName, String reporterAccount, Long reported,
            String reportedName, String reportedAccount, int reason, String chatlog, Integer reporterX, Integer reporterY, Integer reportedX,
            Integer reportedY, Boolean suggestsOrMutes, Boolean triedApplyAction) {}

    /**
     * A report with its evidence: both characters' lines {@link #EVIDENCE_WS} either side of it, their trades with each
     * other in the {@link #EVIDENCE_TRADES_WS} before it, and the reported account's staff rows.
     */
    public record ReportView(Report report, List<LogLine> lines, List<LogLine> trades, List<StaffRow> sanctions) {}

    /** A trade's item as the log has it: the log keeps no noted flag, so {@code noted} is null. */
    public record TradeItem(int id, long amount, Boolean noted) {}

    /**
     * A game log line: its kind ({@code global} for global chat), its characters with their accounts' names now, its
     * detail as the reader may see it (a trade's items taken out into the two lists), and the cursor that continues a
     * search after it.
     */
    public record LogLine(long atWs, int world, String kind, Long actor, String actorName, Long target, String targetName, String message,
            Map<String, Object> detail, List<TradeItem> actorItems, List<TradeItem> targetItems, String cursor) {}

    /** Where a log search's lines go, newest first; {@link #line} false stops the search. */
    @FunctionalInterface
    public interface LogSink {
        /** The search reached the UTC day starting at {@code dayWs}. */
        default void day(long dayWs) {}

        boolean line(LogLine line);
    }

    /**
     * How a log search ended: its lines and days, and the cursor that continues it (null when it reached its start);
     * {@code cancelled} when the sink stopped it, {@code timedOut} when a day's statement ran past the timeout.
     */
    public record LogResult(int lines, int days, String cursor, boolean cancelled, boolean timedOut) {}

    // ---- the reads ----

    /**
     * A player: the user whose handle is {@code user}, or the user of the account named {@code account}, with its logins
     * and its accounts and their characters.
     */
    public Player player(StaffActor a, String account, String user) {
        return read(a, "player", Capability.ACCOUNT, args("account", account, "by_handle", user), (c, v, audit) -> {
            long id;
            if (user != null) {
                id = userByHandle(c, user);
            } else {
                long acc = accountId(c, arg("account", account));
                audit.account(acc);
                try (PreparedStatement p = c.prepareStatement("SELECT user_id FROM accounts WHERE id = ?")) {
                    p.setLong(1, acc);
                    try (ResultSet rs = p.executeQuery()) {
                        rs.next();
                        id = rs.getLong(1);
                    }
                }
            }
            Users.User u = accounts.users().user(c, id);
            audit.user(id);
            Map<Long, String> creationIp = new HashMap<>();
            Map<Long, List<Former>> former = new HashMap<>();
            Map<Long, Object[]> where = new HashMap<>();
            try (PreparedStatement p = c.prepareStatement("SELECT a.id, a.creation_ip, ch.id, ch.x, ch.y, ch.last_ip FROM accounts a"
                    + " LEFT JOIN characters ch ON ch.account_id = a.id WHERE a.user_id = ?")) {
                p.setLong(1, id);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        creationIp.put(rs.getLong(1), rs.getString(2));
                        if (rs.getObject(3) != null) {
                            where.put(rs.getLong(3), new Object[] {rs.getInt(4), rs.getInt(5), rs.getString(6)});
                        }
                    }
                }
            }
            try (PreparedStatement p = c.prepareStatement("SELECT f.account_id, f.former_name, f.changed_ws, f.changed_by, f.reason"
                    + " FROM account_former_names f JOIN accounts a ON a.id = f.account_id WHERE a.user_id = ? ORDER BY f.account_id, f.ord")) {
                p.setLong(1, id);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        former.computeIfAbsent(rs.getLong(1), k -> new ArrayList<>())
                                .add(new Former(rs.getString(2), rs.getLong(3) * 1000, rs.getString(4), rs.getString(5)));
                    }
                }
            }
            boolean tiles = v.allows(Capability.CHARACTER);
            List<PlayerAccount> owned = new ArrayList<>();
            for (Users.OwnedAccount o : u.accounts()) {
                List<PlayerCharacter> characters = new ArrayList<>();
                for (Users.Character ch : o.characters()) {
                    Object[] w = where.get(ch.id());
                    Online online = ch.online() == null ? null : new Online(ch.online().world(), ch.online().worldName());
                    characters.add(new PlayerCharacter(ch.realm(), ch.totalLevel(), ch.combatLevel(), ch.questPoints(), online,
                            ch.lastSeenMs(), ch.lastWorld(), tiles && w != null ? (Integer) w[0] : null, tiles && w != null ? (Integer) w[1] : null,
                            w == null ? null : v.ip((String) w[2])));
                }
                owned.add(new PlayerAccount(o.name(), o.createdMs(), v.ip(creationIp.get(o.id())),
                        List.copyOf(former.getOrDefault(o.id(), List.of())), List.copyOf(characters)));
            }
            audit.rows(1).put("accounts", owned.size());
            return new Player(u.handle(), u.label(), u.rank(), u.groupName(), u.bannedUntil(), u.muteExpires(), u.globalMute(),
                    u.createdMs(), u.onlineLimit(), logins(c, v, id), List.copyOf(owned), u.test());
        });
    }

    /** The user's logins as {@code v}'s staff member may see them. */
    private static List<LoginView> logins(Connection c, StaffView v, long user) throws SQLException {
        boolean subjects = v.allows(Capability.USERS);
        List<LoginView> out = new ArrayList<>();
        for (Users.Login l : Users.logins(c, user)) {
            out.add(new LoginView(l.provider(), subjects ? l.subject() : null, l.username(), l.displayName(), l.linkedMs(), l.lastUsedMs()));
        }
        return List.copyOf(out);
    }

    /**
     * The staff rows about the user or any of its accounts, newest first: its sanctions, account changes and staff
     * commands; staff lookups ({@link #ACTION}, {@code user_lookup}) left out.
     */
    public Page<StaffRow> activity(StaffActor a, String handle, String sort, Boolean desc, String cursor, int limit) {
        int n = Math.clamp(limit, 1, MAX_PAGE);
        Map<String, Object> args = args("by_handle", handle, "sort", sort, "desc", desc, "cursor", cursor, "limit", n);
        return read(a, "player_activity", Capability.HISTORY, args, (c, v, audit) -> {
            Order.Sorted order = STAFF_ROWS.pick(sort, desc);
            long user = userByHandle(c, handle);
            audit.user(user);
            // The accounts bound as values, so each side of the OR is an index's and the planner sees how few rows match.
            List<Long> owned = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT id FROM accounts WHERE user_id = ?")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        owned.add(rs.getLong(1));
                    }
                }
            }
            Page<StaffRow> page = staffRows(c, v, "(s.user_id = ? OR s.account_id = ANY (?)) AND s.action NOT IN ('" + ACTION + "', 'user_lookup')",
                    List.of(user, c.createArrayOf("bigint", owned.toArray())), order, cursor, n);
            audit.rows(page.rows().size());
            return page;
        });
    }

    /**
     * The user's game sessions, every account's, newest first until another order is asked for ({@link
     * LoginHistoryReads#USER_SESSIONS}; by address for those who see addresses alone): the player page's tab.
     */
    public LoginHistoryReads.Page userSessions(StaffActor a, String handle, String sort, Boolean desc, String cursor, int limit) {
        return call(a, "player_sessions", args("by_handle", handle, "sort", sort, "desc", desc, "cursor", cursor, "limit", limit), (v, audit) -> {
            Order.Sorted order = LoginHistoryReads.USER_SESSIONS.pick(sort, desc, c -> v.ips() || !c.equals("ip"));
            long user = db.snapshot(c -> userByHandle(c, handle));
            audit.user(user);
            return page(audit, v, accounts.loginHistory().userSessions(user, order, cursor, limit, v.ips()));
        }, Capability.SESSIONS);
    }

    /**
     * The user whose handle is {@code handle}: looked up only inside a read, after its capability is tested, so that a
     * caller below it is answered alike whether or not the handle names a user.
     */
    private static long userByHandle(Connection c, String handle) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT id FROM users WHERE handle = ?")) {
            p.setString(1, arg("user", handle));
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no such user");
                }
                return rs.getLong(1);
            }
        }
    }

    /** An account's page. */
    public AccountView account(StaffActor a, String name) {
        return read(a, "account", Capability.ACCOUNT, args("name", name), (c, v, audit) -> {
            Accounts.Account x = accounts.lookup(c, arg("name", name));
            audit.account(x.id());
            List<CharacterView> characters = new ArrayList<>();
            for (Accounts.Character ch : x.characters()) {
                characters.add(new CharacterView(ch.realm(), ch.id(), ch.lastLogin(), v.ip(ch.lastIp())));
            }
            List<Online> online = x.sessions().stream().filter(Accounts.Session::live).map(o -> new Online(o.world(), o.worldName())).toList();
            audit.rows(1);
            return new AccountView(x.id(), x.username(), x.group(), x.groupName(), x.bannedUntil(), x.muteExpires(), x.globalMute(),
                    x.createdAt(), v.ip(x.creationIp()), online, characters, x.formerNames(), x.imports());
        });
    }

    /** The account's character in {@code realm} as its last save stored it. */
    public StoredCharacter character(StaffActor a, String name, String realm) {
        return read(a, "character", Capability.CHARACTER, args("name", name, "realm", realm), (c, v, audit) -> {
            try (PreparedStatement p = c.prepareStatement("SELECT a.id, a.username, r.name, ch.id, ch.x, ch.y, ch.fatigue, ch.quest_points,"
                    + " ch.combat_style, ch.inv_item, ch.inv_amount, ch.inv_noted, ch.inv_worn, ch.eq_slot, ch.eq_item, ch.eq_amount,"
                    + " ch.eq_noted, ch.skill_cur, ch.skill_max, ch.skill_xp, ch.quest_id, ch.quest_stage, ch.kill_npc, ch.kill_count,"
                    + " coalesce((extract(epoch FROM ch.saved_at) * 1000)::bigint, 0), ch.last_login_ws, ch.last_ip, b.item, b.amount, b.noted"
                    + " FROM accounts a JOIN characters ch ON ch.account_id = a.id JOIN realms r ON r.id = ch.realm"
                    + " LEFT JOIN character_banks b ON b.character_id = ch.id WHERE lower(a.username) = lower(?) AND r.name = ?")) {
                p.setString(1, arg("name", name));
                p.setString(2, arg("realm", realm));
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no character of " + name + " in " + realm);
                    }
                    audit.account(rs.getLong(1));
                    Integer[] invItem = ints(rs, 10);
                    Integer[] invAmount = ints(rs, 11);
                    Boolean[] invNoted = bools(rs, 12);
                    Boolean[] invWorn = bools(rs, 13);
                    List<Slot> inventory = new ArrayList<>();
                    for (int i = 0; i < invItem.length; i++) {
                        inventory.add(new Slot(invItem[i], invAmount[i], invNoted[i], invWorn[i]));
                    }
                    Integer[] eqSlot = ints(rs, 14);
                    Integer[] eqItem = ints(rs, 15);
                    Integer[] eqAmount = ints(rs, 16);
                    Boolean[] eqNoted = bools(rs, 17);
                    List<Equipped> equipment = new ArrayList<>();
                    for (int i = 0; i < eqSlot.length; i++) {
                        equipment.add(new Equipped(eqSlot[i], eqItem[i], eqAmount[i], eqNoted[i]));
                    }
                    Integer[] cur = ints(rs, 18);
                    Integer[] max = ints(rs, 19);
                    Long[] xp = longs(rs, 20);
                    List<Skill> skills = new ArrayList<>();
                    for (int i = 0; i < cur.length; i++) {
                        skills.add(Skill.stored(cur[i], max[i], xp[i]));
                    }
                    Integer[] qid = ints(rs, 21);
                    Integer[] qstage = ints(rs, 22);
                    List<Quest> quests = new ArrayList<>();
                    for (int i = 0; i < qid.length; i++) {
                        quests.add(new Quest(qid[i], qstage[i]));
                    }
                    Integer[] npc = ints(rs, 23);
                    Integer[] count = ints(rs, 24);
                    List<Kills> kills = new ArrayList<>();
                    for (int i = 0; i < npc.length; i++) {
                        kills.add(new Kills(npc[i], count[i]));
                    }
                    Integer[] bankItem = ints(rs, 28);
                    Integer[] bankAmount = ints(rs, 29);
                    Boolean[] bankNoted = bools(rs, 30);
                    List<Slot> bank = new ArrayList<>();
                    for (int i = 0; i < bankItem.length; i++) {
                        bank.add(new Slot(bankItem[i], bankAmount[i], bankNoted[i], null));
                    }
                    audit.rows(1);
                    return new StoredCharacter(rs.getString(2), rs.getString(3), rs.getInt(5), rs.getInt(6), rs.getInt(7),
                            rs.getInt(8), rs.getInt(9), inventory, equipment, bank, skills, quests, kills, rs.getLong(25), rs.getLong(26),
                            v.ip(rs.getString(27)));
                }
            }
        });
    }

    /**
     * A character's page, by its account's name and its realm: who it is ({@link CharacterIdentity}, for those who hold
     * {@link Capability#ACCOUNT}), and for those who hold {@link Capability#CHARACTER} what its last save stored
     * ({@link CharacterState}), else null.
     */
    public CharacterPage characterPage(StaffActor a, String name, String realm) {
        return read(a, "character_page", Capability.ACCOUNT, args("name", name, "realm", realm), (c, v, audit) -> {
            CharacterIdentity who;
            long character;
            try (PreparedStatement p = c.prepareStatement("SELECT a.id, a.username, r.name, ch.id, u.id, u.handle, u.label, u.rank,"
                    + " ch.iron_mode, ch.iron_restriction, ch.iron_hc_death, a.created_ws, a.creation_ip, ch.last_login_ws, ch.last_ip,"
                    + " w.number, w.name, l.logout_ms, l.world, ch.skill_max"
                    + " FROM accounts a JOIN characters ch ON ch.account_id = a.id JOIN realms r ON r.id = ch.realm"
                    + " LEFT JOIN users u ON u.id = a.user_id"
                    + " LEFT JOIN game_sessions s ON s.account_id = ch.account_id AND s.realm = ch.realm"
                    + " LEFT JOIN worlds w ON w.number = s.world AND w.realm = ch.realm AND w.up AND w.instance = s.instance"
                    + " AND w.heartbeat > now() - make_interval(secs => ?) AND ch.holder <> 0"
                    + " LEFT JOIN LATERAL (SELECT h.logout_ms, h.world FROM game_session_log h WHERE h.character_id = ch.id"
                    + " ORDER BY h.login_ms DESC LIMIT 1) l ON true"
                    + " WHERE lower(a.username) = lower(?) AND r.name = ?")) {
                p.setDouble(1, deployment.expiry().toMillis() / 1000.0);
                p.setString(2, arg("name", name));
                p.setString(3, arg("realm", realm));
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no character of " + name + " in " + realm);
                    }
                    audit.account(rs.getLong(1));
                    if (rs.getObject(5) != null) {
                        audit.user(rs.getLong(5));
                    }
                    character = rs.getLong(4);
                    int world = rs.getInt(16);
                    Online online = rs.wasNull() ? null : new Online(world, rs.getString(17));
                    Long logout = (Long) rs.getObject(18);
                    int last = rs.getInt(19);
                    Integer lastWorld = online != null ? Integer.valueOf(online.world()) : rs.wasNull() ? null : Integer.valueOf(last);
                    int[] max = Users.ints(rs.getArray(20));
                    int total = 0;
                    for (int m : max) {
                        total += m;
                    }
                    int rank = rs.getObject(8) == null ? StaffRules.USER : rs.getInt(8);
                    who = new CharacterIdentity(rs.getString(2), rs.getString(3), rs.getString(6), rs.getString(7), rank, group(rank),
                            (Integer) rs.getObject(9), (Integer) rs.getObject(10), (Integer) rs.getObject(11), rs.getLong(12) * 1000,
                            rs.getLong(14) * 1000, logout == null ? 0 : logout, online, lastWorld,
                            accounts.users().combatLevel(rs.getString(3), max), total, v.ip(rs.getString(13)), v.ip(rs.getString(15)));
                }
            }
            CharacterState state = v.allows(Capability.CHARACTER) ? state(c, character) : null;
            audit.rows(1);
            return new CharacterPage(who, state);
        });
    }

    /** What the character's last save stored. */
    private static CharacterState state(Connection c, long character) throws SQLException {
        Map<Integer, String> keyNames = new HashMap<>();
        CharacterState out;
        try (PreparedStatement p = c.prepareStatement("SELECT ch.x, ch.y, ch.fatigue, ch.quest_points, ch.combat_style, ch.inv_item,"
                + " ch.inv_amount, ch.inv_noted, ch.inv_worn, ch.eq_slot, ch.eq_item, ch.eq_amount, ch.eq_noted, ch.skill_cur, ch.skill_max,"
                + " ch.skill_xp, ch.quest_id, ch.quest_stage, ch.kill_npc, ch.kill_count, ch.pk_kills, ch.pk_deaths, ch.npc_kills,"
                + " ch.cache_key, ch.cache_type, ch.cache_value, coalesce((extract(epoch FROM ch.saved_at) * 1000)::bigint, 0),"
                + " a.block_chat, a.block_private, a.block_trade, a.block_duel, b.item, b.amount, b.noted, ch.hair_colour, ch.top_colour,"
                + " ch.trouser_colour, ch.skin_colour, ch.head_sprite, ch.body_sprite, ch.male"
                + " FROM characters ch JOIN accounts a ON a.id = ch.account_id LEFT JOIN character_banks b ON b.character_id = ch.id"
                + " WHERE ch.id = ?")) {
            p.setLong(1, character);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                Integer[] invItem = ints(rs, 6);
                Integer[] invAmount = ints(rs, 7);
                Boolean[] invNoted = bools(rs, 8);
                Boolean[] invWorn = bools(rs, 9);
                List<Slot> inventory = new ArrayList<>();
                for (int i = 0; i < invItem.length; i++) {
                    inventory.add(new Slot(invItem[i], invAmount[i], invNoted[i], invWorn[i]));
                }
                Integer[] eqSlot = ints(rs, 10);
                Integer[] eqItem = ints(rs, 11);
                Integer[] eqAmount = ints(rs, 12);
                Boolean[] eqNoted = bools(rs, 13);
                List<Equipped> equipment = new ArrayList<>();
                for (int i = 0; i < eqSlot.length; i++) {
                    equipment.add(new Equipped(eqSlot[i], eqItem[i], eqAmount[i], eqNoted[i]));
                }
                Integer[] cur = ints(rs, 14);
                Integer[] max = ints(rs, 15);
                Number[] xp = (Number[]) rs.getArray(16).getArray();
                List<Skill> skills = new ArrayList<>();
                for (int i = 0; i < cur.length; i++) {
                    skills.add(Skill.stored(cur[i], max[i], xp[i].longValue()));
                }
                Integer[] qid = ints(rs, 17);
                Integer[] qstage = ints(rs, 18);
                List<Quest> quests = new ArrayList<>();
                for (int i = 0; i < qid.length; i++) {
                    quests.add(new Quest(qid[i], qstage[i]));
                }
                Integer[] npc = ints(rs, 19);
                Integer[] count = ints(rs, 20);
                List<Kills> kills = new ArrayList<>();
                for (int i = 0; i < npc.length; i++) {
                    kills.add(new Kills(npc[i], count[i]));
                }
                Number[] keys = rs.getArray(24) == null ? new Number[0] : (Number[]) rs.getArray(24).getArray();
                Number[] types = rs.getArray(25) == null ? new Number[0] : (Number[]) rs.getArray(25).getArray();
                String[] values = rs.getArray(26) == null ? new String[0] : (String[]) rs.getArray(26).getArray();
                List<CacheEntry> cache = new ArrayList<>();
                for (int i = 0; i < keys.length; i++) {
                    keyNames.put(keys[i].intValue(), null);
                    cache.add(new CacheEntry(String.valueOf(keys[i].intValue()), CACHE_TYPES[Math.clamp(types[i].intValue(), 0, 3)], values[i]));
                }
                Integer[] bankItem = ints(rs, 32);
                Integer[] bankAmount = ints(rs, 33);
                Boolean[] bankNoted = bools(rs, 34);
                List<Slot> bank = new ArrayList<>();
                for (int i = 0; i < bankItem.length; i++) {
                    bank.add(new Slot(bankItem[i], bankAmount[i], bankNoted[i], null));
                }
                out = new CharacterState(rs.getInt(1), rs.getInt(2), rs.getInt(3), rs.getInt(4), rs.getInt(5), inventory, equipment, bank,
                        List.of(), skills, quests, kills, rs.getInt(21), rs.getInt(22), rs.getInt(23), cache,
                        new Privacy(rs.getInt(28), rs.getInt(29), rs.getInt(30), rs.getInt(31)), rs.getLong(27),
                        new CharacterRow.Appearance(rs.getInt(35), rs.getInt(36), rs.getInt(37), rs.getInt(38), rs.getInt(39), rs.getInt(40),
                                rs.getBoolean(41)));
            }
        }
        if (!keyNames.isEmpty()) {
            try (PreparedStatement p = c.prepareStatement("SELECT id, name FROM cache_keys WHERE id = ANY (?)")) {
                p.setArray(1, c.createArrayOf("smallint", keyNames.keySet().toArray()));
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        keyNames.put(rs.getInt(1), rs.getString(2));
                    }
                }
            }
        }
        List<CacheEntry> cache = new ArrayList<>();
        for (CacheEntry e : out.cache()) {
            String key = keyNames.get(Integer.parseInt(e.key()));
            cache.add(new CacheEntry(key == null ? "#" + e.key() : key, e.type(), e.value()));
        }
        cache.sort(java.util.Comparator.comparing(CacheEntry::key));
        List<Preset> presets = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT preset, inv_item, inv_amount, inv_noted, eq_slot, eq_item, eq_amount, eq_noted"
                + " FROM character_presets WHERE character_id = ? ORDER BY preset")) {
            p.setLong(1, character);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    Integer[] item = ints(rs, 2);
                    Integer[] amount = ints(rs, 3);
                    Boolean[] noted = bools(rs, 4);
                    List<Slot> inv = new ArrayList<>();
                    for (int i = 0; i < item.length; i++) {
                        inv.add(new Slot(item[i], amount[i], noted[i], null));
                    }
                    Integer[] slot = ints(rs, 5);
                    Integer[] eqItem = ints(rs, 6);
                    Integer[] eqAmount = ints(rs, 7);
                    Boolean[] eqNoted = bools(rs, 8);
                    List<Equipped> eq = new ArrayList<>();
                    for (int i = 0; i < slot.length; i++) {
                        eq.add(new Equipped(slot[i], eqItem[i], eqAmount[i], eqNoted[i]));
                    }
                    presets.add(new Preset(rs.getInt(1), inv, eq));
                }
            }
        }
        return new CharacterState(out.x(), out.y(), out.fatigue(), out.questPoints(), out.combatStyle(), out.inventory(), out.equipment(),
                out.bank(), presets, out.skills(), out.quests(), out.kills(), out.pkKills(), out.pkDeaths(), out.npcKills(), cache,
                out.privacy(), out.savedAtMs(), out.appearance());
    }

    /** A cache value's type by its stored number ({@code characters.cache_type}). */
    private static final String[] CACHE_TYPES = {"int", "string", "boolean", "long"};

    /**
     * The handovers' orders, over each side's rows ({@code x}): when (its first), which way, the other character's account,
     * the item (by id), the amount, the cause and the world; then the row's time and its pairing, item and giver.
     */
    public static final Order.Columns HANDOVERS = Order.Columns.of("when",
            List.of(Order.key("x.at", Order.Type.TIME), Order.key("x.pairing", Order.Type.LONG), Order.key("x.item_id", Order.Type.LONG),
                    Order.key("x.giver", Order.Type.LONG)),
            Order.column("when", true, Order.key("x.at", Order.Type.TIME)),
            Order.column("gave", true, Order.key("x.gave", Order.Type.BOOL)),
            Order.column("with", false, Order.orEmpty("lower(x.other)", Order.Type.TEXT)),
            Order.column("item", false, Order.key("x.item_id", Order.Type.LONG)),
            Order.column("amount", true, Order.key("x.amount", Order.Type.LONG)),
            Order.column("cause", false, Order.key("x.cause", Order.Type.TEXT)),
            Order.column("world", false, Order.key("x.world", Order.Type.LONG)));

    /**
     * The items the character handed to or took from another character ({@code handovers}), newest first until another
     * order is asked for: what, how many, which way, the other character by its account's name, why, where and when.
     */
    public Page<Handover> handovers(StaffActor a, String name, String realm, String sort, Boolean desc, String cursor, int limit) {
        int n = Math.clamp(limit, 1, MAX_PAGE);
        Map<String, Object> args = args("name", name, "realm", realm, "sort", sort, "desc", desc, "cursor", cursor, "limit", n);
        return read(a, "handovers", Capability.LOGS_PLAY, args, (c, v, audit) -> {
            Order.Sorted order = HANDOVERS.pick(sort, desc);
            long[] ids = characterOf(c, name, realm);
            audit.account(ids[0]);
            long character = ids[1];
            Object[] after = cursor == null ? null : order.open(cursor);
            String bound = (after == null ? "" : " WHERE " + order.after()) + order.orderBy() + " LIMIT ?";
            // Each side its own page in the order, the other character's name with it, so that its index serves it; the
            // two then merged into the page.
            String side = "SELECT * FROM (SELECT h.at, h.world, h.pairing, h.giver, h.taker, h.item_id, h.noted, h.amount, h.cause,"
                    + " %s AS gave, oa.username AS other FROM handovers h LEFT JOIN characters oc ON oc.id = h.%s"
                    + " LEFT JOIN accounts oa ON oa.id = oc.account_id WHERE h.%s = ?) x" + bound;
            List<Handover> out = new ArrayList<>();
            String next = null;
            try (PreparedStatement p = c.prepareStatement("SELECT x.at, x.world, x.item_id, x.noted, x.amount, x.cause, x.gave, x.other"
                    + order.select() + " FROM ((" + side.formatted("true", "taker", "giver") + ") UNION ALL ("
                    + side.formatted("false", "giver", "taker") + ")) x" + bound)) {
                int k = 1;
                for (int s = 0; s < 3; s++) {
                    if (s < 2) {
                        p.setLong(k++, character);
                    }
                    if (after != null) {
                        k = order.bind(p, k, after);
                    }
                    p.setInt(k++, n + 1);
                }
                Object[] last = null;
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        if (out.size() == n) {
                            next = order.cursor(last);
                            break;
                        }
                        last = order.read(rs, 9);
                        out.add(new Handover(rs.getTimestamp(1).getTime(), rs.getInt(2), rs.getBoolean(7), rs.getString(8), rs.getInt(3),
                                rs.getBoolean(4), rs.getLong(5), rs.getString(6)));
                    }
                }
            }
            audit.rows(out.size());
            return new Page<>(List.copyOf(out), next);
        });
    }

    /**
     * The character's game sessions, newest first: when, where and how long, how they ended and with what client; the
     * address for those who see addresses.
     */
    public LoginHistoryReads.Page characterSessions(StaffActor a, String name, String realm, String sort, Boolean desc, String cursor,
            int limit) {
        int n = Math.clamp(limit, 1, LoginHistoryReads.MAX_LIMIT);
        return call(a, "character_sessions", args("name", name, "realm", realm, "sort", sort, "desc", desc, "cursor", cursor, "limit", n),
                (v, audit) -> {
                    Order.Sorted order = LoginHistoryReads.USER_SESSIONS.pick(sort, desc, c -> v.ips() || !c.equals("ip"));
                    long[] ids = db.snapshot(c -> characterOf(c, name, realm));
                    audit.account(ids[0]);
                    return page(audit, v, accounts.loginHistory().characterSessions(ids[1], order, cursor, n, v.ips()));
                }, Capability.SESSIONS);
    }

    /**
     * The game log's lines the character is party to, newest first, of the kinds asked (all the reader may see when none
     * are), from its making or the oldest day a search may reach, a page at a time.
     */
    public Page<LogLine> characterLog(StaffActor a, String name, String realm, Set<String> kinds, String cursor, int limit, long nowWs) {
        long[] made = db.snapshot(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT a.created_ws FROM accounts a JOIN characters ch ON ch.account_id = a.id"
                    + " JOIN realms r ON r.id = ch.realm WHERE lower(a.username) = lower(?) AND r.name = ?")) {
                p.setString(1, arg("name", name));
                p.setString(2, arg("realm", realm));
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next() ? new long[] {rs.getLong(1)} : null;
                }
            }
        });
        if (made == null) {
            // As a search for no such account answers: refused, with its staff row.
            logs(a, new LogQuery(nowWs - DAY, nowWs + 1, null, null, name, kinds, Set.of(), realm, null, null, 1), l -> false);
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no character of " + name + " in " + realm);
        }
        long from = Math.max(made[0] - DAY, nowWs + 1 - LogQuery.MAX_DAYS * DAY);
        List<LogLine> lines = new ArrayList<>();
        int n = Math.clamp(limit, 1, MAX_PAGE);
        LogResult r = logs(a, new LogQuery(Math.min(from, nowWs), nowWs + 1, null, null, name, kinds, Set.of(), realm, null, cursor, n),
                lines::add);
        return new Page<>(List.copyOf(lines), lines.size() < n ? r.timedOut() ? r.cursor() : null : r.cursor());
    }

    /**
     * The world the character is online on, for a page that follows it there as it plays (the world's feed then shows what
     * it holds); null while it is online nowhere.
     */
    public Online characterOnline(StaffActor a, String name, String realm) {
        return read(a, "character_live", Capability.CHARACTER, args("name", name, "realm", realm), (c, v, audit) -> {
            long[] ids = characterOf(c, name, realm);
            audit.account(ids[0]);
            try (PreparedStatement p = c.prepareStatement("SELECT w.number, w.name FROM characters ch JOIN game_sessions s"
                    + " ON s.account_id = ch.account_id AND s.realm = ch.realm"
                    + " JOIN worlds w ON w.number = s.world AND w.realm = ch.realm AND w.up AND w.instance = s.instance"
                    + " AND w.heartbeat > now() - make_interval(secs => ?) WHERE ch.id = ? AND ch.holder <> 0")) {
                p.setDouble(1, deployment.expiry().toMillis() / 1000.0);
                p.setLong(2, ids[1]);
                try (ResultSet rs = p.executeQuery()) {
                    Online online = rs.next() ? new Online(rs.getInt(1), rs.getString(2)) : null;
                    audit.rows(online == null ? 0 : 1);
                    return online;
                }
            }
        });
    }

    /** The account's id and its character's in {@code realm}; refused when there is none. */
    private static long[] characterOf(Connection c, String name, String realm) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT a.id, ch.id FROM accounts a JOIN characters ch ON ch.account_id = a.id"
                + " JOIN realms r ON r.id = ch.realm WHERE lower(a.username) = lower(?) AND r.name = ?")) {
            p.setString(1, arg("name", name));
            p.setString(2, arg("realm", realm));
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no character of " + name + " in " + realm);
                }
                return new long[] {rs.getLong(1), rs.getLong(2)};
            }
        }
    }

    /** The account's staff rows but staff reads, newest first until another order is asked for: its sanctions and account changes. */
    public Page<StaffRow> history(StaffActor a, String name, String sort, Boolean desc, String cursor, int limit) {
        int n = Math.clamp(limit, 1, MAX_PAGE);
        return read(a, "history", Capability.HISTORY, args("name", name, "sort", sort, "desc", desc, "cursor", cursor, "limit", n),
                (c, v, audit) -> {
            Order.Sorted order = STAFF_ROWS.pick(sort, desc);
            long account = accountId(c, arg("name", name));
            audit.account(account);
            Page<StaffRow> page = staffRows(c, v, "s.account_id = ? AND s.action <> '" + ACTION + "'", List.of(account), order, cursor, n);
            audit.rows(page.rows().size());
            return page;
        });
    }

    /**
     * The staff audit: staff rows, newest first, by issuer, account, actions (a row of any of them; when none, every action
     * but the {@link #ROUTINE} ones, which {@code routine} adds) and time (epoch ms, {@code toMs} not included), each
     * optional. Below {@link Capability#AUDIT_ALL} a staff member sees their own rows alone, and naming another issuer is
     * refused.
     */
    public Page<StaffRow> actions(StaffActor a, String issuer, String account, List<String> actions, boolean routine, Long fromMs,
            Long toMs, String sort, Boolean desc, String cursor, int limit) {
        int n = Math.clamp(limit, 1, MAX_PAGE);
        List<String> named = actions == null ? List.of() : actions.stream().filter(x -> x != null && !x.isBlank()).map(String::strip)
                .distinct().toList();
        if (named.size() > MAX_ACTIONS) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "at most " + MAX_ACTIONS + " actions");
        }
        Map<String, Object> args = args("issuer", issuer, "account", account, "action", named.isEmpty() ? null : named, "routine",
                routine ? Boolean.TRUE : null, "from_ms", fromMs,
                "to_ms", toMs, "sort", sort, "desc", desc, "cursor", cursor, "limit", n);
        return read(a, "actions", Capability.AUDIT_OWN, args, (c, v, audit) -> {
            List<String> where = new ArrayList<>();
            List<Object> binds = new ArrayList<>();
            Long issuerUser;
            if (v.allows(Capability.AUDIT_ALL)) {
                issuerUser = issuer == null ? null : userOf(c, accountId(c, issuer));
            } else {
                if (issuer != null && !issuer.strip().equalsIgnoreCase(a.name())) {
                    v.require(Capability.AUDIT_ALL);
                }
                issuerUser = null;
                where.add("s.issuer_user_id = ?");
                binds.add(a.userId());
            }
            if (issuerUser != null) {
                where.add("s.issuer_user_id = ?");
                binds.add(issuerUser);
            }
            if (account != null) {
                long id = accountId(c, account);
                audit.account(id);
                where.add("s.account_id = ?");
                binds.add(id);
            }
            if (!named.isEmpty()) {
                where.add("s.action = ANY (?)");
                binds.add(c.createArrayOf("text", named.toArray()));
            } else if (!routine) {
                where.add("s.action <> ALL (?)");
                binds.add(c.createArrayOf("text", ROUTINE.toArray()));
            }
            if (fromMs != null) {
                where.add("s.at >= to_timestamp(?::bigint / 1000.0)");
                binds.add(fromMs);
            }
            if (toMs != null) {
                where.add("s.at < to_timestamp(?::bigint / 1000.0)");
                binds.add(toMs);
            }
            Page<StaffRow> page = staffRows(c, v, where.isEmpty() ? "true" : String.join(" AND ", where), binds, STAFF_ROWS.pick(sort, desc),
                    cursor, n);
            audit.rows(page.rows().size());
            return page;
        });
    }

    /**
     * The actions the audit holds, each once, in order: what its action filter offers. Below {@link Capability#AUDIT_ALL}
     * those of the caller's own rows alone.
     */
    public List<String> actionKinds(StaffActor a) {
        return read(a, "action_kinds", Capability.AUDIT_OWN, args(), (c, v, audit) -> {
            boolean all = v.allows(Capability.AUDIT_ALL);
            // Every action once from staff_actions_action (action, id): each step the next action past the last.
            String sql = all
                    ? "WITH RECURSIVE k(action) AS ((SELECT action FROM staff_actions ORDER BY action LIMIT 1) UNION ALL"
                            + " SELECT (SELECT s.action FROM staff_actions s WHERE s.action > k.action ORDER BY s.action LIMIT 1)"
                            + " FROM k WHERE k.action IS NOT NULL) SELECT action FROM k WHERE action IS NOT NULL"
                    : "SELECT DISTINCT action FROM staff_actions WHERE issuer_user_id = ? ORDER BY action";
            List<String> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement(sql)) {
                if (!all) {
                    p.setLong(1, a.userId());
                }
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(rs.getString(1));
                    }
                }
            }
            audit.rows(out.size());
            return out;
        });
    }

    /**
     * Every character of {@code realm}, newest made first; where {@code name} is given, those of the accounts whose name
     * or a former name starts with it, and for those who see addresses, of those made from it or with a character last
     * logged in from it, where it is an address; where {@code onlineNow}, those online now alone. Addresses for those who
     * see addresses alone.
     */
    public Page<ListedCharacter> characters(StaffActor a, String realm, String name, boolean onlineNow, String sort, Boolean desc, String cursor,
            int limit) {
        int n = Math.clamp(limit, 1, MAX_PAGE);
        Map<String, Object> args = args("realm", realm, "q", name, "online", onlineNow ? Boolean.TRUE : null, "sort", sort, "desc", desc, "cursor",
                cursor, "limit", n);
        return read(a, "characters", Capability.SEARCH, args, (c, v, audit) -> {
            String r = arg("realm", realm);
            short id;
            try (PreparedStatement p = c.prepareStatement("SELECT id FROM realms WHERE name = ?")) {
                p.setString(1, r);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no realm is named " + r);
                    }
                    id = rs.getShort(1);
                }
            }
            String starts = starts(name);
            // The address as the worlds write it, so any form of it finds the rows that hold it.
            String ip = starts != null && v.ips() ? fastrsc.server.net.ClientAddresses.canonical(name.strip()) : null;
            List<Long> matched = starts == null ? null : matchedAccounts(c, starts, ip);
            Match match = matched == null ? Match.ALL : matched.size() <= FEW_ACCOUNTS ? Match.FEW : Match.MANY;
            Order.Sorted order = characterColumns(accounts.rules(r).combatMask()).pick(sort, desc, col -> v.ips() || !col.equals("ip"));
            Object[] after = cursor == null ? null : order.open(cursor);
            List<ListedCharacter> rows = new ArrayList<>();
            Object[] last = null;
            boolean more = false;
            try (PreparedStatement p = c.prepareStatement(characterPage(match, ip != null, onlineNow, order, after != null))) {
                int k = 1;
                if (match != Match.ALL) {
                    p.setString(k++, starts);
                    p.setString(k++, starts);
                }
                if (match == Match.FEW) {
                    p.setArray(k++, c.createArrayOf("bigint", matched.toArray()));
                }
                p.setDouble(k++, deployment.expiry().toMillis() / 1000.0);
                p.setShort(k++, id);
                if (match == Match.MANY) {
                    p.setString(k++, starts);
                    p.setString(k++, starts);
                    if (ip != null) {
                        p.setString(k++, ip);
                        p.setString(k++, ip);
                    }
                }
                if (after != null) {
                    k = order.bind(p, k, after);
                }
                p.setInt(k, n + 1);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        if (rows.size() == n) {
                            more = true;
                            break;
                        }
                        last = order.read(rs, 14);
                        int world = rs.getInt(10);
                        Online online = rs.wasNull() ? null : new Online(world, rs.getString(11));
                        int lastWorld = rs.getInt(13);
                        rows.add(new ListedCharacter(rs.getString(3), rs.getString(4), rs.getString(5), rs.getInt(6), group(rs.getInt(6)),
                                accounts.users().combatLevel(r, Users.ints(rs.getArray(7))), rs.getLong(2) * 1000, rs.getLong(8) * 1000,
                                online, rs.wasNull() ? null : lastWorld, v.ip(rs.getString(9)), rs.getString(12)));
                    }
                }
            }
            audit.rows(rows.size());
            return new Page<>(List.copyOf(rows), more ? order.cursor(last) : null);
        });
    }

    /** Up to this many accounts matched, a page of their characters is taken by account; past it, by walking the realm's. */
    static final int FEW_ACCOUNTS = 1_000;

    /** How a page of {@link #characters} finds its rows: every character, those of a few accounts, or of many. */
    enum Match {
        ALL,
        FEW,
        MANY
    }

    /**
     * The accounts a filter matches, by the name's pattern {@code starts} and, where given, the address {@code ip}; at most
     * {@link #FEW_ACCOUNTS} and one more, the one more saying there are many.
     */
    private static List<Long> matchedAccounts(Connection c, String starts, String ip) throws SQLException {
        List<Long> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT id FROM accounts WHERE lower(username) LIKE ? ESCAPE '\\'"
                + " UNION SELECT account_id FROM account_former_names WHERE lower(former_name) LIKE ? ESCAPE '\\'"
                + (ip == null ? "" : " UNION SELECT id FROM accounts WHERE creation_ip = ? UNION SELECT account_id FROM characters WHERE last_ip = ?")
                + " LIMIT ?")) {
            int k = 1;
            p.setString(k++, starts);
            p.setString(k++, starts);
            if (ip != null) {
                p.setString(k++, ip);
                p.setString(k++, ip);
            }
            p.setInt(k, FEW_ACCOUNTS + 1);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.add(rs.getLong(1));
                }
            }
        }
        return out;
    }

    /**
     * The orders of a realm's characters under its combat level {@code mask}: by when the account was made, newest first,
     * until another is asked for; by world, those online by the world they are on, then those offline by the world of
     * their last session, then those never online, each by name; by address (for those who see addresses alone) as {@code
     * inet} orders them, one that is not an address empty. A character was made with its account, so the account's id
     * is the tiebreak.
     */
    static Order.Columns characterColumns(int mask) {
        return Order.Columns.of("created", List.of(Order.key("a.id", Order.Type.LONG)),
                Order.column("account", false, Order.key("lower(a.username)", Order.Type.TEXT)),
                Order.column("user", false, Order.key("lower(u.label)", Order.Type.TEXT)),
                Order.column("rank", false, Order.key("u.rank", Order.Type.LONG)),
                Order.column("combat", true, Order.key(Users.combatLevelSql("ch.skill_max", mask), Order.Type.LONG)),
                Order.column("created", true, Order.key("a.created_ws", Order.Type.LONG)),
                Order.column("login", true, Order.key("ch.last_login_ws", Order.Type.LONG)),
                Order.column("world", false,
                        Order.key("CASE WHEN w.number IS NOT NULL THEN 0 WHEN lw.world IS NOT NULL THEN 1 ELSE 2 END", Order.Type.LONG),
                        Order.key("coalesce(w.number, lw.world, 0)", Order.Type.LONG), Order.key("lower(a.username)", Order.Type.TEXT)),
                Order.column("ip", false, Order.orEmpty("CASE WHEN pg_input_is_valid(ch.last_ip, 'inet') THEN ch.last_ip::inet END",
                        Order.Type.INET)));
    }

    /**
     * The statement of a page of {@link #characters} in {@code order}: its binds, in order, the name's pattern twice
     * unless {@link Match#ALL} (the former name shown), the accounts matched where {@link Match#FEW}, the session expiry's
     * seconds, the realm, the name's pattern twice and the address twice where {@code byIp} where {@link Match#MANY}, the
     * cursor's values where {@code after}, and the rows wanted. A few accounts' characters are taken by {@code characters
     * (account_id, realm)} and sorted. Every character's, or many accounts', by when the account was made are walked from
     * the end of {@code accounts_created}, each account's character in the realm found by {@code characters (account_id,
     * realm)}, stopping at the page's last; in another order, all are read and sorted. The planner cannot tell how many
     * accounts a filter matches, so the count picks the statement. A character is online where its account's session is
     * held by a live world of its realm, as {@link Users} counts it; its last session's world is {@code
     * character_last_world}'s. Where {@code online}, the same joins are inner, so the rows are those the row's world
     * says are online, found from the realm's live worlds by {@code game_sessions_held} and sorted.
     */
    static String characterPage(Match match, boolean byIp, boolean online, Order.Sorted order, boolean after) {
        String join = online ? " JOIN" : " LEFT JOIN";
        return "SELECT a.id, a.created_ws, a.username, u.handle, u.label, u.rank, ch.skill_max, ch.last_login_ws, ch.last_ip, w.number,"
                + " w.name, " + (match == Match.ALL ? "NULL" : "CASE WHEN lower(a.username) LIKE ? ESCAPE '\\' THEN NULL ELSE"
                        + " (SELECT f.former_name FROM account_former_names f WHERE f.account_id = a.id AND lower(f.former_name) LIKE ?"
                        + " ESCAPE '\\' ORDER BY f.ord DESC LIMIT 1) END")
                + ", lw.world" + order.select()
                + (match == Match.FEW ? " FROM unnest(?::bigint[]) m(id) JOIN characters ch ON ch.account_id = m.id" : " FROM characters ch")
                + " JOIN accounts a ON a.id = ch.account_id JOIN users u ON u.id = a.user_id"
                + join + " game_sessions s ON s.account_id = ch.account_id AND s.realm = ch.realm" + (online ? " AND s.world IS NOT NULL" : "")
                + join + " worlds w ON w.number = s.world AND w.realm = ch.realm AND w.up AND w.instance = s.instance"
                + " AND w.heartbeat > now() - make_interval(secs => ?) AND ch.holder <> 0"
                + " LEFT JOIN character_last_world lw ON lw.character_id = ch.id"
                + " WHERE ch.realm = ?"
                + (match == Match.MANY ? " AND (lower(a.username) LIKE ? ESCAPE '\\'"
                        + " OR a.id IN (SELECT account_id FROM account_former_names WHERE lower(former_name) LIKE ? ESCAPE '\\')"
                        + (byIp ? " OR a.creation_ip = ? OR a.id IN (SELECT account_id FROM characters WHERE last_ip = ?)" : "") + ")" : "")
                + (after ? " AND " + order.after() : "")
                + order.orderBy() + " LIMIT ?";
    }

    /**
     * Every provider login of every user and every test login, newest linked (a test login: made) first, those whose
     * username or display name, or whose user's label, starts with {@code name} where one is given; no provider's
     * subject. A test login's row is keyed by its user's id negated, so the logins' keys stay its order's tiebreak.
     */
    public Page<ListedLogin> userLogins(StaffActor a, String name, String sort, Boolean desc, String cursor, int limit) {
        int n = Math.clamp(limit, 1, MAX_PAGE);
        Map<String, Object> args = args("q", name, "sort", sort, "desc", desc, "cursor", cursor, "limit", n);
        return read(a, "user_logins", Capability.SEARCH, args, (c, v, audit) -> {
            String starts = starts(name);
            Order.Sorted order = LOGINS.pick(sort, desc);
            Object[] after = cursor == null ? null : order.open(cursor);
            List<ListedLogin> rows = new ArrayList<>();
            Object[] last = null;
            boolean more = false;
            try (PreparedStatement p = c.prepareStatement("SELECT l.id, l.linked_ms, l.provider, l.username, l.display_name, l.last_used_ms,"
                    + " u.handle, u.label, u.test" + order.select() + " FROM (SELECT id, user_id, provider, username, display_name,"
                    + " linked_ms, last_used_ms FROM user_logins UNION ALL SELECT -id, id, '', '', '', created_ms, 0 FROM users WHERE test) l"
                    + " JOIN users u ON u.id = l.user_id WHERE true"
                    + (starts == null ? "" : " AND (lower(l.username) LIKE ? ESCAPE '\\' OR lower(l.display_name) LIKE ? ESCAPE '\\'"
                            + " OR lower(u.label) LIKE ? ESCAPE '\\')")
                    + (after == null ? "" : " AND " + order.after())
                    + order.orderBy() + " LIMIT ?")) {
                int k = 1;
                if (starts != null) {
                    p.setString(k++, starts);
                    p.setString(k++, starts);
                    p.setString(k++, starts);
                }
                if (after != null) {
                    k = order.bind(p, k, after);
                }
                p.setInt(k, n + 1);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        if (rows.size() == n) {
                            more = true;
                            break;
                        }
                        last = order.read(rs, 10);
                        rows.add(new ListedLogin(rs.getString(3), rs.getString(4), rs.getString(5), rs.getString(7), rs.getString(8), rs.getLong(2),
                                rs.getLong(6), rs.getBoolean(9)));
                    }
                }
            }
            audit.rows(rows.size());
            return new Page<>(List.copyOf(rows), more ? order.cursor(last) : null);
        });
    }

    /**
     * The orders of the logins' list: by when each was linked, newest first, until another is asked for; by its name as
     * the page shows it, the display name or else the username.
     */
    public static final Order.Columns LOGINS = Order.Columns.of("created", List.of(Order.key("l.id", Order.Type.LONG)),
            Order.column("provider", false, Order.key("l.provider", Order.Type.TEXT)),
            Order.column("login", false, Order.orEmpty("nullif(lower(coalesce(nullif(l.display_name, ''), l.username)), '')", Order.Type.TEXT)),
            Order.column("user", false, Order.key("lower(u.label)", Order.Type.TEXT)),
            Order.column("created", true, Order.key("l.linked_ms", Order.Type.LONG)),
            Order.column("used", true, Order.key("l.last_used_ms", Order.Type.LONG)));

    /** The abuse reports, newest first. Every report is open: claiming and closing them is not built. */
    public Page<Report> reports(StaffActor a, String cursor, int limit) {
        int n = Math.clamp(limit, 1, MAX_PAGE);
        return read(a, "reports", Capability.REPORTS, args("cursor", cursor, "limit", n), (c, v, audit) -> {
            long[] after = cursor == null ? null : cursor(cursor, 2);
            List<Report> rows = reportRows(c, after == null ? "true" : "(r.at_ws, r.id) < (?, ?)", after, n + 1);
            String next = null;
            if (rows.size() > n) {
                rows = rows.subList(0, n);
                Report last = rows.getLast();
                next = last.atWs() + ":" + last.id();
            }
            audit.rows(rows.size());
            return new Page<>(List.copyOf(rows), next);
        });
    }

    /** One report with its evidence, each line of it as the reader may see it. */
    public ReportView report(StaffActor a, long id) {
        return call(a, "report", args("id", id), (v, audit) -> {
            List<Report> found = db.snapshot(c -> reportRows(c, "r.id = ?", new long[] {id}, 1));
            if (found.isEmpty()) {
                throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no report " + id);
            }
            Report r = found.getFirst();
            List<Long> both = new ArrayList<>();
            if (r.reporter() != null) {
                both.add(r.reporter());
            }
            if (r.reported() != null) {
                both.add(r.reported());
            }
            List<LogLine> lines = new ArrayList<>();
            List<LogLine> trades = new ArrayList<>();
            if (!both.isEmpty()) {
                Search s = new Search(r.atWs() - EVIDENCE_WS, r.atWs() + EVIDENCE_WS + 1, null, null, both, Set.of(), Set.of(), null, null);
                run(s, v, EVIDENCE_LINES, line -> lines.add(line) || true, null);
                if (both.size() == 2 && v.line("trade", null)) {
                    Search t = new Search(r.atWs() - EVIDENCE_TRADES_WS, r.atWs() + EVIDENCE_WS + 1, List.of(r.reporter()), List.of(r.reported()),
                            null, Set.of("trade"), Set.of(), null, null);
                    Search u = new Search(t.fromWs, t.toWs, List.of(r.reported()), List.of(r.reporter()), null, Set.of("trade"), Set.of(), null,
                            null);
                    run(t, v, EVIDENCE_LINES, line -> trades.add(line) || true, null);
                    run(u, v, EVIDENCE_LINES, line -> trades.add(line) || true, null);
                    trades.sort(java.util.Comparator.comparingLong(LogLine::atWs).reversed());
                }
            }
            List<StaffRow> sanctions = r.reported() == null ? List.of() : db.snapshot(c -> {
                Long account = characterAccount(c, r.reported());
                if (account == null) {
                    return List.<StaffRow>of();
                }
                audit.account(account);
                return v.allows(Capability.HISTORY)
                        ? staffRows(c, v, "s.account_id = ? AND s.action <> '" + ACTION + "'", List.of(account), STAFF_ROWS.pick(null, null), null,
                                MAX_PAGE).rows()
                        : List.<StaffRow>of();
            });
            audit.rows(1).put("lines", lines.size()).put("trades", trades.size());
            return new ReportView(r, List.copyOf(lines), List.copyOf(trades), sanctions);
        }, Capability.REPORTS);
    }

    /** The chat filter's lists (V10__filter_words.sql, {@link FilterWords}), each in its order. */
    public FilterWords.Lists filterWords(StaffActor a) {
        return read(a, "filter_words", Capability.MANAGE_FILTER, args(), (c, v, audit) -> {
            FilterWords.Lists l = new FilterWords.Lists(fastrsc.backbone.store.WordLists.words(c, fastrsc.server.player.WordFilter.Kind.BAD),
                    fastrsc.backbone.store.WordLists.words(c, fastrsc.server.player.WordFilter.Kind.GOOD),
                    fastrsc.backbone.store.WordLists.words(c, fastrsc.server.player.WordFilter.Kind.ALERT));
            audit.rows(l.bad().size() + l.good().size() + l.alert().size());
            return l;
        });
    }

    /** The IP bans and IP mutes held at wall time {@code now} ({@link IpBans}). */
    public IpBans.Lists ipSanctions(StaffActor a, long now) {
        return read(a, "ip_sanctions", Capability.IP_SANCTIONS, args(), (c, v, audit) -> {
            // Hosts are addresses: to those who may not see them, each held with its end alone, as a host found by an
            // account's name is hidden from them in the answer that set it (IpBans.set).
            List<IpBans.Held> bans = new ArrayList<>();
            fastrsc.backbone.store.IpSanctions.holding(c, false, now).forEach((h, u) -> bans.add(new IpBans.Held(v.ips() ? h : null, u)));
            List<IpBans.Held> mutes = new ArrayList<>();
            fastrsc.backbone.store.IpSanctions.holding(c, true, now).forEach((h, u) -> mutes.add(new IpBans.Held(v.ips() ? h : null, u)));
            audit.rows(bans.size() + mutes.size());
            return new IpBans.Lists(bans, mutes);
        });
    }

    // ---- the login history (V6__login_history.sql, LoginHistoryReads) ----

    /** An account's game sessions, newest first: the player page's tab. */
    public LoginHistoryReads.Page sessions(StaffActor a, String name, String before, int limit) {
        return logins(a, new LoginHistoryReads.Filter(null, arg("name", name), null, null, null, null, null), before, limit);
    }

    /**
     * Game sessions by character, account or address, and by world and time (wall ms, {@code to} not included), newest
     * first; by address for those who see addresses alone.
     */
    public LoginHistoryReads.Page logins(StaffActor a, LoginHistoryReads.Filter f, String before, int limit) {
        Map<String, Object> args = args("character", f.character(), "account", f.account(), "ip", range(f.ip()), "world", f.world(),
                "from_ms", f.from(), "to_ms", f.to(), "cursor", before, "limit", limit);
        return call(a, "logins", args, (v, audit) -> {
            account(audit, f.account());
            character(audit, f.character());
            return page(audit, v, accounts.loginHistory().sessions(f, before, limit, v.ips()));
        }, f.ip() == null ? new Capability[] {Capability.SESSIONS} : new Capability[] {Capability.SESSIONS, Capability.SEE_PRIVATE});
    }

    /** Who was online at {@code atMs}, on one world or every world. */
    public LoginHistoryReads.Page online(StaffActor a, long atMs, Integer world, String before, int limit) {
        return call(a, "logins_online", args("at_ms", atMs, "world", world, "cursor", before, "limit", limit),
                (v, audit) -> page(audit, v, accounts.loginHistory().online(atMs, world, before, limit, v.ips())), Capability.SESSIONS);
    }

    /** The refused logins, by the name typed or the address, newest first; by address for those who see addresses alone. */
    public LoginHistoryReads.Page loginRefusals(StaffActor a, String name, LoginHistoryReads.Range ip, Long fromMs, Long toMs, String before,
            int limit) {
        Map<String, Object> args = args("name", name, "ip", range(ip), "from_ms", fromMs, "to_ms", toMs, "cursor", before, "limit", limit);
        return call(a, "login_refusals", args, (v, audit) -> page(audit, v, accounts.loginHistory().refusals(name, ip, fromMs, toMs, before,
                limit, v.ips())), ip == null ? new Capability[] {Capability.SESSIONS} : new Capability[] {Capability.SESSIONS, Capability.SEE_PRIVATE});
    }

    /** The addresses an account logged in from, for those who see addresses alone. */
    public List<Map<String, Object>> addressesOf(StaffActor a, String account, Long fromMs, Long toMs, int limit) {
        return call(a, "login_addresses", args("account", account, "from_ms", fromMs, "to_ms", toMs, "limit", limit), (v, audit) -> {
            account(audit, account);
            return items(audit, v, accounts.loginHistory().addressesOf(account, fromMs, toMs, limit));
        }, Capability.SESSIONS, Capability.SEE_PRIVATE);
    }

    /** The accounts that logged in from an address or a range, for those who see addresses alone. */
    public List<Map<String, Object>> accountsOn(StaffActor a, LoginHistoryReads.Range ip, Long fromMs, Long toMs, int limit) {
        return call(a, "login_accounts", args("ip", range(ip), "from_ms", fromMs, "to_ms", toMs, "limit", limit),
                (v, audit) -> items(audit, v, accounts.loginHistory().accountsOn(ip, fromMs, toMs, limit)), Capability.SESSIONS, Capability.SEE_PRIVATE);
    }

    /**
     * Refuses ({@link Accounts.Refusal#FORBIDDEN}) unless {@code a} holds {@code c}, recorded as a read: for a route that
     * must refuse a request before it reads it.
     */
    public void require(StaffActor a, Capability c) {
        call(a, "check", args("capability", c.key()), (v, audit) -> null, c);
    }

    private static String range(LoginHistoryReads.Range r) {
        return r == null ? null : r.lo().equals(r.hi()) ? r.lo() : r.lo() + "-" + r.hi();
    }

    private void account(Audit audit, String name) {
        if (name != null) {
            Long id = db.snapshot(c -> accountIdOrNull(c, name));
            if (id != null) {
                audit.account(id);
            }
        }
    }

    private void character(Audit audit, Long character) {
        if (character != null) {
            Long id = db.snapshot(c -> characterAccount(c, character));
            if (id != null) {
                audit.account(id);
            }
        }
    }

    /** A login history page as the reader may see it: every item through {@link StaffView#detail} again. */
    private static LoginHistoryReads.Page page(Audit audit, StaffView v, LoginHistoryReads.Page p) {
        return new LoginHistoryReads.Page(items(audit, v, p.items()), p.next());
    }

    private static List<Map<String, Object>> items(Audit audit, StaffView v, List<Map<String, Object>> items) {
        List<Map<String, Object>> out = new ArrayList<>(items.size());
        for (Map<String, Object> i : items) {
            out.add(v.detail(i));
        }
        audit.rows(out.size());
        return out;
    }

    /**
     * The game log's lines {@code q} asks for, into {@code sink}, newest first, a UTC day at a time from the newest, the
     * sink told of each day before its lines; it ends at the query's limit, at its start, when the sink stops it, or when
     * a day runs past the timeout. Each line is one of the kinds the reader may see; naming only kinds they may not is
     * refused.
     */
    public LogResult logs(StaffActor a, LogQuery q, LogSink sink) {
        Audit audit = new Audit("logs", q.args());
        StaffView v;
        Search s;
        try {
            v = view(a);
            if (!v.allows(Capability.LOGS_CHAT) && !v.allows(Capability.LOGS_PLAY) && !v.allows(Capability.SEE_PRIVATE)) {
                v.require(Capability.LOGS_CHAT);
            }
            s = db.snapshot(c -> {
                Search x = new Search(q.fromWs(), q.toWs(), characters(c, q.actor(), q.realm()), characters(c, q.target(), q.realm()),
                        characters(c, q.party(), q.realm()), q.kinds(), worlds(c, q.worlds(), q.realm()), q.text(), q.cursor());
                for (String name : new String[] {q.actor(), q.target(), q.party()}) {
                    if (name != null) {
                        Long id = accountIdOrNull(c, name);
                        if (id != null) {
                            audit.account(id);
                        }
                    }
                }
                return x;
            });
            if (!q.kinds().isEmpty() && s.kinds(v).isEmpty()) {
                v.require(q.kinds().contains("private") ? Capability.SEE_PRIVATE
                        : q.kinds().contains("trade") || q.kinds().contains("generic") || q.kinds().contains("drop") ? Capability.LOGS_PLAY
                        : Capability.LOGS_CHAT);
            }
        } catch (Accounts.Refused e) {
            audit.refused(e);
            write(a, audit);
            throw e;
        } catch (RuntimeException e) {
            audit.put("failed", e.getClass().getSimpleName());
            write(a, audit);
            throw e;
        }
        long[] row = write(a, audit);
        LogResult r = null;
        try {
            r = run(s, v, q.limit(), sink::line, sink::day);
            return r;
        } finally {
            if (r != null) {
                audit.rows(r.lines()).put("days", r.days()).put("cancelled", r.cancelled()).put("timed_out", r.timedOut());
            } else {
                audit.put("failed", true);
            }
            complete(row, a, audit);
        }
    }

    // ---- the audit ----

    /** What a read's staff row records, filled in as the read goes. */
    static final class Audit {
        final String op;
        final Map<String, Object> detail = new LinkedHashMap<>();
        Long account;
        Long user;

        Audit(String op, Map<String, Object> args) {
            this.op = op;
            detail.put("op", op);
            detail.put("args", args);
        }

        Audit account(long id) {
            if (account == null) {
                account = id;
            }
            return this;
        }

        Audit user(long id) {
            if (user == null) {
                user = id;
            }
            return this;
        }

        Audit rows(int n) {
            return put("rows", n);
        }

        Audit put(String k, Object value) {
            detail.put(k, value);
            return this;
        }

        void refused(Accounts.Refused e) {
            detail.put(e.kind() == Accounts.Refusal.FORBIDDEN ? "refused" : "error", e.kind().name().toLowerCase(Locale.ROOT));
        }
    }

    @FunctionalInterface
    private interface Read<T> {
        T run(Connection c, StaffView v, Audit audit) throws SQLException;
    }

    /**
     * {@code read} under the reader's rules, refused below {@code needs}, its staff row written before its answer is
     * given; a refusal or a failure is recorded and thrown.
     */
    private <T> T read(StaffActor a, String op, Capability needs, Map<String, Object> args, Read<T> read) {
        Audit audit = new Audit(op, args);
        T t;
        try {
            t = db.snapshot(c -> {
                StaffView v = new StaffView(StaffRuleRows.read(c), a);
                v.require(needs);
                return read.run(c, v, audit);
            });
        } catch (Accounts.Refused e) {
            audit.refused(e);
            write(a, audit);
            throw e;
        } catch (RuntimeException e) {
            audit.put("failed", e.getClass().getSimpleName());
            write(a, audit);
            throw e;
        }
        write(a, audit);
        return t;
    }

    @FunctionalInterface
    private interface Call<T> {
        T run(StaffView v, Audit audit);
    }

    /**
     * {@code call} under the reader's rules, refused below any of {@code needs}, with no connection held around it, its
     * staff row written before its answer is given; a refusal or a failure is recorded and thrown.
     */
    private <T> T call(StaffActor a, String op, Map<String, Object> args, Call<T> call, Capability... needs) {
        Audit audit = new Audit(op, args);
        T t;
        try {
            StaffView v = view(a);
            for (Capability c : needs) {
                v.require(c);
            }
            t = call.run(v, audit);
        } catch (Accounts.Refused e) {
            audit.refused(e);
            write(a, audit);
            throw e;
        } catch (RuntimeException e) {
            audit.put("failed", e.getClass().getSimpleName());
            write(a, audit);
            throw e;
        }
        write(a, audit);
        return t;
    }

    private StaffView view(StaffActor a) {
        return new StaffView(StaffRuleRows.read(db), a);
    }

    /** The read's staff row, written now; its id and its time in microseconds, for {@link #complete}. */
    private long[] write(StaffActor a, Audit audit) {
        audit.detail.put("session", a.session());
        audit.detail.put("peer", a.peer());
        return db.tx(c -> AccountRows.staffRow(c, 0, audit.account, a.name(), null, a.userId(), audit.user, ACTION,
                Json.write(audit.detail)));
    }

    /**
     * The staff row {@link #write} wrote, its detail completed with what the read found. A completion that fails leaves
     * the row as it was written, the read and its arguments recorded, and does not hide how the read itself ended.
     */
    private void complete(long[] row, StaffActor a, Audit audit) {
        try {
            completeRow(row, audit);
        } catch (RuntimeException e) {
            // the row stands with the read's arguments; only its counts are missing
        }
    }

    private void completeRow(long[] row, Audit audit) {
        db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE staff_actions SET account_id = coalesce(account_id, ?), detail = ?::jsonb"
                    + " WHERE id = ? AND at = timestamptz 'epoch' + ? * interval '1 microsecond'")) {
                p.setObject(1, audit.account, java.sql.Types.BIGINT);
                p.setString(2, Json.write(audit.detail));
                p.setLong(3, row[0]);
                p.setLong(4, row[1]);
                p.executeUpdate();
            }
            return null;
        });
    }

    // ---- staff rows ----

    /** A list of staff rows' orders: by when, newest first, until another is asked for. */
    public static final Order.Columns STAFF_ROWS = Order.Columns.of("when", List.of(Order.key("s.id", Order.Type.LONG)),
            Order.column("when", true, Order.key("s.at", Order.Type.TIME)),
            Order.column("action", false, Order.key("s.action", Order.Type.TEXT)),
            Order.column("by", false, Order.orEmpty("lower(s.issuer)", Order.Type.TEXT)),
            Order.column("account", false, Order.orEmpty("lower(a.username)", Order.Type.TEXT)),
            Order.column("world", false, Order.orEmpty("nullif(s.world, 0)", Order.Type.LONG)));

    private static Page<StaffRow> staffRows(Connection c, StaffView v, String where, List<Object> binds, Order.Sorted sort, String cursor,
            int n) throws SQLException {
        Object[] after = cursor == null ? null : sort.open(cursor);
        String sql = "SELECT s.id, (extract(epoch FROM s.at) * 1000000)::bigint, s.world, s.account_id, a.username, s.version, s.issuer,"
                + " s.issuer_id, s.action, s.detail::text, s.user_id, s.issuer_user_id, u.handle, iu.handle" + sort.select()
                + " FROM staff_actions s LEFT JOIN accounts a ON a.id = s.account_id LEFT JOIN users u ON u.id = s.user_id LEFT JOIN users iu"
                + " ON iu.id = s.issuer_user_id WHERE " + where + (after == null ? "" : " AND " + sort.after()) + sort.orderBy() + " LIMIT ?";
        List<StaffRow> rows = new ArrayList<>();
        List<Map<String, Object>> details = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement(sql)) {
            int k = 1;
            for (Object b : binds) {
                p.setObject(k++, b);
            }
            if (after != null) {
                k = sort.bind(p, k, after);
            }
            p.setInt(k, n + 1);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    long micros = rs.getLong(2);
                    details.add(v.detail(map(rs.getString(10))));
                    Long user = (Long) rs.getObject(11);
                    Long issuerUser = (Long) rs.getObject(12);
                    rows.add(new StaffRow(rs.getLong(1), Math.floorDiv(micros, 1000), rs.getInt(3), (Long) rs.getObject(4), rs.getString(5),
                            (Long) rs.getObject(6), rs.getString(7), (Long) rs.getObject(8), rs.getString(9), null,
                            sort.cursor(sort.read(rs, 15)), user, issuerUser, handle(user, rs.getString(13)), handle(issuerUser, rs.getString(14))));
                }
            }
        }
        Set<Long> users = new HashSet<>();
        Set<Long> accounts = new HashSet<>();
        for (Map<String, Object> d : details) {
            idsIn(d, USER_KEYS, users);
            idsIn(d, ACCOUNT_KEYS, accounts);
        }
        Map<Long, String> handles = byId(c, "SELECT id, handle FROM users WHERE id = ANY (?)", users);
        Map<Long, String> names = byId(c, "SELECT id, username FROM accounts WHERE id = ANY (?)", accounts);
        Map<String, String> logins = loginNames(c, details);
        for (int i = 0; i < rows.size(); i++) {
            StaffRow r = rows.get(i);
            rows.set(i, new StaffRow(r.id(), r.atMs(), r.world(), r.accountId(), r.account(), r.version(), r.issuer(), r.issuerId(),
                    r.action(), named(details.get(i), handles, names, logins), r.cursor(), r.userId(), r.issuerUserId(), r.user(),
                    r.issuerUser()));
        }
        String next = null;
        if (rows.size() > n) {
            rows = rows.subList(0, n);
            next = rows.getLast().cursor();
        }
        return new Page<>(List.copyOf(rows), next);
    }

    /**
     * A user a staff row names: by handle, {@link #DELETED} for one deleted since ({@link Users#delete}), a handle being
     * eight characters.
     */
    private static String handle(Long user, String handle) {
        return user == null ? null : handle == null ? DELETED : handle;
    }

    /** How a staff row names a user deleted since it was written. */
    public static final String DELETED = "deleted";

    /** A staff row's detail keys that hold a user's id, or a list of them: a number, or its digits as text. */
    private static final Set<String> USER_KEYS = Set.of("user", "from_user", "to_user", "found");
    /** A staff row's detail keys that hold an account's id as a number; as text they hold its name. */
    private static final Set<String> ACCOUNT_KEYS = Set.of("account");
    /**
     * A staff row's detail keys that hold a character's or another row's id, a read's cursor, which holds a row's id, an
     * edit's or an auction op's request id, a website session's id, or a provider's id of a person (a Discord user id):
     * the row names the account and the issuer already, and a login by its username ({@link #loginNames}).
     */
    private static final Set<String> ROW_KEYS = Set.of("staff_character", "affected_character", "character", "id", "cursor", "request",
            "session", "subject");

    /** A read's cursor as some reads' rows hold it: left out where it holds no object, an edit's {@code before} being one. */
    private static final String OLD_CURSOR = "before";

    /** The {@code login} a detail is given: its provider login's username, by provider and subject. */
    private static String loginKey(Object provider, Object subject) {
        return provider + "\n" + subject;
    }

    /**
     * The usernames of the provider logins the details name by provider and subject at their top level, where a detail
     * holds none as {@code login} itself, by {@link #loginKey}; a login unlinked since is not found.
     */
    private static Map<String, String> loginNames(Connection c, List<Map<String, Object>> details) throws SQLException {
        List<String> providers = new ArrayList<>();
        List<String> subjects = new ArrayList<>();
        for (Map<String, Object> d : details) {
            if (d != null && d.get("provider") instanceof String pr && d.get("subject") instanceof String sub && !(d.get("login") instanceof String)) {
                providers.add(pr);
                subjects.add(sub);
            }
        }
        Map<String, String> out = new HashMap<>();
        if (providers.isEmpty()) {
            return out;
        }
        try (PreparedStatement p = c.prepareStatement("SELECT l.provider, l.subject, l.username FROM user_logins l"
                + " JOIN unnest(?::text[], ?::text[]) AS w(provider, subject) ON l.provider = w.provider AND l.subject = w.subject"
                + " WHERE l.username <> ''")) {
            p.setArray(1, c.createArrayOf("text", providers.toArray()));
            p.setArray(2, c.createArrayOf("text", subjects.toArray()));
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.put(loginKey(rs.getString(1), rs.getString(2)), rs.getString(3));
                }
            }
        }
        return out;
    }

    /** Whether {@code key} is a user lookup's query by a user's id: {@code q} in a detail with {@code by} {@code id}. */
    private static boolean byId(Map<String, Object> detail, String key) {
        return key.equals("q") && "id".equals(detail.get("by"));
    }

    /** The id {@code v} holds: a whole number, or one's digits; null for anything else. */
    private static Long id(Object v) {
        if (v instanceof Number n) {
            return n.longValue();
        }
        if (v instanceof String t && !t.isEmpty() && t.length() < 19 && t.chars().allMatch(ch -> ch >= '0' && ch <= '9')) {
            return Long.parseLong(t);
        }
        return null;
    }

    /** The ids {@code detail} holds under {@code keys}, at any depth, one or a list, added to {@code out}. */
    @SuppressWarnings("unchecked")
    private static void idsIn(Map<String, Object> detail, Set<String> keys, Set<Long> out) {
        if (detail == null) {
            return;
        }
        for (Map.Entry<String, Object> e : detail.entrySet()) {
            Object v = e.getValue();
            if (v instanceof Map<?, ?> m) {
                idsIn((Map<String, Object>) m, keys, out);
            } else if (keys == USER_KEYS && byId(detail, e.getKey()) && id(v) != null) {
                out.add(id(v));
            } else if (keys.contains(e.getKey())) {
                for (Object x : v instanceof List<?> l ? l : java.util.Collections.singletonList(v)) {
                    Long id = keys == ACCOUNT_KEYS && !(x instanceof Number) ? null : id(x);
                    if (id != null) {
                        out.add(id);
                    }
                }
            }
        }
    }

    /**
     * {@code detail} with each user's id under {@link #USER_KEYS} given as that user's handle ({@link #DELETED} for one
     * deleted since) and each account's under {@link #ACCOUNT_KEYS} as its name now ({@code handles}, {@code names}; one
     * gone since, null), a provider login named by its subject given its username as {@code login} ({@code logins}), and
     * the keys of {@link #ROW_KEYS} left out, with an old read's cursor ({@link #OLD_CURSOR}) and a lookup's query by a
     * provider's id.
     */
    @SuppressWarnings("unchecked")
    private static Map<String, Object> named(Map<String, Object> detail, Map<Long, String> handles, Map<Long, String> names,
            Map<String, String> logins) {
        if (detail == null) {
            return null;
        }
        Map<String, Object> out = new java.util.LinkedHashMap<>();
        for (Map.Entry<String, Object> e : detail.entrySet()) {
            String k = e.getKey();
            Object v = e.getValue();
            if (ROW_KEYS.contains(k) || k.equals(OLD_CURSOR) && !(v instanceof Map) || k.equals("q") && "subject".equals(detail.get("by"))) {
                continue;
            }
            if (v instanceof Map<?, ?> m) {
                out.put(k, named((Map<String, Object>) m, handles, names, Map.of()));
            } else if (USER_KEYS.contains(k) && v instanceof List<?> l) {
                List<Object> h = new ArrayList<>(l.size());
                for (Object x : l) {
                    Long id = id(x);
                    h.add(id == null ? x : handle(id, handles.get(id)));
                }
                out.put(k, h);
            } else if ((USER_KEYS.contains(k) || byId(detail, k)) && id(v) != null) {
                out.put(k, handle(id(v), handles.get(id(v))));
            } else if (k.equals("by") && "id".equals(v)) {
                out.put(k, "handle");
            } else if (ACCOUNT_KEYS.contains(k) && v instanceof Number n) {
                out.put(k, names.get(n.longValue()));
            } else {
                out.put(k, v);
            }
        }
        String login = logins.get(loginKey(detail.get("provider"), detail.get("subject")));
        if (login != null) {
            out.put("login", login);
        }
        return out;
    }

    /** {@code sql}'s second column by its first, for the ids {@code ids}, bound as its one array. */
    private static Map<Long, String> byId(Connection c, String sql, Set<Long> ids) throws SQLException {
        Map<Long, String> out = new HashMap<>();
        if (ids.isEmpty()) {
            return out;
        }
        try (PreparedStatement p = c.prepareStatement(sql)) {
            p.setArray(1, c.createArrayOf("bigint", ids.toArray()));
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.put(rs.getLong(1), rs.getString(2));
                }
            }
        }
        return out;
    }

    // ---- reports ----

    private static List<Report> reportRows(Connection c, String where, long[] binds, int n) throws SQLException {
        List<Report> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT r.id, r.at_ws, r.world, r.reporter, r.reporter_name, ar.username, r.reported,"
                + " r.reported_name, ad.username, r.reason, r.chatlog, r.reporter_x, r.reporter_y, r.reported_x, r.reported_y,"
                + " r.suggests_or_mutes, r.tried_apply_action FROM abuse_reports r"
                + " LEFT JOIN characters cr ON cr.id = r.reporter LEFT JOIN accounts ar ON ar.id = cr.account_id"
                + " LEFT JOIN characters cd ON cd.id = r.reported LEFT JOIN accounts ad ON ad.id = cd.account_id"
                + " WHERE " + where + " ORDER BY r.at_ws DESC, r.id DESC LIMIT ?")) {
            int k = 1;
            if (binds != null) {
                for (long b : binds) {
                    p.setLong(k++, b);
                }
            }
            p.setInt(k, n);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.add(new Report(rs.getLong(1), rs.getLong(2), rs.getInt(3), (Long) rs.getObject(4), rs.getString(5), rs.getString(6),
                            (Long) rs.getObject(7), rs.getString(8), rs.getString(9), rs.getInt(10), rs.getString(11), (Integer) rs.getObject(12),
                            (Integer) rs.getObject(13), (Integer) rs.getObject(14), (Integer) rs.getObject(15), (Boolean) rs.getObject(16),
                            (Boolean) rs.getObject(17)));
                }
            }
        }
        return out;
    }

    // ---- the log search ----

    /** A log search resolved to characters and worlds: null for no bound, an empty list for one nothing matches. */
    private record Search(long fromWs, long toWs, List<Long> actors, List<Long> targets, List<Long> party, Set<String> kinds,
            Set<Integer> worlds, String text, String cursor) {

        /** The log kinds searched, those asked (all when none are) that the reader may see. */
        Set<String> kinds(StaffView v) {
            Set<String> asked = kinds.isEmpty() ? LogQuery.KINDS : kinds;
            Set<String> out = new LinkedHashSet<>();
            for (String k : asked) {
                boolean may = switch (k) {
                    case "global" -> v.line("private", Map.of("receiver", StaffView.GLOBAL));
                    case "private" -> v.line("private", null);
                    default -> v.line(k, null);
                };
                if (may) {
                    out.add(k);
                }
            }
            return out;
        }
    }

    /**
     * {@code s}'s lines, newest first, a day at a time, each passed through {@link StaffView#line} again whatever the
     * statement chose, at most {@code limit}.
     */
    private LogResult run(Search s, StaffView v, int limit, java.util.function.Predicate<LogLine> sink, java.util.function.LongConsumer day) {
        Set<String> kinds = s.kinds(v);
        if (kinds.isEmpty() || s.actors() != null && s.actors().isEmpty() || s.targets() != null && s.targets().isEmpty()
                || s.party() != null && s.party().isEmpty() || s.worlds() == null) {
            return new LogResult(0, 0, null, false, false);
        }
        long[] after = s.cursor() == null ? null : cursor(s.cursor(), 3);
        long to = after == null ? s.toWs() : Math.min(s.toWs(), after[0] + 1);
        int lines = 0;
        int days = 0;
        String last = null;
        Map<Long, String> names = new HashMap<>();
        try (Connection c = logs.connection()) {
            try {
                c.setReadOnly(true);
                for (long d = Math.floorDiv(to - 1, DAY); d >= Math.floorDiv(s.fromWs(), DAY); d--) {
                    long from = Math.max(s.fromWs(), d * DAY);
                    long until = Math.min(to, (d + 1) * DAY);
                    days++;
                    if (day != null) {
                        day.accept(d * DAY);
                    }
                    List<LogLine> batch = new ArrayList<>(FETCH);
                    try (Statement x = c.createStatement()) {
                        x.execute("SET LOCAL statement_timeout = " + logTimeout.toMillis());
                    }
                    Day q = day(s, kinds, d, from, until, after, limit - lines);
                    try (PreparedStatement p = c.prepareStatement(q.sql)) {
                        p.setFetchSize(FETCH);
                        q.bind(c, p);
                        try (ResultSet rs = p.executeQuery()) {
                            while (true) {
                                boolean more = rs.next();
                                if (more) {
                                    LogLine line = line(rs, v);
                                    if (line != null) {
                                        batch.add(line);
                                    }
                                }
                                if (batch.size() == FETCH || !more && !batch.isEmpty()) {
                                    for (LogLine line : named(c, batch, names)) {
                                        lines++;
                                        last = line.cursor();
                                        if (!sink.test(line)) {
                                            c.rollback();
                                            return new LogResult(lines, days, last, true, false);
                                        }
                                        if (lines >= limit) {
                                            c.rollback();
                                            return new LogResult(lines, days, last, false, false);
                                        }
                                    }
                                    batch.clear();
                                }
                                if (!more) {
                                    break;
                                }
                            }
                        }
                    }
                    c.commit();
                    after = null;
                }
                return new LogResult(lines, days, null, false, false);
            } catch (SQLException e) {
                c.rollback();
                if ("57014".equals(e.getSQLState())) {
                    return new LogResult(lines, days, last == null ? s.cursor() : last, false, true);
                }
                throw e;
            } catch (RuntimeException e) {
                c.rollback();
                throw e;
            } finally {
                c.setReadOnly(false);
            }
        } catch (SQLException e) {
            throw new Database.DatabaseException(e);
        }
    }

    /** One day's statement and its binds. */
    private record Day(String sql, List<Object> binds) {
        void bind(Connection c, PreparedStatement p) throws SQLException {
            int k = 1;
            for (Object b : binds) {
                if (b instanceof Long[] ids) {
                    p.setArray(k++, c.createArrayOf("bigint", ids));
                } else if (b instanceof String[] ks) {
                    p.setArray(k++, c.createArrayOf("text", ks));
                } else if (b instanceof Integer[] ws) {
                    p.setArray(k++, c.createArrayOf("integer", ws));
                } else {
                    p.setObject(k++, b);
                }
            }
        }
    }

    /**
     * Day {@code d}'s statement: the day's partition alone by its chunks' first seconds, the chunks by the day's GINs
     * on their actors and targets where a character is named, their lines unpacked and filtered, newest first.
     */
    private static Day day(Search s, Set<String> kinds, long d, long from, long until, long[] after, int limit) {
        StringBuilder w = new StringBuilder("c.from_ws >= ? AND c.from_ws < ? AND c.to_ws >= ? AND c.from_ws < ?"
                + " AND l.at_ws >= ? AND l.at_ws < ?");
        List<Object> b = new ArrayList<>(List.of(d * DAY, (d + 1) * DAY, from, until, from, until));
        if (s.actors() != null) {
            w.append(" AND c.actor && ?::bigint[] AND l.actor = ANY (?::bigint[])");
            Long[] ids = s.actors().toArray(Long[]::new);
            b.add(ids);
            b.add(ids);
        }
        if (s.targets() != null) {
            w.append(" AND c.target && ?::bigint[] AND l.target = ANY (?::bigint[])");
            Long[] ids = s.targets().toArray(Long[]::new);
            b.add(ids);
            b.add(ids);
        }
        if (s.party() != null) {
            w.append(" AND (c.actor && ?::bigint[] OR c.target && ?::bigint[]) AND (l.actor = ANY (?::bigint[]) OR l.target = ANY (?::bigint[]))");
            Long[] ids = s.party().toArray(Long[]::new);
            b.add(ids);
            b.add(ids);
            b.add(ids);
            b.add(ids);
        }
        Set<String> logKinds = new LinkedHashSet<>();
        for (String k : kinds) {
            logKinds.add(k.equals("global") ? "private" : k);
        }
        w.append(" AND c.kind = ANY (?::log_kind[])");
        b.add(logKinds.toArray(String[]::new));
        if (logKinds.contains("private") && kinds.contains("global") != kinds.contains("private")) {
            w.append(kinds.contains("global") ? " AND (c.kind <> 'private' OR l.detail ->> 'receiver' = ?)"
                    : " AND (c.kind <> 'private' OR l.detail ->> 'receiver' IS DISTINCT FROM ?)");
            b.add(StaffView.GLOBAL);
        }
        if (!s.worlds().isEmpty()) {
            w.append(" AND c.world = ANY (?::integer[])");
            b.add(s.worlds().toArray(Integer[]::new));
        }
        if (s.text() != null) {
            w.append(" AND strpos(lower(l.message), ?) > 0");
            b.add(s.text().toLowerCase(Locale.ROOT));
        }
        if (after != null) {
            w.append(" AND c.from_ws <= ? AND (l.at_ws, c.id, l.line) < (?, ?, ?)");
            b.add(after[0]);
            b.add(after[0]);
            b.add(after[1]);
            b.add(after[2]);
        }
        b.add(limit);
        return new Day("SELECT l.at_ws, c.world, c.kind::text, l.actor, l.target, l.message, l.detail::text, c.id, l.line"
                + " FROM game_log_chunks c CROSS JOIN LATERAL unnest(c.at_ws, c.actor, c.target, c.message, c.detail) WITH ORDINALITY"
                + " AS l (at_ws, actor, target, message, detail, line) WHERE " + w + " ORDER BY l.at_ws DESC, c.id DESC, l.line DESC LIMIT ?", b);
    }

    /** The statement's row as the reader may see it, its names not yet filled; null for a line not theirs to see. */
    private static LogLine line(ResultSet rs, StaffView v) throws SQLException {
        String kind = rs.getString(3);
        Map<String, Object> detail = map(rs.getString(7));
        if (!v.line(kind, detail)) {
            return null;
        }
        List<TradeItem> actorItems = null;
        List<TradeItem> targetItems = null;
        if (kind.equals("trade") && detail != null) {
            actorItems = items(detail.remove("player1_items"));
            targetItems = items(detail.remove("player2_items"));
        }
        long at = rs.getLong(1);
        return new LogLine(at, rs.getInt(2), kind.equals("private") && StaffView.global(detail) ? "global" : kind, (Long) rs.getObject(4), null,
                (Long) rs.getObject(5), null, rs.getString(6), v.detail(detail), actorItems, targetItems,
                at + ":" + rs.getLong(8) + ":" + rs.getLong(9));
    }

    /** {@code batch} with its characters' accounts' names, those not in {@code names} read on {@code c}. */
    private static List<LogLine> named(Connection c, List<LogLine> batch, Map<Long, String> names) throws SQLException {
        Set<Long> missing = new HashSet<>();
        for (LogLine l : batch) {
            for (Long id : new Long[] {l.actor(), l.target()}) {
                if (id != null && !names.containsKey(id)) {
                    missing.add(id);
                }
            }
        }
        if (!missing.isEmpty()) {
            try (PreparedStatement p = c.prepareStatement("SELECT ch.id, a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                    + " WHERE ch.id = ANY (?)")) {
                p.setArray(1, c.createArrayOf("bigint", missing.toArray()));
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        names.put(rs.getLong(1), rs.getString(2));
                    }
                }
            }
            for (Long id : missing) {
                names.putIfAbsent(id, null);
            }
        }
        List<LogLine> out = new ArrayList<>(batch.size());
        for (LogLine l : batch) {
            out.add(new LogLine(l.atWs(), l.world(), l.kind(), l.actor(), l.actor() == null ? null : names.get(l.actor()), l.target(),
                    l.target() == null ? null : names.get(l.target()), l.message(), l.detail(), l.actorItems(), l.targetItems(), l.cursor()));
        }
        return out;
    }

    /** A trade's side as its log line writes it ({@code Trades.offer}: {@code id:amount,} an item). */
    static List<TradeItem> items(Object side) {
        List<TradeItem> out = new ArrayList<>();
        if (!(side instanceof String s)) {
            return out;
        }
        for (String item : s.split(",")) {
            int colon = item.indexOf(':');
            if (colon <= 0) {
                continue;
            }
            try {
                out.add(new TradeItem(Integer.parseInt(item.substring(0, colon).strip()), Long.parseLong(item.substring(colon + 1).strip()), null));
            } catch (NumberFormatException e) {
                // a side the log holds otherwise than Trades.offer writes it keeps no items
            }
        }
        return out;
    }

    // ---- names ----

    /** The characters of the account now named {@code name}, in {@code realm} or every realm; null for no name. */
    private static List<Long> characters(Connection c, String name, String realm) throws SQLException {
        if (name == null) {
            return null;
        }
        List<Long> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT ch.id FROM accounts a JOIN characters ch ON ch.account_id = a.id"
                + " JOIN realms r ON r.id = ch.realm WHERE lower(a.username) = lower(?) AND (?::text IS NULL OR r.name = ?) ORDER BY ch.id")) {
            p.setString(1, name);
            p.setString(2, realm);
            p.setString(3, realm);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.add(rs.getLong(1));
                }
            }
        }
        if (out.isEmpty() && accountIdOrNull(c, name) == null) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no account is named " + name);
        }
        return out;
    }

    /** The worlds asked, of {@code realm} where one is named: empty for every world, null for none. */
    private static Set<Integer> worlds(Connection c, Set<Integer> asked, String realm) throws SQLException {
        if (realm == null) {
            return asked;
        }
        Set<Integer> of = new HashSet<>();
        try (PreparedStatement p = c.prepareStatement("SELECT w.number FROM worlds w JOIN realms r ON r.id = w.realm WHERE r.name = ?")) {
            p.setString(1, realm);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    of.add(rs.getInt(1));
                }
            }
        }
        if (!asked.isEmpty()) {
            of.retainAll(asked);
        }
        return of.isEmpty() ? null : of;
    }

    private static long accountId(Connection c, String name) throws SQLException {
        Long id = accountIdOrNull(c, name);
        if (id == null) {
            throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "no account is named " + name);
        }
        return id;
    }

    private static Long accountIdOrNull(Connection c, String name) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT id FROM accounts WHERE lower(username) = lower(?)")) {
            p.setString(1, name);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? rs.getLong(1) : null;
            }
        }
    }

    /** The user of the account {@code account}: a staff row's issuer is by user, whichever way their session signed in. */
    private static long userOf(Connection c, long account) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT user_id FROM accounts WHERE id = ?")) {
            p.setLong(1, account);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return rs.getLong(1);
            }
        }
    }

    private static Long characterAccount(Connection c, long character) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT account_id FROM characters WHERE id = ?")) {
            p.setLong(1, character);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? rs.getLong(1) : null;
            }
        }
    }

    // ---- small things ----

    private static String group(int rank) {
        return ImportPolicy.GROUPS.getOrDefault(rank, "unknown");
    }

    private static String arg(String key, String value) {
        if (value == null || value.isBlank() || value.length() > 64) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, key + " is 1 to 64 characters");
        }
        return value.strip();
    }

    private static String like(String s) {
        return s.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_");
    }

    /** A list's name filter as a pattern of the names it starts, lower case; null for none given. */
    private static String starts(String name) {
        if (name == null || name.isBlank()) {
            return null;
        }
        return like(arg("q", name).toLowerCase(Locale.ROOT)) + "%";
    }

    /** A cursor's {@code parts} numbers, colon-separated; anything else is refused. */
    static long[] cursor(String cursor, int parts) {
        String[] f = cursor.split(":", -1);
        if (f.length != parts) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "not a cursor");
        }
        long[] out = new long[parts];
        try {
            for (int i = 0; i < parts; i++) {
                out[i] = Long.parseLong(f[i]);
            }
        } catch (NumberFormatException e) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "not a cursor");
        }
        return out;
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Object> map(String json) {
        if (json == null) {
            return null;
        }
        return Json.read(json) instanceof Map<?, ?> m ? new LinkedHashMap<>((Map<String, Object>) m) : null;
    }

    /** A read's arguments as its staff row records them, before they are checked: a long text cut at 200 characters. */
    private static Map<String, Object> args(Object... kv) {
        Map<String, Object> m = new LinkedHashMap<>();
        for (int i = 0; i < kv.length; i += 2) {
            Object v = kv[i + 1];
            if (v != null) {
                m.put((String) kv[i], v instanceof String s && s.length() > 200 ? s.substring(0, 200) : v);
            }
        }
        return m;
    }

    private static Integer[] ints(ResultSet rs, int column) throws SQLException {
        Array a = rs.getArray(column);
        return a == null ? new Integer[0] : (Integer[]) a.getArray();
    }

    private static Long[] longs(ResultSet rs, int column) throws SQLException {
        Array a = rs.getArray(column);
        return a == null ? new Long[0] : (Long[]) a.getArray();
    }

    private static Boolean[] bools(ResultSet rs, int column) throws SQLException {
        Array a = rs.getArray(column);
        return a == null ? new Boolean[0] : (Boolean[]) a.getArray();
    }

    /** The rules the reads hold to now, for a page that hides what its viewer cannot use. */
    public StaffRules rules() {
        return StaffRuleRows.read(db);
    }
}
