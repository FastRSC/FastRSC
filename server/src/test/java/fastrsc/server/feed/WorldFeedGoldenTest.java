package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.server.persist.GameLogRow;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The feed's frames for one fixed walk, byte for byte against {@code golden.ndjson} and, binary, {@code golden.hex}
 * (a frame a line, after its length): the hello, a full snapshot, then a
 * delta of each kind (a step, a hit with a dialogue line over the head, an NPC's step with a line naming a player, an
 * arrow from a player at an NPC and a spell back, an item placed, restacked and taken, a
 * player gone, an NPC gone, a login at a freed index wearing a helmet beside steps ranked among the rows held before it,
 * a lone step ranked after it, a player's drop placed private and marked public as its owner's time runs out, a sword
 * wielded and nothing else, every kind of chat, the typed public line also over its speaker's head, the public and
 * clan lines naming whom they were sent to and the private and global ones no one, a teleport's bubble
 * and an opted-out player's telegrab bubble, a doorframe and a fire in the wilderness placed where the boot had none,
 * the fire burnt out, a live tick timed, and one timed with the memory read, of a fixed JVM). The map service's feed
 * client reads these files in its own tests (the web module's {@code GoldenFramesTest}), so a change to the wire format
 * fails here and there.
 * A mismatch writes what the feed sent to {@code build/test-results/feed-golden.ndjson}. Needs {@code -Dfastrsc.dataRoot}.
 */
class WorldFeedGoldenTest {

    private GameWorld world;
    private WorldFeed feed;
    private FeedRecorder recorder;
    private final List<Player> players = new ArrayList<>();
    private final List<Npc> npcs = new ArrayList<>();
    private long tick = 100;
    private final StringBuilder binaryOut = new StringBuilder();
    private final FeedJson.Model json = new FeedJson.Model();
    private final FeedBinary binary = new FeedBinary();
    private final List<Object> jsonDetails = new ArrayList<>();

    @Test
    void theFramesOfAFixedWalkAreTheGoldenOnes() throws IOException {
        world = TestWorld.of("uranium.conf");
        feed = new WorldFeed(new WorldFeed.Identity(1, "radium", "1", 1), line -> {});
        recorder = feed.recorder(world);
        world.gameLogs.tap = recorder::logged;
        world.onlinePlayer = hash -> players.stream().filter(p -> p.usernameHash == hash).findFirst().orElse(null);

        Player alpha = join("Alpha", 0, 120, 648);
        Player bravo = join("Bravo", 1, 125, 650);
        join("Wilder", 2, 220, 300);
        Player hider = join("Hider", 3, 122, 648);
        hider.flags = hider.flags.with(fastrsc.server.persist.CharacterStore.Flag.MAP_HIDDEN, true);
        Player staff = join("Staff", 4, 124, 648);
        staff.groupId = 3;
        staff.cache.put("invisible", true);
        alpha.level[3] = 7;
        alpha.sprite = 4;
        Npc man = npc(11, 126, 649);
        Npc far = npc(11, 230, 310);
        world.ground.add(new GroundItem(10, 25, false, 0, 0, 130, 650, null));

        StringBuilder out = new StringBuilder();
        out.append(new String(feed.hello(), StandardCharsets.UTF_8));
        WorldFeed.Reader r = feed.subscribe(64);
        WorldFeed.Reader rb = feed.subscribe(64, true);
        binaryOut.append(HexFormat.of().formatHex(feed.binaryHello())).append('\n');
        sample(r, rb, out);
        sample(r, rb, out);
        alpha.x = 121;
        alpha.hasMoved = true;
        sample(r, rb, out);
        bravo.damageUpdate = 3;
        bravo.level[3] = 7;
        bravo.chat = Mob.ChatLine.said("hello", man);
        man.x += 1;
        man.chat = Mob.ChatLine.said("Welcome, alpha!", bravo);
        bravo.projectile = new Mob.Projectile(man, 2);
        man.projectile = new Mob.Projectile(bravo, 1);
        sample(r, rb, out);
        GroundItem g = new GroundItem(20, 1, true, 0, 0, 131, 651, null);
        world.ground.add(g);
        sample(r, rb, out);
        g.amount = 2;
        world.ground.touched(g);
        sample(r, rb, out);
        world.ground.remove(g);
        g.removed = true;
        players.remove(bravo);
        world.unregisterNpc(man);
        sample(r, rb, out);
        join("Delta", 1, 126, 650).inventory.add(new Item(6, 1, false, true));
        hider.x = 123;
        hider.sprite = 2;
        hider.hasMoved = true;
        staff.y = 649;
        staff.sprite = 4;
        staff.hasMoved = true;
        far.x += 1;
        far.sprite = 2;
        sample(r, rb, out);
        hider.x = 124;
        hider.hasMoved = true;
        sample(r, rb, out);
        world.placeItem(10, 3, false, alpha, 132, 652);
        sample(r, rb, out);
        world.skipTicks(world.scaledGameMs(64000) / world.gameTick + 1);
        sample(r, rb, out);
        alpha.inventory.add(new Item(1, 1, false, true));
        sample(r, rb, out);
        alpha.chat = Mob.ChatLine.typed("Hi all", null, false);
        world.gameLog(GameLogRow.Table.CHAT_LOGS, alpha, null, "Alpha", "Hi all");
        world.gameLog(GameLogRow.Table.PRIVATE_MESSAGE_LOGS, alpha, null, "Alpha", "psst", "Charlie");
        world.gameLog(GameLogRow.Table.PRIVATE_MESSAGE_LOGS, alpha, null, "Alpha", "to everyone", "Global$");
        recorder.clanChat(alpha, "Clan", "clan \"line\"");
        recorder.heardPublic(staff, alpha);
        recorder.heardPublic(hider, alpha);
        recorder.heardClan(alpha, "Alpha", "Clan", "clan \"line\"");
        sample(r, rb, out);
        world.feed = recorder;
        fastrsc.server.player.Walking walking = new fastrsc.server.player.Walking(world);
        walking.teleport(alpha, 128, 656, true);
        walking.teleportBubble(hider, 133, 653, true);
        sample(r, rb, out);
        // The world is not populated: its boot has no scenery, and each object registered is one the boot lacks.
        world.sceneryChanges.register(new fastrsc.world.spawn.SceneryLoc(1, 134, 654, 1, 1));
        fastrsc.server.model.WorldObject fire = world.sceneryChanges.register(new fastrsc.world.spawn.SceneryLoc(97, 221, 301, 0, 0));
        sample(r, rb, out);
        world.sceneryChanges.unregister(fire);
        sample(r, rb, out);
        long[] jvm = {300L << 20, 512L << 20, 40, 75, -1};
        recorder.memorySource = into -> System.arraycopy(jvm, 0, into, 0, jvm.length);
        assertEquals(2, recorder.memoryEvery, "about a second of 640 ms ticks");
        recorder.timed(tick - 1, 4_321_987, 12_345, 1_500_000, 6);
        sample(r, rb, out);
        recorder.timed(tick - 1, 650_123_456, 0, -1, 6);
        jvm[0] = 280L << 20;
        jvm[2] = 43;
        jvm[3] = 79;
        jvm[4] = 1;
        recorder.timed(tick, 2_000_001, 999, 0, 7);
        recorder.timed(tick + 1, 3_000_000, 1_000, 2_048, 7);
        tick += 2;
        sample(r, rb, out);

        String expected;
        try (InputStream in = WorldFeedGoldenTest.class.getResourceAsStream("golden.ndjson")) {
            expected = in == null ? "" : new String(in.readAllBytes(), StandardCharsets.UTF_8);
        }
        if (!expected.equals(out.toString())) {
            Path actual = Path.of("build", "test-results", "feed-golden.ndjson");
            Files.createDirectories(actual.getParent());
            Files.writeString(actual, out);
        }
        assertEquals(expected, out.toString(), "the frames are golden.ndjson's; build/test-results/feed-golden.ndjson has what the feed sent");
        String expectedBinary;
        try (InputStream in = WorldFeedGoldenTest.class.getResourceAsStream("golden.hex")) {
            expectedBinary = in == null ? "" : new String(in.readAllBytes(), StandardCharsets.UTF_8);
        }
        if (!expectedBinary.equals(binaryOut.toString())) {
            Path actual = Path.of("build", "test-results", "feed-golden.hex");
            Files.createDirectories(actual.getParent());
            Files.writeString(actual, binaryOut);
        }
        assertEquals(expectedBinary, binaryOut.toString(),
                "the binary frames are golden.hex's, one a line after its length; build/test-results/feed-golden.hex has what the feed sent");
    }

    /**
     * The frames of a JSON reader and a binary one watching two players, byte for byte against {@code details-golden.ndjson}
     * and {@code details-golden.hex}, the whole stream (a frame a line, the binary ones after their length): the hello,
     * a full snapshot, the watch asked and answered at once with both players' details (one wielding, one carrying a note, a bank of
     * two stacks) and with the next sample their skills, quests, cache and fatigue, a change of amount, an unwatched
     * player's change sending nothing, a watched player gone, another player at its index, and the watch cut to one so
     * that the other's change sends nothing. The map service's feed
     * client reads the same files in its own tests. A mismatch writes what the feed sent to
     * {@code build/test-results/details-golden.*} and prints it.
     */
    @Test
    void theDetailsFramesOfAFixedWatchAreTheGoldenOnes() throws IOException {
        world = TestWorld.of("uranium.conf");
        feed = new WorldFeed(new WorldFeed.Identity(1, "radium", "1", 1), line -> {});
        recorder = feed.recorder(world);
        Player alpha = join("Alpha", 0, 120, 648);
        alpha.inventory.add(new Item(10, 25, false, false));
        alpha.inventory.add(new Item(1, 1, false, true));
        alpha.bank.add(new Item(11, 300, false, false));
        alpha.bank.add(new Item(10, 1_000_000, false, false));
        Player bravo = join("Bravo", 1, 125, 650);
        bravo.inventory.add(new Item(10, 3, true, false));
        Player carol = join("Carol", 2, 127, 650);
        carol.inventory.add(new Item(10, 1, false, false));

        StringBuilder out = new StringBuilder();
        out.append(new String(feed.hello(), StandardCharsets.UTF_8));
        WorldFeed.Reader r = feed.subscribe(64);
        WorldFeed.Reader rb = feed.subscribe(64, true);
        binaryOut.append(HexFormat.of().formatHex(feed.binaryHello())).append('\n');
        sample(r, rb, out);
        feed.watch(r, new int[] {0, 1});
        feed.watch(rb, new int[] {1, 0});
        sample(r, rb, out);
        alpha.inventory.getFirst().setAmount(30);
        sample(r, rb, out);
        carol.inventory.getFirst().setAmount(2);
        sample(r, rb, out);
        players.remove(bravo);
        sample(r, rb, out);
        join("Dora", 1, 126, 650).bank.add(new Item(20, 4, false, false));
        sample(r, rb, out);
        feed.watch(r, new int[] {1});
        feed.watch(rb, new int[] {1});
        sample(r, rb, out);
        alpha.inventory.getFirst().setAmount(31);
        sample(r, rb, out);
        assertEquals(5, jsonDetails.size(), "both players, their other parts, the amount, Bravo gone, Dora");

        golden("details-golden.ndjson", out.toString());
        golden("details-golden.hex", binaryOut.toString());
    }

    /** {@code actual} against the resource {@code name}; on a mismatch, written to build/test-results and printed. */
    private static void golden(String name, String actual) throws IOException {
        String expected;
        try (InputStream in = WorldFeedGoldenTest.class.getResourceAsStream(name)) {
            expected = in == null ? "" : new String(in.readAllBytes(), StandardCharsets.UTF_8);
        }
        if (!expected.equals(actual)) {
            Path file = Path.of("build", "test-results", name);
            Files.createDirectories(file.getParent());
            Files.writeString(file, actual);
            System.out.println("---- " + name + " ----\n" + actual + "---- end ----");
        }
        assertEquals(expected, actual, "the frames are " + name + "'s; build/test-results/" + name + " has what the feed sent");
    }

    private Player join(String name, int index, int x, int y) {
        Player p = TestWorld.player(world, name, index, x, y);
        p.resetWornItems();
        players.add(p);
        return p;
    }

    private Npc npc(int id, int x, int y) {
        Npc n = world.registerNpc(new NpcLoc(id, x, y, x - 3, x + 3, y - 3, y + 3));
        n.teleporting = false;
        npcs.add(n);
        return n;
    }

    /** One tick's cleanup, as GameServer.tick runs it (WorldFeedTest.tick), and the frames it sent the reader. */
    private void sample(WorldFeed.Reader r, WorldFeed.Reader rb, StringBuilder out) {
        assertTrue(recorder.begin(tick));
        for (Player p : players) {
            recorder.player(p);
            p.hasMoved = false;
            p.spriteChanged = false;
            p.appearanceChanged = false;
            p.chat = null;
            p.damageUpdate = Mob.NO_DAMAGE;
            p.actionBubble = -1;
            p.projectile = null;
        }
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            recorder.npc(i, n);
            if (n != null) {
                n.damageUpdate = Mob.NO_DAMAGE;
                n.chat = null;
                n.projectile = null;
            }
        }
        recorder.end();
        tick++;
        assertTrue(feed.step(), "a sample handed over");
        for (byte[] f; (f = r.frames.poll()) != null; ) {
            out.append(new String(f, StandardCharsets.UTF_8));
            java.util.Map<String, Object> frame = FeedJson.frame(f);
            json.apply(frame);
            if ("details".equals(frame.get("e"))) {
                jsonDetails.add(frame.get("d"));
            }
        }
        for (byte[] f; (f = rb.frames.poll()) != null; ) {
            binaryOut.append(HexFormat.of().formatHex(f)).append('\n');
            binary.apply(f);
        }
        assertEquals(json.classes, binary.classes, "the binary frames leave the world the JSON ones do, tick " + tick);
        assertEquals(json.chat, binary.chat);
        assertEquals(json.bubbles, binary.bubbles);
        assertEquals(json.projectiles, binary.projectiles);
        assertEquals(json.ticks, binary.ticks);
        assertEquals(json.memory, binary.memory);
        assertEquals(jsonDetails, binary.details);
        List<int[]> held = feed.heldForTest();
        int c = 0;
        for (var pool : binary.classes.values()) {
            assertEquals(pool.keySet().stream().sorted().toList(), java.util.Arrays.stream(held.get(c++)).mapToObj(k -> (long) k).toList(),
                    "the keys the ranks count among are the reader's, tick " + tick);
        }
    }
}
