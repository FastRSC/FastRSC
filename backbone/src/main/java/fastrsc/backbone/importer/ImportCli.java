package fastrsc.backbone.importer;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.bus.PgBus;
import fastrsc.server.login.SkillTable;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.DefinitionLoader;
import fastrsc.world.defs.Definitions;
import fastrsc.world.defs.ItemDef;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * The importer from a shell, until the hosting UI exists (design §9):
 *
 * <pre>
 * ImportCli [--old-names] &lt;deployment.properties&gt; sqlite &lt;upstream.db&gt; &lt;source server&gt;
 * ImportCli [--old-names] &lt;deployment.properties&gt; mysql &lt;jdbc url&gt; &lt;user&gt; &lt;password file&gt; &lt;table prefix&gt; &lt;source server&gt;
 * ImportCli [--old-names] &lt;deployment.properties&gt; website &lt;export.zip&gt;
 * </pre>
 *
 * The deployment config names the database, the realm map ({@code import.<source> = <realm>}), the answers to the
 * policy's open hooks ({@code import_group.<n>}, {@code import_market}, {@code import_account_recovery},
 * {@link ImportPolicy#configured}) and, for each realm a source maps to, a world whose data root and conf give the realm's
 * skills, wield positions, name rules, bank size and {@code account_recovery}. Each account's name is asked on
 * the console, the old one by default; {@code --old-names} takes every old name without asking. The report goes to
 * standard output.
 */
public final class ImportCli {

    private ImportCli() {}

    public static void main(String[] args) throws Exception {
        List<String> a = new ArrayList<>(List.of(args));
        boolean oldNames = a.remove("--old-names");
        if (a.size() < 3) {
            usage();
            return;
        }
        DeploymentConfig config = DeploymentConfig.read(Path.of(a.get(0)));
        PrintStream out = System.out;
        NameChooser names = oldNames ? NameChooser.OLD_NAME
                : NameChooser.prompt(new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8)), out);
        ImportPolicy policy = ImportPolicy.configured(config.imports(), properties(Path.of(a.get(0))));
        // Each account made goes on the deployment's bus with its rows, for the worlds running. A memory bus lives in its
        // worlds' JVM, not this one: none of them is reached, and each learns of it at its next boot. The import may come
        // before any world has booted: the config's realms are declared first, as a world's boot declares them (Worlds.boot).
        Database db = Database.open(config.database());
        Endpoint.Bus bus = config.memoryBus() ? new MemoryBus(Endpoint.Mode.STEPPED) : new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofSeconds(1));
        try (Deployment d = new Deployment(db, bus, config.expiry(), config.busRetention())) {
            for (String realm : config.realms()) {
                d.defineRealm(realm);
            }
            Importer importer = new Importer(d, policy, realms(config));
            ImportReport report = switch (a.get(1)) {
                case "sqlite" -> {
                    need(a, 4);
                    try (UpstreamSchema src = UpstreamSchema.sqlite(Path.of(a.get(2)))) {
                        yield importer.importAll(src, Importer.Source.database(a.get(3), System.currentTimeMillis()), names);
                    }
                }
                case "mysql" -> {
                    need(a, 7);
                    // The file's first line; an empty file is an empty password.
                    String password = Files.readString(Path.of(a.get(4))).lines().findFirst().orElse("").trim();
                    try (UpstreamSchema src = UpstreamSchema.mysql(a.get(2), a.get(3), password, a.get(5))) {
                        yield importer.importAll(src, Importer.Source.database(a.get(6), System.currentTimeMillis()), names);
                    }
                }
                case "website" -> {
                    need(a, 3);
                    WebsiteExport.Contents contents = WebsiteExport.read(Path.of(a.get(2)),
                            WebsiteExport.trusting(WebsiteExport.websiteKeys()));
                    yield WebsiteExport.importInto(importer, contents, Path.of(System.getProperty("java.io.tmpdir")), names);
                }
                default -> throw new IllegalArgumentException("a source is sqlite, mysql or website, not " + a.get(1));
            };
            out.print(report);
        }
    }

    private static void need(List<String> a, int n) {
        if (a.size() != n) {
            usage();
            throw new IllegalArgumentException("expected " + n + " arguments");
        }
    }

    private static void usage() {
        System.err.println("ImportCli [--old-names] <deployment.properties> sqlite <upstream.db> <source server>");
        System.err.println("ImportCli [--old-names] <deployment.properties> mysql <jdbc url> <user> <password file> <table prefix> <source server>");
        System.err.println("ImportCli [--old-names] <deployment.properties> website <export.zip>");
    }

    /** The config file's keys as they stand, for the ones {@link DeploymentConfig} does not read. */
    public static java.util.Properties properties(Path file) throws java.io.IOException {
        java.util.Properties p = new java.util.Properties();
        try (java.io.Reader r = Files.newBufferedReader(file)) {
            p.load(r);
        }
        return p;
    }

    /** Each realm the map names, shaped by the first world of it in the config. */
    public static Map<String, Importer.Realm> realms(DeploymentConfig config) throws Exception {
        Map<String, Importer.Realm> out = new HashMap<>();
        for (String realm : new java.util.TreeSet<>(config.imports().values())) {
            DeploymentConfig.World w = config.worlds().stream().filter(x -> x.realm().equals(realm)).findFirst()
                    .orElseThrow(() -> new IllegalArgumentException("realm " + realm + " has no world in this config to read its shape from"));
            out.put(realm, realm(w));
        }
        return out;
    }

    /**
     * A realm as one of its worlds boots it: the skill table, every wearable item's slot, the name rules, the bank, the
     * presets, the auction house, {@code account_recovery}.
     */
    static Importer.Realm realm(DeploymentConfig.World w) throws Exception {
        ConfSettings raw = raw(w);
        ServerConfig sc = ConfigParser.parse(raw, w.dataRoot(), w.conf());
        SkillTable skills = SkillTable.of(sc);
        Definitions defs = DefinitionLoader.load(w.dataRoot().resolve("conf/server"), sc).definitions();
        List<String> columns = skills.shortNames().stream().map(s -> s.toLowerCase(Locale.ROOT)).toList();
        return new Importer.Realm(columns, skills.minLevels().clone(), skills.newXp(), id -> {
            ItemDef d = defs.item(id);
            // ItemDefinition.getWieldPosition for a wieldable item (PlayerService.java:263-267).
            return d != null && d.isWearable() ? d.wornItemIndex() : -1;
        }, sc.client().charNameCanContainMod(), sc.client().charNameCanEqualGlobal(), maxBankSize(sc), sc.custom().wantBankPresets(),
                id -> defs.item(id) != null, id -> defs.item(id) != null && defs.item(id).isStackable(), sc.custom().spawnAuctionNpcs(),
                fastrsc.server.Settings.accountRecovery(raw));
    }

    /** {@code World.maxBankSize} (World.java:147, ItemId.java:1661). */
    public static int maxBankSize(ServerConfig sc) {
        return sc.game().memberWorld() ? (sc.bank().wantCustomBanks() ? 1592 : 192) : 48;
    }

    /** The world's conf as it boots: connections.conf, its conf, its overrides. */
    public static ServerConfig conf(DeploymentConfig.World w) throws java.io.IOException {
        return ConfigParser.parse(raw(w), w.dataRoot(), w.conf());
    }

    /** The world's conf as its keys read, before parsing: {@code connections.conf}, its conf, its overrides. */
    public static ConfSettings raw(DeploymentConfig.World w) throws java.io.IOException {
        Path conf = Path.of(w.conf()).isAbsolute() ? Path.of(w.conf()) : w.dataRoot().resolve(w.conf());
        return ConfSettings.empty().read(w.dataRoot().resolve("connections.conf")).read(conf).override(w.overrides());
    }
}
