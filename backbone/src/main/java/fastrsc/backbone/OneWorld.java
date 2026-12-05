package fastrsc.backbone;

import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.NoBus;
import fastrsc.backbone.social.PgClanTables;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.Settings;
import fastrsc.server.WorldHost;
import fastrsc.server.persist.ClanTables;
import fastrsc.server.persist.WorldStore;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.LocalBackbone;
import fastrsc.server.social.Notice;
import fastrsc.server.social.Peer;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.List;
import java.util.function.LongFunction;
import java.util.function.LongSupplier;
import java.util.function.Supplier;

/**
 * A world on its own, upstream's scope: a deployment of one world in the Postgres database its {@code store_host} and
 * {@code store_database} name ({@link Settings.Store}). Its characters and auction house are a {@link PgCharacterStore}'s, its clans a
 * {@link PgClanTables}' written at upstream's moments, and its socials its own ({@link LocalBackbone}); no other world
 * reads its bus. With {@code store_scratch} the database is a scratch one of the world's own, made from the schema's
 * template as the world boots and dropped once it stops ({@link Database#scratch}).
 */
public final class OneWorld implements WorldHost {

    /** The realm and the world number a world on its own registers as. */
    public static final String REALM = "world";
    public static final int NUMBER = 1;

    /** Live: how often the instance's heartbeat beats, and how stale it may grow before its sessions are let go. */
    private static final Duration HEARTBEAT = Duration.ofSeconds(5);
    private static final Duration EXPIRY = Duration.ofSeconds(30);
    /** In test mode no heartbeat runs, and the instance stays up for as long as a host could hold the world. */
    private static final Duration HELD = Duration.ofDays(1);

    /** The backbone module's host for a world on its own, which the server finds on its class path. */
    public static final class Provider implements WorldHost.OnItsOwn {
        @Override
        public WorldHost host() {
            return new OneWorld();
        }
    }

    private Database.Config server;
    private Database.Config scratch;
    private Deployment deployment;
    private WorldNode node;
    private PgCharacterStore store;
    private PgClanTables clans;
    private boolean closed;

    @Override
    public boolean hostsStore() {
        return false;
    }

    @Override
    public synchronized WorldStore store(ServerConfig config, Settings settings, Path dataRoot, LongSupplier now) {
        Settings.Store s = settings.store().orElseThrow(() -> new IllegalStateException("a world on its own names a store_host"));
        String password = s.passwordFile().map(f -> password(dataRoot.resolve(f))).orElse(null);
        String name = config.game().serverName();
        boolean test = settings.testCapability();
        Database.Config at = Database.Config.of(s.url(), s.user(), password, "fastrsc " + name).withPool(test ? 4 : 8);
        if (s.scratch()) {
            server = at;
            scratch = Database.scratch(at, "world");
            at = scratch;
        }
        try {
            Database db = Database.open(at);
            deployment = new Deployment(db, new NoBus(test ? Endpoint.Mode.STEPPED : Endpoint.Mode.LIVE), test ? HELD : EXPIRY, HELD);
            deployment.defineRealm(REALM);
            node = deployment.register(NUMBER, name, REALM, true);
            node.wallClock(now);
            if (!test) {
                node.startHeartbeat(HEARTBEAT);
            }
            store = new PgCharacterStore(node, DeploymentHost.defaults(config), test ? 1 : 8);
            clans = new PgClanTables(db, name);
            return store;
        } catch (RuntimeException e) {
            close();
            throw e;
        }
    }

    /**
     * A world on its own's database opened outside the world, as the world's own instance: what a tool or a test seeds
     * the database with or reads back. Refused while the world runs; closing it marks its instance down.
     */
    public record Offline(Deployment deployment, WorldNode node, PgCharacterStore store, PgClanTables clans) implements AutoCloseable {
        @Override
        public void close() {
            try {
                clans.close();
                store.close();
                node.close();
            } finally {
                deployment.close();
            }
        }
    }

    /** {@code db}'s world on its own, offline: its characters with no first login elsewhere, and its clans. */
    public static Offline offline(Database.Config db) {
        Deployment d = new Deployment(Database.open(db), new NoBus(Endpoint.Mode.LIVE), HELD, HELD);
        try {
            d.defineRealm(REALM);
            WorldNode n = d.register(NUMBER, "offline", REALM, false);
            return new Offline(d, n, new PgCharacterStore(n, null, 1), new PgClanTables(d.db(), "offline"));
        } catch (RuntimeException e) {
            d.close();
            throw e;
        }
    }

    private static String password(Path file) {
        try {
            return Files.readAllLines(file).getFirst().trim();
        } catch (IOException e) {
            throw new UncheckedIOException("could not read the store's password from " + file, e);
        }
    }

    @Override
    public ClanTables clanTables() {
        return clans;
    }

    @Override
    public Backbone backbone(List<Backbone.Account> accounts, LongFunction<Peer> local, Supplier<List<Peer>> players,
            Notice.Receiver receiver) {
        LocalBackbone b = new LocalBackbone(accounts, local);
        b.receiver(receiver);
        return b;
    }

    @Override
    public boolean fenced() {
        WorldNode n = node;
        return n != null && n.fenced();
    }

    /** The clans' writes, then the store's, then the instance down and the database closed; a scratch one dropped. */
    @Override
    public synchronized void close() {
        if (closed) {
            return;
        }
        closed = true;
        try {
            if (clans != null) {
                clans.close();
            }
            if (store != null) {
                store.close();
            }
            if (node != null) {
                node.close();
            }
        } finally {
            try {
                if (deployment != null) {
                    deployment.close();
                }
            } finally {
                if (scratch != null) {
                    Database.dropScratch(server, scratch);
                }
            }
        }
    }
}
