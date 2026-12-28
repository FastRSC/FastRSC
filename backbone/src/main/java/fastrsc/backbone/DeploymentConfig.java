package fastrsc.backbone;

import java.io.IOException;
import java.io.Reader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.OptionalInt;
import java.util.Properties;
import java.util.TreeSet;

/**
 * What one JVM of a deployment boots (design §8): the deployment's database and bus, its realms, and the worlds this
 * JVM runs. Read from a properties file:
 *
 * <pre>
 * database.url = jdbc:postgresql://db.example/fastrsc
 * database.user = fastrsc
 * database.password_file = /etc/fastrsc/database-password   (optional; its first line)
 * database.pool = 8
 * bus = postgres                                             (or memory, when every world is in this JVM)
 * expiry_seconds = 30                                       (at least three times heartbeat_seconds)
 * heartbeat_seconds = 5
 * bus_retention_minutes = 60
 * game_log_retention_days = 90                              (optional; unset keeps 365 days of game_log)
 * login_history_retention_days = 365                        (optional; unset keeps 365 days of the login history)
 * realms = radium, kimchi
 * realm.radium.data_root = /srv/fastrsc/server              (optional; each world of the realm's, unless it names one)
 * realm.radium.conf = /etc/fastrsc/radium.conf              (optional; likewise: the realm's rules)
 * realm.radium.overrides = spawn_auction_npcs=false         (optional; before each world's own)
 * world.1.name = Uranium
 * world.1.realm = radium
 * world.1.data_root = /srv/fastrsc/uranium                  (its realm's unless set)
 * world.1.conf = uranium.conf                               (its realm's unless set)
 * world.1.overrides = server_port=43594, server_name=Uranium
 * world.1.take_over = false
 * world.1.store_lanes = 8
 * world.1.lazy_autosaves = true                             (optional: false makes autosaves wait for the log's flush)
 * world.1.log_dir = /var/log/fastrsc                        (optional; the data root's logs by default)
 * import.preservation = radium                              (the importer's source servers, by name, to realms)
 * import.uranium = radium
 * import.cabbage = kimchi
 * import.coleslaw = kimchi
 * metrics.listen = 127.0.0.1:9460                           (this JVM's metrics endpoint, host:port or off)
 * </pre>
 *
 * A world's {@code server_name} is its name unless an override names another, and its {@code world_number} its number,
 * which no override may change. Worlds boot in number order. A realm is
 * one ruleset (design §8): its worlds take its conf, and {@code max_players_per_ip} counts across them, so a world's
 * own overrides may not set it. The {@code import.*} keys are the importer's realm map (design §9): a source server
 * named there (metadata.txt's Server, or the name an operator gives a database) imports into that realm, one not named
 * is refused. {@code deployment.example.properties} beside the module is this project's deployment; {@code deploy/} holds
 * its two realms.
 */
