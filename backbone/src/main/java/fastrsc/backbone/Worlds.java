package fastrsc.backbone;

import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.bus.PgBus;
import fastrsc.server.GameServer;
import java.io.IOException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;

/**
 * The worlds one JVM of a deployment runs, live (design §8): each registered as a new instance of its number, its
 * heartbeat started, booted on the deployment's store and backbone, ticking. A world that finds itself fenced stops on
 * its own without saving anyone; {@link #close} stops the rest, each with its final saves and then its instance
 * marked down, which frees its sessions.
 */
public final class Worlds implements AutoCloseable {

    /** How often a live reader of the Postgres bus reads when no doorbell has rung. */
    private static final Duration BUS_POLL = Duration.ofMillis(200);

    /** One booted world. */
    public record World(DeploymentConfig.World config, WorldNode node, DeploymentHost host, GameServer server) {}

    private final DeploymentConfig config;
    private final Deployment deployment;
    /** The worlds up, in boot order; a restart's new boot takes its world's place. */
    private final List<World> worlds;
    private volatile boolean closing;
    /** The bot transports of the JVM's worlds, one a realm: one link serves every world of a realm here. */
    private final fastrsc.server.net.BotTransport.Shared bots;
    /** The hosted engine's hubs of the JVM's worlds, one a realm: one link reaches every world of a realm here. */
    private final fastrsc.server.net.EngineLinks.Shared engines;
    /** Where a world that fails fast exits ({@code GameServer.failFast}), each reboot's too. */
    private volatile java.util.function.IntConsumer exit = status -> {};

    private Worlds(DeploymentConfig config, Deployment deployment, List<World> worlds, fastrsc.server.net.BotTransport.Shared bots,
            fastrsc.server.net.EngineLinks.Shared engines) {
        this.config = config;
        this.deployment = deployment;
        this.bots = bots;
        this.engines = engines;
        this.worlds = new java.util.concurrent.CopyOnWriteArrayList<>(worlds);
    }

    public static Worlds boot(DeploymentConfig c) throws IOException {
        return boot(c, status -> {});
    }

    /**
     * The deployment's worlds booted, each failing fast ({@code GameServer.failFast}) to {@code exit}: the process's exit,
     * whose shutdown hook stops the other worlds with their saves, for the supervisor to start the realm again.
     */
    public static Worlds boot(DeploymentConfig c, java.util.function.IntConsumer exit) throws IOException {
        Database db = Database.open(c.database());
        Endpoint.Bus bus = c.memoryBus() ? new MemoryBus(Endpoint.Mode.LIVE) : new PgBus(db, Endpoint.Mode.LIVE, BUS_POLL);
        Deployment deployment = new Deployment(db, bus, c.expiry(), c.busRetention());
        List<World> booted = new ArrayList<>();
        fastrsc.server.net.BotTransport.Shared bots = new fastrsc.server.net.BotTransport.Shared();
        fastrsc.server.net.EngineLinks.Shared engines = new fastrsc.server.net.EngineLinks.Shared();
        try {
            for (String realm : c.realms()) {
                deployment.defineRealm(realm);
            }
            for (DeploymentConfig.World w : c.worlds()) {
                booted.add(bootOne(c, deployment, w, exit, bots, engines));
            }
        } catch (IOException | RuntimeException e) {
            new Worlds(c, deployment, booted, bots, engines).close();
            throw e;
        }
        Worlds out = new Worlds(c, deployment, booted, bots, engines);
        out.exit = exit;
        return out;
    }

    /**
     * One world registered as a new instance of its number, its heartbeat started, booted and ticking: in the slot of its
     * place among the JVM's worlds, so that their ticks start evenly apart within a tick and not all at once, on the
     * cores they share.
     */
    private static World bootOne(DeploymentConfig c, Deployment deployment, DeploymentConfig.World w,
            java.util.function.IntConsumer exit, fastrsc.server.net.BotTransport.Shared bots,
            fastrsc.server.net.EngineLinks.Shared engines) throws IOException {
        WorldNode node = deployment.register(w.number(), w.name(), w.realm(), w.takeOver());
        node.gameLogRetention(c.gameLogRetentionDays());
        node.loginHistoryRetention(c.loginHistoryRetentionDays());
        GameServer server;
        DeploymentHost host = new DeploymentHost(node, w.storeLanes(), w.lazyAutosaves()).botTransports(bots).engineLinks(engines);
        try {
            node.startHeartbeat(c.heartbeat());
            server = GameServer.boot(host, w.dataRoot(), w.conf(), w.overrides(), w.logDir());
        } catch (IOException | RuntimeException e) {
            node.close();
            throw e;
        }
        server.exit = exit;
        try {
            server.startLiveTicks(c.worlds().indexOf(w), c.worlds().size());
        } catch (RuntimeException e) {
            server.close();
            node.close();
            throw e;
        }
        return new World(w, node, host, server);
    }

    public List<World> worlds() {
        return List.copyOf(worlds);
    }

    public Deployment deployment() {
        return deployment;
    }

    /**
     * Upstream's main thread (Server.java:231-248) for this JVM's worlds, on a thread of its own: once a second, a world
     * whose countdown has run out stops, with its final saves and then its instance down (Server.java:320-329), and when
     * it was a restart's it boots again as a new instance of its number. {@code allStopped} runs once no world is left.
     */
    public void watch(Runnable allStopped) {
        Thread.ofPlatform().name("worlds").daemon().start(() -> {
            while (!closing) {
                try {
                    Thread.sleep(1000);
                } catch (InterruptedException e) {
                    return;
                }
                for (World w : worlds) {
                    if (closing || !w.server().shuttingDown()) {
                        continue;
                    }
                    boolean restart = w.server().restarting();
                    w.server().close();
                    w.node().close();
                    if (!restart) {
                        worlds.remove(w);
                        continue;
                    }
                    try {
                        worlds.set(worlds.indexOf(w), bootOne(config, deployment, w.config(), exit, bots, engines));
                    } catch (IOException | RuntimeException e) {
                        System.err.println("world " + w.config().number() + " (" + w.config().name() + ") could not boot again: " + e);
                        worlds.remove(w);
                    }
                }
                if (!closing && worlds.isEmpty()) {
                    allStopped.run();
                    return;
                }
            }
        });
    }

    /**
     * Every world stopped, last booted first: its final saves, then its instance down. A world with
     * {@code stop_countdown_seconds} runs its countdown first, every world's at once.
     */
    @Override
    public void close() {
        closing = true;
        List<Thread> countdowns = new ArrayList<>();
        for (World w : worlds) {
            countdowns.add(Thread.ofPlatform().name("countdown " + w.config().number()).start(() -> {
                // Without a countdown the world is closed below at once.
                var _ = w.server().countDownToStop();
            }));
        }
        for (Thread t : countdowns) {
            try {
                t.join();
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                break;
            }
        }
        for (World w : worlds.reversed()) {
            w.server().close();
            w.node().close();
        }
        bots.close();
        engines.close();
        deployment.close();
    }
}
