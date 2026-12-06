package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.testing.AuctionLedger;
import fastrsc.server.GameServer;
import fastrsc.server.WorldAccess;
import fastrsc.server.login.Logins;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import java.util.function.Function;

/**
 * Cabbage worlds in this JVM on one deployment, sharing the realm's auction house through Postgres and its bus
 * (docs/auction-house.md), live as a deployment runs them: players logged in over real sockets, and the auction house's
 * tasks asked for on the game threads, as a packet asks for them.
 */
final class AuctionWorlds implements AutoCloseable {

    static final String CONF = "rsccabbage.conf";
    static final int COINS = 10;
    static final int PICKAXE = 156;
    /** Stackable: arrows. */
    static final int ARROWS = 11;

    final String url;
    Worlds worlds;
    private final DeploymentConfig config;
    /** What the worlds reach the database through, when {@link #bootProxied}; else null. */
    final fastrsc.backbone.TcpProxy proxy;
    private final RsaKeys keys;
    private final Map<String, Client> clients = new LinkedHashMap<>();
    private final Map<String, Integer> on = new ConcurrentHashMap<>();
    private final Map<Client, Thread> alive = new ConcurrentHashMap<>();
    /** Every character made, logged in or not. */
    private final List<String> names;

    private AuctionWorlds(String url, DeploymentConfig config, Worlds worlds, RsaKeys keys, fastrsc.backbone.TcpProxy proxy,
            List<String> names) {
        this.config = config;
        this.names = names;
        this.url = url;
        this.worlds = worlds;
        this.keys = keys;
        this.proxy = proxy;
    }

    /** The characters made, then {@code setup} on the database (their items), then {@code count} worlds booted. */
    static AuctionWorlds boot(Path logs, int count, java.util.function.Consumer<String> setup, String... names) throws Exception {
        return boot(logs, count, setup, false, names);
    }

    /** As {@link #boot}, the worlds reaching the database through {@link #proxy}, which the test may cut. */
    static AuctionWorlds bootProxied(Path logs, int count, java.util.function.Consumer<String> setup, String... names) throws Exception {
        return boot(logs, count, setup, true, names);
    }

