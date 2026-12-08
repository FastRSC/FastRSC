package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.bus.PgBus;
import fastrsc.backbone.importer.ImportCli;
import fastrsc.backbone.importer.ImportPolicy;
import fastrsc.backbone.importer.Importer;
import fastrsc.backbone.importer.WebsiteExport;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.CharacterRow;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.function.Supplier;

/**
 * The deployment as the operator's tools open it from a config file, as {@code ImportCli} does: the database, the bus
 * the running worlds read (Postgres's, unless the config's bus is memory, whose worlds no tool outside their JVM
 * reaches), the realms declared, each realm's name rules from the first world of it the config lists, and the importer
 * of website exports, shaped by those worlds and made at its first use.
 */
public final class Operator implements AutoCloseable {

    private final DeploymentConfig config;
    private final Properties raw;
    private final Deployment deployment;
    private final Accounts accounts;
    private Importer importer;

    private Operator(DeploymentConfig config, Properties raw, Path scratch) throws Exception {
        this.config = config;
        this.raw = raw;
        Database db = Database.open(config.database());
        try {
            deployment = open(config, db);
        } catch (RuntimeException e) {
            db.close();
            throw e;
        }
        Supplier<Importer> importers = this::importer;
        try {
            this.accounts = new Accounts(deployment, nameRules(config), importers, WebsiteExport.trusting(WebsiteExport.websiteKeys()),
                    scratch, System::currentTimeMillis);
            java.util.List<fastrsc.server.net.ClientAddresses> rules = new java.util.ArrayList<>();
            for (DeploymentConfig.World w : config.worlds()) {
                rules.add(fastrsc.server.net.ClientAddresses.read(ImportCli.raw(w)));
            }
            this.accounts.addressRules(rules.stream().anyMatch(fastrsc.server.net.ClientAddresses::publicOnly),
                    name -> rules.stream().anyMatch(r -> r.operatorLocal(name)));
        } catch (Exception e) {
            deployment.close();
            throw e;
        }
    }

