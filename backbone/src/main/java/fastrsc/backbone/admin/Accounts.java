package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.importer.ImportPolicy;
import fastrsc.backbone.importer.ImportReport;
import fastrsc.backbone.importer.Importer;
import fastrsc.backbone.importer.NameChooser;
import fastrsc.backbone.importer.WebsiteExport;
import fastrsc.backbone.social.Wire;
import fastrsc.backbone.store.AccountRows;
import fastrsc.backbone.store.LoginTokenRows;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.Logins;
import fastrsc.server.login.Passwords;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.staff.StaffRules;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.LongFunction;
import java.util.function.LongSupplier;
import java.util.function.Supplier;
import org.bouncycastle.openpgp.PGPPublicKey;

/**
 * What an operator does to accounts outside the game, for the command line ({@link AccountsCli}) and the admin API
 * ({@link AdminApi}) alike: an account made, a password set, a group, a ban, a mute, a rename, a lookup, a name's
 * availability, and a website export imported under the importer's rules.
 *
 * <p><b>Safe while worlds run.</b> The group, a ban and a mute are the whole account's, in every realm
 * (docs/account-changes.md §4.1, §8): each is an account change ({@link AccountRows#change}), made whoever is online,
 * the account's row locked, its version moved on, its staff row written, and every running world told as it commits,
 * from world 0; the world holding the player takes the change into its play, and a ban's logs the player out, as
 * {@code ::ban} does (GameDatabase.java:467-469). A password is set whoever is online, as only a login reads it. A rename
 * of a player online is parked with the world holding it, which makes it after the player's final save, as
 * {@code ::rename} renames a player online (Moderator.java:603-618); one whose session a world that is down or stale
 * holds is refused ({@link Refusal#ONLINE}). Players listing the account follow a rename in memory on every world. A
 * rename runs in one transaction that holds the session rows locked from the test to the commit, as a login's claim
 * locks them, and moves the free sessions' epochs on, so a login that read the character before it reads it again at
 * its claim (docs/account-changes.md §4.8).
 *
 * <p>The rules are upstream's: a name passes registration's (CharacterCreateRequest.java:153-164, :317-394) under every
 * realm's conf, upstream's reserved names refused; a password is 4 to 20 characters (:166) and hashed as a login checks
 * it ({@link Passwords}); a group follows {@code ::setgroup}'s limits (Event.java:986-1055) with the operator in the
 * Owner's place; a ban and a mute are {@code ::ban}'s and {@code ::mute}'s values (MySqlGameDatabase.java:225-268,
 * :2663-2722); a rename is {@code ::rename}'s ({@code renamePlayer}, MySqlGameDatabase.java:179-221).
 */
public final class Accounts {

    /** Why a change was refused, which the API answers with a status and the command line with its exit code. */
    public enum Refusal {
        /** No account has the name. */
        NOT_FOUND,
        /** A world that is down or whose heartbeat is stale holds the session of the account a rename would change. */
        ONLINE,
        /** The name is held. */
        TAKEN,
        /** Against the rules: a name, a password, a group, an argument. */
        RULES,
        /** The source character was imported before. */
        REPEAT,
        /** An export that does not verify or read. */
        BAD_EXPORT,
        /** Not a staff member's name and password, or no live session: told apart from no other refusal, so it names no account. */
        DENIED,
        /** A staff member's session below the capability a read needs ({@link fastrsc.server.staff.StaffRules}). */
        FORBIDDEN,
        /** A user who owns no account yet: their first is made before the rest of their own routes answer. */
        FIRST_CHARACTER,
        /** A sanction in force outlasts the one asked for, which is asked for again to overwrite it. */
        IN_FORCE,
        /** A change that needs a provider's sign-in more recent than {@code Users.STEP_UP_MS}, which the session's is not. */
        STEP_UP
    }

    /** A change refused, with what to tell the operator. */
    public static class Refused extends RuntimeException {
        private final Refusal kind;

        public Refused(Refusal kind, String message) {
            super(message, null, false, false);
            this.kind = kind;
        }

        public Refusal kind() {
            return kind;
        }
    }

    /**
     * What the accounts layer reads of a realm's conf: its name flags ({@code char_name_can_contain_mod}, {@code
     * char_name_can_equal_global}) and how its combat level counts ranged, magic and prayer ({@code
     * combat_level_non_melee_mask}), -1 where the conf divides good and evil skills, which no combat level is
     * modelled for; its experience rates ({@code combat_exp_rate}, {@code skilling_exp_rate}); its game tick ({@code
     * game_tick}, ms); how many skills its characters have ({@code SkillTable.of(conf).count()}); and how many players a
     * world of it takes ({@code max_players}); and whether its characters may be iron men, by the tutorial's Iron Man
     * ({@code spawn_iron_man_npcs}, IronMan.java:74) or the character design screen ({@code character_creation_mode} 1,
     * PlayerAppearanceUpdater.java:115-117), either of which offers all three modes; and whether its worlds take the
     * authentic clients, which a conf with {@code want_custom_sprites} refuses (LoginRequest.java:224-226).
     */
    public record RealmRules(boolean canContainMod, boolean canEqualGlobal, int combatMask, double combatXpRate,
            double skillingXpRate, int tickMs, int skills, int maxPlayers, boolean ironMan, boolean authenticClients) {
        /**
         * Upstream's defaults (ServerConfiguration.java:528-529): neither name flag; every skill in the combat level; 1x;
         * a 640 ms tick (ServerConfiguration.java:408); the authentic eighteen skills; 2,000 players
         * (ServerConfiguration.java:435); no iron men (ServerConfiguration.java:468, 578); no custom sprites, so the
         * authentic clients.
         */
        public static final RealmRules DEFAULT = new RealmRules(false, false, 7, 1, 1, 640, 18, 2000, false, true);
    }

    /** The realm's rules, its conf's ({@link RealmRules}); upstream's defaults for a realm the deployment does not name. */
    public RealmRules rules(String realm) {
        return realms.getOrDefault(realm, RealmRules.DEFAULT);
    }

    /** Whether a name can be taken, and why not. */
    public record NameCheck(String name, boolean available, String reason) {}

    /**
     * An account as the operator sees it: its group, ban and mutes its user's ({@code userId}), in every realm, the ban's end
     * {@code bannedUntil} (0 none, -1 for good, else epoch milliseconds) and the mute keys' values (0 for none, -1 for
     * good).
     */
    public record Account(long id, String username, String formerName, long createdAt, String creationIp, Session session, int group,
            String groupName, long bannedUntil, long muteExpires, long globalMute, List<Character> characters, List<FormerName> formerNames,
            boolean recoveryQuestions, List<Import> imports, long userId) {}

    /** The world holding the account's session; {@code live} while that world is up with a fresh heartbeat. */
    public record Session(int world, String worldName, boolean live) {}

    /** A character, one per realm. */
    public record Character(String realm, long id, long lastLogin, String lastIp) {}

    /** A ban's end: epoch milliseconds, -1 for good. */
    public record Ban(long until) {}

    public record FormerName(String name, int changeType, long changedAt, String changedBy, String reason) {}

    public record Import(long id, String sourceServer, long sourceAccount, String sourceUsername, String realm) {}

    /** A group set: the group before and after. */
    public record GroupChange(String username, int before, int after) {}

    /** A mute set: its end, epoch milliseconds, -1 for good, 0 lifted. */
    public record Mute(long until, boolean globalOnly) {}

    /**
     * A rename: the names, the change type (UsernameChangeType.java:6-13), what the account keeps as its former name, and
     * whether it waits for the player's logout on the world holding it.
     */
    public record Rename(String from, String to, int changeType, String formerName, boolean atLogout) {}

    /** An export imported: the importer's entry, and the name the account took. */
    public record Imported(ImportReport.Entry entry, String username) {}

    private static final int VOLUNTARY = 0;
    private static final int INAPPROPRIATE = 1;
    private static final int CAPITALIZATION = 2;
    private static final int OWNER = 0;

    private final Deployment deployment;
    private final Database db;
    private final fastrsc.backbone.store.CacheKeys keys;
    private final Map<String, RealmRules> realms;
    private final Supplier<Importer> importer;
    private final LongFunction<PGPPublicKey> trusted;
    private final Path scratch;
    private final LongSupplier clock;

