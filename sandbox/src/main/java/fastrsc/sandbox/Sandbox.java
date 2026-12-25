package fastrsc.sandbox;

import fastrsc.content.api.model.Shop;
import fastrsc.content.api.plugins.AbstractShop;
import fastrsc.content.plugins.authentic.minigames.mage_arena.Gundai;
import fastrsc.content.plugins.authentic.npcs.Bankers;
import fastrsc.content.runtime.Registry;
import fastrsc.server.GameServer;
import fastrsc.server.model.Npc;
import fastrsc.server.net.MemoryTransport;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeoutException;

/**
 * One world on its own, booted under the test capability as a replay boots it (Embedded), its characters in memory and
 * its clients the caller: it connects, sends a client's bytes, closes a client's end, ticks, and drains what the world
 * wrote back. The same on the JVM and compiled to WebAssembly ({@code fastrsc.sandbox.wasm.Exports}).
 */
public final class Sandbox implements AutoCloseable {

    /** How long a tick may take before the world is taken to have hung. */
    private static final long TICK_TIMEOUT_MS = 60_000;
    /** The client ports connections are numbered from: any, as nothing the world sends depends on them. */
    private static final int FIRST_CLIENT_PORT = 40_000;
    private static final String CLIENT_ADDRESS = "127.0.0.1";

    private final GameServer server;
    private final MemoryTransport net;
    private final MemoryStore store;
    private final List<MemoryTransport.Memory> connections = new ArrayList<>();

    private Sandbox(GameServer server, MemoryTransport net, MemoryStore store) {
        this.server = server;
        this.net = net;
        this.store = store;
    }

    /**
     * Boots {@code conf} of {@code dataRoot} with {@code overrides} on top, as Embedded lays them: one IO thread, upstream's
     * {@code db_type}, no websockets, the test capability. Its log goes in {@code logDir}.
     */
    public static Sandbox boot(Path dataRoot, String conf, Map<String, String> overrides, Path logDir) throws IOException {
        Map<String, String> settings = new HashMap<>();
        settings.put("server_port", "0");
        settings.put("io_threads", "1");
        settings.put("server_name", "sandbox");
        settings.putAll(overrides);
        settings.put("db_type", "sqlite");
        settings.put("want_feature_websockets", "false");
        settings.put("test_capability", "true");
        SandboxHost host = new SandboxHost();
        GameServer server = GameServer.boot(host, dataRoot, conf, settings, logDir);
        return new Sandbox(server, host.platform.memory(), host.store);
    }

    /** A new client's connection, accepted now: its number, the world's accept ordinal. */
    public int connect() {
        MemoryTransport.Memory c = net.connect(FIRST_CLIENT_PORT + connections.size(), CLIENT_ADDRESS);
        if (c.ordinal() != connections.size()) {
            throw new IllegalStateException("connection " + connections.size() + " was accepted as " + c.ordinal());
        }
        connections.add(c);
        return c.ordinal();
    }

    /** {@code bytes} from connection {@code conn}'s client, each whole frame queued for the world. */
    public void send(int conn, byte[] bytes) {
        connection(conn).receive(bytes);
    }

    /** Connection {@code conn}'s client closes its end. */
    public void close(int conn) {
        connection(conn).clientClose();
    }

    /** Whether connection {@code conn} has ended, by either side. */
    public boolean closed(int conn) {
        return connection(conn).closed();
    }

    /** What the world wrote to connection {@code conn} since the last drain. */
    public byte[] drain(int conn) {
        return connection(conn).drain();
    }

    /**
     * Holds {@code c} in the world's store, in place of any character of its name, for its next login: a character set up
     * as the test capability's store allows, which nothing a client sends can do.
     */
    public void character(Character c) {
        store.put(c, fastrsc.server.login.SkillTable.of(server.config()), server.config().custom().wantEquipmentTab(),
                server.questPoints(c.quests()));
    }

    /** What a custom client on the world's own definitions logs in with after its credentials ({@link GameServer#loginLimits}). */
    public byte[] loginLimits() {
        return server.loginLimits();
    }

    /** The flags the world's config packet gives its custom client, as JSON ({@link fastrsc.server.protocol.ClientFlags}). */
    public String clientFlags() {
        return fastrsc.server.protocol.ClientFlags.json(server.config());
    }