    private static Deployment open(DeploymentConfig config, Database db) {
        Endpoint.Bus bus = config.memoryBus() ? new MemoryBus(Endpoint.Mode.STEPPED) : new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofSeconds(1));
        Deployment d = new Deployment(db, bus, config.expiry(), config.busRetention());
        for (String realm : config.realms()) {
            d.defineRealm(realm);
        }
        return d;
    }

    /** The tools' deployment from {@code file}; an export's database is written under {@code scratch} while it is read. */
    public static Operator open(Path file, Path scratch) throws Exception {
        return new Operator(DeploymentConfig.read(file), ImportCli.properties(file), scratch);
    }

    /**
     * {@link #open(Path, Path)}, a connection waited for {@code connectTimeout} at most, from the pool or the server, rather
     * than the config's own, and a call that times out on the pool thrown at once ({@link Database.PoolTimeout}).
     */
    public static Operator open(Path file, Path scratch, Duration connectTimeout) throws Exception {
        DeploymentConfig c = DeploymentConfig.read(file);
        Database.Config db = c.database().withTimeouts(connectTimeout, c.database().socketTimeout()).withPoolWaitOnce();
        return new Operator(new DeploymentConfig(db, c.memoryBus(), c.expiry(), c.heartbeat(), c.busRetention(), c.gameLogRetentionDays(),
                c.loginHistoryRetentionDays(), c.realms(), c.worlds(), c.imports(), c.metricsListen()), ImportCli.properties(file), scratch);
    }

    /**
     * Reads what {@link #open} reads of {@code file} but the database: the config, and each realm's worlds, which shape the
     * importer and the name rules; throws as {@code open} would.
     *
     * @return each realm's rules ({@link Accounts#rules})
     */
    public static Map<String, Accounts.RealmRules> check(Path file) throws Exception {
        DeploymentConfig config = DeploymentConfig.read(file);
        ImportPolicy.configured(config.imports(), ImportCli.properties(file));
        ImportCli.realms(config);
        return nameRules(config);
    }

    public Accounts accounts() {
        return accounts;
    }

    private StaffEdits staffEdits;
    private final Map<String, fastrsc.server.staff.StoredEdits> storedEdits = new java.util.concurrent.ConcurrentHashMap<>();

    /** The website's staff edits of characters (docs/staff-edits.md), each realm's stored rows edited by its first world's rules. */
    public synchronized StaffEdits staffEdits() {
        if (staffEdits == null) {
            staffEdits = new StaffEdits(accounts, realm -> storedEdits.computeIfAbsent(realm, this::storedEdits));
        }
        return staffEdits;
    }

    private StaffAuctions staffAuctions;

    /** The realms' auction houses on the website, and the staff's deletes of their listings (docs/staff-pages.md). */
    public synchronized StaffAuctions staffAuctions() {
        if (staffAuctions == null) {
            staffAuctions = new StaffAuctions(accounts);
        }
        return staffAuctions;
    }

    /** The rules a stored character of {@code realm} is edited by: the first world of it in the config, as it boots. */
    private fastrsc.server.staff.StoredEdits storedEdits(String realm) {
        for (DeploymentConfig.World w : config.worlds()) {
            if (w.realm().equals(realm)) {
                try {
                    fastrsc.world.config.ConfSettings raw = ImportCli.raw(w);
                    ServerConfig sc = ImportCli.conf(w);
                    fastrsc.world.defs.Definitions defs = fastrsc.world.defs.DefinitionLoader.load(w.dataRoot().resolve("conf/server"), sc)
                            .definitions();
                    SkillTable skills = SkillTable.of(sc);
                    boolean uncapped = fastrsc.server.Settings.uncappedExperience(raw);
                    return new fastrsc.server.staff.StoredEdits(defs, ImportCli.maxBankSize(sc), sc.game().restrictItemId(),
                            sc.game().playerLevelLimit(), uncapped, fastrsc.server.staff.StoredEdits.experienceCap(sc, uncapped),
                            sc.game().wantFatigue(),
                            !sc.custom().wantOpenpkPoints(), skills.names(), new fastrsc.server.player.Wield(defs, sc, skills.shortNames()::get));
                } catch (Exception e) {
                    throw new IllegalStateException("world " + w.number() + "'s conf could not be read: " + e.getMessage(), e);
                }
            }
        }
        throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "realm " + realm + " has no world in this deployment's config");
    }

    public Deployment deployment() {
        return deployment;
    }

    public Properties properties() {
        return raw;
    }

    public DeploymentConfig config() {
        return config;
    }

    /** The importer the config describes: its realm map and policy, each mapped realm shaped by its first world. */
    synchronized Importer importer() {
        if (importer == null) {
            try {
                importer = new Importer(deployment, ImportPolicy.configured(config.imports(), raw), ImportCli.realms(config));
            } catch (Exception e) {
                throw new IllegalStateException("the importer could not read its realms' worlds: " + e.getMessage(), e);
            }
        }
        return importer;
    }

    /**
     * Each realm's rules from the first world of it in the config; a realm with none there takes upstream's defaults
     * ({@link Accounts.RealmRules#DEFAULT}).
     */
    static Map<String, Accounts.RealmRules> nameRules(DeploymentConfig config) throws Exception {
        Map<String, Accounts.RealmRules> out = new LinkedHashMap<>();
        for (String realm : config.realms()) {
            Accounts.RealmRules rules = Accounts.RealmRules.DEFAULT;
            for (DeploymentConfig.World w : config.worlds()) {
                if (w.realm().equals(realm)) {
                    ServerConfig sc = ImportCli.conf(w);
                    rules = new Accounts.RealmRules(sc.client().charNameCanContainMod(), sc.client().charNameCanEqualGlobal(),
                            sc.retro().dividedGoodEvil() ? -1 : sc.game().combatLevelNonMeleeMask(), sc.game().combatExpRate(),
                            sc.game().skillingExpRate(), sc.game().gameTick(), SkillTable.of(sc).count(), sc.game().maxPlayers(),
                            sc.custom().spawnIronManNpcs() || sc.game().characterCreationMode() == 1,
                            !sc.custom().wantCustomSprites(), sc.custom().spawnAuctionNpcs());
                    break;
                }
            }
            out.put(realm, rules);
        }
        return out;
    }

    private final Map<String, fastrsc.server.player.Look.Rules> looks = new java.util.concurrent.ConcurrentHashMap<>();

    /**
     * The world feed's appearance token of a character as its last save stored it, the look a world gives it as it
     * loads it ({@link fastrsc.server.player.Look}), by the rules and definitions of the first world of {@code realm} in
     * the config; null where the realm has no world there, or that world's data root holds no game data.
     */
    public String look(String realm, StaffReads.CharacterState s) {
        fastrsc.server.player.Look.Rules rules = looks.computeIfAbsent(realm, this::lookRules);
        if (rules == null) {
            return null;
        }
        List<CharacterRow.Slot> inventory = new ArrayList<>(s.inventory().size());
        for (int i = 0; i < s.inventory().size(); i++) {
            StaffReads.Slot x = s.inventory().get(i);
            inventory.add(new CharacterRow.Slot(i, x.item(), (int) x.amount(), Boolean.TRUE.equals(x.noted()), Boolean.TRUE.equals(x.worn())));
        }
        List<CharacterRow.Slot> equipment = new ArrayList<>(s.equipment().size());
        for (StaffReads.Equipped x : s.equipment()) {
            equipment.add(new CharacterRow.Slot(x.slot(), x.item(), (int) x.amount(), x.noted(), false));
        }
        return fastrsc.server.player.Look.token(rules.stored(s.appearance(), inventory, equipment), 0, true);
    }

    /** Whether {@code realm}'s worn items go to an equipment tab ({@code want_equipment_tab}); null where {@link #look} has no rules. */
    public Boolean equipmentTab(String realm) {
        fastrsc.server.player.Look.Rules rules = looks.computeIfAbsent(realm, this::lookRules);
        return rules == null ? null : rules.equipmentTab();
    }

    private fastrsc.server.player.Look.Rules lookRules(String realm) {
        for (DeploymentConfig.World w : config.worlds()) {
            if (w.realm().equals(realm)) {
                if (!java.nio.file.Files.isDirectory(w.dataRoot().resolve("conf/server"))) {
                    return null;
                }
                ServerConfig sc;
                try {
                    sc = ImportCli.conf(w);
                } catch (Exception e) {
                    throw new IllegalStateException("world " + w.number() + "'s conf could not be read: " + e.getMessage(), e);
                }
                return new fastrsc.server.player.Look.Rules(storedEdits.computeIfAbsent(realm, this::storedEdits).defs(),
                        sc.custom().wantEquipmentTab(), sc.custom().wantCustomSprites());
            }
        }
        return null;
    }

    /**
     * The staff commands' Discord webhooks the deployment's realms name, each with its world's data root: of each realm's
     * first world's conf, where it wants them ({@code want_discord_staff_commands}), each URL once; {@code log} told of a
     * conf that does not read.
     */
    public Map<String, Path> staffCommandsWebhooks(java.util.function.Consumer<String> log) {
        Map<String, Path> out = new LinkedHashMap<>();
        for (String realm : config.realms()) {
            for (DeploymentConfig.World w : config.worlds()) {
                if (w.realm().equals(realm)) {
                    try {
                        ServerConfig.Discord d = ImportCli.conf(w).discord();
                        if (d.wantDiscordStaffCommands()) {
                            out.putIfAbsent(d.discordStaffCommandsWebhookUrl(), w.dataRoot());
                        }
                    } catch (Exception e) {
                        log.accept("world " + w.number() + "'s conf could not be read: " + e.getMessage());
                    }
                    break;
                }
            }
        }
        return out;
    }

    @Override
    public void close() {
        deployment.close();
    }
}