    /**
     * @param realms every realm of the deployment, with its conf's name flags: a name passes every realm's rules
     * @param importer the importer an export goes through, made when the first export comes
     * @param trusted the keys a website export must be signed by
     * @param scratch where an export's database is written while it is read
     * @param clock epoch milliseconds: the wall clock, a live world's wall time
     */
    public Accounts(Deployment deployment, Map<String, RealmRules> realms, Supplier<Importer> importer, LongFunction<PGPPublicKey> trusted,
            Path scratch, LongSupplier clock) {
        this.deployment = deployment;
        this.db = deployment.db();
        this.keys = new fastrsc.backbone.store.CacheKeys(this.db);
        this.realms = Map.copyOf(realms);
        this.importer = importer;
        this.trusted = trusted;
        this.scratch = scratch;
        this.clock = clock;
        this.loginHistory = new LoginHistoryReads(this.db);
        this.users = new Users(this, this.db, this.keys, clock);
        this.ipBans = new IpBans(this, this.db, this.keys, clock);
        this.launchers = new Launchers(this, this.db, clock);
        this.staffReads = new StaffReads(deployment, this, this.db, StaffReads.LOG_TIMEOUT, clock);
    }

    private final LoginHistoryReads loginHistory;
    private final StaffReads staffReads;
    private final Users users;
    private final IpBans ipBans;
    private final Launchers launchers;
    /** {@code public_clients_only}, as {@link #addressRules} set it: off, upstream's, until then. */
    private volatile boolean publicOnly;
    /** The names of {@code operator_local_accounts}, as {@link #addressRules} set them: none until then. */
    private volatile java.util.function.Predicate<String> operatorLocal = n -> false;

    /**
     * The deployment's address rules, its worlds' ({@code public_clients_only}, {@code operator_local_accounts}): which
     * addresses relate users and take IP bans and mutes ({@link fastrsc.server.net.ClientAddresses#relatable}), as on the
     * worlds, and which names a user may not take, as a world's registration may not.
     * A deliberate deviation (design §2, D-public-clients).
     */
    public void addressRules(boolean publicOnly, java.util.function.Predicate<String> operatorLocal) {
        this.publicOnly = publicOnly;
        this.operatorLocal = operatorLocal;
    }

    /** {@code public_clients_only} on, whatever the worlds' confs say: the website's own ({@code map.public_clients_only}). */
    public void publicClientsOnly() {
        this.publicOnly = true;
    }

    /** {@code public_clients_only} ({@link #addressRules}). */
    boolean publicOnly() {
        return publicOnly;
    }

    /** Whether {@code name} is one of {@code operator_local_accounts}, which the operator's tools alone make. */
    boolean operatorLocal(String name) {
        return operatorLocal.test(name);
    }

    /** The launcher's and runners' sessions (docs/launcher.md §4). */
    public Launchers launchers() {
        return launchers;
    }

    /** The deployment's IP bans and IP mutes, as the staff pages change them. */
    public IpBans ipBans() {
        return ipBans;
    }

    /** The users who own these accounts: their logins, game passwords and allowances. */
    public Users users() {
        return users;
    }

    /** The deployment's session expiry: a world whose heartbeat is older holds no live session. */
    java.time.Duration expiry() {
        return deployment.expiry();
    }

    /** The login history's reads, which {@link StaffReads} alone calls: what a group may see of them is its to decide. */
    LoginHistoryReads loginHistory() {
        return loginHistory;
    }

    /**
     * The staff reads on the deployment's own pool, as the admin API serves the login history; a host serving the log
     * search makes its own on a pool of its own ({@link StaffReads}).
     */
    public StaffReads staffReads() {
        return staffReads;
    }

    /** The deployment these accounts are, whose store and bus the admin module's other changes go through. */
    Deployment deployment() {
        return deployment;
    }

    // ---- names ----

    /**
     * Registration's tests of {@code name} under every realm's conf, a name only an Admin gives refused; null when it
     * passes them all.
     */
    public String nameRule(String name) {
        return nameRule(name, false);
    }

    /**
     * Registration's tests of {@code name} under every realm's conf; null when it passes them all. A name only an Admin
     * gives ({@link fastrsc.server.login.AdminOnlyNames}) passes when {@code adminOnly} says the operator or an Admin
     * gives it, as {@code setGroup}'s {@code owner} says the operator means an Owner: a caller giving a name a player
     * chose never sets it. A deliberate deviation (design §2, D-admin-only-names).
     */
    public String nameRule(String name, boolean adminOnly) {
        String why = null;
        if (realms.isEmpty()) {
            why = Importer.nameRule(name, false, false, true);
        }
        for (RealmRules r : realms.values()) {
            why = Importer.nameRule(name, r.canContainMod(), r.canEqualGlobal(), true);
            if (why != null) {
                break;
            }
        }
        if (why == null && !adminOnly && fastrsc.server.login.AdminOnlyNames.holds(name)) {
            why = name + " is given only by an Admin or the operator: --admin-only (adminOnly in the admin API)";
        }
        return why;
    }

    /** {@link #nameRule(String, boolean)}'s refusal as a code ({@link Importer#nameRuleCode}); null when the name passes. */
    public String nameRuleCode(String name, boolean adminOnly) {
        String code = null;
        if (realms.isEmpty()) {
            code = Importer.nameRuleCode(name, false, false, true);
        }
        for (RealmRules r : realms.values()) {
            code = Importer.nameRuleCode(name, r.canContainMod(), r.canEqualGlobal(), true);
            if (code != null) {
                break;
            }
        }
        if (code == null && !adminOnly && fastrsc.server.login.AdminOnlyNames.holds(name)) {
            code = Importer.NOT_ALLOWED;
        }
        return code;
    }

    /** Whether {@code name} can be taken by a new account: the rules, then the deployment's names and their hashes. */
    public NameCheck nameCheck(String name) {
        return nameCheck(name, false);
    }

    /**
     * {@link #nameCheck(String)}, a name only an Admin gives passing when {@code adminOnly} says so
     * ({@link #nameRule(String, boolean)}).
     */
    public NameCheck nameCheck(String name, boolean adminOnly) {
        String rule = nameRule(name, adminOnly);
        if (rule != null) {
            return new NameCheck(name, false, rule);
        }
        String holder = db.snapshot(c -> holder(c, name, 0));
        return holder == null ? new NameCheck(name, true, null) : new NameCheck(name, false, name + " is taken");
    }

    // ---- reads ----

    public Account lookup(String name) {
        return db.snapshot(c -> lookup(c, name));
    }