    /**
     * What a bot reads of the world's rules, as JSON: {@code tickMs}, the game tick; {@code idleTimeOut}, the ticks from
     * the warning to stand still no longer to the time-out; {@code idleInFights}, whether a fight's ticks count to it.
     */
    public String serverTraits() {
        var game = server.config().game();
        var idle = fastrsc.server.player.PlayerEvents.idleTimer(game.gameTick(), game.idleTimer());
        return "{\"tickMs\":" + game.gameTick() + ",\"idleTimeOut\":" + idle.timeOutTicks() + ",\"idleInFights\":"
                + idle.countsFights() + "}";
    }

    /** The connections made so far. */
    public int connections() {
        return connections.size();
    }

    private MemoryTransport.Memory connection(int conn) {
        if (conn < 0 || conn >= connections.size()) {
            throw new IllegalArgumentException("no connection " + conn);
        }
        return connections.get(conn);
    }

    /** One tick, once the world has taken every byte sent. */
    public void tick() throws InterruptedException {
        if (!server.tickOnce(TICK_TIMEOUT_MS)) {
            throw new IllegalStateException("the tick did not finish in " + TICK_TIMEOUT_MS + " ms");
        }
    }

    /** Keys the world's random streams from {@code seed}, as a recording's host does. */
    public void seed(long seed) throws TimeoutException {
        server.seed(seed);
    }

    /** The world's digest of the last finished tick (record/replay §10.3). */
    public byte[] digest() {
        return server.digest();
    }

    /** The character {@code username} plays as JSON ({@link GameServer#labCharacter}); null for none in the world. */
    public String labCharacter(String username) throws TimeoutException {
        return server.labCharacter(username);
    }

    /** {@code edit}, a staff edit's JSON object, made to the character {@code username} plays ({@link GameServer#labEdit}). */
    public String labEdit(String username, String edit) throws TimeoutException {
        return server.labEdit(username, edit);
    }

    /** What the lab's calls made at this tick boundary written to every player's client now ({@link GameServer#labShow}). */
    public void labShow() throws TimeoutException {
        server.labShow();
    }

    /** The character {@code username} plays killed with no opponent ({@link GameServer#labKill}). */
    public String labKill(String username) throws TimeoutException {
        return server.labKill(username);
    }

    /** NPC {@code id} spawned at a tile for {@code minutes}, never respawning ({@link GameServer#labSpawnNpc}). */
    public String labSpawnNpc(int id, int x, int y, int radius, int minutes) throws TimeoutException {
        return server.labSpawnNpc(id, x, y, radius, minutes);
    }

    /** The NPC at {@code index} killed by no player's hand ({@link GameServer#labKillNpc}). */
    public String labKillNpc(int index) throws TimeoutException {
        return server.labKillNpc(index);
    }

    /** The NPC at {@code index}, waiting to respawn, respawned now ({@link GameServer#labRespawnNpc}). */
    public String labRespawnNpc(int index) throws TimeoutException {
        return server.labRespawnNpc(index);
    }

    /** The NPCs waiting to respawn, as JSON ({@link GameServer#labRespawns}). */
    public String labRespawns() throws TimeoutException {
        return server.labRespawns();
    }

    /** Each player's look as the world feed shows it, as JSON ({@link GameServer#labLooks}). */
    public String labLooks() throws TimeoutException {
        return server.labLooks();
    }

