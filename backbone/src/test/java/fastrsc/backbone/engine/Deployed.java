package fastrsc.backbone.engine;


import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.testing.TestInputs;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;

/**
 * What the tests that boot real worlds on a deployment share: the data root ({@code -Dfastrsc.dataRoot}, with a fresh
 * login RSA pair), the accounts made before any world boots, and the deployment config of Uranium worlds of the realm
 * {@code radium}.
 */
final class Deployed {

    static final String CONF = "uranium.conf";
    static final String PASSWORD = "password1";

    private Deployed() {}

    /** The data root with a fresh login RSA pair, which a live boot takes ({@link fastrsc.backbone.testing.LiveRoot}). */
    static Path dataRoot() {
        return fastrsc.backbone.testing.LiveRoot.of(TestInputs.dataRoot());
    }

    /** Accounts in Lumbridge, logged in before (no tutorial), with {@link #PASSWORD} under bcrypt, made by a world that then stops. */
    static void accounts(String url, Path dataRoot, String... names) {
        accountsOf(url, dataRoot, CONF, Fixtures.RADIUM, names);
    }

    /** As {@link #accounts}, the characters those of {@code realm} with the skills of {@code conf}. */
    static void accountsOf(String url, Path dataRoot, String conf, String realm, String... names) {
        ServerConfig config;
        try {
            config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(conf)),
                    dataRoot, conf);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        SkillTable skills = SkillTable.of(config);
        String hash = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (Deployment d = Fixtures.pg(url, "accounts", Endpoint.Mode.STEPPED);
                WorldNode node = d.register(90, "Setup", realm, false);
                PgCharacterStore store = new PgCharacterStore(node, new PgCharacterStore.RealmDefaults(216, 451, skills.minLevels().clone(),
                        skills.newXp()), 2)) {
            for (String name : names) {
                store.create(new NewCharacter(name, hash, "127.0.0.1", "127.0.0.1", 10, 120, 648, 1_000, 1, skills.minLevels().clone(),
                        skills.newXp())).join();
            }
        }
    }

    static Database.Config database(String url) {
        return Database.Config.of(url, "postgres", null, "fastrsc").withPool(8);
    }

    /** World {@code number} of the realm, named as {@link #name} has it, on an ephemeral port. */
    static DeploymentConfig.World world(int number, Path dataRoot, Path logs) {
        return world(number, dataRoot, logs, Map.of());
    }

    /** As {@link #world(int, Path, Path)}, with the conf settings {@code more} too. */
    static DeploymentConfig.World world(int number, Path dataRoot, Path logs, Map<String, String> more) {
        Map<String, String> overrides = new LinkedHashMap<>();
        overrides.put("server_name", name(number));
        overrides.put("server_port", "0");
        overrides.put("session_id_sender_timer", "0");
        overrides.putAll(more);
        return new DeploymentConfig.World(number, name(number), Fixtures.RADIUM, dataRoot, CONF, overrides, false, 4, logs, true);
    }

    static String name(int number) {
        return switch (number) {
            case 1 -> "One";
            case 2 -> "Two";
            default -> "W" + number;
        };
    }

    static DeploymentConfig config(String url, Path dataRoot, Path logs, int... numbers) {
        return config(url, dataRoot, logs, Map.of(), numbers);
    }

    /** As {@link #config(String, Path, Path, int...)}, every world with the conf settings {@code more} too. */
    static DeploymentConfig config(String url, Path dataRoot, Path logs, Map<String, String> more, int... numbers) {
        List<DeploymentConfig.World> worlds = new ArrayList<>();
        for (int n : numbers) {
            worlds.add(world(n, dataRoot, logs, more));
        }
        return new DeploymentConfig(database(url), false, Fixtures.EXPIRY, Duration.ofSeconds(2), Duration.ofMinutes(10),
                java.util.OptionalInt.empty(), List.of(Fixtures.RADIUM, Fixtures.KIMCHI), worlds, Map.of(), "off");
    }

    /** The same deployment as a properties file names it, for a JVM of its own running world {@code number}. */
    static Properties properties(String url, Path dataRoot, Path logs, int number) {
        return propertiesOf(url, dataRoot, logs, number, CONF, Fixtures.RADIUM);
    }

    /** As {@link #properties}, the world one of {@code realm} on {@code conf}. */
    static Properties propertiesOf(String url, Path dataRoot, Path logs, int number, String conf, String realm) {
        Properties p = new Properties();
        p.setProperty("database.url", url);
        p.setProperty("database.user", "postgres");
        p.setProperty("database.pool", "6");
        p.setProperty("bus", "postgres");
        p.setProperty("expiry_seconds", String.valueOf(Fixtures.EXPIRY.toSeconds()));
        p.setProperty("heartbeat_seconds", "2");
        p.setProperty("realms", Fixtures.RADIUM + ", " + Fixtures.KIMCHI);
        String at = "world." + number + ".";
        p.setProperty(at + "name", name(number));
        p.setProperty(at + "realm", realm);
        p.setProperty(at + "data_root", dataRoot.toString());
        p.setProperty(at + "conf", conf);
        p.setProperty(at + "overrides", "server_port=0, session_id_sender_timer=0");
        p.setProperty(at + "store_lanes", "4");
        p.setProperty(at + "log_dir", logs.toString());
        return p;
    }
}