    /** {@link #lookup(String)} inside {@code c}'s transaction. */
    Account lookup(Connection c, String name) throws SQLException {
        Row i = row(c, name);
        if (i == null) {
            throw notFound(name);
        }
        Session session = null;
        try (PreparedStatement p = c.prepareStatement("SELECT s.world, coalesce(w.name, ''), w.up AND w.instance = s.instance"
                + " AND w.heartbeat > now() - make_interval(secs => ?) FROM sessions s LEFT JOIN worlds w ON w.number = s.world"
                + " WHERE s.account_id = ? AND s.world IS NOT NULL")) {
            p.setDouble(1, deployment.expiry().toMillis() / 1000.0);
            p.setLong(2, i.id);
            try (ResultSet rs = p.executeQuery()) {
                if (rs.next()) {
                    session = new Session(rs.getInt(1), rs.getString(2), rs.getBoolean(3));
                }
            }
        }
        long muteExpires;
        long globalMute;
        try (PreparedStatement p = c.prepareStatement("SELECT (SELECT k.v FROM unnest(u.cache_key, u.cache_value) k(k, v)"
                + " JOIN cache_keys n ON n.id = k.k WHERE n.name = 'mute_expires'), (SELECT k.v FROM unnest(u.cache_key,"
                + " u.cache_value) k(k, v) JOIN cache_keys n ON n.id = k.k WHERE n.name = 'global_mute') FROM users u WHERE u.id = ?")) {
            p.setLong(1, i.user);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                muteExpires = longOf(rs.getString(1));
                globalMute = longOf(rs.getString(2));
            }
        }
        List<Character> characters = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT r.name, ch.id, ch.last_login_ws, ch.last_ip FROM characters ch"
                + " JOIN realms r ON r.id = ch.realm WHERE ch.account_id = ? ORDER BY r.name")) {
            p.setLong(1, i.id);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    characters.add(new Character(rs.getString(1), rs.getLong(2), rs.getLong(3), rs.getString(4)));
                }
            }
        }
        List<FormerName> former = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT former_name, change_type, changed_ws, changed_by, reason"
                + " FROM account_former_names WHERE account_id = ? ORDER BY ord")) {
            p.setLong(1, i.id);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    former.add(new FormerName(rs.getString(1), rs.getInt(2), rs.getLong(3), rs.getString(4), rs.getString(5)));
                }
            }
        }
        boolean recovery;
        try (PreparedStatement p = c.prepareStatement("SELECT EXISTS (SELECT 1 FROM account_recovery WHERE account_id = ? AND NOT pending)")) {
            p.setLong(1, i.id);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                recovery = rs.getBoolean(1);
            }
        }
        List<Import> imports = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT i.id, i.source_server, i.source_account, i.source_username, r.name"
                + " FROM imports i LEFT JOIN realms r ON r.id = i.realm WHERE i.account_id = ? AND i.outcome = 'imported' ORDER BY i.id")) {
            p.setLong(1, i.id);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    imports.add(new Import(rs.getLong(1), rs.getString(2), rs.getLong(3), rs.getString(4), rs.getString(5)));
                }
            }
        }
        return new Account(i.id, i.username, i.formerName, i.createdAt, i.creationIp, session, i.rank,
                ImportPolicy.GROUPS.getOrDefault(i.rank, "unknown"), i.banned, muteExpires, globalMute, characters, former, recovery,
                imports, i.user);
    }

    // ---- changes ----

    /**
     * A new account, made with its character in every realm as a registration there makes it, never logged in, so its
     * first login opens the appearance screen ({@link PgCharacterStore#newCharacters}): the name by registration's rules and free across the deployment, the
     * password hashed as a registration hashes it, the rank a player's. A name only an Admin gives is taken only when
     * {@code adminOnly} says the operator or an Admin gives it ({@link #nameRule(String, boolean)}).
     */
    public Account create(String name, String password, String creationIp) {
        return create(name, password, creationIp, false);
    }

    public Account create(String name, String password, String creationIp, boolean adminOnly) {
        String rule = nameRule(name, adminOnly);
        if (rule != null) {
            throw new Refused(Refusal.RULES, rule);
        }
        String bad = passwordRule(password);
        if (bad != null) {
            throw new Refused(Refusal.RULES, bad);
        }
        String hash = Passwords.hash(name, password, "");
        long created = clock.getAsLong() / 1000;
        List<Message> after = new ArrayList<>();
        db.tx(c -> {
            after.clear();
            if (holder(c, name, 0) != null) {
                throw new Refused(Refusal.TAKEN, name + " is taken");
            }
            long account;
            try {
                account = PgCharacterStore.insertAccount(c, name, Logins.usernameToHash(name), hash, 10, created, creationIp);
            } catch (PgCharacterStore.NameTaken e) {
                throw new Refused(Refusal.TAKEN, name + " is taken");
            }
            announce(c, after, new Wire.Account("", name, "", 10));
            for (Message m : PgCharacterStore.newCharacters(c, account, keys)) {
                within(c, after, m);
            }
            return null;
        });
        flush(after);
        return lookup(name);
    }

    /**
     * A new account owned by the user {@code user}, whose game password it logs in with, as {@link #create} makes one
     * otherwise: the operator's, so no creation bucket or policy applies ({@link Users#createAccount} is the website's).
     */
    public Account createFor(long user, String name, String creationIp, boolean adminOnly) {
        String rule = nameRule(name, adminOnly);
        if (rule != null) {
            throw new Refused(Refusal.RULES, rule);
        }
        long created = clock.getAsLong() / 1000;
        List<Message> after = new ArrayList<>();
        db.tx(c -> {
            after.clear();
            int rank;
            try (PreparedStatement p = c.prepareStatement("SELECT rank FROM users WHERE id = ? FOR UPDATE")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        throw new Refused(Refusal.NOT_FOUND, "no user #" + user);
                    }
                    rank = rs.getInt(1);
                }
            }
            if (holder(c, name, 0) != null) {
                throw new Refused(Refusal.TAKEN, name + " is taken");
            }
            long account;
            try {
                account = PgCharacterStore.insertAccount(c, user, name, Logins.usernameToHash(name), created, creationIp);
            } catch (PgCharacterStore.NameTaken e) {
                throw new Refused(Refusal.TAKEN, name + " is taken");
            }
            announce(c, after, new Wire.Account("", name, "", rank));
            for (Message m : PgCharacterStore.newCharacters(c, account, keys)) {
                within(c, after, m);
            }
            return null;
        });
        flush(after);
        return lookup(name);
    }

    /**
     * The game password of the account's user, which every account of the user logs in with, hashed as a password change
     * hashes it under the user's legacy salt, whoever is online: only a login reads it, and no world writes it back
     * (docs/account-changes.md §4.8). An account change of each of the user's accounts.
     */
    public void setPassword(String name, String password) {
        String bad = passwordRule(password);
        if (bad != null) {
            throw new Refused(Refusal.RULES, bad);
        }
        Row found = db.snapshot(c -> row(c, name));
        if (found == null) {
            throw notFound(name);
        }
        String hash = Passwords.hash(found.username, password, found.salt);
        List<Message> after = new ArrayList<>();
        db.tx(c -> {
            after.clear();
            Row i = row(c, name);
            if (i == null || i.id != found.id || i.user != found.user || !i.salt.equals(found.salt)) {
                throw new Refused(Refusal.RULES, name + " changed while its password was being set: try again");
            }
            AccountRows.changeUser(c, i.user, hash, i.salt, null, "operator", null, "password", "{\"account\": "
                    + Json.write(i.username) + "}", keys, m -> within(c, after, m));
            return null;
        });
        flush(after);
    }

    /**
     * {@code ::setgroup}'s change (Event.java:986-1055) of the account's rank, in every realm: the group by id or by name
     * ignoring case, one of upstream's (Group.java:20-30), and the issuer's limits with the operator as the Owner, so a
     * group must be below the issuer's and the account's group below it too (:1034), tested on the locked row: no one is
     * made an Owner, and no Owner's group changed, unless {@code owner} says the operator means it. A player online takes
     * it where it plays.
     */
    public GroupChange setGroup(String name, String group, boolean owner) {
        int to = group(group);
        return change(c -> {
            Locked a = lock(c, name);
            if (!owner && (to <= OWNER || a.rank <= OWNER)) {
                throw new Refused(Refusal.RULES, to <= OWNER ? "no one is made an Owner without --owner (::setgroup allows it no one)"
                        : a.username + " is an Owner: their group changes only with --owner (::setgroup allows it no one)");
            }
            return a;
        }, new CharacterStore.AccountChange(name, to, null, List.of(), false, "operator", "setgroup", null, null),
                (a, s) -> new GroupChange(s.username(), a.rank, s.rank()));
    }

    /**
     * A ban of the account, in every realm: {@code ::ban}'s ends (Moderator.java, banPlayer: -1 for good, else now plus
     * the minutes), which a login reads as 12 or 11 (LoginRequest.java:254-263). A player online is kicked where its
     * session is held, as upstream's world kicks its own (GameDatabase.java:467-469).
     */
    public Ban ban(String name, long minutes, String by) {
        if (minutes != -1 && minutes <= 0) {
            throw new Refused(Refusal.RULES, "a ban is -1 minutes (for good) or more than 0; unban lifts one");
        }
        long until = minutes == -1 ? -1 : clock.getAsLong() + minutes * 60_000L;
        return change(c -> null, new CharacterStore.AccountChange(name, null, until, List.of(), true, by, "ban", null, null),
                (a, s) -> new Ban(s.banned()));
    }

    /** The account's ban lifted: 1 when it had one, else 0. A player online plays on. */
    public int unban(String name) {
        return change(c -> lock(c, name), new CharacterStore.AccountChange(name, null, 0L, List.of(), false, "operator", "unban", null, null),
                (a, s) -> a.banned == 0 ? 0 : 1);
    }

    /** The account's row as it stood, locked {@code FOR UPDATE}. */
    private record Locked(String username, int rank, long banned) {}

    /**
     * The account's user's row locked first, as every change of a user's state locks it ({@link AccountRows#change}), so
     * the test is made on what the change finds.
     */
    private static Locked lock(Connection c, String name) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT a.username, u.rank, u.banned_until_ms FROM accounts a JOIN users u"
                + " ON u.id = a.user_id WHERE lower(a.username) = lower(?) FOR UPDATE OF u")) {
            p.setString(1, name);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw notFound(name);
                }
                return new Locked(rs.getString(1), rs.getInt(2), rs.getLong(3));
            }
        }
    }

    @FunctionalInterface
    private interface Check {
        Locked run(Connection c) throws SQLException;
    }

    /**
     * The account change {@code change} in one transaction after {@code check}, which may lock the account's row and
     * refuse on what it holds; every running world told as it commits. {@code result} reads {@code check}'s row and the
     * state after.
     */
    private <T> T change(Check check, CharacterStore.AccountChange change,
            java.util.function.BiFunction<Locked, CharacterStore.AccountState, T> result) {
        List<Message> after = new ArrayList<>();
        T t = db.tx(c -> {
            after.clear();
            Locked before = check.run(c);
            CharacterStore.AccountState s = AccountRows.change(c, change, 0, keys, m -> within(c, after, m), null).made()
                    .orElseThrow(() -> notFound(change.username()));
            return result.apply(before, s);
        });
        flush(after);
        return t;
    }

    /** {@code m} on the bus inside {@code c}'s transaction when the bus is the database's, else after it commits. */
    void within(Connection c, List<Message> after, Message m) {
        try {
            if (!deployment.bus().announceWithin(c, m)) {
                after.add(m);
            }
        } catch (SQLException e) {
            throw new fastrsc.backbone.Database.DatabaseException(e);
        }
    }

    /**
     * An offline mute (PlayerModerator.java:293-371) of the account, in every realm: {@code mute_expires} and
     * {@code global_mute} (a regular mute covers global chat too, :303-309), or {@code global_mute} alone, as a Long
     * cache value: -1 for good, 0 lifts it, else now plus the minutes (GameDatabase.java:1108-1127); a key already there
     * keeps its type (MySqlQueries.java updateMute). A player online takes it where it plays.
     */
    public Mute mute(String name, long minutes, boolean globalOnly) {
        if (minutes < -1) {
            throw new Refused(Refusal.RULES, "a mute is -1 minutes (for good), 0 (lifted) or more");
        }
        long until = minutes == -1 || minutes == 0 ? minutes : clock.getAsLong() + minutes * 60_000L;
        List<CharacterStore.KeyChange> keys = new ArrayList<>();
        for (String key : globalOnly ? List.of("global_mute") : List.of("mute_expires", "global_mute")) {
            keys.add(new CharacterStore.KeyChange(key, until, CharacterStore.KeyMode.UPSERT_KEEPING_TYPE, null));
        }
        return change(c -> null, new CharacterStore.AccountChange(name, null, null, keys, false, "operator", "mute", null, null),
                (a, s) -> new Mute(until, globalOnly));
    }

    /**
     * {@code ::rename} of the account (Moderator.java:547-655, UsernameChange.java:35-81): the new name by the
     * rules and free (the account's own in another case is a capitalization change), the account, every friend entry of
     * the old name and every ignore of its hash moved to the new one ({@code renamePlayer}, MySqlGameDatabase.java:179-221),
     * the change among the former names ({@code insertFormerName}, :2838-2852). The former name the account and the
     * friend entries keep is the old name for a voluntary change, else the one the account had (:191-208). A player
     * online is renamed by the world holding it after its final save, as {@code ::rename} renames one (:603-618), and
     * told so there; every world's players listing the account follow in memory. Refused for a clan member, whose clan
     * every clan world holds by name, and while a world whose heartbeat is stale or that is down holds the session. A
     * name only an Admin gives is taken only when {@code adminOnly} says the operator or an Admin gives it
     * ({@link #nameRule(String, boolean)}).
     */
    public Rename rename(String name, String newName, boolean inappropriate, String reason, String by) {
        return rename(name, newName, inappropriate, reason, by, false);
    }

    public Rename rename(String name, String newName, boolean inappropriate, String reason, String by, boolean adminOnly) {
        // Registration's rules, reserved names refused, where upstream's ::rename tests only the length and the name in
        // use (Moderator.java:547-590), a deliberate deviation (design §2, D-reserved-names).
        String rule = nameRule(newName, adminOnly);
        if (rule != null) {
            throw new Refused(Refusal.RULES, rule);
        }
        List<Message> after = new ArrayList<>();
        Rename r = db.tx(c -> {
            after.clear();
            Row found = row(c, name);
            if (found == null) {
                throw notFound(name);
            }
            Held h = lockSession(c, found.id);
            // The name is read again under the lock: a rename between the two reads is no longer this name.
            Row i = row(c, name);
            if (i == null || i.id != found.id) {
                throw notFound(name);
            }
            if (h != null && !h.live) {
                throw new Refused(Refusal.ONLINE, i.username + "'s session is still held by world " + h.world + " (" + h.worldName
                        + "), whose heartbeat is stale or which is down: try again once the deployment frees it (expiry_seconds)");
            }
            String holder = holder(c, newName, i.id);
            if (holder != null) {
                throw new Refused(Refusal.TAKEN, "The name \"" + newName + "\" is already in use.");
            }
            if (newName.equals(i.username)) {
                throw new Refused(Refusal.RULES, i.username + " is already named so");
            }
            try (PreparedStatement p = c.prepareStatement("SELECT c.name FROM clan_members m JOIN clans c ON c.id = m.clan_id"
                    + " WHERE m.account_id = ? AND NOT c.deleted")) {
                p.setLong(1, i.id);
                try (ResultSet rs = p.executeQuery()) {
                    if (rs.next()) {
                        throw new Refused(Refusal.RULES, i.username + " is in the clan " + rs.getString(1)
                                + ", which every clan world holds by name: they leave it before a rename");
                    }
                }
            }
            long oldHash = Logins.usernameToHash(i.username);
            List<Long> listing = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT account_id FROM account_friends WHERE lower(name) = lower(?)"
                    + " UNION SELECT account_id FROM account_ignores WHERE hash = ? ORDER BY 1")) {
                p.setString(1, i.username);
                p.setLong(2, oldHash);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        if (rs.getLong(1) != i.id) {
                            listing.add(rs.getLong(1));
                        }
                    }
                }
            }
            int type = inappropriate ? INAPPROPRIATE : newName.equalsIgnoreCase(i.username) ? CAPITALIZATION : VOLUNTARY;
            String former = type == VOLUNTARY ? i.username : i.formerName;
            long formerHash = former.isEmpty() ? 0 : Logins.usernameToHash(former);
            CharacterStore.Rename spec = new CharacterStore.Rename(0, i.username, newName, former, formerHash, type,
                    clock.getAsLong() / 1000, by, reason == null ? "" : reason);
            if (h != null) {
                // Moderator.java:610-617's lines for the player, told on its world as ::rename tells its own.
                List<String> lines = type == INAPPROPRIATE
                        ? List.of("@whi@Your username was deemed inappropriate by a moderator.",
                                "@whi@Your account will be renamed to @cya@" + newName + "@whi@ next login.",
                                "@whi@Use your new account name, @mag@" + newName + "@whi@ to log in.")
                        : List.of("@whi@You will be renamed from @cya@" + i.username + "@whi@ to @cya@" + newName + "@whi@ next login!",
                                "@whi@Use your new account name, @mag@" + newName + "@whi@ to log in.");
                // Named by one of the account's characters, as the store parks one, so a rename asked again never meets
                // another account that has taken the old name since.
                long character;
                try (PreparedStatement p = c.prepareStatement("SELECT min(id) FROM characters WHERE account_id = ?")) {
                    p.setLong(1, i.id);
                    try (ResultSet rs = p.executeQuery()) {
                        rs.next();
                        character = rs.getLong(1);
                    }
                }
                CharacterStore.Rename named = new CharacterStore.Rename(character, spec.oldName(), spec.newName(), spec.formerName(),
                        spec.formerHash(), spec.changeType(), spec.timeSec(), spec.whoChanged(), spec.reason());
                within(c, after, AccountRows.parked(new fastrsc.server.social.StaffOrder.RenameParked(named, h.world, h.epoch, lines, "")));
                return new Rename(i.username, newName, type, former, true);
            }
            AccountRows.rename(c, i.id, spec, 0, keys, m -> within(c, after, m));
            // A lister's login that read its list before reads it again at its claim; one online follows in memory.
            for (long other : listing) {
                lockSession(c, other);
                moveFreeEpoch(c, other);
            }
            moveEpoch(c, i.id);
            return new Rename(i.username, newName, type, former, false);
        });
        flush(after);
        return r;
    }

    /**
     * A website export verified and imported as {@code ImportCli website} imports one ({@link WebsiteExport}, the
     * importer's rules: one import per source character, the source's bans and mutes ignored, the staff and auction
     * policies), under {@code name}, or the old name when null; a name against the rules or held is refused, for the
     * website to ask for another.
     */
    public Imported importExport(byte[] outerZip, String name) {
        WebsiteExport.Contents export;
        try {
            export = WebsiteExport.fromBytes(outerZip, trusted);
        } catch (WebsiteExport.Refused e) {
            throw new Refused(Refusal.BAD_EXPORT, e.getMessage());
        } catch (java.io.IOException | RuntimeException e) {
            throw new Refused(Refusal.BAD_EXPORT, "the export could not be read: " + e.getMessage());
        }
        NameChooser chosen = (c, refused) -> refused == null ? (name == null || name.isBlank() ? c.username() : name.strip()) : null;
        ImportReport report;
        try {
            report = WebsiteExport.importInto(importer.get(), export, scratch, chosen);
        } catch (java.io.IOException e) {
            throw new IllegalStateException("could not write the export's database under " + scratch, e);
        } catch (SQLException e) {
            throw new Refused(Refusal.BAD_EXPORT, "the export's database could not be read: " + e.getMessage());
        }
        if (report.entries().size() != 1) {
            throw new Refused(Refusal.BAD_EXPORT, "the export holds " + report.entries().size() + " accounts, not one");
        }
        ImportReport.Entry e = report.entries().getFirst();
        if (e.outcome() == ImportReport.Outcome.IMPORTED) {
            String username = db.snapshot(c -> {
                try (PreparedStatement p = c.prepareStatement("SELECT username FROM accounts WHERE id = ?")) {
                    p.setLong(1, e.identityId());
                    try (ResultSet rs = p.executeQuery()) {
                        rs.next();
                        return rs.getString(1);
                    }
                }
            });
            return new Imported(e, username);
        }
        throw new Refused(switch (e.hook()) {
            case "repeat" -> Refusal.REPEAT;
            case "name" -> e.why().contains(" is taken") ? Refusal.TAKEN : Refusal.RULES;
            case "read", "translate" -> Refusal.BAD_EXPORT;
            default -> Refusal.RULES;
        }, "refused at " + e.hook() + ": " + e.why());
    }

    // ---- the account's rows ----

    private record Row(long id, String username, String formerName, String salt, long createdAt, String creationIp, int rank,
            long banned, long user) {}

    private record Held(String username, int world, String worldName, boolean live, long epoch) {}

    /** The account's session row locked, made first if missing; the world holding it, or null for a free session. */
    private Held lockSession(Connection c, long account) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO sessions (account_id) VALUES (?) ON CONFLICT DO NOTHING")) {
            p.setLong(1, account);
            p.executeUpdate();
        }
        try (PreparedStatement p = c.prepareStatement("SELECT s.world, coalesce(w.name, ''), coalesce(w.up AND w.instance = s.instance"
                + " AND w.heartbeat > now() - make_interval(secs => ?), false), a.username, s.epoch FROM sessions s JOIN accounts a"
                + " ON a.id = s.account_id LEFT JOIN worlds w ON w.number = s.world WHERE s.account_id = ? FOR UPDATE OF s")) {
            p.setDouble(1, deployment.expiry().toMillis() / 1000.0);
            p.setLong(2, account);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                int world = rs.getInt(1);
                return rs.wasNull() ? null : new Held(rs.getString(4), world, rs.getString(2), rs.getBoolean(3), rs.getLong(5));
            }
        }
    }

    /** A free session moved on, as {@link #moveEpoch}; one a world holds keeps its epoch, or that world's saves are refused. */
    private static void moveFreeEpoch(Connection c, long account) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE sessions SET epoch = epoch + 1 WHERE account_id = ? AND world IS NULL")) {
            p.setLong(1, account);
            p.executeUpdate();
        }
    }

    /** The session moved on: a login that read the character before this change reads it again at its claim. */
    private static void moveEpoch(Connection c, long account) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE sessions SET epoch = epoch + 1 WHERE account_id = ?")) {
            p.setLong(1, account);
            p.executeUpdate();
        }
    }

    /**
     * The account messages for the running worlds' account indexes: inside {@code c}'s transaction on a bus in the
     * database, else into {@code after}, for {@link #flush} once it commits.
     */
    private void announce(Connection c, List<Message> after, Wire.Account... accounts) throws SQLException {
        for (Wire.Account a : accounts) {
            Message m = Message.of(Message.EVERY_WORLD, Wire.ACCOUNT, Wire.account(a));
            if (!deployment.bus().announceWithin(c, m)) {
                after.add(m);
            }
        }
    }

    void flush(List<Message> after) {
        for (Message m : after) {
            deployment.bus().announce(m);
        }
    }

    private static Row row(Connection c, String name) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT a.id, a.username, a.former_name, u.password_salt, a.created_ws, a.creation_ip,"
                + " u.rank, u.banned_until_ms, u.id FROM accounts a JOIN users u ON u.id = a.user_id WHERE lower(a.username) = lower(?)")) {
            p.setString(1, name);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? new Row(rs.getLong(1), rs.getString(2), rs.getString(3), rs.getString(4), rs.getLong(5),
                        rs.getString(6), rs.getInt(7), rs.getLong(8), rs.getLong(9)) : null;
            }
        }
    }

    /** The name of the account other than {@code except} holding {@code name} or its hash; null for none. */
    private static String holder(Connection c, String name, long except) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT username FROM accounts WHERE (lower(username) = lower(?) OR username_hash = ?)"
                + " AND id <> ?")) {
            p.setString(1, name);
            p.setLong(2, Logins.usernameToHash(name));
            p.setLong(3, except);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? rs.getString(1) : null;
            }
        }
    }

    /** A group by its id or its name, ignoring case, among upstream's (Group.java:20-30, Event.java:1012-1032). */
    static int group(String g) {
        String s = g.strip();
        try {
            int id = Integer.parseInt(s);
            if (ImportPolicy.GROUPS.containsKey(id)) {
                return id;
            }
        } catch (NumberFormatException e) {
            for (Map.Entry<Integer, String> en : ImportPolicy.GROUPS.entrySet()) {
                if (en.getValue().equalsIgnoreCase(s)) {
                    return en.getKey();
                }
            }
        }
        throw new Refused(Refusal.RULES, "Invalid group_id or group_name: " + g + " (one of " + new java.util.TreeMap<>(ImportPolicy.GROUPS) + ")");
    }

    // ---- the world map's sessions ----

    /** The staff row's action of every world map session's start and end. */
    static final String MAP_SESSION = "map_session";
    private static final int MAX_MAP_FIELD = 64;
    private static final int MAX_USER_AGENT = 256;
    /** A session's renewal moves its expiry at most this often, so a busy viewer does not write its row every request. */
    static final long MAP_RENEW_MS = 60_000;
    private static final java.util.regex.Pattern MAP_TOKEN = java.util.regex.Pattern.compile("[A-Za-z0-9_-]{43}");
    private static final java.security.SecureRandom SESSION_IDS = new java.security.SecureRandom();
    /** What a login by a name no account has is checked against, so it costs what a wrong password costs. */
    private static final String NO_ACCOUNT_HASH = Passwords.hash("no account", "no account's password", "");

    /**
     * Which website logins the admin API takes, and how long their sessions last: {@code idle} after the last use,
     * renewed by each use, and {@code max} after the login at most.
     *
     * @param players every user's logins, not only staff members'
     * @param passwordLogins whether a login with an account's name and the game password is taken; off, the sessions such
     *     logins started end at their next resolve, and only a provider's logins sign in
     */
    public record MapPolicy(boolean players, java.time.Duration idle, java.time.Duration max, boolean passwordLogins) {
        public static final java.time.Duration IDLE = java.time.Duration.ofDays(30);
        public static final java.time.Duration MAX = java.time.Duration.ofDays(90);

        public MapPolicy(boolean players, java.time.Duration idle, java.time.Duration max) {
            this(players, idle, max, true);
        }

        /** Staff's logins alone, or every account's, with the default lengths. */
        public static MapPolicy of(boolean players) {
            return new MapPolicy(players, IDLE, MAX);
        }

        public MapPolicy withPasswordLogins(boolean on) {
            return new MapPolicy(players, idle, max, on);
        }
    }

    /**
     * A website session: its id, which logs and its end name; its token, the browser's credential, in the login's answer
     * alone (null elsewhere); when it expires unless used again; its user ({@code userId}) as it is: the name it is shown
     * by (the account's a password login named, else the provider login's display name, else the user's label), whether
     * it is a staff member's (a rank holding any staff capability: {@link StaffRules#staff}, the deployment's rules), the
     * names of every account the user owns (each one's character in every realm bears it), and the staff capabilities it
     * holds now, by the same rules: none for a session that is not staff's, a banned staff member's among them; and how it
     * signed in ({@code via}): a provider's id, or {@code password}.
     */
    public record MapSession(String id, String token, long expiresMs, String username, int group, String groupName, boolean staff,
            List<String> characters, java.util.Set<StaffRules.Capability> capabilities, long userId, String via) {

        public MapSession {
            capabilities = staff ? java.util.Set.copyOf(capabilities) : java.util.Set.of();
        }
    }

    /**
     * A website session as its user stands now: {@code valid} while it would be resolved ({@link #mapResolve}),
     * {@code staff} while it is a staff member's.
     */
    public record MapSessionState(String id, String username, int group, String groupName, boolean staff, boolean valid) {}

    /**
     * A website login with an account's name and its user's game password (docs/2026-11-24-world-map.md §3.2, §6.13,
     * §6.15), checked as a game login checks it ({@link Passwords#check}): of any account, a banned user's too (its session
     * a player's, with no staff capability: a ban refuses the game's login alone), of a staff member's rank unless the
     * policy takes every user's, while the policy takes password logins. It starts the user's session, naming the account
     * and keeping the password's digest so a change of it ends the session: a new random token, of which the {@code
     * website_sessions} row keeps only the SHA-256, and a staff row ({@link #MAP_SESSION}, {@code {"event": "login",
     * "session": <id>, "peer": <the viewer's address>}}). Every other login is refused alike ({@link Refusal#DENIED}), and
     * costs as long: the password is checked first, whatever the account.
     */
    public MapSession mapLogin(String name, String password, String peer, String userAgent, MapPolicy policy) {
        String where = mapField("peer", peer);
        String agent = agent(userAgent);
        if (name == null || password == null) {
            throw new Refused(Refusal.DENIED, "not a staff member's name and password");
        }
        record Login(long id, String username, long user, String hash, String salt, int rank, boolean staff) {}
        Login a = db.snapshot(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT a.id, a.username, u.id, u.password, u.password_salt, u.rank FROM accounts a"
                    + " JOIN users u ON u.id = a.user_id WHERE lower(a.username) = lower(?)")) {
                p.setString(1, name.strip());
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        return null;
                    }
                    int rank = rs.getInt(6);
                    return new Login(rs.getLong(1), rs.getString(2), rs.getLong(3), rs.getString(4), rs.getString(5), rank,
                            StaffRuleRows.read(c).staff(rank));
                }
            }
        });
        // Read trimmed, as every family's login reads it (passwordRule); checked as LoginRequest.java:265 checks it.
        boolean matches;
        if (a == null) {
            Passwords.check(password.strip(), "", NO_ACCOUNT_HASH);
            matches = false;
        } else {
            matches = Passwords.check(password.strip(), a.salt(), a.hash());
        }
        // A ban refuses the game's login, never the website's: a banned user's session is its own, a player's whatever
        // its rank, so it can see why it is banned.
        if (!matches || !policy.passwordLogins() || (!policy.players() && !a.staff())) {
            throw new Refused(Refusal.DENIED, "not a staff member's name and password");
        }
        return start(a.user(), a.id(), null, passwordDigest(a.hash(), a.salt()), a.staff(), where, agent, policy);
    }

    /**
     * A website login by the provider login {@code login} of the user {@code user}, which the caller has just proved (an
     * OAuth grant): a new session as {@link #mapLogin} starts one, naming the login, so unlinking it ends the session.
     * Refused ({@link Refusal#DENIED}) for a login that is not the user's, and for a user who is not staff while the
     * policy takes staff alone.
     */
    public MapSession userLogin(long user, long login, String peer, String userAgent, MapPolicy policy) {
        String where = mapField("peer", peer);
        String agent = agent(userAgent);
        Boolean staff = db.snapshot(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT u.rank FROM users u JOIN user_logins l ON l.user_id = u.id"
                    + " WHERE u.id = ? AND l.id = ?")) {
                p.setLong(1, user);
                p.setLong(2, login);
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next() ? StaffRuleRows.read(c).staff(rs.getInt(1)) : null;
                }
            }
        });
        if (staff == null || (!policy.players() && !staff)) {
            throw new Refused(Refusal.DENIED, "no such login");
        }
        return start(user, null, login, null, staff, where, agent, policy);
    }

    private MapSession start(long user, Long account, Long login, byte[] password, boolean groupStaff, String where, String agent,
            MapPolicy policy) {
        String id = sessionId(16);
        String token = token();
        long now = clock.getAsLong();
        long expires = Math.min(now + policy.idle().toMillis(), now + policy.max().toMillis());
        db.tx(c -> {
            // A renewal never moves expires_ms past the login plus the longest length, so it alone finds every lapsed row;
            // while password logins are off, every session one started has lapsed too, used again or not.
            List<MapRow> lapsed = mapRows(c, "s.expires_ms <= ? OR (? AND s.password_sha256 IS NOT NULL)", p -> {
                p.setLong(1, now);
                p.setBoolean(2, !policy.passwordLogins());
            }, true);
            for (MapRow r : lapsed) {
                String why = r.ended(now, policy);
                endRow(c, r, why != null ? why : "expired");
            }
            try (PreparedStatement p = c.prepareStatement("INSERT INTO website_sessions (id, token_sha256, user_id, account_id, login_id,"
                    + " staff, password_sha256, created_ms, last_seen_ms, expires_ms, peer, user_agent)"
                    + " VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")) {
                p.setString(1, id);
                p.setBytes(2, sha256(token));
                p.setLong(3, user);
                p.setObject(4, account, java.sql.Types.BIGINT);
                p.setObject(5, login, java.sql.Types.BIGINT);
                p.setBoolean(6, groupStaff);
                p.setBytes(7, password);
                p.setLong(8, now);
                p.setLong(9, now);
                p.setLong(10, expires);
                p.setString(11, where);
                p.setString(12, agent);
                p.executeUpdate();
            }
            if (login != null) {
                try (PreparedStatement p = c.prepareStatement("UPDATE user_logins SET last_used_ms = ? WHERE id = ?")) {
                    p.setLong(1, now);
                    p.setLong(2, login);
                    p.executeUpdate();
                }
            }
            return null;
        });
        MapSession s = db.tx(c -> {
            MapRow r = mapRow(c, "s.id = ?", p -> p.setString(1, id), false);
            sessionRow(c, r, mapDetail("login", id, "peer", where));
            return session(r, null, expires, now);
        });
        return new MapSession(s.id(), token, s.expiresMs(), s.username(), s.group(), s.groupName(), s.staff(), s.characters(),
                s.capabilities(), s.userId(), s.via());
    }

    /**
     * The live session whose token is {@code token}, renewed: its expiry moved to {@code idle} from now, never past
     * {@code max} from its login. Null for a token no session has, and for a session that expired or no longer holds,
     * which is ended (its row deleted, and an end staff row written): see {@link MapRow#ended}. A ban ends nothing: it
     * answers the session as staff's no more.
     */
    public MapSession mapResolve(String token, MapPolicy policy) {
        if (token == null || !MAP_TOKEN.matcher(token).matches()) {
            return null;
        }
        byte[] digest = sha256(token);
        return db.tx(c -> {
            MapRow r = mapRow(c, "s.token_sha256 = ?", p -> p.setBytes(1, digest), true);
            if (r == null) {
                return null;
            }
            long now = clock.getAsLong();
            String ended = r.ended(now, policy);
            if (ended != null) {
                endRow(c, r, ended);
                return null;
            }
            long expires = r.expiresMs();
            if (now - r.lastSeenMs() >= MAP_RENEW_MS) {
                expires = Math.min(now + policy.idle().toMillis(), r.createdMs() + policy.max().toMillis());
                try (PreparedStatement p = c.prepareStatement("UPDATE website_sessions SET last_seen_ms = ?, expires_ms = ? WHERE id = ?")) {
                    p.setLong(1, now);
                    p.setLong(2, expires);
                    p.setString(3, r.id());
                    p.executeUpdate();
                }
            }
            return session(r, null, expires, now);
        });
    }

    private MapSession session(MapRow r, String token, long expires, long now) {
        return new MapSession(r.id(), token, expires, r.username(), r.rank(), ImportPolicy.GROUPS.getOrDefault(r.rank(), "unknown"),
                r.staff(now), r.characters(), r.capabilities(), r.user(), r.login() != null ? r.provider() : "password");
    }

    /** The session {@link #mapLogin} started, as its user stands now, read without renewing or ending it. */
    public MapSessionState mapSession(String session, MapPolicy policy) {
        return db.snapshot(c -> {
            MapRow r = mapRow(c, "s.id = ?", p -> p.setString(1, session), false);
            if (r == null) {
                throw new Refused(Refusal.NOT_FOUND, "no map session " + session);
            }
            long now = clock.getAsLong();
            return new MapSessionState(session, r.username(), r.rank(), ImportPolicy.GROUPS.getOrDefault(r.rank(), "unknown"), r.staff(now),
                    r.ended(now, policy) == null);
        });
    }

    /**
     * The staff member whose website session's token is {@code token}, the browser's credential, as its user stands now,
     * for a request from {@code peer}: refused alike ({@link Refusal#DENIED}) for a token no session has and a session
     * that no longer holds ({@link MapRow#ended}), which is left for its next resolve to end. A session's id, which staff
     * rows name, is no credential and makes no actor. Any user's live session is an actor; what it may read is {@link
     * StaffReads}' rules' to say. A banned user's actor holds a player's group, whatever its own: a ban leaves its
     * session, and takes every staff capability.
     */
    public StaffActor staffActor(String token, String peer, MapPolicy policy) {
        String where = mapField("peer", peer);
        if (token == null || !MAP_TOKEN.matcher(token).matches()) {
            throw new Refused(Refusal.DENIED, "no live world map session");
        }
        byte[] digest = sha256(token);
        return db.snapshot(c -> actor(mapRow(c, "s.token_sha256 = ?", p -> p.setBytes(1, digest), false), where, policy));
    }

    /**
     * {@link #staffActor} by the session's id, for the admin API alone, whose caller the shared secret has proved and
     * which names whom it reads for ({@code AdminApi.ACTING_SESSION}): the id is no credential of its own.
     */
    StaffActor staffActorBySession(String session, String peer, MapPolicy policy) {
        String where = mapField("peer", peer);
        if (session == null || session.isBlank()) {
            throw new Refused(Refusal.DENIED, "no live world map session");
        }
        return db.snapshot(c -> actor(mapRow(c, "s.id = ?", p -> p.setString(1, session.strip()), false), where, policy));
    }

    private StaffActor actor(MapRow r, String where, MapPolicy policy) {
        long now = clock.getAsLong();
        if (r == null || r.ended(now, policy) != null) {
            throw new Refused(Refusal.DENIED, "no live world map session");
        }
        return new StaffActor(r.account() == null ? 0 : r.account(), r.user(), r.username(), until(r.banned(), now) ? StaffRules.USER
                : r.rank(), r.id(), where, r.provider(), r.createdMs());
    }

    /**
     * The end of a session {@link #mapLogin} started: its row deleted, and a staff row written ({@link #MAP_SESSION},
     * {@code {"event": "end", "session": <id>, "reason": <why>}}). A session ended before is no longer found.
     */
    public void mapLogout(String session, String reason) {
        String why = mapField("reason", reason);
        db.tx(c -> {
            MapRow r = mapRow(c, "s.id = ?", p -> p.setString(1, session), true);
            if (r == null) {
                throw new Refused(Refusal.NOT_FOUND, "no map session " + session);
            }
            endRow(c, r, why);
            return null;
        });
    }

    /**
     * {@link #mapLogout} of the session whose token is {@code token}, which needs no resolve first, and every browser login
     * token of its user revoked ({@link LoginTokenRows#revokeBrowser}); false when no session has the token.
     */
    public boolean mapLogoutByToken(String token, String reason) {
        String why = mapField("reason", reason);
        if (token == null || !MAP_TOKEN.matcher(token).matches()) {
            return false;
        }
        byte[] digest = sha256(token);
        return db.tx(c -> {
            MapRow r = mapRow(c, "s.token_sha256 = ?", p -> p.setBytes(1, digest), true);
            if (r == null) {
                return false;
            }
            endRow(c, r, why);
            LoginTokenRows.revokeBrowser(c, r.user());
            return true;
        });
    }

    /**
     * A login token of each account named, minted by the operator for bots that open their channels with one
     * (docs/bot-transport.md §4), each opening logins in every realm for {@code validMs} from now and as long again after
     * each use; by name as given, in order. Refused, with nothing minted, when a name is no account.
     */
    public java.util.LinkedHashMap<String, String> mintLoginTokens(List<String> names, long validMs) {
        return db.tx(c -> {
            java.util.LinkedHashMap<String, String> out = new java.util.LinkedHashMap<>();
            for (String name : names) {
                try (java.sql.PreparedStatement p = c.prepareStatement("SELECT id, user_id FROM accounts WHERE lower(username) = lower(?)")) {
                    p.setString(1, name);
                    try (java.sql.ResultSet r = p.executeQuery()) {
                        if (!r.next()) {
                            throw new Refused(Refusal.NOT_FOUND, "no account " + name);
                        }
                        out.put(name, LoginTokenRows.mintFor(c, r.getLong(2), r.getLong(1), validMs, validMs));
                    }
                }
            }
            return out;
        });
    }

    /**
     * Every website session of the user {@code user} ended, as {@link #mapLogout} ends one, and every login token of the
     * user revoked, the launcher's and runners' sessions among them; the characters those tokens logged in are kicked
     * where they play (docs/launcher.md §5.3). How many website sessions.
     */
    public int logoutUser(long user, String reason) {
        String why = mapField("reason", reason);
        List<String> kicked = new ArrayList<>();
        int n = db.tx(c -> {
            kicked.clear();
            List<MapRow> rows = mapRows(c, "s.user_id = ?", p -> p.setLong(1, user), true);
            kicked.addAll(LoginTokenRows.openedBy(c, "t.user_id = ?", p -> p.setLong(1, user)));
            for (MapRow r : rows) {
                endRow(c, r, why);
            }
            LoginTokenRows.revokeAll(c, user);
            return rows.size();
        });
        launchers.kick(kicked, "log out everywhere");
        return n;
    }

    /**
     * The website session {@code session} of user {@code user} ended, as {@link #mapLogout} ends one, and the characters
     * the browser tokens it minted logged in kicked where they play; false for none of theirs.
     */
    public boolean endSessionOf(long user, String session, String reason) {
        String why = mapField("reason", reason);
        List<String> kicked = new ArrayList<>();
        boolean ended = db.tx(c -> {
            kicked.clear();
            MapRow r = mapRow(c, "s.id = ?", p -> p.setString(1, session), true);
            if (r == null || r.user() != user) {
                return false;
            }
            kicked.addAll(LoginTokenRows.openedBy(c, "t.website_session = ?", p -> p.setString(1, session)));
            endRow(c, r, why);
            return true;
        });
        launchers.kick(kicked, "session revoked");
        return ended;
    }

    /**
     * The account's player kicked where its session is held, as {@code ::kick} kicks (once it can leave), {@code by} the
     * staff row's issuer; offline, nothing but the row. Refused for no such account ({@link Refusal#NOT_FOUND}).
     */
    public int kick(String name, String by) {
        return change(c -> lock(c, name), new CharacterStore.AccountChange(name, null, null, List.of(), true, by, "kick", null, null),
                (a, s) -> 1);
    }

    /** Every website session of the user {@code user} signed in with the login {@code login} ended. */
    static void endLoginSessions(Connection c, long user, long login, String reason) throws SQLException {
        for (MapRow r : mapRows(c, "s.user_id = ? AND s.login_id = ?", p -> {
            p.setLong(1, user);
            p.setLong(2, login);
        }, true)) {
            endRow(c, r, reason);
        }
    }

    /** A user's live website session, as its own page lists it. */
    public record UserSession(String id, long createdMs, long lastSeenMs, long expiresMs, String peer, String userAgent, String via) {}

    /** The user's website sessions that hold now, newest first. */
    public List<UserSession> sessionsOf(long user, MapPolicy policy) {
        long now = clock.getAsLong();
        return db.snapshot(c -> {
            List<UserSession> out = new ArrayList<>();
            for (MapRow r : mapRows(c, "s.user_id = ?", p -> p.setLong(1, user), false)) {
                if (r.ended(now, policy) == null) {
                    out.add(new UserSession(r.id(), r.createdMs(), r.lastSeenMs(), r.expiresMs(), r.peer(), r.userAgent(),
                            r.login() != null ? r.provider() : "password"));
                }
            }
            out.sort(java.util.Comparator.comparingLong(UserSession::createdMs).reversed());
            return out;
        });
    }

    /**
     * A session's row and its user's as it stands now.
     *
     * @param account the account a password login named, null for a provider's
     * @param accountUser that account's user now, which is the session's while the account stays the user's
     * @param staffAtLogin whether the user's rank was a staff member's at the login, a ban aside
     * @param passwordAtLogin a password login's digest of the game password then; null for a provider's
     * @param groupStaff whether the user's rank is a staff member's under the deployment's rules now, a ban aside
     */
    private record MapRow(String id, long user, Long account, Long accountUser, Long login, String provider, boolean staffAtLogin,
            byte[] passwordAtLogin, long createdMs, long lastSeenMs, long expiresMs, String username, int rank, long banned, String hash,
            String salt, String peer, String userAgent, List<String> characters, boolean groupStaff,
            java.util.Set<StaffRules.Capability> capabilities) {

        /** Whether the session is staff's at {@code now}: its rank's, and no ban holding the user. */
        boolean staff(long now) {
            return groupStaff && !until(banned, now);
        }

        /** Why the session no longer holds at {@code now}; null while it does. */
        String ended(long now, MapPolicy policy) {
            if (now >= expiresMs || now >= createdMs + policy.max().toMillis()) {
                return "expired";
            }
            if (passwordAtLogin != null && !java.security.MessageDigest.isEqual(passwordAtLogin, passwordDigest(hash, salt))) {
                return "revoked: password changed";
            }
            if (account != null && (accountUser == null || accountUser != user)) {
                return "revoked: account moved";
            }
            if (groupStaff != staffAtLogin) {
                return "revoked: group changed";
            }
            if (!groupStaff && !policy.players()) {
                return "revoked: staff only";
            }
            if (passwordAtLogin != null && !policy.passwordLogins()) {
                return "revoked: password logins off";
            }
            return null;
        }
    }

    @FunctionalInterface
    private interface Bind {
        void on(PreparedStatement p) throws SQLException;
    }

    private static MapRow mapRow(Connection c, String where, Bind bind, boolean lock) throws SQLException {
        List<MapRow> rows = mapRows(c, where, bind, lock);
        return rows.isEmpty() ? null : rows.getFirst();
    }

    private static List<MapRow> mapRows(Connection c, String where, Bind bind, boolean lock) throws SQLException {
        List<MapRow> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT s.id, s.user_id, s.account_id, a.user_id, s.login_id, l.provider, s.staff,"
                + " s.password_sha256, s.created_ms, s.last_seen_ms, s.expires_ms, coalesce(a.username, nullif(l.display_name, ''),"
                + " nullif(l.username, ''), u.label), u.rank, u.banned_until_ms, u.password, u.password_salt, s.peer, s.user_agent,"
                + " ARRAY(SELECT o.username FROM accounts o WHERE o.user_id = s.user_id ORDER BY lower(o.username))"
                + " FROM website_sessions s JOIN users u ON u.id = s.user_id LEFT JOIN accounts a ON a.id = s.account_id"
                + " LEFT JOIN user_logins l ON l.id = s.login_id WHERE " + where + " ORDER BY s.id" + (lock ? " FOR UPDATE OF s" : ""))) {
            bind.on(p);
            try (ResultSet rs = p.executeQuery()) {
                StaffRules rules = null;
                while (rs.next()) {
                    if (rules == null) {
                        rules = StaffRuleRows.read(c);
                    }
                    int rank = rs.getInt(13);
                    out.add(new MapRow(rs.getString(1), rs.getLong(2), (Long) rs.getObject(3), (Long) rs.getObject(4),
                            (Long) rs.getObject(5), rs.getString(6), rs.getBoolean(7), rs.getBytes(8), rs.getLong(9), rs.getLong(10),
                            rs.getLong(11), rs.getString(12), rank, rs.getLong(14), rs.getString(15), rs.getString(16), rs.getString(17),
                            rs.getString(18), List.of((String[]) rs.getArray(19).getArray()), rules.staff(rank), rules.held(rank)));
                }
            }
        }
        return out;
    }

    private static void endRow(Connection c, MapRow r, String reason) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("DELETE FROM website_sessions WHERE id = ?")) {
            p.setString(1, r.id());
            p.executeUpdate();
        }
        sessionRow(c, r, mapDetail("end", r.id(), "reason", reason));
    }

    /** A session's staff row: by the user, of the account a password login named. */
    private static void sessionRow(Connection c, MapRow r, String detail) throws SQLException {
        AccountRows.staffRow(c, 0, r.account(), r.username(), r.account(), r.user(), r.user(), MAP_SESSION, detail);
    }

    private static String agent(String userAgent) {
        return userAgent == null ? "" : userAgent.length() > MAX_USER_AGENT ? userAgent.substring(0, MAX_USER_AGENT) : userAgent;
    }

    /** A ban a login is refused for (LoginRequest.java:254-263): for good, or until a time to come. */
    private boolean banned(long until) {
        return until(until, clock.getAsLong());
    }

    private static boolean until(long until, long now) {
        return until == -1 || until > now;
    }

    private static String mapField(String key, String value) {
        if (value == null || value.isBlank() || value.length() > MAX_MAP_FIELD) {
            throw new Refused(Refusal.RULES, key + " is 1 to " + MAX_MAP_FIELD + " characters");
        }
        return value;
    }

    private static String mapDetail(String event, String session, String key, String value) {
        Map<String, Object> d = new java.util.LinkedHashMap<>();
        d.put("event", event);
        d.put("session", session);
        d.put(key, value);
        return Json.write(d);
    }

    private static String sessionId(int bytes) {
        byte[] b = new byte[bytes];
        SESSION_IDS.nextBytes(b);
        return java.util.HexFormat.of().formatHex(b);
    }

    /** A session's token: 256 random bits, URL-safe base64 without padding, 43 characters. */
    private static String token() {
        byte[] b = new byte[32];
        SESSION_IDS.nextBytes(b);
        return java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(b);
    }

    private static byte[] sha256(String s) {
        try {
            return java.security.MessageDigest.getInstance("SHA-256").digest(s.getBytes(java.nio.charset.StandardCharsets.UTF_8));
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /** What a session keeps of its account's password: the SHA-256 of the stored hash and salt, never the hash itself. */
    private static byte[] passwordDigest(String hash, String salt) {
        return sha256(hash + "\n" + salt);
    }

    /**
     * Registration's password length (CharacterCreateRequest.java:166), and no space at either end, which no login
     * keeps: every family's login reads its password trimmed.
     */
    public static String passwordRule(String password) {
        if (password == null || password.length() < 4 || password.length() > 20) {
            return "a password is 4 to 20 characters";
        }
        if (!password.strip().equals(password)) {
            return "a password has no space at either end";
        }
        return null;
    }

    private static long longOf(String v) {
        if (v == null) {
            return 0;
        }
        try {
            return Long.parseLong(v.trim());
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    private static Refused notFound(String name) {
        return new Refused(Refusal.NOT_FOUND, "no account is named " + name);
    }
}