public record DeploymentConfig(Database.Config database, boolean memoryBus, Duration expiry, Duration heartbeat,
        Duration busRetention, OptionalInt gameLogRetentionDays, OptionalInt loginHistoryRetentionDays, List<String> realms,
        List<World> worlds, Map<String, String> imports, String metricsListen) {

    /** A deployment that keeps every month of its login history. */
    public DeploymentConfig(Database.Config database, boolean memoryBus, Duration expiry, Duration heartbeat, Duration busRetention,
            OptionalInt gameLogRetentionDays, List<String> realms, List<World> worlds, Map<String, String> imports, String metricsListen) {
        this(database, memoryBus, expiry, heartbeat, busRetention, gameLogRetentionDays, OptionalInt.empty(), realms, worlds, imports,
                metricsListen);
    }

    /**
     * The highest world number: a 235 client's private message id carries the sender's world in two bytes
     * (Payload235Generator.java:527). A client before 205 is sent a friend's world in one byte, where a number past what it
     * shows goes out as one fixed value ({@code rev177.Generator}, {@code rev203.Generator}).
     */
    public static final int MAX_WORLD_NUMBER = 65_535;

    /**
     * The settings that are a realm's and never one world's: {@code max_players_per_ip} counts across its worlds;
     * {@code want_experience_cap} decides how its characters' experience is held, and a world with it would load a
     * count past an unsigned int's as that int's top and save it so (Xp.loaded).
     */
    static final java.util.Set<String> REALM_ONLY = java.util.Set.of("max_players_per_ip", "want_experience_cap");

    /**
     * How many heartbeat intervals the expiry is at least (docs/backbone.md, Heartbeat and expiry): a world back from an
     * outage beats within an interval of the database answering, inside the grace of one expiry the first world back
     * gives it, and a world that is merely slow misses two beats in a row before anyone may reap it.
     */
    public static final int EXPIRY_BEATS = 3;

    public DeploymentConfig {
        if (heartbeat.isNegative() || heartbeat.isZero()) {
            throw new IllegalArgumentException("heartbeat_seconds is more than 0, not " + heartbeat.toSeconds());
        }
        if (expiry.compareTo(heartbeat.multipliedBy(EXPIRY_BEATS)) < 0) {
            throw new IllegalArgumentException("expiry_seconds is at least " + EXPIRY_BEATS + " times heartbeat_seconds ("
                    + heartbeat.toSeconds() + "), " + heartbeat.multipliedBy(EXPIRY_BEATS).toSeconds() + ", not " + expiry.toSeconds()
                    + ": a world back from an outage, or one that misses a beat, would be reaped while it still beats");
        }
    }

    /** A world this JVM boots: its number (unique across the deployment), name, realm and upstream conf. */
    public record World(int number, String name, String realm, Path dataRoot, String conf, Map<String, String> overrides,
            boolean takeOver, int storeLanes, Path logDir, boolean lazyAutosaves) {}

    public static DeploymentConfig read(Path file) throws IOException {
        Properties p = new Properties();
        try (Reader r = Files.newBufferedReader(file)) {
            p.load(r);
        }
        return of(p, file.toAbsolutePath().getParent());
    }

    /** @param base what a relative path in {@code p} is relative to */
    public static DeploymentConfig of(Properties p, Path base) throws IOException {
        String password = null;
        String passwordFile = p.getProperty("database.password_file");
        if (passwordFile != null && !passwordFile.isBlank()) {
            password = Files.readAllLines(base.resolve(passwordFile.trim())).getFirst().trim();
        }
        Database.Config db = Database.Config.of(required(p, "database.url"), required(p, "database.user"), password, "fastrsc")
                .withPool(Integer.parseInt(p.getProperty("database.pool", "8").trim()));
        String bus = p.getProperty("bus", "postgres").trim();
        if (!bus.equals("postgres") && !bus.equals("memory")) {
            throw new IllegalArgumentException("bus is postgres or memory, not " + bus);
        }
        List<String> realms = list(p.getProperty("realms", ""));
        Map<String, String> imports = new java.util.TreeMap<>();
        TreeSet<Integer> numbers = new TreeSet<>();
        for (String key : p.stringPropertyNames()) {
            if (key.startsWith("import.")) {
                String source = key.substring("import.".length()).trim().toLowerCase(java.util.Locale.ROOT);
                String realm = p.getProperty(key).trim();
                if (source.isEmpty() || !realms.contains(realm)) {
                    throw new IllegalArgumentException(key + " names realm " + realm + ", which is not among the realms " + realms);
                }
                imports.put(source, realm);
            }
            if (key.startsWith("world.")) {
                String[] parts = key.split("\\.", 3);
                if (parts.length != 3) {
                    throw new IllegalArgumentException("not world.<number>.<key>: " + key);
                }
                numbers.add(Integer.parseInt(parts[1]));
            }
        }
        for (String key : p.stringPropertyNames()) {
            if (key.startsWith("realm.")) {
                String[] parts = key.split("\\.", 3);
                if (parts.length != 3 || !realms.contains(parts[1]) || !List.of("data_root", "conf", "overrides").contains(parts[2])) {
                    throw new IllegalArgumentException("not realm.<one of " + realms + ">.data_root, .conf or .overrides: " + key);
                }
            }
        }
        List<World> worlds = new ArrayList<>();
        for (int n : numbers) {
            if (n < 1 || n > MAX_WORLD_NUMBER) {
                throw new IllegalArgumentException("world " + n + ": a world's number is 1 to " + MAX_WORLD_NUMBER + ", which a 235"
                        + " client's private message carries in two bytes, and 0 is this world in a friend's status");
            }
            String at = "world." + n + ".";
            String name = required(p, at + "name");
            String realm = required(p, at + "realm");
            if (!realms.contains(realm)) {
                throw new IllegalArgumentException("world " + n + "'s realm " + realm + " is not among the realms " + realms);
            }
            String ofRealm = "realm." + realm + ".";
            Map<String, String> overrides = new LinkedHashMap<>();
            overrides.put("server_name", name);
            overrides.put("world_number", String.valueOf(n));
            overrides.putAll(overrides(p, ofRealm + "overrides"));
            Map<String, String> own = overrides(p, at + "overrides");
            for (String key : REALM_ONLY) {
                if (own.containsKey(key)) {
                    throw new IllegalArgumentException(at + "overrides sets " + key + ", which is the realm's, one value for all of"
                            + " its worlds: set it in " + ofRealm + "overrides or the realm's conf");
                }
            }
            overrides.putAll(own);
            if (!overrides.get("world_number").equals(String.valueOf(n))) {
                throw new IllegalArgumentException("world " + n + "'s overrides set world_number=" + overrides.get("world_number")
                        + ", not its number: a private message's id is told apart across the deployment by it");
            }
            Path dataRoot = base.resolve(either(p, at + "data_root", ofRealm + "data_root"));
            String logDir = p.getProperty(at + "log_dir");
            worlds.add(new World(n, name, realm, dataRoot, either(p, at + "conf", ofRealm + "conf"), overrides,
                    Boolean.parseBoolean(p.getProperty(at + "take_over", "false").trim()),
                    Integer.parseInt(p.getProperty(at + "store_lanes", "8").trim()),
                    logDir == null || logDir.isBlank() ? dataRoot.resolve("logs") : base.resolve(logDir.trim()),
                    Boolean.parseBoolean(p.getProperty(at + "lazy_autosaves", "true").trim())));
        }
        if (worlds.isEmpty()) {
            throw new IllegalArgumentException("no world.<number>.* keys: this JVM boots no world");
        }
        return new DeploymentConfig(db, bus.equals("memory"), seconds(p, "expiry_seconds", 30), seconds(p, "heartbeat_seconds", 5),
                Duration.ofMinutes(Long.parseLong(p.getProperty("bus_retention_minutes", "60").trim())),
                retentionDays("game_log_retention_days", p.getProperty("game_log_retention_days")),
                retentionDays("login_history_retention_days", p.getProperty("login_history_retention_days")), realms, List.copyOf(worlds),
                Map.copyOf(imports),
                metrics(p.getProperty("metrics.listen", fastrsc.server.ops.MetricsEndpoint.DEFAULT)));
    }

    /** How many days {@code game_log_retention_days} and {@code login_history_retention_days} keep when unset. */
    public static final int RETENTION_DAYS = 365;

    /**
     * {@code game_log_retention_days}: how many days before today {@code game_log} keeps, a whole day dropped once its
     * every line is older; unset keeps {@link #RETENTION_DAYS}. Abuse reports, staff rows and hand-overs are kept whatever
     * it says. {@code login_history_retention_days}: likewise for the login history ({@code game_session_log},
     * {@code login_refusals}), a whole month dropped once its every row is older.
     */
    private static OptionalInt retentionDays(String key, String value) {
        if (value == null || value.isBlank()) {
            return OptionalInt.of(RETENTION_DAYS);
        }
        int days = Integer.parseInt(value.trim());
        if (days < 1) {
            throw new IllegalArgumentException(key + " is at least 1, not " + days + "; unset keeps " + RETENTION_DAYS + " days");
        }
        return OptionalInt.of(days);
    }

    private static String metrics(String listen) {
        fastrsc.server.ops.MetricsEndpoint.address(listen);
        return listen.trim();
    }

    private static Map<String, String> overrides(Properties p, String key) {
        Map<String, String> out = new LinkedHashMap<>();
        for (String kv : list(p.getProperty(key, ""))) {
            int eq = kv.indexOf('=');
            if (eq <= 0) {
                throw new IllegalArgumentException("not key=value in " + key + ": " + kv);
            }
            out.put(kv.substring(0, eq).trim(), kv.substring(eq + 1).trim());
        }
        return out;
    }

    /** {@code key}, else {@code otherwise}; one of them is required. */
    private static String either(Properties p, String key, String otherwise) {
        String v = p.getProperty(key);
        if (v != null && !v.isBlank()) {
            return v.trim();
        }
        String w = p.getProperty(otherwise);
        if (w == null || w.isBlank()) {
            throw new IllegalArgumentException("the deployment config needs " + key + " or " + otherwise);
        }
        return w.trim();
    }

    private static Duration seconds(Properties p, String key, long otherwise) {
        return Duration.ofSeconds(Long.parseLong(p.getProperty(key, String.valueOf(otherwise)).trim()));
    }

    private static String required(Properties p, String key) {
        String v = p.getProperty(key);
        if (v == null || v.isBlank()) {
            throw new IllegalArgumentException("the deployment config needs " + key);
        }
        return v.trim();
    }

    private static List<String> list(String v) {
        return Arrays.stream(v.split(",")).map(String::trim).filter(s -> !s.isEmpty()).toList();
    }
}
