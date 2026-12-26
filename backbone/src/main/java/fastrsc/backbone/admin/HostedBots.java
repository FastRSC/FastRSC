package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * A user's hosted bots as their owner wants them (docs/hosted-engine.md §12.2): a character of theirs assigned a script
 * compiled from their files, on a world of its realm, running or stopped. A start takes the user's row first and holds
 * them to their online limit in the bot's realm by the login's own count ({@code online_accounts}, V37): their other
 * characters logged in there however they logged in (a client, the launcher's link, a hosted seat), and their other
 * characters' bots wanted running there, which will log in; the world's login holds the limit again as the bot logs
 * in. The realm's JVMs read the rows ({@code HostedDesired}) and say what became of each. A bot's program is of the
 * bot API version it was compiled for: one of another than {@link #API} is not run. The website compiles a bot again
 * as its script changes, a deploy's or its owner's (docs/hosted-engine.md §12.4): a new program, or why its owner's
 * latest version does not compile, written only on the row as it was read; a bot of an earlier API from its own
 * sources migrated, their texts before the last migration kept, or stopped, faulted with why.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
public final class HostedBots {

    /**
     * The bot API version this build's engine runs: bot-lang-rs/compile/src/migrate.rs's {@code API_VERSION}, which the
     * compiler's every answer names (bot-lang-rs/compile/tests/migrate.rs holds them equal).
     */
    public static final int API = 12;

    /**
     * A script compiled for {@link #API}: its IR, the IR's SHA-256, what its bot cares about, the version of each file
     * it read, and the texts it read, by path.
     */
    public record Compiled(String ir, byte[] sha256, int interests, Map<String, Long> files, Map<String, String> sources) {
        public Compiled {
            if (sha256.length != 32) {
                throw new IllegalArgumentException("a SHA-256 of " + sha256.length + " bytes");
            }
            files = Map.copyOf(files);
            sources = Map.copyOf(sources);
        }
    }

    /** A bot whose program is of an earlier bot API than {@link #API}: its character, entry, sources and version. */
    public record Behind(long character, String entry, Map<String, String> sources, int api) {}

    /**
     * A bot's script as it was assigned: its character, entry, the versions of the files it was compiled from and their
     * texts, by path, its program's bot API version and SHA-256 (hex), and the newest version of its owner's files when
     * their latest version of the script was last found not to compile, 0 for none since it was compiled.
     */
    public record Assigned(long character, String entry, Map<String, Long> files, Map<String, String> sources, int api,
            String program, long tried) {
        /** As a bot of an earlier bot API, for {@link #migrated} and {@link #stuck}. */
        public Behind behind() {
            return new Behind(character, entry, sources, api);
        }
    }

    /**
     * A bot as its owner sees it: its character's realm and name, its world, its script's entry and the versions of the
     * files it was compiled from, whether it is wanted running, its generation, its state as its JVM last said it
     * ({@code starting}, {@code running}, {@code faulted}, {@code stopped}), why, and since when (epoch ms), its program's
     * bot API version; why its owner's latest version of its script does not run, in their words ("" for none: it runs
     * what its files hold); and the status its script last set, as it stopped, its JSON ({@code
     * fastrsc.server.net.BotNotes#resolved}), null for none or while it runs.
     */
    public record Bot(String realm, String character, int world, String entry, Map<String, Long> files, String program,
            boolean running, long generation, String state, String reason, long stateMs, int api, String updateError,
            String lastStatus) {}

    private final Database db;
    /** The deployment's session expiry: a world whose heartbeat is older holds no live session. */
    private final Duration expiry;

    HostedBots(Database db, Duration expiry) {
        this.db = db;
        this.expiry = expiry;
    }

    /** How many of the user's bots are wanted running; {@link HostedRefused#NOT_FOUND} for no such user. */
    public long running(long user) {
        return db.snapshot(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT (SELECT count(*) FROM hosted_bots h WHERE h.user_id = u.id"
                    + " AND h.desired = 'running') FROM users u WHERE u.id = ?")) {
                p.setLong(1, user);
                try (ResultSet r = p.executeQuery()) {
                    if (!r.next()) {
                        throw HostedRefused.notFound("no such user");
                    }
                    return r.getLong(1);
                }
            }
        });
    }

    /** The user's bots, by realm and name. */
    public List<Bot> list(long user) {
        return db.snapshot(c -> {
            List<Bot> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement(SELECT + " WHERE h.user_id = ? ORDER BY r.name, lower(a.username)")) {
                p.setLong(1, user);
                try (ResultSet r = p.executeQuery()) {
                    while (r.next()) {
                        out.add(bot(r));
                    }
                }
            }
            return out;
        });
    }

    /**
     * The user's bots of realm {@code realm} whose characters' names, lowercased, are in {@code names}, by name: {@link
     * #list}'s, as their realm's JVM sends them to the user's pages.
     */
    public static List<Bot> list(Connection c, long user, short realm, java.util.Set<String> names) throws SQLException {
        List<Bot> out = new ArrayList<>();
        try (PreparedStatement p = c.prepareStatement(SELECT + " WHERE h.user_id = ? AND h.realm = ? ORDER BY lower(a.username)")) {
            p.setLong(1, user);
            p.setShort(2, realm);
            try (ResultSet r = p.executeQuery()) {
                while (r.next()) {
                    Bot b = bot(r);
                    if (names.contains(b.character().toLowerCase(java.util.Locale.ROOT))) {
                        out.add(b);
                    }
                }
            }
        }
        return out;
    }

    /** How many of the user's bots are wanted running, of every realm: {@link #running}'s. */
    public static long running(Connection c, long user) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT count(*) FROM hosted_bots WHERE user_id = ? AND desired = 'running'")) {
            p.setLong(1, user);
            try (ResultSet r = p.executeQuery()) {
                r.next();
                return r.getLong(1);
            }
        }
    }

    /** The user's bot of character {@code character} of realm {@code realm}; {@link HostedRefused#NOT_FOUND} for none. */
    public Bot get(long user, String realm, String character) {
        Bot b = db.snapshot(c -> find(c, user, realm, character));
        if (b == null) {
            throw HostedRefused.notFound("no bot of yours is " + character + " in " + realm);
        }
        return b;
    }

    private static final String SELECT = "SELECT r.name, a.username, h.world, h.entry,"
            + " ARRAY(SELECT f.key FROM jsonb_each_text(h.files) f ORDER BY f.key COLLATE \"C\"),"
            + " ARRAY(SELECT f.value::bigint FROM jsonb_each_text(h.files) f ORDER BY f.key COLLATE \"C\"), h.ir_sha256, h.desired, h.generation,"
            + " h.state, h.reason, (extract(epoch FROM h.state_at) * 1000)::bigint, h.api,"
            + " h.update_error, h.last_status FROM hosted_bots h"
            + " JOIN characters ch ON ch.id = h.character_id JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = h.realm";

    private static Bot find(Connection c, long user, String realm, String character) throws SQLException {
        try (PreparedStatement p = c.prepareStatement(SELECT + " WHERE h.user_id = ? AND r.name = ? AND lower(a.username) = lower(?)")) {
            p.setLong(1, user);
            p.setString(2, realm);
            p.setString(3, character);
            try (ResultSet r = p.executeQuery()) {
                return r.next() ? bot(r) : null;
            }
        }
    }

    private static Bot bot(ResultSet r) throws SQLException {
        String[] paths = (String[]) r.getArray(5).getArray();
        Long[] versions = (Long[]) r.getArray(6).getArray();
        Map<String, Long> files = new LinkedHashMap<>();
        for (int i = 0; i < paths.length; i++) {
            files.put(paths[i], versions[i]);
        }
        return new Bot(r.getString(1), r.getString(2), r.getInt(3), r.getString(4), files, HexFormat.of().formatHex(r.getBytes(7)),
                r.getString(8).equals("running"), r.getLong(9), r.getString(10), r.getString(11), r.getLong(12), r.getInt(13),
                r.getString(14), r.getString(15));
    }

    /** The user's character {@code character} of realm {@code realm}: its id, and its realm's; null for none of theirs. */
    private static long[] character(Connection c, long user, String realm, String character) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT ch.id, ch.realm FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                + " JOIN realms r ON r.id = ch.realm WHERE a.user_id = ? AND r.name = ? AND lower(a.username) = lower(?)")) {
            p.setLong(1, user);
            p.setString(2, realm);
            p.setString(3, character);
            try (ResultSet r = p.executeQuery()) {
                return r.next() ? new long[] {r.getLong(1), r.getLong(2)} : null;
            }
        }
    }

    /**
     * Assigns {@code compiled}, from the user's file {@code entry}, to their character {@code character} of realm {@code
     * realm}, to run on world {@code world} of that realm: a new bot stopped, or the bot's new program, which a bot
     * running runs from its next tick (a new generation). {@code address} is the user's, as the website recorded the
     * request, which the bot's seat logs in from.
     */
    public Bot assign(long user, String realm, String character, int world, String entry, Compiled compiled, String address) {
        return db.tx(c -> {
            lockUser(c, user);
            long[] ch = assignable(c, user, realm, character, world);
            try (PreparedStatement p = c.prepareStatement("INSERT INTO hosted_bots (character_id, user_id, realm, world, entry, files, ir,"
                    + " ir_sha256, interests, sources, api, address) VALUES (?, ?, ?, ?, ?, jsonb_object(?::text[], ?::text[]), ?, ?, ?,"
                    + " jsonb_object(?::text[], ?::text[]), ?, ?) ON CONFLICT (character_id) DO UPDATE SET address = excluded.address,"
                    + " world = excluded.world, entry = excluded.entry, files = excluded.files, ir = excluded.ir, ir_sha256 = excluded.ir_sha256,"
                    + " interests = excluded.interests, sources = excluded.sources, api = excluded.api, original_sources = NULL,"
                    + " original_api = NULL, update_error = '', update_version = 0, updated_at = now(), generation = hosted_bots.generation"
                    + " + CASE WHEN hosted_bots.ir_sha256 = excluded.ir_sha256 AND hosted_bots.world = excluded.world THEN 0 ELSE 1 END")) {
                p.setLong(1, ch[0]);
                p.setLong(2, user);
                p.setShort(3, (short) ch[1]);
                p.setInt(4, world);
                p.setString(5, entry);
                List<String> paths = new ArrayList<>(compiled.files().keySet());
                List<String> versions = new ArrayList<>();
                for (String f : paths) {
                    versions.add(Long.toString(compiled.files().get(f)));
                }
                p.setArray(6, c.createArrayOf("text", paths.toArray()));
                p.setArray(7, c.createArrayOf("text", versions.toArray()));
                p.setString(8, compiled.ir());
                p.setBytes(9, compiled.sha256());
                p.setInt(10, compiled.interests());
                setSources(c, p, 11, compiled.sources());
                p.setInt(13, API);
                p.setString(14, address);
                p.executeUpdate();
            }
            return find(c, user, realm, character);
        });
    }

    private static void setSources(Connection c, PreparedStatement p, int at, Map<String, String> sources) throws SQLException {
        List<String> paths = new ArrayList<>(sources.keySet());
        p.setArray(at, c.createArrayOf("text", paths.toArray()));
        p.setArray(at + 1, c.createArrayOf("text", paths.stream().map(sources::get).toArray()));
    }

    /**
     * The users with a bot to bring up to date at the website's start, by id: one of an earlier bot API than {@link
     * #API}, one of an example ({@code examples/…}), whose text a build ships, and one compiled from a version of a file
     * of theirs they no longer have.
     */
    public List<Long> stale() {
        return db.snapshot(c -> {
            List<Long> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT DISTINCT h.user_id FROM hosted_bots h WHERE h.api < ?"
                    + " OR h.entry LIKE 'examples/%' OR EXISTS (SELECT 1 FROM jsonb_each_text(h.files) f LEFT JOIN script_files s"
                    + " ON s.user_id = h.user_id AND s.path = f.key WHERE f.key NOT LIKE 'examples/%'"
                    + " AND s.version IS DISTINCT FROM f.value::bigint) ORDER BY h.user_id")) {
                p.setInt(1, API);
                try (ResultSet r = p.executeQuery()) {
                    while (r.next()) {
                        out.add(r.getLong(1));
                    }
                }
            }
            return out;
        });
    }

    /** The user's bots' scripts as they were assigned, by character. */
    public List<Assigned> assigned(long user) {
        return db.snapshot(c -> {
            List<Assigned> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT character_id, entry,"
                    + " ARRAY(SELECT f.key FROM jsonb_each_text(files) f ORDER BY f.key COLLATE \"C\"),"
                    + " ARRAY(SELECT f.value::bigint FROM jsonb_each_text(files) f ORDER BY f.key COLLATE \"C\"),"
                    + " ARRAY(SELECT s.key FROM jsonb_each_text(sources) s ORDER BY s.key COLLATE \"C\"),"
                    + " ARRAY(SELECT s.value FROM jsonb_each_text(sources) s ORDER BY s.key COLLATE \"C\"), api,"
                    + " encode(ir_sha256, 'hex'), update_version FROM hosted_bots WHERE user_id = ? ORDER BY character_id")) {
                p.setLong(1, user);
                try (ResultSet r = p.executeQuery()) {
                    while (r.next()) {
                        String[] paths = (String[]) r.getArray(3).getArray();
                        Long[] versions = (Long[]) r.getArray(4).getArray();
                        Map<String, Long> files = new LinkedHashMap<>();
                        for (int i = 0; i < paths.length; i++) {
                            files.put(paths[i], versions[i]);
                        }
                        String[] sourcePaths = (String[]) r.getArray(5).getArray();
                        String[] texts = (String[]) r.getArray(6).getArray();
                        Map<String, String> sources = new LinkedHashMap<>();
                        for (int i = 0; i < sourcePaths.length; i++) {
                            sources.put(sourcePaths[i], texts[i]);
                        }
                        out.add(new Assigned(r.getLong(1), r.getString(2), files, sources, r.getInt(7), r.getString(8), r.getLong(9)));
                    }
                }
            }
            return out;
        });
    }

    /** The row of bot {@code was} as it was read: its script not assigned again since. */
    private static final String AS_READ = " WHERE character_id = ? AND entry = ? AND api = ? AND ir_sha256 = decode(?, 'hex')"
            + " AND files = jsonb_object(?::text[], ?::text[])";

    private static void setAsRead(Connection c, PreparedStatement p, int at, Assigned was) throws SQLException {
        p.setLong(at, was.character());
        p.setString(at + 1, was.entry());
        p.setInt(at + 2, was.api());
        p.setString(at + 3, was.program());
        setFiles(c, p, at + 4, was.files());
    }

    private static void setFiles(Connection c, PreparedStatement p, int at, Map<String, Long> files) throws SQLException {
        List<String> paths = new ArrayList<>(files.keySet());
        p.setArray(at, c.createArrayOf("text", paths.toArray()));
        p.setArray(at + 1, c.createArrayOf("text", paths.stream().map(f -> Long.toString(files.get(f))).toArray()));
    }

    /**
     * Bot {@code was} given {@code compiled}, its script compiled again from its files as they are now: a bot running
     * runs it from its next tick (a new generation, where the IR changed), as an assign's. Nothing where the bot was
     * assigned again since {@code was} was read.
     */
    public void updated(Assigned was, Compiled compiled) {
        db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE hosted_bots SET files = jsonb_object(?::text[], ?::text[]),"
                    + " sources = jsonb_object(?::text[], ?::text[]), api = ?, ir = ?,"
                    + " generation = generation + CASE WHEN ir_sha256 = ? THEN 0 ELSE 1 END, ir_sha256 = ?, interests = ?,"
                    + " original_sources = NULL, original_api = NULL, update_error = '', update_version = 0, updated_at = now()"
                    + AS_READ)) {
                setFiles(c, p, 1, compiled.files());
                setSources(c, p, 3, compiled.sources());
                p.setInt(5, API);
                p.setString(6, compiled.ir());
                p.setBytes(7, compiled.sha256());
                p.setBytes(8, compiled.sha256());
                p.setInt(9, compiled.interests());
                setAsRead(c, p, 10, was);
                p.executeUpdate();
            }
            return null;
        });
    }

    /**
     * Bot {@code was} left on the program it has, its owner's latest version of its script not compiling for {@code why},
     * tried with their files' newest version {@code tried}. Nothing where the bot was assigned again since {@code was}
     * was read.
     */
    public void notUpdated(Assigned was, String why, long tried) {
        db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE hosted_bots SET update_error = ?, update_version = ?" + AS_READ)) {
                p.setString(1, why);
                p.setLong(2, tried);
                setAsRead(c, p, 3, was);
                p.executeUpdate();
            }
            return null;
        });
    }

    /**
     * Bot {@code was}'s program compiled again for {@link #API} from its sources migrated, {@code compiled}: a bot
     * running runs it from its next tick (a new generation, where the IR changed). Its sources before this migration are
     * kept. Nothing where the bot was assigned again since {@code was} was read.
     */
    public void migrated(Behind was, Compiled compiled) {
        db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE hosted_bots SET original_sources = sources, original_api = api,"
                    + " sources = jsonb_object(?::text[], ?::text[]), api = ?, ir = ?,"
                    + " generation = generation + CASE WHEN ir_sha256 = ? THEN 0 ELSE 1 END, ir_sha256 = ?, interests = ?,"
                    + " updated_at = now() WHERE character_id = ? AND api = ?")) {
                setSources(c, p, 1, compiled.sources());
                p.setInt(3, API);
                p.setString(4, compiled.ir());
                p.setBytes(5, compiled.sha256());
                p.setBytes(6, compiled.sha256());
                p.setInt(7, compiled.interests());
                p.setLong(8, was.character());
                p.setInt(9, was.api());
                p.executeUpdate();
            }
            return null;
        });
    }

    /**
     * Bot {@code was} left of its bot API, its sources not migrated or not compiled for {@code why}: wanted running no
     * more, faulted with why, as its owner sees it. Nothing where the bot was assigned again since {@code was} was read.
     */
    public void stuck(Behind was, String why) {
        db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE hosted_bots SET desired = 'stopped', state = 'faulted', reason = ?,"
                    + " state_at = CASE WHEN state = 'faulted' AND reason = ? THEN state_at ELSE now() END, updated_at = now()"
                    + " WHERE character_id = ? AND api = ?")) {
                p.setString(1, why);
                p.setString(2, why);
                p.setLong(3, was.character());
                p.setInt(4, was.api());
                p.executeUpdate();
            }
            return null;
        });
    }

    /**
     * Whether the user's character {@code character} of realm {@code realm} may be assigned a script on world {@code
     * world}: refused as {@link HostedRefused#NOT_FOUND} for no such character of theirs and {@link HostedRefused#RULES}
     * for a world not of its realm, before a compile is spent on it.
     */
    public void check(long user, String realm, String character, int world) {
        db.snapshot(c -> assignable(c, user, realm, character, world));
    }

    private static long[] assignable(Connection c, long user, String realm, String character, int world) throws SQLException {
        long[] ch = character(c, user, realm, character);
        if (ch == null) {
            throw HostedRefused.notFound("no character of yours is " + character + " in " + realm);
        }
        try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM worlds WHERE number = ? AND realm = ?")) {
            p.setInt(1, world);
            p.setLong(2, ch[1]);
            try (ResultSet r = p.executeQuery()) {
                if (!r.next()) {
                    throw HostedRefused.rules("no world " + world + " in " + realm);
                }
            }
        }
        return ch;
    }

    /**
     * Starts the user's bot of {@code character}: wanted running from now on, a new generation, its state {@code
     * starting}. Refused as {@link HostedRefused#ONLINE_LIMIT} where the user has as many other characters in the realm
     * as their online limit, counted as the world's login counts them ({@code online_admits}), their other bots wanted
     * running there with them; a character logged in already is let attach, so it counts nothing more. A staff member's
     * rank is held to no online limit, as the world's login holds it to none. {@code address} is the user's, as the website
     * recorded the request, which the bot's seat logs in from.
     */
    public Bot start(long user, String realm, String character, String address) {
        return db.tx(c -> {
            int[] limits = lockUser(c, user);
            Bot b = find(c, user, realm, character);
            if (b == null) {
                throw HostedRefused.notFound("no bot of yours is " + character + " in " + realm);
            }
            if (b.running()) {
                return b;
            }
            long[] ch = character(c, user, realm, character);
            if (limits[0] >= 8) {
                long others = others(c, user, ch[0], ch[1]);
                if (others >= limits[1]) {
                    throw new HostedRefused(409, HostedRefused.ONLINE_LIMIT, "you have at most " + limits[1] + " characters online in "
                            + realm + " at once, your running bots counted", Map.of("onlineLimit", limits[1], "online", others));
                }
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE hosted_bots SET desired = 'running', generation = generation + 1,"
                    + " state = 'starting', reason = '', state_at = now(), updated_at = now(), address = ? WHERE character_id = ?")) {
                p.setString(1, address);
                p.setLong(2, ch[0]);
                p.executeUpdate();
            }
            return find(c, user, realm, character);
        });
    }

    /** Stops the user's bot of {@code character}: wanted running no more; it logs out by the normal rules. */
    public Bot stop(long user, String realm, String character) {
        return db.tx(c -> {
            long[] ch = character(c, user, realm, character);
            if (ch == null || find(c, user, realm, character) == null) {
                throw HostedRefused.notFound("no bot of yours is " + character + " in " + realm);
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE hosted_bots SET desired = 'stopped', updated_at = now(),"
                    + " state = CASE WHEN state = 'starting' THEN 'stopped' ELSE state END,"
                    + " state_at = CASE WHEN state = 'starting' THEN now() ELSE state_at END WHERE character_id = ? AND desired = 'running'")) {
                p.setLong(1, ch[0]);
                p.executeUpdate();
            }
            return find(c, user, realm, character);
        });
    }

    /** The user's bot of {@code character} gone, stopped first where it runs. */
    public void remove(long user, String realm, String character) {
        db.tx(c -> {
            long[] ch = character(c, user, realm, character);
            int n = 0;
            if (ch != null) {
                try (PreparedStatement p = c.prepareStatement("DELETE FROM hosted_bots WHERE character_id = ? AND user_id = ?")) {
                    p.setLong(1, ch[0]);
                    p.setLong(2, user);
                    n = p.executeUpdate();
                }
            }
            if (n == 0) {
                throw HostedRefused.notFound("no bot of yours is " + character + " in " + realm);
            }
            return null;
        });
    }

    /**
     * A store of a user's kept memory in a realm, as its row holds it (docs/hosted-engine.md §10.1): {@code user} their
     * {@code bot.userMemory}, {@code world} their {@code bot.worldMemory} on {@code world}, {@code bot} the {@code
     * bot.memory} of {@code character}; its bytes as kept, 0 for none, and when it was last written, null for never.
     */
    public record Store(String kind, Integer world,
            String character, long bytes, Long savedMs) {}

    /**
     * The user's stores in realm {@code realm}: their {@code bot.userMemory}, a {@code bot.worldMemory} for each world of
     * the realm they have one or a bot on, and a {@code bot.memory} for each character there with one or a bot, by world
     * and name. {@link HostedRefused#NOT_FOUND} for no such realm.
     */
    public List<Store> memory(long user, String realm) {
        return db.snapshot(c -> {
            long r = realm(c, realm);
            List<Store> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT octet_length(memory), (extract(epoch FROM saved_at) * 1000)::bigint"
                    + " FROM hosted_user_memory WHERE user_id = ?")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    out.add(rs.next() ? new Store("user", null, null, rs.getLong(1), rs.getLong(2)) : new Store("user", null, null, 0, null));
                }
            }
            try (PreparedStatement p = c.prepareStatement("SELECT w.number, coalesce(octet_length(m.base) + octet_length(m.log), 0),"
                    + " (extract(epoch FROM m.saved_at) * 1000)::bigint FROM worlds w"
                    + " LEFT JOIN hosted_world_memory m ON m.user_id = ? AND m.world = w.number WHERE w.realm = ?"
                    + " AND (m.user_id IS NOT NULL OR EXISTS (SELECT 1 FROM hosted_bots h WHERE h.user_id = ? AND h.world = w.number))"
                    + " ORDER BY w.number")) {
                p.setLong(1, user);
                p.setLong(2, r);
                p.setLong(3, user);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        long at = rs.getLong(3);
                        out.add(new Store("world", rs.getInt(1), null, rs.getLong(2), rs.wasNull() ? null : at));
                    }
                }
            }
            try (PreparedStatement p = c.prepareStatement("SELECT a.username, coalesce(octet_length(m.base) + octet_length(m.log), 0),"
                    + " (extract(epoch FROM m.saved_at) * 1000)::bigint FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                    + " LEFT JOIN hosted_memory m ON m.character_id = ch.id WHERE a.user_id = ? AND ch.realm = ?"
                    + " AND (m.character_id IS NOT NULL OR EXISTS (SELECT 1 FROM hosted_bots h WHERE h.character_id = ch.id))"
                    + " ORDER BY lower(a.username)")) {
                p.setLong(1, user);
                p.setLong(2, r);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        long at = rs.getLong(3);
                        out.add(new Store("bot", null, rs.getString(1), rs.getLong(2), rs.wasNull() ? null : at));
                    }
                }
            }
            return out;
        });
    }

    /** The user's character {@code character} of realm {@code realm}: its id; {@link HostedRefused#NOT_FOUND} for none of theirs. */
    public long characterId(long user, String realm, String character) {
        long[] ch = db.snapshot(c -> character(c, user, realm, character));
        if (ch == null) {
            throw HostedRefused.notFound("no character of yours is " + character + " in " + realm);
        }
        return ch[0];
    }

    /** Whether world {@code world} is of realm {@code realm}; {@link HostedRefused#NOT_FOUND} for no such realm. */
    public boolean worldOf(String realm, int world) {
        return db.snapshot(c -> {
            long r = realm(c, realm);
            try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM worlds WHERE number = ? AND realm = ?")) {
                p.setInt(1, world);
                p.setLong(2, r);
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next();
                }
            }
        });
    }

    private static long realm(Connection c, String realm) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT id FROM realms WHERE name = ?")) {
            p.setString(1, realm);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    throw HostedRefused.notFound("no realm " + realm);
                }
                return rs.getLong(1);
            }
        }
    }

    /** The user's row taken: their rank and online limit. */
    private static int[] lockUser(Connection c, long user) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT u.rank, coalesce(u.online_limit, (SELECT s.default_online_limit"
                + " FROM signup_policy s), 300) FROM users u WHERE u.id = ? FOR UPDATE OF u")) {
            p.setLong(1, user);
            try (ResultSet r = p.executeQuery()) {
                if (!r.next()) {
                    throw HostedRefused.notFound("no such user");
                }
                return new int[] {r.getInt(1), r.getInt(2)};
            }
        }
    }

    /**
     * The user's characters in realm {@code realm} but {@code character} the online limit counts: those logged in, as a
     * login's claim counts them ({@code online_accounts}), and those whose bots are wanted running, each once.
     */
    private long others(Connection c, long user, long character, long realm) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT count(*) FROM (SELECT o FROM online_accounts(?, ?, ?) o UNION"
                + " SELECT ch.account_id FROM hosted_bots h JOIN characters ch ON ch.id = h.character_id"
                + " WHERE h.user_id = ? AND h.realm = ? AND h.desired = 'running') n(account)"
                + " WHERE n.account <> (SELECT account_id FROM characters WHERE id = ?)")) {
            p.setLong(1, user);
            p.setShort(2, (short) realm);
            p.setDouble(3, expiry.toMillis() / 1000.0);
            p.setLong(4, user);
            p.setShort(5, (short) realm);
            p.setLong(6, character);
            try (ResultSet r = p.executeQuery()) {
                r.next();
                return r.getLong(1);
            }
        }
    }
}