    private static AuctionWorlds boot(Path logs, int count, java.util.function.Consumer<String> setup, boolean proxied, String... names)
            throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accountsOf(url, root, CONF, Fixtures.KIMCHI, names);
        setup.accept(url);
        fastrsc.backbone.TcpProxy proxy = proxied ? new fastrsc.backbone.TcpProxy(Pg.server().getPort()) : null;
        String reach = proxied ? Pg.url(proxy.port(), url.substring(url.lastIndexOf('/') + 1)) : url;
        List<DeploymentConfig.World> list = new ArrayList<>();
        for (int n = 1; n <= count; n++) {
            Map<String, String> overrides = new LinkedHashMap<>();
            overrides.put("server_name", Deployed.name(n));
            overrides.put("server_port", "0");
            overrides.put("session_id_sender_timer", "0");
            list.add(new DeploymentConfig.World(n, Deployed.name(n), Fixtures.KIMCHI, root, CONF, overrides, false, 4, logs, true));
        }
        DeploymentConfig config = new DeploymentConfig(Deployed.database(reach), false, Fixtures.EXPIRY, Duration.ofSeconds(2),
                Duration.ofMinutes(10), java.util.OptionalInt.empty(), List.of(Fixtures.RADIUM, Fixtures.KIMCHI), list, Map.of(), "off");
        return new AuctionWorlds(url, config, Worlds.boot(config), RsaKeys.load(root), proxy, List.of(names));
    }

    /** {@code amount} of the item in the next free slot of the stored inventory, before the boot. */
    static void give(String url, String name, int id, int amount, boolean noted) {
        Pg.exec(url, "UPDATE characters SET inv_item = inv_item || " + id + ", inv_amount = inv_amount || " + amount + ", inv_noted = inv_noted || "
                + noted + ", inv_worn = inv_worn || false WHERE id = " + character(name));
    }

    static String character(String name) {
        return "(SELECT c.id FROM characters c JOIN accounts i ON i.id = c.account_id WHERE lower(i.username) = '" + name.toLowerCase()
                + "')";
    }

    GameServer server(int world) {
        return worlds.worlds().get(world - 1).server();
    }

    /** {@code work} on world {@code world}'s game thread, between its ticks. */
    <T> T on(int world, Function<GameWorld, T> work) throws Exception {
        GameServer s = server(world);
        return s.call(() -> work.apply(WorldAccess.world(s)), 20_000);
    }

    /** {@code name}'s player on the world it is logged in to, on that world's game thread. */
    <T> T with(String name, Function<Player, T> work) throws Exception {
        return on(on.get(name), g -> work.apply(player(g, name)));
    }

    static Player player(GameWorld g, String name) {
        Player p = g.onlinePlayer.apply(Logins.usernameToHash(name));
        return p != null && p.loggedIn ? p : null;
    }

    /** {@code name} logged in to world {@code world}, kept alive until it logs out. */
    Client logIn(int world, String name) throws Exception {
        // Each player from an address of its own, as a world takes few from one address.
        Client c = Client.connectFrom(server(world).port(), name, "127.0.0." + (2 + Math.floorMod(name.hashCode(), 250)));
        c.seen = new Client.Seen(true);
        c.write(Client.loginFrame(name, Deployed.PASSWORD, keys));
        assertEquals(0x40, c.answer() & 0x40, name + " logged in to world " + world);
        on.put(name, world);
        clients.put(name, c);
        until(() -> on(world, g -> player(g, name) != null), name + " in world " + world);
        // The join stamps the login on the character in a write of its own, which the player's being in the world does not
        // wait for (World.java:678): a test that takes the row's version as its baseline takes it once that write has landed.
        long stamp = on(world, g -> player(g, name).loginStamp);
        until(() -> Pg.one(url, "SELECT last_login_ws FROM characters WHERE id = " + character(name)) == stamp, name + "'s login stamp stored");
        keepAlive(c);
        return c;
    }

    private void keepAlive(Client c) {
        alive.put(c, Thread.ofVirtual().start(() -> {
            try {
                while (!Thread.currentThread().isInterrupted() && !c.ended()) {
                    c.await(f -> false, Duration.ofMillis(500));
                }
            } catch (Exception e) {
                // the connection or the test ended
            }
        }));
    }

    /** Asks {@code name} to log out, the keeping alive stopped first so the confirm is read here. */
    boolean logOut(String name, Duration within) throws Exception {
        Client c = clients.remove(name);
        Thread t = alive.remove(c);
        t.interrupt();
        t.join(5_000);
        boolean out = c.logOut(within);
        on.remove(name);
        return out;
    }

    /** Whether the character's session is free: its final save written. */
    boolean released(String name) {
        return Pg.one(url, "SELECT count(*) FROM game_sessions s JOIN characters c ON c.account_id = s.account_id WHERE c.id = " + character(name)
                + " AND s.world IS NULL") == 1;
    }

    Client client(String name) {
        return clients.get(name);
    }

    /** World {@code world} stopped cleanly, its final saves written; its players are no longer kept alive or counted. */
    void stop(int world) {
        server(world).close();
        on.entrySet().removeIf(e -> e.getValue() == world);
    }

    /** Every world stopped cleanly, then booted again as new instances; no player is logged in after. */
    void restart() throws Exception {
        for (Thread t : alive.values()) {
            t.interrupt();
        }
        alive.clear();
        for (Client c : clients.values()) {
            c.close();
        }
        clients.clear();
        on.clear();
        worlds.close();
        worlds = Worlds.boot(config);
    }

    /**
     * The operator's tools on this deployment, as the website opens them: its config the worlds' (each world's conf and
     * realm), written under {@code dir}.
     */
    fastrsc.backbone.admin.Operator operator(Path dir) throws Exception {
        java.util.Properties p = Deployed.propertiesOf(url, config.worlds().getFirst().dataRoot(), dir, 1, CONF, Fixtures.KIMCHI);
        Path file = dir.resolve("tools.properties");
        try (java.io.Writer out = java.nio.file.Files.newBufferedWriter(file)) {
            p.store(out, "the deployment");
        }
        return fastrsc.backbone.admin.Operator.open(file, java.nio.file.Files.createDirectories(dir.resolve("operator-scratch")));
    }

    /** World {@code world}'s log so far. */
    String log(int world) throws java.io.IOException {
        return java.nio.file.Files.readString(Path.of(server(world).logFile()), java.nio.charset.StandardCharsets.ISO_8859_1);
    }

    /** Until every world's auction house has no task queued and no operation in flight. */
    void untilIdle() throws Exception {
        until(() -> {
            for (int w = 1; w <= worlds.worlds().size(); w++) {
                if (!on(w, g -> g.market.idle())) {
                    return false;
                }
            }
            return true;
        }, "the auction houses idle");
    }

    /**
     * What the running worlds hold, every logged-in player's, every other character's as stored, and the house's: exact
     * once {@link #untilIdle}, and once a player who logged out is released.
     */
    Map<Integer, Long> live() throws Exception {
        List<Map<Integer, Long>> parts = new ArrayList<>();
        for (int w = 1; w <= worlds.worlds().size(); w++) {
            int world = w;
            parts.add(on(w, g -> {
                List<Player> here = new ArrayList<>();
                on.forEach((name, at) -> {
                    if (at == world && player(g, name) != null) {
                        here.add(player(g, name));
                    }
                });
                return AuctionLedger.players(here);
            }));
        }
        List<String> offline = names.stream().filter(n -> !on.containsKey(n)).toList();
        parts.add(AuctionLedger.characters(url, offline));
        parts.add(AuctionLedger.house(url));
        @SuppressWarnings("unchecked")
        Map<Integer, Long>[] all = parts.toArray(Map[]::new);
        return AuctionLedger.sum(all);
    }

    /** Every player logged out, their final saves written. */
    void logOutAll() throws Exception {
        for (String name : List.copyOf(clients.keySet())) {
            assertTrue(logOut(name, Duration.ofSeconds(30)), name + " logged out");
            until(() -> released(name), name + "'s final save");
        }
    }

    interface Check {
        boolean holds() throws Exception;
    }

    static void until(Check check, String what) throws Exception {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(30);
        while (!check.holds()) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + what);
            Thread.sleep(50);
        }
    }

    @Override
    public void close() throws java.io.IOException {
        for (Thread t : alive.values()) {
            t.interrupt();
        }
        for (Client c : clients.values()) {
            c.close();
        }
        worlds.close();
        if (proxy != null) {
            proxy.close();
        }
    }
}