    /**
     * What opens a shop or the bank in the world, as its content says to the character {@code username} plays, as
     * JSON: {@code {"shops": [...], "bankers": [...]}}. A shop's keeper is an NPC whose talk a shop plugin takes
     * ({@code AbstractShop.blockTalkNpc}, which takes its Trade command too, AbstractShop.java:43-46), with the shops
     * its talk opens: the plugin's shop naming it as an owner, else every shop it has. A banker is an NPC whose talk
     * {@code Bankers} or the Mage Arena's {@code Gundai} takes, and whether it stands in a bank, outside of which it opens
     * none (Bankers.java:73-77, Gundai.java:51-54). Each
     * NPC: {@code index, id, x, y} where it stands, {@code sx, sy} its spawn.
     */
    public String labOpeners(String username) throws TimeoutException {
        return server.labRead(username, (world, triggers, owner) -> {
            if (owner == null) {
                throw new IllegalArgumentException("no " + username + " in the world");
            }
            if (!(triggers instanceof Registry r)) {
                throw new IllegalStateException("the world's triggers are no content registry: " + triggers);
            }
            var content = r.world();
            int bankMap = content.getServer().getConfig().BASED_MAP_DATA;
            var player = content.player(owner);
            player.fromEngine();
            try {
                StringBuilder shops = new StringBuilder();
                StringBuilder bankers = new StringBuilder();
                List<Object> talks = r.plugins("TalkNpcTrigger");
                for (int i = 0; i < world.npcCount; i++) {
                    Npc n = world.npcs[i];
                    if (n == null || n.removed) {
                        continue;
                    }
                    var npc = content.npc(n);
                    String where = "\"index\":" + n.index + ",\"id\":" + n.id + ",\"x\":" + n.x + ",\"y\":" + n.y
                            + ",\"sx\":" + n.loc.startX() + ",\"sy\":" + n.loc.startY();
                    for (Object plugin : talks) {
                        if (plugin instanceof AbstractShop shop && shop.blockTalkNpc(player, npc)) {
                            shops.append(shops.isEmpty() ? "" : ",").append('{').append(where).append(",\"plugin\":\"")
                                    .append(plugin.getClass().getSimpleName()).append("\",\"shops\":[");
                            List<Shop> its = keeperShops(shop.getShops(content), n.id);
                            for (int k = 0; k < its.size(); k++) {
                                shops.append(k == 0 ? "" : ",").append(shopJson(its.get(k).engine()));
                            }
                            shops.append("]}");
                        } else if (plugin instanceof Bankers b && b.blockTalkNpc(player, npc)
                                || plugin instanceof Gundai g && g.blockTalkNpc(player, npc)) {
                            bankers.append(bankers.isEmpty() ? "" : ",").append('{').append(where)
                                    .append(",\"inBank\":").append(npc.getLocation().isInBank(bankMap)).append('}');
                        }
                    }
                }
                return "{\"shops\":[" + shops + "],\"bankers\":[" + bankers + "]}";
            } finally {
                player.toEngine();
            }
        });
    }

    /** The shops of a plugin's {@code all} a keeper's talk opens: those naming it as an owner, else all of them. */
    private static List<Shop> keeperShops(Shop[] all, int id) {
        List<Shop> out = new ArrayList<>();
        for (Shop s : all) {
            if (s != null && s.ownerIDs != null && Arrays.stream(s.ownerIDs).anyMatch(o -> o == id)) {
                out.add(s);
            }
        }
        if (out.isEmpty()) {
            for (Shop s : all) {
                if (s != null) {
                    out.add(s);
                }
            }
        }
        return out;
    }

    /** A shop's definition: general, its buy and sell rates, its price sensitivity, its items' ids and base stock. */
    private static String shopJson(fastrsc.server.model.Shop s) {
        StringBuilder o = new StringBuilder("{\"general\":").append(s.general)
                .append(",\"buy\":").append(s.buyModifier)
                .append(",\"sell\":").append(s.sellModifier)
                .append(",\"sensitivity\":").append(s.priceModifier)
                .append(",\"items\":[");
        for (int i = 0; i < s.getShopSize(); i++) {
            int id = s.getShopItem(i).id;
            o.append(i == 0 ? "" : ",").append('[').append(id).append(',').append(s.getStock(id)).append(']');
        }
        return o.append("]}").toString();
    }

    /** A link to the world as the hosted engine's, in memory (docs/hosted-engine.md §1): its number. */
    public int engineOpen() {
        return server.engineOpen();
    }

    /** The engine's {@code bytes} on link {@code link}, handed to the world now. */
    public void engineWrite(int link, byte[] bytes) {
        server.engineWrite(link, bytes);
    }

    /** What the world wrote on link {@code link} since the last read; null once it closed the link and all was read. */
    public byte[] engineRead(int link) {
        return server.engineRead(link);
    }

    /** The engine closes link {@code link}: its seats stay as silent connections. */
    public void engineClose(int link) {
        server.engineClose(link);
    }

    /** Keeps {@code token} as the hosted bot's token of {@code username}'s character: false for no such character. */
    public boolean hostedToken(String username, String token) throws TimeoutException {
        return server.hostedToken(username, token);
    }

    /** The digest's entities as JSON (record/replay §10.6), the last tick's. */
    public String dump() throws java.util.concurrent.TimeoutException {
        return server.dump();
    }

    @Override
    public void close() {
        server.close();
    }
}
