package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.GameLogRow;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * The world feed on a world of the data root's Uranium conf with no server around it, the tick's cleanup played by
 * {@link #tick}: what a sample holds, what a delta carries, a map service's copy rebuilt from the frames against the world,
 * the line between the game thread and the feed's, and the readers that fall behind. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class WorldFeedTest {

    private static final int WILD_X = 220;
    private static final int WILD_Y = 300;

    private GameWorld world;
    private WorldFeed feed;
    private FeedRecorder recorder;
    private final List<Player> players = new ArrayList<>();
    private final List<String> log = new ArrayList<>();
    private long tick;

    @BeforeEach
    void boot() throws Exception {
        world = TestWorld.of("uranium.conf");
        world.populate();
        feed = new WorldFeed(new WorldFeed.Identity(1, "authentic", "1", 1), log::add);
        recorder = feed.recorder(world);
        world.gameLogs.tap = recorder::logged;
        world.onlinePlayer = hash -> players.stream().filter(p -> p.usernameHash == hash).findFirst().orElse(null);
    }

    /** The cleanup phase of one tick, as GameServer.tick runs it: the sample, then the flags reset. */
    private void tick() {
        boolean sampled = recorder.begin(tick);
        for (Player p : players) {
            if (sampled) {
                recorder.player(p);
            } else {
                recorder.skipped(p);
            }
            p.hasMoved = false;
            p.spriteChanged = false;
            p.appearanceChanged = false;
            p.chat = null;
            p.damageUpdate = Mob.NO_DAMAGE;
            p.actionBubble = -1;
        }
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (sampled) {
                recorder.npc(i, n);
            }
            if (n != null) {
                n.damageUpdate = Mob.NO_DAMAGE;
                n.chat = null;
            }
        }
        if (sampled) {
            recorder.end();
        }
        tick++;
        world.advanceTick();
    }

    private Player join(String name, int index, int x, int y) {
        Player p = TestWorld.player(world, name, index, x, y);
        p.resetWornItems();
        players.add(p);
        return p;
    }

    /** Every frame the reader has waiting. */
    private static List<Map<String, Object>> frames(WorldFeed.Reader r) {
        List<Map<String, Object>> out = new ArrayList<>();
        for (byte[] f; (f = r.frames.poll()) != null; ) {
            out.add(FeedJson.frame(f));
        }
        return out;
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Object> data(Map<String, Object> frame) {
        return (Map<String, Object>) frame.get("d");
    }

    private FeedJson.Model sampled(WorldFeed.Reader r) {
        tick();
        assertTrue(feed.step(), "a sample handed over");
        FeedJson.Model m = new FeedJson.Model();
        frames(r).forEach(m::apply);
        return m;
    }

    @Test
    void theFullSnapshotHoldsEveryPlayerNpcAndGroundItem() {
        Player plain = join("Plain", 0, 120, 648);
        Player wild = join("Wilder", 1, WILD_X, WILD_Y);
        Player hider = join("Hider", 2, 122, 648);
        hider.cache.put(FeedRecorder.MAP_HIDDEN, true);
        Player status = join("Status", 3, 123, 648);
        status.cache.put("setting_hide_online", 1);
        Player staff = join("Staff", 4, 124, 648);
        staff.groupId = 3;
        staff.cache.put("invisible", true);
        plain.level[3] = 7;
        plain.sprite = 4;
        WorldFeed.Reader r = feed.subscribe(16);
        FeedJson.Model m = sampled(r);
        assertEquals(1, m.fulls, "a reader's first frame is a full snapshot");

        Map<Long, List<Object>> ps = m.rows("players");
        assertEquals(5, ps.size());
        List<Object> row = ps.get(0L);
        assertEquals(List.of(0L, 0L, 120L, 648L, "Plain", 4L), row.subList(0, 6));
        assertNull(FeedJson.Model.col(row, WorldFeed.IN_COMBAT));
        assertEquals(7L, row.get(WorldFeed.HP));
        assertEquals(10L, row.get(WorldFeed.MAX_HP));
        assertEquals((long) fastrsc.server.view.ViewUpdater.combatLevel(world, plain), row.get(WorldFeed.COMBAT));
        assertEquals("1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0", row.get(WorldFeed.LOOK), "the renderer's appearance token");
        assertNull(FeedJson.Model.col(row, WorldFeed.FLAGS), "no flags");
        assertEquals(10L, row.get(WorldFeed.GROUP));
        assertEquals((long) WorldFeed.WILDERNESS, ps.get(1L).get(WorldFeed.FLAGS));
        assertEquals((long) WorldFeed.OPTED_OUT, ps.get(2L).get(WorldFeed.FLAGS), "the account's map_hidden");
        assertEquals((long) WorldFeed.OPTED_OUT, ps.get(3L).get(WorldFeed.FLAGS), "upstream's setting_hide_online");
        assertEquals((long) WorldFeed.HIDDEN_STAFF, ps.get(4L).get(WorldFeed.FLAGS));
        assertEquals(3L, ps.get(4L).get(WorldFeed.GROUP));
        assertNotNull(wild);

        Map<Long, List<Object>> ns = m.rows("npcs");
        int npcs = 0;
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n != null && !n.removed) {
                npcs++;
                List<Object> nr = ns.get((long) i);
                assertNotNull(nr, "NPC " + i + ", seen by nobody");
                assertEquals(List.of((long) i, (long) n.id, (long) n.x, (long) n.y, n.def.name(), (long) n.sprite), nr.subList(0, 6));
                assertEquals((long) n.level[Npc.HITS], nr.get(WorldFeed.HP));
                assertEquals((long) n.def.combatLevel(), nr.get(WorldFeed.COMBAT));
                assertEquals(fastrsc.server.npc.NpcAi.inWilderness(n.x, n.y) ? (Object) (long) WorldFeed.WILDERNESS : null,
                        FeedJson.Model.col(nr, WorldFeed.FLAGS));
            }
        }
        assertTrue(npcs > 1_000, npcs + " NPCs");
        assertEquals(npcs, ns.size());
        assertEquals(world.ground.count(), m.rows("ground").size());
        assertTrue(world.ground.count() > 100, world.ground.count() + " ground items");
    }

    @Test
    @SuppressWarnings("unchecked")
    void aDeltaCarriesOnlyWhatChanged() {
        Player a = join("Alpha", 0, 120, 648);
        Player b = join("Bravo", 1, 125, 648);
        WorldFeed.Reader r = feed.subscribe(64);
        WorldFeed.Reader asked = feed.subscribe(64, true);
        WorldFeed.Reader unasked = feed.subscribe(64, true, FeedWire.FORMAT_UNASKED);
        sampled(r);
        Map<String, Object> quiet = deltaAfter(() -> {});
        assertEquals(Map.of("tick", tick - 1), quiet, "a tick where nothing changed names its tick alone");

        Map<String, Object> d = deltaAfter(() -> {
            a.x = 121;
            a.hasMoved = true;
        });
        assertEquals(List.of(List.of(0L, (long) WorldFeed.X, 121L)), ((Map<String, Object>) d.get("players")).get("p"));
        assertEquals(List.of("tick", "players"), new ArrayList<>(d.keySet()));

        d = deltaAfter(() -> {
            b.damageUpdate = 3;
            b.level[3] = 7;
            b.chat = Mob.ChatLine.typed("hello", null, false);
        });
        List<Object> patch = (List<Object>) ((List<Object>) ((Map<String, Object>) d.get("players")).get("p")).getFirst();
        Map<Long, Object> cols = new TreeMap<>();
        for (int i = 1; i < patch.size(); i += 2) {
            cols.put((Long) patch.get(i), patch.get(i + 1));
        }
        long at = tick - 1;
        assertEquals(Map.of((long) WorldFeed.HP, 7L, (long) WorldFeed.DMG, 3L, (long) WorldFeed.DMG_TICK, at, (long) WorldFeed.MSG, "hello",
                (long) WorldFeed.MSG_TICK, at), cols);

        Npc n = firstNpc();
        d = deltaAfter(() -> n.x += 1);
        assertEquals(List.of(List.of((long) n.index, (long) WorldFeed.X, (long) n.x)), ((Map<String, Object>) d.get("npcs")).get("p"));

        d = deltaAfter(() -> {
            a.appearanceChanged = true;
            a.wornItems[5] = 77;
        });
        assertEquals(List.of(List.of(0L, (long) WorldFeed.LOOK, "1,2,3,0,0,77,0,0,0,0,0,0|2,8,14,0")),
                ((Map<String, Object>) d.get("players")).get("p"));

        d = deltaAfter(() -> players.remove(b));
        assertEquals(List.of(1L), ((Map<String, Object>) d.get("players")).get("r"));
        long npcIndex = n.index;
        d = deltaAfter(() -> world.unregisterNpc(n));
        assertEquals(List.of(npcIndex), ((Map<String, Object>) d.get("npcs")).get("r"));

        GroundItem g = new GroundItem(10, 25, false, 0, 0, 130, 650, null);
        d = deltaAfter(() -> world.ground.add(g));
        List<Object> u = (List<Object>) ((List<Object>) ((Map<String, Object>) d.get("ground")).get("u")).getFirst();
        assertEquals(List.of(10L, 130L, 650L), u.subList(1, 4));
        assertEquals(25L, u.get(WorldFeed.AMOUNT));
        long key = (Long) u.getFirst();
        d = deltaAfter(() -> {
            g.amount = 26;
            world.ground.touched(g);
        });
        assertEquals(List.of(List.of(key, (long) WorldFeed.AMOUNT, 26L)), ((Map<String, Object>) d.get("ground")).get("p"));
        d = deltaAfter(() -> {
            world.ground.remove(g);
            g.removed = true;
        });
        assertEquals(List.of(key), ((Map<String, Object>) d.get("ground")).get("r"));

        Player c = join("Charlie", 2, 125, 650);
        int keysBefore = recorder.keysMade;
        d = deltaAfter(() -> {
            a.chat = Mob.ChatLine.typed("Hi all", null, false);
            world.gameLog(GameLogRow.Table.CHAT_LOGS, a, null, "Alpha", "Hi all");
            recorder.heardPublic(c, a);
            recorder.heardPublic(c, a);
            world.gameLog(GameLogRow.Table.PRIVATE_MESSAGE_LOGS, a, null, "Alpha", "psst", "Charlie");
            recorder.heardPrivate(c, "Alpha", "Charlie", "psst");
            world.gameLog(GameLogRow.Table.PRIVATE_MESSAGE_LOGS, a, null, "Alpha", "to everyone", "Global$");
            recorder.heardGlobal(c, "Alpha", "to everyone");
            world.gameLog(GameLogRow.Table.CHAT_LOGS, a, null, "Alpha", "(Global) and again");
            recorder.clanChat(a, "Clan", "clan line");
            recorder.heardClan(c, "Alpha", "Clan", "clan line");
            recorder.heardClan(a, "Alpha", "Clan", "clan line");
            recorder.heardGlobal(c, "Alpha", "a line no row holds");
            world.gameLog(GameLogRow.Table.GENERIC_LOGS, a, null, "Alpha picked up coins");
        });
        assertEquals(List.of(Map.of("k", "public", "f", "Alpha", "i", 0L, "m", "Hi all", "h", List.of(2L)),
                Map.of("k", "private", "f", "Alpha", "i", 0L, "t", "Charlie", "m", "psst", "h", List.of(2L)),
                Map.of("k", "global", "f", "Alpha", "i", 0L, "m", "to everyone", "h", List.of(2L)),
                Map.of("k", "global", "f", "Alpha", "i", 0L, "m", "(Global) and again"),
                Map.of("k", "clan", "f", "Alpha", "i", 0L, "t", "Clan", "m", "clan line", "h", List.of(0L, 2L))),
                d.get("chat"), "each line with the players it was sent to, by key, once each and ascending");
        assertEquals(5, recorder.keysMade - keysBefore, "a line's key is made once for the readers it goes to in turn");

        FeedBinary six = new FeedBinary();
        FeedBinary five = new FeedBinary();
        for (byte[] f; (f = asked.frames.poll()) != null; ) {
            six.chat.clear();
            six.apply(f);
        }
        for (byte[] f; (f = unasked.frames.poll()) != null; ) {
            five.chat.clear();
            five.apply(f);
        }
        assertEquals(java.util.Arrays.asList(List.of(2L), List.of(2L), List.of(2L), null, List.of(0L, 2L)),
                six.chat.stream().map(l -> l.get("h")).toList(), "a reader of format 6 is told who was sent each line");
        assertEquals(5, five.chat.size());
        assertTrue(five.chat.stream().noneMatch(l -> l.containsKey("h")), "a reader of 5 is not: " + five.chat);
        assertEquals(six.classes, five.classes, "and the two are sent the same rows");
    }

    private Npc firstNpc() {
        for (int i = 0; i < world.npcCount; i++) {
            if (world.npcs[i] != null && !world.npcs[i].removed) {
                return world.npcs[i];
            }
        }
        throw new AssertionError("no NPC");
    }

    /**
     * The view meets each viewer's speakers in that viewer's own order, so public lines go to their readers interleaved:
     * each line's key is made once all the same, and each line names its readers once each and ascending.
     */
    @Test
    @SuppressWarnings("unchecked")
    void interleavedPublicLinesNameTheirReadersWithOneKeyALine() {
        Player a = join("Alpha", 0, 120, 648);
        Player b = join("Bravo", 1, 125, 648);
        Player c = join("Charlie", 2, 125, 650);
        Player d = join("Delta", 3, 126, 650);
        WorldFeed.Reader r = feed.subscribe(64);
        sampled(r);
        int keysBefore = recorder.keysMade;
        Mob.ChatLine fromA = Mob.ChatLine.typed("from a", null, false);
        Map<String, Object> delta = deltaAfter(() -> {
            a.chat = fromA;
            b.chat = Mob.ChatLine.typed("from b", null, false);
            world.gameLog(GameLogRow.Table.CHAT_LOGS, a, null, "Alpha", "from a");
            world.gameLog(GameLogRow.Table.CHAT_LOGS, b, null, "Bravo", "from b");
            recorder.heardPublic(d, a);
            recorder.heardPublic(d, b);
            recorder.heardPublic(c, b);
            recorder.heardPublic(c, a);
            recorder.heardPublic(b, a);
            recorder.heardPublic(d, a);
            recorder.heardPublic(a, b);
        });
        assertEquals(List.of(Map.of("k", "public", "f", "Alpha", "i", 0L, "m", "from a", "h", List.of(1L, 2L, 3L)),
                Map.of("k", "public", "f", "Bravo", "i", 1L, "m", "from b", "h", List.of(0L, 2L, 3L))), delta.get("chat"));
        assertEquals(2, recorder.keysMade - keysBefore, "one key a line, whatever order its readers come in");

        int keysAfter = recorder.keysMade;
        delta = deltaAfter(() -> {
            a.chat = fromA;
            world.gameLog(GameLogRow.Table.CHAT_LOGS, a, null, "Alpha", "from a");
            recorder.heardPublic(c, a);
        });
        assertEquals(List.of(Map.of("k", "public", "f", "Alpha", "i", 0L, "m", "from a", "h", List.of(2L))), delta.get("chat"),
                "the next sample's line, the very same line, names only its own readers");
        assertEquals(1, recorder.keysMade - keysAfter);
    }

    private Map<String, Object> deltaAfter(Runnable change) {
        WorldFeed.Reader r = feed.readersForTest().stream().filter(x -> !x.binary).findFirst().orElseThrow();
        frames(r);
        change.run();
        tick();
        assertTrue(feed.step());
        List<Map<String, Object>> f = frames(r);
        assertEquals(1, f.size());
        return data(f.getFirst());
    }

    /**
     * A seeded walk of joins, leaves, steps, turns, hits, looks, flags, NPC moves, deaths and respawns, and items placed,
     * restacked and taken, sampled every tick: the copy a map service rebuilds from the full snapshot and the deltas is the
     * world as it stands, row for row, and a full snapshot taken at the end agrees with it.
     */
    @Test
    void aCopyRebuiltFromTheDeltasIsTheWorld() {
        Random rnd = new Random(20261124);
        WorldFeed.Reader r = feed.subscribe(1_000);
        WorldFeed.Reader rb = feed.subscribe(1_000, true);
        FeedJson.Model copy = new FeedJson.Model();
        FeedBinary binary = new FeedBinary();
        List<GroundItem> placed = new ArrayList<>();
        List<Npc> dead = new ArrayList<>();
        int next = 0;
        for (int step = 0; step < 400; step++) {
            for (int c = 0; c < 6; c++) {
                switch (rnd.nextInt(11)) {
                    case 0 -> {
                        int index = freeIndex();
                        if (index >= 0) {
                            join("p" + next++, index, 100 + rnd.nextInt(100), 500 + rnd.nextInt(200));
                        }
                    }
                    case 1 -> {
                        if (!players.isEmpty()) {
                            players.remove(rnd.nextInt(players.size()));
                        }
                    }
                    case 2, 3 -> {
                        if (!players.isEmpty()) {
                            Player p = players.get(rnd.nextInt(players.size()));
                            p.x += rnd.nextInt(3) - 1;
                            p.y += rnd.nextInt(3) - 1;
                            p.sprite = rnd.nextInt(8);
                        }
                    }
                    case 4 -> {
                        if (!players.isEmpty()) {
                            Player p = players.get(rnd.nextInt(players.size()));
                            p.level[3] = rnd.nextInt(11);
                            if (rnd.nextBoolean()) {
                                p.damageUpdate = rnd.nextInt(5);
                            }
                        }
                    }
                    case 5 -> {
                        if (!players.isEmpty()) {
                            Player p = players.get(rnd.nextInt(players.size()));
                            p.wornItems[rnd.nextInt(Player.WORN_SLOTS)] = rnd.nextInt(200);
                            p.appearanceChanged = true;
                            if (rnd.nextBoolean()) {
                                p.cache.put(FeedRecorder.MAP_HIDDEN, rnd.nextBoolean());
                            }
                        }
                    }
                    case 6, 7 -> {
                        Npc n = world.npcs[rnd.nextInt(world.npcCount)];
                        if (n != null && !n.removed) {
                            n.x += rnd.nextInt(3) - 1;
                            n.sprite = rnd.nextInt(8);
                            n.level[Npc.HITS] = Math.max(0, n.level[Npc.HITS] - rnd.nextInt(3));
                        }
                    }
                    case 8 -> {
                        Npc n = world.npcs[rnd.nextInt(world.npcCount)];
                        if (n != null && !n.removed) {
                            n.removed = true;
                            dead.add(n);
                        } else if (!dead.isEmpty()) {
                            dead.removeFirst().removed = false;
                        }
                    }
                    case 9 -> {
                        long owner = players.isEmpty() || rnd.nextBoolean() ? 0 : players.get(rnd.nextInt(players.size())).usernameHash;
                        GroundItem g = new GroundItem(10 + rnd.nextInt(50), 1 + rnd.nextInt(5), false, owner, world.gameTime(),
                                100 + rnd.nextInt(100), 500 + rnd.nextInt(200), null);
                        world.ground.add(g);
                        placed.add(g);
                    }
                    default -> {
                        if (!placed.isEmpty()) {
                            GroundItem g = placed.get(rnd.nextInt(placed.size()));
                            if (rnd.nextBoolean()) {
                                g.amount++;
                                world.ground.touched(g);
                            } else {
                                world.ground.remove(g);
                                g.removed = true;
                                placed.remove(g);
                            }
                        }
                    }
                }
            }
            tick();
            assertTrue(feed.step());
            frames(r).forEach(copy::apply);
            for (byte[] f; (f = rb.frames.poll()) != null; ) {
                binary.apply(f);
            }
            assertEquals(copy.classes, binary.classes, "the binary frames' copy is the JSON frames', step " + step);
            assertEquals(copy.chat, binary.chat, "and so is their chat");
            List<int[]> held = feed.heldForTest();
            int c = 0;
            for (var pool : binary.classes.values()) {
                assertEquals(pool.keySet().stream().sorted().toList(), Arrays.stream(held.get(c++)).mapToObj(k -> (long) k).toList(),
                        "the keys a frame's ranks count among are the reader's, step " + step);
            }
            if (step % 50 == 49) {
                assertCopyIsTheWorld(copy);
            }
        }
        assertEquals(1, copy.fulls, "one full snapshot, at the start");
        assertEquals(1, binary.fulls);
        WorldFeed.Reader late = feed.subscribe(4);
        WorldFeed.Reader lateBinary = feed.subscribe(4, true);
        tick();
        assertTrue(feed.step());
        frames(r).forEach(copy::apply);
        FeedJson.Model fresh = new FeedJson.Model();
        frames(late).forEach(fresh::apply);
        assertEquals(1, fresh.fulls);
        assertEquals(fresh.classes, shown(copy.classes, copy.tick),
                "a full snapshot now is the copy the deltas built, but for the hits the client no longer shows");
        FeedBinary freshBinary = new FeedBinary();
        freshBinary.apply(lateBinary.frames.poll());
        assertEquals(fresh.classes, freshBinary.classes, "and so is a binary one");
        assertCopyIsTheWorld(copy);
        for (Player p : players) {
            p.x++;
            p.sprite = 2;
            p.hasMoved = true;
        }
        players.remove(0);
        tick();
        assertTrue(feed.step());
        frames(r).forEach(copy::apply);
        freshBinary.apply(lateBinary.frames.poll());
        assertEquals(shown(copy.classes, copy.tick), shown(freshBinary.classes, copy.tick),
                "a delta after it is ranked among the rows the snapshot held");
    }

    /** {@code classes} as a full snapshot at {@code tick} sends them: each hit, line and bubble the client no longer shows left out. */
    private static Map<String, Map<Long, List<Object>>> shown(Map<String, Map<Long, List<Object>>> classes, long tick) {
        Map<String, Map<Long, List<Object>>> out = new java.util.LinkedHashMap<>();
        classes.forEach((cls, rows) -> {
            Map<Long, List<Object>> m = new java.util.LinkedHashMap<>();
            rows.forEach((k, row) -> {
                List<Object> c = new ArrayList<>(row);
                drop(c, tick, WorldFeed.DMG, WorldFeed.SPLAT_SHOWN_MS);
                drop(c, tick, WorldFeed.MSG, WorldFeed.LINE_SHOWN_MS);
                drop(c, tick, WorldFeed.BUBBLE, WorldFeed.BUBBLE_SHOWN_MS);
                while (!c.isEmpty() && c.getLast() == null) {
                    c.removeLast();
                }
                m.put(k, c);
            });
            out.put(cls, m);
        });
        return out;
    }

    private static void drop(List<Object> row, long tick, int col, int shownMs) {
        if (FeedJson.Model.col(row, col + 1) instanceof Long at && (tick - at) * WorldFeed.DEFAULT_TICK_MS >= shownMs) {
            row.set(col, null);
            row.set(col + 1, null);
        }
    }

    /**
     * Each line over a head says where it came from: one typed in public chat is not {@link WorldFeed#DIALOGUE}, a
     * player's side of a dialogue and an NPC's line are, a moderator's typed through an NPC it possesses is not, and a
     * dialogue line holding a player's name as words of it, in any case and whatever stands between them, is
     * {@link WorldFeed#NAMED} too (a word that only starts with a name is not). The flags stay with the line while the
     * row changes otherwise and go with it, and only the typed line is chat.
     */
    @Test
    void eachLineSaysWhetherItWasTypedAndWhetherItNamesAPlayer() {
        Player a = join("Alpha", 0, 120, 648);
        Player b = join("Mr_Bravo", 1, 125, 648);
        WorldFeed.Reader r = feed.subscribe(64);
        WorldFeed.Reader rb = feed.subscribe(64, true);
        FeedJson.Model copy = new FeedJson.Model();
        FeedBinary binary = new FeedBinary();
        Runnable read = () -> {
            tick();
            assertTrue(feed.step());
            frames(r).forEach(copy::apply);
            for (byte[] f; (f = rb.frames.poll()) != null; ) {
                binary.apply(f);
            }
            assertEquals(copy.classes, binary.classes);
            assertEquals(copy.chat, binary.chat);
        };
        read.run();
        Npc greeter = firstNpc();
        Npc speller = nextNpc(greeter);
        Npc possessed = nextNpc(speller);
        a.chat = Mob.ChatLine.typed("Hi all", null, false);
        world.gameLog(GameLogRow.Table.CHAT_LOGS, a, null, "Alpha", "Hi all");
        b.chat = Mob.ChatLine.said("What's the problem?", greeter);
        greeter.chat = Mob.ChatLine.said("Well met, mr bravo!", b);
        speller.chat = Mob.ChatLine.said("Alphabet soup", a);
        possessed.chat = Mob.ChatLine.typed("I am a man", null, false);
        read.run();
        assertEquals(0, lineFlags(copy, "players", 0), "a line typed in public chat");
        assertEquals(WorldFeed.DIALOGUE, lineFlags(copy, "players", 1), "a player's side of a dialogue");
        assertEquals(WorldFeed.DIALOGUE | WorldFeed.NAMED, lineFlags(copy, "npcs", greeter.index), "an NPC's line naming Mr_Bravo");
        assertEquals(WorldFeed.DIALOGUE, lineFlags(copy, "npcs", speller.index), "alphabet is no name");
        assertEquals(0, lineFlags(copy, "npcs", possessed.index), "typed through an NPC");
        assertEquals(List.of("Hi all"), copy.chat.stream().map(l -> l.get("m")).toList(), "only the typed line is chat");
        assertEquals(List.of(FeedWire.CHAT_FROM_SPEAKER | FeedWire.CHAT_OVERHEAD), binary.heads,
                "the typed line is the one over its speaker's head");

        b.x = 126;
        b.hasMoved = true;
        greeter.x += 1;
        read.run();
        assertEquals(WorldFeed.DIALOGUE, lineFlags(copy, "players", 1), "the flags stay with the line as the row steps");
        assertEquals(WorldFeed.DIALOGUE | WorldFeed.NAMED, lineFlags(copy, "npcs", greeter.index));
        assertEquals("What's the problem?", copy.rows("players").get(1L).get(WorldFeed.MSG));

        a.chat = Mob.ChatLine.said("Alpha, here", greeter);
        b.chat = Mob.ChatLine.typed("Bye", null, false);
        read.run();
        assertEquals(WorldFeed.DIALOGUE | WorldFeed.NAMED, lineFlags(copy, "players", 0), "a dialogue line naming its own speaker");
        assertEquals(0, lineFlags(copy, "players", 1), "and they go with the line a typed one replaces");
        assertEquals(List.of("Hi all"), copy.chat.stream().map(l -> l.get("m")).toList(), "a typed line no game log row holds is no chat");

        a.chat = Mob.ChatLine.said("Hi all", greeter);
        world.gameLog(GameLogRow.Table.CHAT_LOGS, a, null, "Alpha", "Hi all");
        read.run();
        assertEquals(List.of(FeedWire.CHAT_FROM_SPEAKER), binary.heads,
                "a typed line a dialogue one of the same words replaced over the head is not the line over it");
        assertEquals(WorldFeed.DIALOGUE, lineFlags(copy, "players", 0));
    }

    /** The row's flags of its line ({@link WorldFeed#DIALOGUE}, {@link WorldFeed#NAMED}). */
    private static int lineFlags(FeedJson.Model copy, String cls, long key) {
        Object f = FeedJson.Model.col(copy.rows(cls).get(key), WorldFeed.FLAGS);
        return f == null ? 0 : (int) (long) (Long) f & (WorldFeed.DIALOGUE | WorldFeed.NAMED);
    }

    private Npc nextNpc(Npc after) {
        for (int i = after.index + 1; i < world.npcCount; i++) {
            if (world.npcs[i] != null && !world.npcs[i].removed) {
                return world.npcs[i];
            }
        }
        throw new AssertionError("no NPC after " + after.index);
    }

    /**
     * A full snapshot, the first frame of a reader that joins late, carries a row's hit only while the game's client
     * shows its splat (1 s: ages 0 and 1 at 640 ms a tick) and its line and bubble only while it shows them (3 s: up to
     * age 4), else null; a reader that saw them come keeps them, as the deltas carry nothing new of them.
     */
    @Test
    void aFullSnapshotCarriesAHitALineOrABubbleOnlyWhileTheClientShowsIt() {
        Player a = join("Alpha", 0, 120, 648);
        WorldFeed.Reader r = feed.subscribe(64);
        FeedJson.Model copy = sampled(r);
        a.chat = Mob.ChatLine.said("Hello there", null);
        a.damageUpdate = 2;
        a.actionBubble = 33;
        for (int age = 0; age <= 6; age++) {
            WorldFeed.Reader late = feed.subscribe(4);
            WorldFeed.Reader lateBinary = feed.subscribe(4, true);
            tick();
            assertTrue(feed.step());
            frames(r).forEach(copy::apply);
            FeedJson.Model fresh = new FeedJson.Model();
            frames(late).forEach(fresh::apply);
            FeedBinary freshBinary = new FeedBinary();
            freshBinary.apply(lateBinary.frames.poll());
            feed.unsubscribe(late);
            feed.unsubscribe(lateBinary);
            assertEquals(fresh.classes, freshBinary.classes, "age " + age);
            List<Object> row = fresh.rows("players").get(0L);
            long at = copy.tick - age;
            assertEquals(age <= 1 ? List.of(2L, at) : java.util.Arrays.asList(null, null),
                    java.util.Arrays.asList(FeedJson.Model.col(row, WorldFeed.DMG), FeedJson.Model.col(row, WorldFeed.DMG_TICK)), "the hit at age " + age);
            assertEquals(age <= 4 ? List.of("Hello there", at) : java.util.Arrays.asList(null, null),
                    java.util.Arrays.asList(FeedJson.Model.col(row, WorldFeed.MSG), FeedJson.Model.col(row, WorldFeed.MSG_TICK)), "the line at age " + age);
            assertEquals(age <= 4 ? List.of(33L, at) : java.util.Arrays.asList(null, null),
                    java.util.Arrays.asList(FeedJson.Model.col(row, WorldFeed.BUBBLE), FeedJson.Model.col(row, WorldFeed.BUBBLE_TICK)), "the bubble at age " + age);
            assertEquals("Hello there", copy.rows("players").get(0L).get(WorldFeed.MSG), "the reader that saw it keeps it");
        }
        players.remove(a);
        join("Bravo", 0, 121, 648).chat = Mob.ChatLine.said("Hi", null);
        tick();
        assertTrue(feed.step());
        frames(r).forEach(copy::apply);
        assertEquals(java.util.Arrays.asList("Hi", copy.tick, null, null), java.util.Arrays.asList(FeedJson.Model.col(copy.rows("players").get(0L),
                WorldFeed.MSG), FeedJson.Model.col(copy.rows("players").get(0L), WorldFeed.MSG_TICK), FeedJson.Model.col(copy.rows("players").get(0L),
                WorldFeed.DMG), FeedJson.Model.col(copy.rows("players").get(0L), WorldFeed.BUBBLE)), "a login at the index: the new player's own line alone");
    }

    /**
     * A teleport's bubble (Player.java:2939-2945) and content's at a tile (Functions.java:1372-1377) go in the sample of
     * their tick, at the tile, with the packet's kind and the hiding bits and tile of the player they give away: opted
     * out, invisible staff, the wilderness where the player or the bubble stands. Bubbles of a tick not sampled wait for
     * the next sample, unless the client would have stopped drawing them by then; a full snapshot carries none; the
     * binary frames carry the same as the JSON ones.
     */
    @Test
    void aTeleportBubbleGoesInTheSampleOfItsTickWithItsPlayersHidingBits() {
        Player a = join("Alpha", 0, 120, 648);
        Player hider = join("Hider", 1, 122, 648);
        hider.cache.put(FeedRecorder.MAP_HIDDEN, true);
        Player staff = join("Staff", 2, 124, 648);
        staff.groupId = 3;
        staff.cache.put("invisible", true);
        Player wild = join("Wilder", 3, WILD_X, WILD_Y);
        world.feed = recorder;
        fastrsc.server.player.Walking walking = new fastrsc.server.player.Walking(world);
        WorldFeed.Reader r = feed.subscribe(64);
        WorldFeed.Reader rb = feed.subscribe(64, true);
        FeedJson.Model copy = new FeedJson.Model();
        FeedBinary binary = new FeedBinary();
        assertEquals(List.of(), bubblesOfNext(r, rb, copy, binary), "none before any");

        walking.teleport(a, 130, 660, true);
        walking.teleport(a, 140, 660, false);
        walking.teleport(hider, 131, 661, true);
        walking.teleport(staff, 132, 662, true);
        walking.teleport(wild, 133, 663, true);
        walking.teleportBubble(a, 150, 670, true);
        walking.teleportBubble(a, 150, 670, true);
        walking.teleportBubble(hider, 150, 670, true);
        assertEquals(List.of(List.of(120L, 648L, 0L, 0L, 120L, 648L), List.of(122L, 648L, 0L, (long) WorldFeed.OPTED_OUT, 122L, 648L),
                List.of(124L, 648L, 0L, (long) WorldFeed.HIDDEN_STAFF, 124L, 648L),
                List.of((long) WILD_X, (long) WILD_Y, 0L, (long) WorldFeed.WILDERNESS, (long) WILD_X, (long) WILD_Y),
                List.of(150L, 670L, 1L, 0L, 140L, 660L), List.of(150L, 670L, 1L, 0L, 140L, 660L),
                List.of(150L, 670L, 1L, (long) WorldFeed.OPTED_OUT, 131L, 661L)), bubblesOfNext(r, rb, copy, binary),
                "where each stood, the teleport without one left out, each bubble with the bits and tile of whom it gives away");

        walking.teleportBubble(a, WILD_X, WILD_Y, false);
        assertEquals(List.of(List.of((long) WILD_X, (long) WILD_Y, 0L, (long) WorldFeed.WILDERNESS, 140L, 660L)),
                bubblesOfNext(r, rb, copy, binary),
                "a bubble in the wilderness, its player outside");
        assertEquals(List.of(), bubblesOfNext(r, rb, copy, binary), "gone the sample after");

        WorldFeed.Reader late = feed.subscribe(4);
        WorldFeed.Reader lateBinary = feed.subscribe(4, true);
        walking.teleport(a, 120, 648, true);
        assertEquals(List.of(List.of(140L, 660L, 0L, 0L, 140L, 660L)), bubblesOfNext(r, rb, copy, binary),
                "a reader reading on is sent it");
        FeedJson.Model fresh = new FeedJson.Model();
        frames(late).forEach(fresh::apply);
        FeedBinary freshBinary = new FeedBinary();
        freshBinary.apply(lateBinary.frames.poll());
        assertEquals(1, fresh.fulls);
        assertEquals(List.of(), fresh.bubbles, "while a full snapshot carries no bubble");
        assertEquals(List.of(), freshBinary.bubbles);
        feed.unsubscribe(late);
        feed.unsubscribe(lateBinary);
    }

    /** The bubbles of the next sample's frames, applied to the copies, the binary frame's checked to be the JSON one's. */
    private List<List<Long>> bubblesOfNext(WorldFeed.Reader r, WorldFeed.Reader rb, FeedJson.Model copy, FeedBinary binary) {
        tick();
        assertTrue(feed.step(), "a sample handed over");
        int was = copy.bubbles.size();
        frames(r).forEach(copy::apply);
        for (byte[] f; (f = rb.frames.poll()) != null; ) {
            binary.apply(f);
        }
        assertEquals(copy.classes, binary.classes);
        assertEquals(copy.bubbles, binary.bubbles, "the binary frames carry the JSON ones' bubbles");
        return copy.bubbles.subList(was, copy.bubbles.size());
    }

    /**
     * A live tick's time goes in the next sample, binary and JSON alike: its tick whole in the JSON, µs, the KiB
     * allocated and the players; the memory every {@link FeedRecorder#memoryEvery} ticks with the collections and pauses
     * since the read before; the ticks of samples not taken (the feed behind, or an interval) wait for the next one; a
     * full snapshot carries its sample's; and none come from a tick no one timed.
     */
    @Test
    void aTickTimedAndTheMemoryGoInTheNextSample() {
        long[] jvm = {100L << 20, 200L << 20, 10, 30, -1};
        recorder.memorySource = into -> System.arraycopy(jvm, 0, into, 0, jvm.length);
        assertEquals(2, recorder.memoryEvery, "640 ms ticks: every second tick");
        join("Alpha", 0, 120, 648);
        WorldFeed.Reader r = feed.subscribe(64);
        WorldFeed.Reader rb = feed.subscribe(64, true);
        FeedJson.Model copy = new FeedJson.Model();
        FeedBinary binary = new FeedBinary();
        Runnable next = () -> {
            tick();
            assertTrue(feed.step(), "a sample handed over");
            frames(r).forEach(copy::apply);
            for (byte[] f; (f = rb.frames.poll()) != null; ) {
                binary.apply(f);
            }
            assertEquals(copy.ticks, binary.ticks, "the binary frames carry the JSON ones' ticks");
            assertEquals(copy.memory, binary.memory);
        };
        next.run();
        assertEquals(List.of(), copy.ticks, "no tick timed: none sent");
        long first = tick - 1;
        assertEquals(0, first % 2, "the tick the memory is read after");
        recorder.timed(first, 3_456_789, 1_234_567, 5_000, 1);
        next.run();
        assertEquals(List.of(Arrays.asList(first, 3_456L, 1_234L, 4L, 1L)), copy.ticks);
        assertEquals(List.of(Arrays.asList(first, 102_400L, 204_800L, 0L, 0L, null)), copy.memory,
                "the first read counts from itself");
        jvm[0] = 90L << 20;
        jvm[2] = 13;
        jvm[3] = 37;
        jvm[4] = 4;
        recorder.timed(tick - 1, 700_000_000, -5, -1, 2);
        next.run();
        assertEquals(Arrays.asList(tick - 2, 700_000L, 0L, null, 2L), copy.ticks.getLast(), "an unknown allocation is null");
        assertEquals(1, copy.memory.size(), "an odd tick reads no memory");
        copy.ticks.clear();
        copy.memory.clear();
        binary.ticks.clear();
        binary.memory.clear();
        long from = tick;
        for (int i = 0; i <= WorldFeed.SAMPLES; i++) {
            tick();
            recorder.timed(tick - 1, 1_000, 0, 0, 2);
        }
        assertEquals(1, recorder.dropped(), "the feed's thread behind: the last sample not taken");
        while (feed.step()) {
            frames(r).forEach(copy::apply);
        }
        WorldFeed.Reader late = feed.subscribe(64);
        tick();
        assertTrue(feed.step());
        frames(r).forEach(copy::apply);
        assertEquals(java.util.stream.LongStream.range(from, tick - 1).boxed().toList(), copy.ticks.stream().map(List::getFirst).toList(),
                "each tick timed once and in order, those after the sample not taken in the next one");
        assertEquals(2, copy.memory.size(), "every second tick's memory");
        List<Map<String, Object>> lateFrames = frames(late);
        assertTrue(Boolean.TRUE.equals(data(lateFrames.getFirst()).get("full")));
        assertEquals(List.of(Arrays.asList(tick - 3, 1L, 0L, 0L, 2L), Arrays.asList(tick - 2, 1L, 0L, 0L, 2L)),
                data(lateFrames.getFirst()).get("ticks"), "a full snapshot carries its sample's");
    }

    /**
     * A sample goes back to the game thread only once every frame of it is made: a reader's full snapshot, which reads
     * the sample's ticks timed, is made before it, so a game thread filling it again at once changes no frame.
     */
    @Test
    @SuppressWarnings("unchecked")
    void aSampleIsFreedOnlyOnceItsFramesAreMade() throws Exception {
        recorder.memorySource = into -> java.util.Arrays.fill(into, 0, 5, 0L);
        join("Alpha", 0, 120, 648);
        Field free = WorldFeed.class.getDeclaredField("free");
        free.setAccessible(true);
        java.util.concurrent.ArrayBlockingQueue<FeedTick> was =
                (java.util.concurrent.ArrayBlockingQueue<FeedTick>) free.get(feed);
        // The game thread taking the sample the moment it is offered, and timing another tick into it.
        java.util.concurrent.ArrayBlockingQueue<FeedTick> scribbling =
                new java.util.concurrent.ArrayBlockingQueue<>(WorldFeed.SAMPLES) {
                    @Override
                    public boolean offer(FeedTick t) {
                        t.timed = 0;
                        t.memories = 0;
                        return super.offer(t);
                    }
                };
        for (FeedTick t; (t = was.poll()) != null; ) {
            scribbling.add(t);
        }
        free.set(feed, scribbling);
        tick();
        assertTrue(feed.step());
        long first = tick - 1;
        recorder.timed(first, 2_000_000, 0, 0, 1);
        WorldFeed.Reader late = feed.subscribe(4);
        tick();
        assertTrue(feed.step());
        List<Map<String, Object>> f = frames(late);
        assertTrue(Boolean.TRUE.equals(data(f.getFirst()).get("full")));
        assertEquals(List.of(Arrays.asList(first, 2_000L, 0L, 0L, 1L)), data(f.getFirst()).get("ticks"),
                "the full snapshot's ticks are its sample's");
    }

    /** At most {@link FeedRecorder#TIMED_HELD} ticks wait for a sample: the oldest go first. */
    @Test
    void theTicksWaitingForASampleAreBounded() {
        recorder.memorySource = into -> java.util.Arrays.fill(into, 0, 5, 0L);
        WorldFeed.Reader r = feed.subscribe(64);
        FeedJson.Model copy = sampled(r);
        for (int i = 0; i < FeedRecorder.TIMED_HELD + 10; i++) {
            recorder.timed(i, i, 0, 0, 0);
        }
        tick = FeedRecorder.TIMED_HELD + 10;
        tick();
        assertTrue(feed.step());
        frames(r).forEach(copy::apply);
        assertEquals(FeedRecorder.TIMED_HELD, copy.ticks.size());
        assertEquals(10L, copy.ticks.getFirst().getFirst(), "the ten oldest gone");
        assertEquals(FeedRecorder.MEMORY_HELD, copy.memory.size());
    }

    /**
     * Timing the ticks only reads: a sample's players, NPCs, items, chat and bubbles are the same with the ticks timed as
     * without, and so are the bytes the players are sent, through the timed path's real memory reads.
     */
    @Test
    void timingTheTicksChangesNothingElse() throws Exception {
        assertEquals(timedWalk(false), timedWalk(true));
    }

    private List<Object> timedWalk(boolean timed) throws Exception {
        GameWorld w = TestWorld.of("uranium.conf");
        WorldFeed f = new WorldFeed(new WorldFeed.Identity(1, "authentic", "1", 1), log::add);
        FeedRecorder rec = f.recorder(w);
        w.feed = rec;
        Player a = TestWorld.player(w, "Alpha", 0, 120, 648);
        Player b = TestWorld.player(w, "Bravo", 1, 123, 650);
        WorldFeed.Reader r = f.subscribe(64);
        FeedJson.Model copy = new FeedJson.Model();
        fastrsc.server.player.Walking walking = new fastrsc.server.player.Walking(w);
        List<String> bytes = new ArrayList<>();
        for (int t = 0; t < 6; t++) {
            if (rec.begin(t)) {
                rec.player(a);
                rec.player(b);
                for (int i = 0; i < w.npcCount; i++) {
                    rec.npc(i, w.npcs[i]);
                }
                rec.end();
            }
            assertTrue(f.step());
            frames(r).forEach(copy::apply);
            if (timed) {
                rec.timed(t, 1_000_000 + t, t, 100, 2);
            }
            a.x++;
            walking.teleport(b, 130 + t, 660, true);
            bytes.add(java.util.HexFormat.of().formatHex(a.out.take()) + "/" + java.util.HexFormat.of().formatHex(b.out.take()));
        }
        assertEquals(timed ? 5 : 0, copy.ticks.size());
        return List.of(copy.classes, copy.chat, copy.bubbles, bytes);
    }

    /** Bubbles shown on a tick the feed does not sample go in its next sample. */
    @Test
    void aBubbleOfATickNotSampledGoesInTheNext() {
        feed = new WorldFeed(new WorldFeed.Identity(1, "authentic", "1", 2), log::add);
        recorder = feed.recorder(world);
        world.feed = recorder;
        Player a = join("Alpha", 0, 120, 648);
        WorldFeed.Reader r = feed.subscribe(64);
        FeedJson.Model copy = sampled(r);
        new fastrsc.server.player.Walking(world).teleport(a, 130, 660, true);
        tick();
        assertFalse(feed.step(), "an odd tick is not sampled");
        tick();
        assertTrue(feed.step(), "the next is");
        frames(r).forEach(copy::apply);
        assertEquals(List.of(List.of(120L, 648L, 0L, 0L, 120L, 648L)), copy.bubbles, "in the next tick's sample");
    }

    /**
     * A bubble that waited past the time the client draws one (1020 ms: two ticks of 640 ms) while the feed's thread was
     * behind is not sent; one of the tick sampled is.
     */
    @Test
    void aBubbleTheClientNoLongerDrawsIsNotSent() {
        world.feed = recorder;
        Player a = join("Alpha", 0, 120, 648);
        fastrsc.server.player.Walking walking = new fastrsc.server.player.Walking(world);
        WorldFeed.Reader r = feed.subscribe(64);
        FeedJson.Model copy = sampled(r);
        copy.bubbles.clear();
        for (int i = 0; i < WorldFeed.SAMPLES; i++) {
            tick();
        }
        walking.teleport(a, 130, 660, true);
        tick();
        tick();
        tick();
        assertTrue(recorder.dropped() >= 3, "the feed's thread behind: " + recorder.dropped());
        while (feed.step()) {
            frames(r).forEach(copy::apply);
        }
        assertEquals(List.of(), copy.bubbles, "none in the samples taken before it");
        walking.teleport(a, 140, 660, true);
        tick();
        assertTrue(feed.step());
        frames(r).forEach(copy::apply);
        assertEquals(List.of(List.of(130L, 660L, 0L, 0L, 130L, 660L)), copy.bubbles,
                "the next sample: the bubble of its tick, not the one four ticks old");
    }

    /**
     * The feed only reads: a teleport with its bubble and a bubble at a tile send the teleporter and a player in view the
     * same bytes with the feed as without it.
     */
    @Test
    void aBubbleSendsThePlayersTheSameBytesWithTheFeedAsWithout() throws Exception {
        assertEquals(bubbleBytes(false), bubbleBytes(true));
    }

    private List<String> bubbleBytes(boolean withFeed) throws Exception {
        GameWorld w = TestWorld.of("uranium.conf");
        if (withFeed) {
            w.feed = new WorldFeed(new WorldFeed.Identity(1, "authentic", "1", 1), log::add).recorder(w);
        }
        Player a = TestWorld.player(w, "Alpha", 0, 120, 648);
        Player b = TestWorld.player(w, "Bravo", 1, 123, 650);
        fastrsc.server.player.Walking walking = new fastrsc.server.player.Walking(w);
        walking.teleport(a, 130, 660, true);
        walking.teleportBubble(b, 125, 651, true);
        return List.of(java.util.HexFormat.of().formatHex(a.out.take()), java.util.HexFormat.of().formatHex(b.out.take()),
                a.x + "," + a.y);
    }

    /**
     * A dialogue line naming a player who left the world in the same sample, or within the minute before, is
     * {@link WorldFeed#NAMED} still.
     */
    @Test
    void aNameStaysANameForAMinuteAfterItsPlayerLeaves() {
        Player a = join("Alpha", 0, 120, 648);
        Player b = join("Bravo", 1, 125, 648);
        WorldFeed.Reader r = feed.subscribe(1_000);
        FeedJson.Model copy = sampled(r);
        Npc n = firstNpc();
        players.remove(b);
        n.chat = Mob.ChatLine.said("Goodbye, Bravo", a);
        tick();
        assertTrue(feed.step());
        frames(r).forEach(copy::apply);
        assertEquals(WorldFeed.DIALOGUE | WorldFeed.NAMED, lineFlags(copy, "npcs", n.index), "named as its player leaves");
        for (int i = 0; i < 60_000 / WorldFeed.DEFAULT_TICK_MS - 2; i++) {
            tick();
            assertTrue(feed.step());
        }
        n.chat = Mob.ChatLine.said("Bravo was here", a);
        tick();
        assertTrue(feed.step());
        frames(r).forEach(copy::apply);
        assertEquals(WorldFeed.DIALOGUE | WorldFeed.NAMED, lineFlags(copy, "npcs", n.index), "and within the minute");
        tick();
        assertTrue(feed.step());
        tick();
        assertTrue(feed.step());
        n.chat = Mob.ChatLine.said("Bravo was here", a);
        tick();
        assertTrue(feed.step());
        frames(r).forEach(copy::apply);
        assertEquals(WorldFeed.DIALOGUE, lineFlags(copy, "npcs", n.index), "not after it");
    }

    private static long flags(List<Object> row) {
        return FeedJson.Model.col(row, WorldFeed.FLAGS) instanceof Long f ? f : 0;
    }

    /**
     * A ground item is marked public from the sample of the tick a stranger's view adds it (GroundItem.java:147-166) and
     * not before: nobody's at once, another's drop as its owner's 64 s run out, an untradable drop never; one taken while
     * private is never marked; a full snapshot marks each as it stands; and the binary frames carry the same marks.
     */
    @Test
    void aGroundItemIsMarkedPublicFromTheTickAStrangersViewAddsIt() {
        final int coins = 10;
        int untradable = 0;
        while (world.image.definitions().item(untradable) != null && !world.image.definitions().item(untradable).isUntradable()) {
            untradable++;
        }
        assertNotNull(world.image.definitions().item(untradable), "an untradable item");
        Player owner = join("Owner", 0, 130, 650);
        Player stranger = join("Stranger", 1, 131, 650);
        stranger.profile = fastrsc.server.protocol.ClientProfile.of(10010,
                new fastrsc.server.protocol.ClientProfile.LoginLimits(1289, 793, 1188, 213, 228, 40, false), false);
        fastrsc.server.view.ViewUpdater view = new fastrsc.server.view.ViewUpdater(world);
        WorldFeed.Reader r = feed.subscribe(1_000);
        WorldFeed.Reader rb = feed.subscribe(1_000, true);
        FeedJson.Model copy = new FeedJson.Model();
        FeedBinary binary = new FeedBinary();

        GroundItem nobodys = world.placeItem(coins, 5, false, null, 132, 650);
        GroundItem drop = world.placeItem(coins, 7, false, owner, 132, 651);
        GroundItem kept = world.placeItem(untradable, 1, false, owner, 132, 652);
        GroundItem taken = world.placeItem(coins, 9, false, owner, 132, 653);
        Map<GroundItem, Long> seenAt = new java.util.IdentityHashMap<>();
        Map<GroundItem, Long> markedAt = new java.util.IdentityHashMap<>();
        Map<GroundItem, Long> keys = new java.util.IdentityHashMap<>();
        long hidden = world.scaledGameMs(64000) / world.gameTick + 1;
        for (long t = 0; t <= hidden + 3; t++) {
            if (t == hidden / 2) {
                world.unregisterItem(taken);
                taken.removed = true;
            }
            List<String> added = itemsAdded(view, stranger);
            tick();
            assertTrue(feed.step());
            for (Map<String, Object> f : frames(r)) {
                copy.apply(f);
            }
            for (byte[] f; (f = rb.frames.poll()) != null; ) {
                binary.apply(f);
            }
            assertEquals(copy.classes, binary.classes, "the binary frames carry the marks too, tick " + t);
            for (GroundItem g : List.of(nobodys, drop, kept, taken)) {
                if (added.contains(g.id + " " + g.x + " " + g.y)) {
                    seenAt.putIfAbsent(g, t);
                }
                for (Map.Entry<Long, List<Object>> e : copy.rows("ground").entrySet()) {
                    List<Object> row = e.getValue();
                    if (row.get(WorldFeed.X).equals((long) g.x) && row.get(WorldFeed.Z).equals((long) g.y)) {
                        keys.put(g, e.getKey());
                        if ((flags(row) & WorldFeed.PUBLIC_ITEM) != 0) {
                            markedAt.putIfAbsent(g, t);
                        }
                    }
                }
            }
        }
        assertEquals(0L, seenAt.get(nobodys), "nobody's: the stranger sees it at once");
        assertEquals(0L, markedAt.get(nobodys), "and it is marked at once");
        assertEquals(hidden, seenAt.get(drop), "another's drop, seen as the owner's time runs out");
        assertEquals(hidden, markedAt.get(drop), "and marked that tick, not before");
        assertNull(seenAt.get(kept), "an untradable drop, never seen");
        assertNull(markedAt.get(kept), "nor marked");
        assertNull(markedAt.get(taken), "taken while private: never marked");
        assertFalse(copy.rows("ground").containsKey(keys.get(taken)), "and gone");

        WorldFeed.Reader late = feed.subscribe(4);
        tick();
        assertTrue(feed.step());
        FeedJson.Model fresh = new FeedJson.Model();
        frames(late).forEach(fresh::apply);
        assertEquals(1, fresh.fulls);
        assertEquals((long) WorldFeed.PUBLIC_ITEM, flags(fresh.rows("ground").get(keys.get(drop))), "a full snapshot marks the drop");
        assertEquals(0L, flags(fresh.rows("ground").get(keys.get(kept))), "and not the untradable one");
        assertTrue(log.stream().noneMatch(l -> l.contains("failed")), "no sample failed: " + log);
    }

    /** The ground items one view update adds for {@code viewer}, each as its id and place (GroundItemPassesTest's reading). */
    private static List<String> itemsAdded(fastrsc.server.view.ViewUpdater view, Player viewer) {
        view.startUpdates();
        view.sendUpdatePackets(viewer);
        byte[] out = viewer.out.take();
        List<String> added = new ArrayList<>();
        for (int at = 0; at < out.length; ) {
            int length = (out[at] & 0xFF) << 8 | out[at + 1] & 0xFF;
            if ((out[at + 2] & 0xFF) == 99) {
                for (int e = at + 3; e < at + length; ) {
                    if ((out[e] & 0xFF) == 255) {
                        e += 3;
                    } else {
                        int id = (out[e] & 0xFF) << 8 | out[e + 1] & 0xFF;
                        if (id < 32768) {
                            added.add(id + " " + (viewer.x + out[e + 2]) + " " + (viewer.y + out[e + 3]));
                        }
                        e += 4;
                    }
                }
            }
            at += length;
        }
        return added;
    }

    /** Ground items' keys wrap to 0 at the end of their range and skip the keys items still hold. */
    @Test
    void groundItemKeysWrapAndSkipTheKeysItemsHold() {
        WorldFeed.Reader r = feed.subscribe(64);
        WorldFeed.Reader rb = feed.subscribe(64, true);
        FeedBinary binary = new FeedBinary();
        FeedJson.Model copy = sampled(r);
        java.util.Set<Long> held = new java.util.HashSet<>(copy.rows("ground").keySet());
        assertTrue(held.contains(0L) && held.contains(1L), "the world's own items hold the first keys");
        recorder.nextItemKey = Integer.MAX_VALUE - 1;
        List<Long> keys = new ArrayList<>();
        for (int i = 0; i < 3; i++) {
            GroundItem g = new GroundItem(10, 1, false, 0, 0, 130 + i, 650, null);
            world.ground.add(g);
            tick();
            assertTrue(feed.step());
            for (Map<String, Object> f : frames(r)) {
                copy.apply(f);
            }
            for (byte[] f; (f = rb.frames.poll()) != null; ) {
                binary.apply(f);
            }
            assertEquals(copy.rows("ground"), binary.classes.get("ground"), "the binary frames carry the keys too");
            for (long k : copy.rows("ground").keySet()) {
                if (!held.contains(k)) {
                    held.add(k);
                    keys.add(k);
                }
            }
        }
        assertEquals(List.of((long) Integer.MAX_VALUE - 1, (long) Integer.MAX_VALUE), keys.subList(0, 2));
        assertTrue(keys.get(2) >= 0, "past the end, a key from 0 up: " + keys.get(2));
        assertEquals(3, keys.size(), "three items under three keys no other item holds: " + keys);
        assertTrue(log.stream().noneMatch(l -> l.contains("failed")), "no sample failed: " + log);
    }

    private int freeIndex() {
        boolean[] taken = new boolean[64];
        for (Player p : players) {
            taken[p.index] = true;
        }
        for (int i = 0; i < taken.length; i++) {
            if (!taken[i]) {
                return i;
            }
        }
        return -1;
    }

    /** The copy's rows against the world's players, NPCs and ground items, read straight from the model. */
    private void assertCopyIsTheWorld(FeedJson.Model copy) {
        Map<Long, List<Object>> want = new TreeMap<>();
        for (Player p : players) {
            want.put((long) p.index, List.of(p.username, (long) p.x, (long) p.y, (long) p.sprite, (long) p.level[3]));
        }
        Map<Long, List<Object>> got = new TreeMap<>();
        copy.rows("players").forEach((k, row) -> got.put(k, List.of(row.get(WorldFeed.NAME), row.get(WorldFeed.X), row.get(WorldFeed.Z),
                row.get(WorldFeed.DIR), row.get(WorldFeed.HP))));
        assertEquals(want, got, "players");
        Map<Long, List<Object>> wantNpcs = new TreeMap<>();
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n != null && !n.removed) {
                wantNpcs.put((long) i, List.of((long) n.id, (long) n.x, (long) n.y, (long) n.sprite, (long) n.level[Npc.HITS]));
            }
        }
        Map<Long, List<Object>> gotNpcs = new TreeMap<>();
        copy.rows("npcs").forEach((k, row) -> gotNpcs.put(k, List.of(row.get(WorldFeed.ID), row.get(WorldFeed.X), row.get(WorldFeed.Z),
                row.get(WorldFeed.DIR), row.get(WorldFeed.HP))));
        assertEquals(wantNpcs, gotNpcs, "NPCs");
        // The copy is the world as the last sample saw it, a tick before the clock's now (tick).
        long sampledAt = world.gameTime() - world.gameTick;
        Map<List<Object>, Integer> wantItems = new HashMap<>();
        world.ground.forEachTile((tile, items) -> {
            for (GroundItem g : items) {
                boolean seenByAll = sampledAt >= fastrsc.server.view.ViewUpdater.itemVisibleFrom(world, g, null);
                wantItems.merge(List.of((long) g.id, (long) g.x, (long) g.y, (long) g.amount, seenByAll), 1, Integer::sum);
            }
        });
        Map<List<Object>, Integer> gotItems = new HashMap<>();
        copy.rows("ground").values().forEach(row -> gotItems.merge(List.of(row.get(WorldFeed.ID), row.get(WorldFeed.X), row.get(WorldFeed.Z),
                row.get(WorldFeed.AMOUNT), (flags(row) & WorldFeed.PUBLIC_ITEM) != 0), 1, Integer::sum));
        assertEquals(wantItems, gotItems, "ground items, each marked public when every player sees it");
    }

    /**
     * The feed's thread reads the sample, never the world: a sample handed over and the world changed before the feed's
     * thread takes it, the frame carries the world as it was sampled. Nothing the feed's thread holds is of the world's
     * model: its fields and the sample's are ints, Strings and the feed's own types.
     */
    @Test
    void theFeedsThreadReadsTheSampleNeverTheWorld() throws Exception {
        Player a = join("Alpha", 0, 120, 648);
        WorldFeed.Reader r = feed.subscribe(16);
        sampled(r);
        a.x = 121;
        tick();
        a.x = 140;
        Thread other = Thread.ofPlatform().start(() -> assertTrue(feed.step()));
        other.join();
        List<Map<String, Object>> f = frames(r);
        assertEquals(1, f.size());
        @SuppressWarnings("unchecked")
        List<Object> patch = (List<Object>) ((List<Object>) ((Map<String, Object>) data(f.getFirst()).get("players")).get("p")).getFirst();
        assertEquals(List.of(0L, (long) WorldFeed.X, 121L), patch, "the sampled x, not the world's now");

        for (Class<?> c : List.of(WorldFeed.class, FeedTick.class, WorldFeed.Reader.class, WorldFeed.Delta.class, WorldFeed.Json.class)) {
            for (Field field : c.getDeclaredFields()) {
                if (Modifier.isStatic(field.getModifiers())) {
                    continue;
                }
                Class<?> t = field.getType();
                while (t.isArray()) {
                    t = t.getComponentType();
                }
                String pkg = t.getPackageName();
                assertFalse(pkg.startsWith("fastrsc.server.model") || pkg.startsWith("fastrsc.server.npc") || pkg.startsWith("fastrsc.server.player")
                        || t == GameWorld.class, c.getSimpleName() + "." + field.getName() + " is of the world's: " + t);
            }
        }
        for (int i = 0; i < 3; i++) {
            tick();
            FeedTick t = feed.readyForTest();
            for (Object o : t.playerRefs) {
                assertTrue(o == null || o instanceof String, "a player's refs are Strings: " + o);
            }
            for (Object o : t.npcRefs) {
                assertTrue(o == null || o instanceof String, "an NPC's refs are Strings: " + o);
            }
            for (Object o : t.chat) {
                assertTrue(o == null || o instanceof String, "a line's refs are Strings: " + o);
            }
            feed.applyForTest(t);
        }
    }

    /**
     * A feed's thread that has stopped taking samples never holds up the game thread: once the samples are all handed
     * over, the ticks go unsampled, each at once, and the first sample after the thread catches up is full, so a reader's
     * copy is the world again.
     */
    @Test
    void aStalledFeedThreadNeverHoldsUpTheGameThread() {
        List<Player> crowd = new ArrayList<>();
        for (int i = 0; i < 200; i++) {
            crowd.add(join("c" + i, i, 100 + i % 50, 600 + i / 50));
        }
        WorldFeed.Reader r = feed.subscribe(1_000);
        FeedJson.Model copy = sampled(r);
        long slowest = 0;
        for (int i = 0; i < 50; i++) {
            for (Player p : crowd) {
                p.x++;
            }
            long t0 = System.nanoTime();
            tick();
            slowest = Math.max(slowest, System.nanoTime() - t0);
        }
        assertEquals(50 - (WorldFeed.SAMPLES), recorder.dropped(), "every sample is held; the ticks past them go unsampled");
        assertTrue(slowest < 1_000_000_000L, "no tick waited: the slowest took " + slowest / 1e6 + " ms");
        while (feed.step()) {
            frames(r).forEach(copy::apply);
        }
        for (Player p : crowd) {
            p.x++;
        }
        tick();
        assertTrue(feed.step());
        frames(r).forEach(copy::apply);
        assertCopyIsTheWorld(copy);
    }

    /**
     * A reader that reads nothing has at most its queue's frames waiting: past them it loses what it has not read and is
     * sent a full snapshot instead, from which its copy is the world again.
     */
    @Test
    void aReaderBehindIsSentAFullSnapshotNeverQueuedWithoutBound() {
        Player a = join("Alpha", 0, 120, 648);
        WorldFeed.Reader r = feed.subscribe(4);
        for (int i = 0; i < 40; i++) {
            a.x = 100 + i;
            tick();
            assertTrue(feed.step());
            assertTrue(r.frames.size() <= 4, r.frames.size() + " frames waiting");
        }
        assertTrue(feed.resyncs() >= 9, feed.resyncs() + " full snapshots");
        FeedJson.Model copy = new FeedJson.Model();
        List<Map<String, Object>> f = frames(r);
        assertTrue(Boolean.TRUE.equals(data(f.getFirst()).get("full")), "what it has waiting starts with a full snapshot");
        f.forEach(copy::apply);
        assertCopyIsTheWorld(copy);
    }

    /** Every {@code world_feed_interval}th tick is sampled, and a look changed between samples reaches the next one. */
    @Test
    void anIntervalSamplesEveryNthTickAndKeepsALookChangedBetween() {
        feed = new WorldFeed(new WorldFeed.Identity(1, "authentic", "1", 2), log::add);
        recorder = feed.recorder(world);
        Player a = join("Alpha", 0, 120, 648);
        WorldFeed.Reader r = feed.subscribe(16);
        tick();
        assertTrue(feed.step());
        frames(r);
        a.wornItems[3] = 9;
        a.appearanceChanged = true;
        tick();
        assertFalse(feed.step(), "an odd tick is not sampled");
        tick();
        assertTrue(feed.step());
        @SuppressWarnings("unchecked")
        List<Object> patch = (List<Object>) ((List<Object>) ((Map<String, Object>) data(frames(r).getFirst()).get("players")).get("p")).getFirst();
        assertEquals(List.of(0L, (long) WorldFeed.LOOK, "1,2,3,9,0,0,0,0,0,0,0,0|2,8,14,0"), patch);
    }

    /**
     * What a player wears is its row's {@link WorldFeed#WORN}, by the equipment tab's slots: on a world without the tab
     * (Uranium) its wielded inventory items, each at its wield position's slot. Equipping and unequipping change the
     * column alone, a patch of that column, in the binary frames a record of its mask bit alone; nothing worn is null; a
     * full snapshot carries it; NPCs and ground items never carry it.
     */
    @Test
    void whatAPlayerWearsIsItsWornColumn() {
        Player a = join("Alpha", 0, 120, 648);
        WorldFeed.Reader r = feed.subscribe(64);
        WorldFeed.Reader rb = feed.subscribe(64, true);
        FeedJson.Model copy = new FeedJson.Model();
        FeedBinary binary = new FeedBinary();
        Object[] lastPatches = new Object[1];
        Runnable read = () -> {
            tick();
            assertTrue(feed.step());
            List<Map<String, Object>> f = frames(r);
            assertEquals(1, f.size());
            copy.apply(f.getFirst());
            lastPatches[0] = data(f.getFirst()).get("players") instanceof Map<?, ?> ps ? ps.get("p") : null;
            for (byte[] b; (b = rb.frames.poll()) != null; ) {
                binary.apply(b);
            }
            assertEquals(copy.classes, binary.classes, "the binary frames' copy is the JSON frames'");
        };
        read.run();
        assertNull(FeedJson.Model.col(copy.rows("players").get(0L), WorldFeed.WORN), "nothing worn: null");

        Item sword = new Item(IRON_SHORT_SWORD, 1, false, true);
        Item helmet = new Item(LARGE_IRON_HELMET, 1, false, true);
        a.inventory.add(sword);
        a.inventory.add(new Item(IRON_KITE_SHIELD, 1, false, false));
        a.inventory.add(helmet);
        read.run();
        assertEquals(List.of(List.of(0L, (long) WorldFeed.WORN, "0:6:1,3:1:1")), lastPatches[0], "the head and the weapon, a carried shield not");
        assertOnlyWorn(binary);

        sword.setWielded(false);
        read.run();
        assertEquals("0:6:1", copy.rows("players").get(0L).get(WorldFeed.WORN), "the sword unwielded");
        assertOnlyWorn(binary);
        a.inventory.remove(helmet);
        read.run();
        assertNull(FeedJson.Model.col(copy.rows("players").get(0L), WorldFeed.WORN), "the helmet gone: nothing worn");
        assertOnlyWorn(binary);
        read.run();
        assertEquals(List.of(), binary.patches.get("players"), "no change, no patch");

        helmet.setWielded(true);
        a.inventory.add(helmet);
        read.run();
        WorldFeed.Reader late = feed.subscribe(4);
        WorldFeed.Reader lateBinary = feed.subscribe(4, true);
        read.run();
        FeedJson.Model fresh = new FeedJson.Model();
        frames(late).forEach(fresh::apply);
        assertEquals("0:6:1", fresh.rows("players").get(0L).get(WorldFeed.WORN), "a full snapshot carries it");
        FeedBinary freshBinary = new FeedBinary();
        freshBinary.apply(lateBinary.frames.poll());
        assertEquals(fresh.classes, freshBinary.classes);
        for (String cls : List.of("npcs", "ground")) {
            assertFalse(fresh.rows(cls).isEmpty(), cls);
            fresh.rows(cls).forEach((k, row) -> assertNull(FeedJson.Model.col(row, WorldFeed.WORN), cls + " " + k + " wears nothing"));
            freshBinary.classes.get(cls).forEach((k, row) -> assertTrue(row.size() <= WorldFeed.WORN, cls + " " + k + ": " + row));
        }
    }

    /**
     * On a world with the equipment tab (Coleslaw) the column is the equipment, each at its tab slot: ammo carries its
     * count, which changes the column as it is spent though no appearance changes.
     */
    @Test
    void onATabWorldTheWornColumnIsTheEquipmentAmmoWithItsCount() throws Exception {
        world = TestWorld.of("rsccoleslaw.conf");
        assertTrue(world.config.custom().wantEquipmentTab());
        feed = new WorldFeed(new WorldFeed.Identity(1, "coleslaw", "1", 1), log::add);
        recorder = feed.recorder(world);
        Player a = join("Alpha", 0, 120, 648);
        a.equipment[EQUIPMENT_MAINHAND] = new Item(IRON_SHORT_SWORD, 1, false, false);
        a.equipment[EQUIPMENT_AMMO] = new Item(BRONZE_ARROWS, 250, false, false);
        a.equipment[EQUIPMENT_MEDIUM_HELMET] = new Item(MEDIUM_IRON_HELMET, 1, false, false);
        WorldFeed.Reader r = feed.subscribe(64);
        WorldFeed.Reader rb = feed.subscribe(64, true);
        FeedJson.Model copy = sampled(r);
        FeedBinary binary = new FeedBinary();
        binary.apply(rb.frames.poll());
        assertEquals("0:5:1,3:1:1,10:11:250", copy.rows("players").get(0L).get(WorldFeed.WORN),
                "the medium helmet the head, the main hand the weapon, the arrows the ammo with their count");
        assertEquals(copy.classes, binary.classes);

        a.equipment[EQUIPMENT_AMMO].setAmount(a.equipment[EQUIPMENT_AMMO].amount - 1);
        tick();
        assertTrue(feed.step());
        List<Map<String, Object>> f = frames(r);
        assertEquals(1, f.size());
        assertEquals(Map.of("p", List.of(List.of(0L, (long) WorldFeed.WORN, "0:5:1,3:1:1,10:11:249"))), data(f.getFirst()).get("players"),
                "an arrow spent");
        binary.apply(rb.frames.poll());
        assertOnlyWorn(binary);
        assertEquals("0:5:1,3:1:1,10:11:249", binary.classes.get("players").get(0L).get(WorldFeed.WORN));
    }

    private static final int IRON_SHORT_SWORD = 1;
    private static final int IRON_KITE_SHIELD = 2;
    private static final int MEDIUM_IRON_HELMET = 5;
    private static final int LARGE_IRON_HELMET = 6;
    private static final int BRONZE_ARROWS = 11;
    private static final int EQUIPMENT_MAINHAND = 4;
    private static final int EQUIPMENT_MEDIUM_HELMET = 5;
    private static final int EQUIPMENT_AMMO = 12;

    /** The binary frame's one player record is a patch of nothing but {@link WorldFeed#WORN}'s mask bit. */
    private static void assertOnlyWorn(FeedBinary binary) {
        List<long[]> records = binary.patches.get("players");
        assertEquals(1, records.size(), "one player record");
        assertEquals(List.of(0x80L, 1L << 11), List.of(records.getFirst()[1], records.getFirst()[2]),
                "a head of the mask alone, and the mask EXT_WORN's bit alone");
    }
}
