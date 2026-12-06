package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * The details of watched players: each reader's watch, the inventory and bank the game thread copies only for the
 * players some reader watches and only when they change, the skills, quests, cache, fatigue and equipment it copies only
 * for the players a reader watches, the records each reader is sent after its tick frames, and that watching reads and
 * changes nothing else. On a world of the data root's Uranium conf, the cleanup played by
 * {@link #tick} as {@code WorldFeedTest} plays it.
 */
class WorldFeedDetailsTest {

    private static final int IRON_SHORT_SWORD = 1;
    private static final int COINS = 10;
    private static final int BRONZE_ARROWS = 11;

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
        feed = new WorldFeed(new WorldFeed.Identity(1, "radium", "1", 1), log::add);
        recorder = feed.recorder(world);
    }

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
        }
        if (sampled) {
            recorder.end();
        }
        tick++;
        world.advanceTick();
    }

    /** One sampled tick, applied: every frame each reader was sent by it, in order. */
    private void sample() {
        tick();
        assertTrue(feed.step(), "a sample handed over");
    }

    private Player join(String name, int index, int x, int y) {
        Player p = TestWorld.player(world, name, index, x, y);
        p.resetWornItems();
        players.add(p);
        return p;
    }

    private static List<Map<String, Object>> frames(WorldFeed.Reader r) {
        List<Map<String, Object>> out = new ArrayList<>();
        for (byte[] f; (f = r.frames.poll()) != null; ) {
            out.add(FeedJson.frame(f));
        }
        return out;
    }

    /** The {@code d} of each details frame among {@code frames}. */
    @SuppressWarnings("unchecked")
    private static List<Map<String, Object>> details(List<Map<String, Object>> frames) {
        List<Map<String, Object>> out = new ArrayList<>();
        for (Map<String, Object> f : frames) {
            if ("details".equals(f.get("e"))) {
                out.add((Map<String, Object>) f.get("d"));
            }
        }
        return out;
    }

    /** The players' records of every details frame among {@code frames}, in order. */
    @SuppressWarnings("unchecked")
    private static List<Map<String, Object>> records(List<Map<String, Object>> frames) {
        List<Map<String, Object>> out = new ArrayList<>();
        for (Map<String, Object> d : details(frames)) {
            out.addAll((List<Map<String, Object>>) d.get("players"));
        }
        return out;
    }

    /**
     * The players' records of every details frame among {@code frames}, as {@link #records}, each with its key, name,
     * inventory and bank alone: a named record that carries neither list left out.
     */
    private static List<Map<String, Object>> lists(List<Map<String, Object>> frames) {
        List<Map<String, Object>> out = new ArrayList<>();
        for (Map<String, Object> r : records(frames)) {
            if (r.get("name") != null && !r.containsKey("inv") && !r.containsKey("bank")) {
                continue;
            }
            Map<String, Object> m = new java.util.LinkedHashMap<>(r);
            m.keySet().retainAll(List.of("key", "name", "inv", "bank"));
            out.add(m);
        }
        return out;
    }

    private static Map<String, Object> record(long key, String name, List<List<Long>> inv, List<List<Long>> bank) {
        Map<String, Object> m = new java.util.LinkedHashMap<>();
        m.put("key", key);
        m.put("name", name);
        m.put("inv", inv);
        m.put("bank", bank);
        return m;
    }

    private static Map<String, Object> gone(long key) {
        Map<String, Object> m = new java.util.LinkedHashMap<>();
        m.put("key", key);
        m.put("name", null);
        return m;
    }

    private static List<Long> item(long id, long amount, long bits) {
        return List.of(id, amount, bits);
    }

    /**
     * A watched player's inventory and bank come at once, as the last sample left them, before any tick, and after that
     * only in a sample that changed one of them: an amount, an item added, wielded or noted. A player nobody watches is
     * never sent.
     */
    @Test
    void aWatchedPlayersDetailsComeAfterTheWatchThenOnlyOnAChange() {
        Player a = join("Alpha", 0, 120, 648);
        Player b = join("Bravo", 1, 123, 650);
        a.inventory.add(new Item(COINS, 25, false, false));
        a.inventory.add(new Item(IRON_SHORT_SWORD, 1, false, true));
        a.bank.add(new Item(BRONZE_ARROWS, 300, false, false));
        b.inventory.add(new Item(COINS, 9, false, false));
        WorldFeed.Reader r = feed.subscribe(64);
        sample();
        assertEquals(List.of(), details(frames(r)), "no watch, no details");

        feed.watch(r, new int[] {0});
        feed.answerWatches();
        List<Map<String, Object>> f = frames(r);
        assertEquals(1, f.size(), "its details alone, no tick waited for: " + f);
        assertEquals(tick - 1, details(f).getFirst().get("tick"), "as the last sample left them");
        assertEquals(List.of(record(0, "Alpha", List.of(item(COINS, 25, 0), item(IRON_SHORT_SWORD, 1, FeedTick.DETAIL_WIELDED)),
                List.of(item(BRONZE_ARROWS, 300, 0)))), records(f));

        sample();
        assertEquals(List.of(), lists(frames(r)), "nothing changed");

        a.inventory.getFirst().setAmount(30);
        sample();
        assertEquals(List.of(item(COINS, 30, 0), item(IRON_SHORT_SWORD, 1, FeedTick.DETAIL_WIELDED)),
                lists(frames(r)).getFirst().get("inv"), "an amount");
        a.inventory.get(1).setWielded(false);
        sample();
        assertEquals(item(IRON_SHORT_SWORD, 1, 0), ((List<?>) lists(frames(r)).getFirst().get("inv")).get(1), "unwielded");
        a.bank.add(new Item(COINS, 1_000, false, false));
        sample();
        assertEquals(List.of(item(BRONZE_ARROWS, 300, 0), item(COINS, 1_000, 0)), lists(frames(r)).getFirst().get("bank"),
                "a bank deposit");
        a.inventory.add(new Item(COINS, 2, true, false));
        sample();
        assertEquals(item(COINS, 2, FeedTick.DETAIL_NOTED), ((List<?>) lists(frames(r)).getFirst().get("inv")).get(2), "a note");

        b.inventory.getFirst().setAmount(1);
        sample();
        assertEquals(List.of(), details(frames(r)), "Bravo is watched by nobody");
    }

    /** A reader that begins to watch a player another reader watches already is sent its details in the next sample. */
    @Test
    void aSecondReaderWatchingAWatchedPlayerIsSentItsDetailsAtOnce() {
        Player a = join("Alpha", 0, 120, 648);
        a.inventory.add(new Item(COINS, 25, false, false));
        WorldFeed.Reader r1 = feed.subscribe(64);
        WorldFeed.Reader r2 = feed.subscribe(64);
        feed.watch(r1, new int[] {0});
        sample();
        sample();
        assertEquals(1, records(frames(r1)).size());
        frames(r2);

        feed.watch(r2, new int[] {0});
        sample();
        List<Map<String, Object>> sent = records(frames(r2));
        assertEquals(List.of(record(0, "Alpha", List.of(item(COINS, 25, 0)), List.of())), lists(List.of(Map.of("e", "details",
                "d", Map.of("players", sent)))), "kept from the other reader's watch");
        assertTrue(sent.getFirst().containsKey("skills"), "with what the other reader's watch copied of the rest: " + sent);
        assertEquals(List.of(), records(frames(r1)), "nothing new for the first");
    }

    /**
     * A watched player leaving the world is a record without a name; another player at its index is sent whole, even
     * with the same items.
     */
    @Test
    void aWatchedPlayerLeavingIsAGoneRecordAndAnotherAtItsIndexIsSentFresh() {
        Player a = join("Alpha", 0, 120, 648);
        a.inventory.add(new Item(COINS, 25, false, false));
        WorldFeed.Reader r = feed.subscribe(64);
        feed.watch(r, new int[] {0});
        sample();
        sample();
        assertEquals(1, records(frames(r)).size());

        players.remove(a);
        sample();
        assertEquals(List.of(gone(0)), records(frames(r)));
        sample();
        assertEquals(List.of(), records(frames(r)), "gone once");

        Player c = join("Charlie", 0, 121, 648);
        c.inventory.add(new Item(COINS, 25, false, false));
        sample();
        assertEquals(List.of(record(0, "Charlie", List.of(item(COINS, 25, 0)), List.of())), lists(frames(r)));
    }

    /**
     * A reader that fell behind is sent a full snapshot and right after it every watched player's details; so is a new
     * reader that sets its watch before its first frame.
     */
    @Test
    void aReaderSentAFullSnapshotIsSentEveryWatchedPlayersDetailsAfterIt() {
        Player a = join("Alpha", 0, 120, 648);
        Player b = join("Bravo", 1, 123, 650);
        a.inventory.add(new Item(COINS, 25, false, false));
        b.bank.add(new Item(BRONZE_ARROWS, 5, false, false));
        WorldFeed.Reader watcher = feed.subscribe(64);
        feed.watch(watcher, new int[] {0, 1});
        sample();
        sample();
        assertEquals(2, records(frames(watcher)).size());

        WorldFeed.Reader late = feed.subscribe(64);
        feed.watch(late, new int[] {1});
        sample();
        List<Map<String, Object>> f = frames(late);
        assertEquals(List.of("tick", "details"), f.stream().map(m -> m.get("e")).toList());
        assertEquals(Boolean.TRUE, ((Map<?, ?>) f.getFirst().get("d")).get("full"));
        assertEquals(List.of(record(1, "Bravo", List.of(), List.of(item(BRONZE_ARROWS, 5, 0)))), lists(f));

        WorldFeed.Reader behind = feed.subscribe(4);
        feed.watch(behind, new int[] {0});
        long before = feed.resyncs();
        while (feed.resyncs() == before) {
            a.x++;
            sample();
        }
        f = frames(behind);
        int full = -1;
        for (int i = 0; i < f.size(); i++) {
            if ("tick".equals(f.get(i).get("e")) && Boolean.TRUE.equals(((Map<?, ?>) f.get(i).get("d")).get("full"))) {
                full = i;
            }
        }
        assertTrue(full >= 0 && full + 1 < f.size(), "a full snapshot, and a frame after it: " + f);
        assertEquals(List.of(record(0, "Alpha", List.of(item(COINS, 25, 0)), List.of())), lists(f.subList(full + 1, full + 2)));
        assertTrue(records(f.subList(full + 1, full + 2)).getFirst().containsKey("skills"), "every part after a full snapshot");
    }

    /** A player taken off a reader's watch and watched again is sent its details again, at once. */
    @Test
    void aPlayerWatchedAgainIsCopiedAgain() {
        Player a = join("Alpha", 0, 120, 648);
        a.inventory.add(new Item(COINS, 25, false, false));
        WorldFeed.Reader r = feed.subscribe(64);
        feed.watch(r, new int[] {0});
        sample();
        sample();
        assertEquals(1, records(frames(r)).size());
        feed.watch(r, new int[] {});
        sample();
        assertEquals(List.of(), records(frames(r)));
        feed.watch(r, new int[] {0});
        sample();
        assertEquals(List.of(record(0, "Alpha", List.of(item(COINS, 25, 0)), List.of())), lists(frames(r)));
    }

    /**
     * A watch is answered before the sample waiting is applied, from what the samples before it left; the waiting one
     * then sends only what changed in it. A player logged in since the last sample applied comes with the next.
     */
    @Test
    void aWatchIsAnsweredBeforeTheSampleWaiting() {
        Player a = join("Alpha", 0, 120, 648);
        a.inventory.add(new Item(COINS, 25, false, false));
        WorldFeed.Reader r = feed.subscribe(64);
        sample();
        frames(r);

        a.inventory.getFirst().setAmount(26);
        join("Bravo", 1, 123, 650);
        tick();
        feed.watch(r, new int[] {0, 1});
        assertTrue(feed.step(), "a sample handed over");
        List<Map<String, Object>> f = frames(r);
        assertEquals(List.of("details", "tick", "details"), f.stream().map(m -> m.get("e")).toList());
        assertEquals(List.of(record(0, "Alpha", List.of(item(COINS, 25, 0)), List.of())), records(f.subList(0, 1)),
                "what the sample before left, at once");
        Map<String, Object> changed = record(0, "Alpha", List.of(item(COINS, 26, 0)), List.of());
        changed.remove("bank");
        assertEquals(List.of(changed, record(1, "Bravo", List.of(), List.of())),
                records(f.subList(2, 3)), "the waiting sample's change alone, and the login it brought whole");
    }

    /**
     * While a reader reads, the game thread copies every player's details; with none, none, and the copies kept go.
     */
    @Test
    void everyPlayerIsCopiedWhileAReaderReads() {
        join("Alpha", 0, 120, 648);
        assertEquals(0, feed.watched().length, "no reader, no copies");
        WorldFeed.Reader r = feed.subscribe(64);
        assertEquals(2 * 2048, feed.watched().length, "every index");
        feed.unsubscribe(r);
        sample();
        assertEquals(0, feed.watched().length);
    }

    /** The binary details frames carry what the JSON ones do. */
    @Test
    void binaryAndJsonCarryTheSameDetails() {
        Player a = join("Alpha", 0, 120, 648);
        Player b = join("Bravo", 1, 123, 650);
        a.inventory.add(new Item(COINS, 25, false, false));
        a.inventory.add(new Item(IRON_SHORT_SWORD, 1, false, true));
        b.bank.add(new Item(BRONZE_ARROWS, 300, false, false));
        b.inventory.add(new Item(COINS, 3, true, false));
        a.cache.put("an_int", -3);
        a.cache.put("a_long", Long.MIN_VALUE);
        a.cache.put("a_bool", true);
        a.cache.put("a_string", "a \"line\"");
        a.setQuestStage(3, -1);
        WorldFeed.Reader json = feed.subscribe(64);
        WorldFeed.Reader binary = feed.subscribe(64, true);
        feed.watch(json, new int[] {0, 1});
        feed.watch(binary, new int[] {0, 1});
        FeedBinary read = new FeedBinary();
        List<Map<String, Object>> fromJson = new ArrayList<>();
        for (int i = 0; i < 6; i++) {
            if (i == 3) {
                a.bank.add(new Item(COINS, 7, false, false));
            }
            if (i == 4) {
                players.remove(b);
            }
            sample();
            fromJson.addAll(details(frames(json)));
            for (byte[] f; (f = binary.frames.poll()) != null; ) {
                read.apply(f);
            }
        }
        assertEquals(3, fromJson.size(), "the first copy, the deposit, Bravo gone");
        assertEquals(fromJson, read.details);
    }

    /**
     * A binary reader is sent only the list a sample changed, and fills the other from its last record; a JSON reader
     * is sent the same. A reader that begins to watch, or takes a full snapshot, is sent both.
     */
    @Test
    @SuppressWarnings("unchecked")
    void aDetailsRecordCarriesTheChangedListAlone() {
        Player a = join("Alpha", 0, 120, 648);
        a.inventory.add(new Item(COINS, 25, false, false));
        a.bank.add(new Item(BRONZE_ARROWS, 300, false, false));
        WorldFeed.Reader json = feed.subscribe(64);
        WorldFeed.Reader binary = feed.subscribe(64, true);
        for (WorldFeed.Reader r : List.of(json, binary)) {
            feed.watch(r, new int[] {0});
        }
        FeedBinary read = new FeedBinary();
        List<Map<String, Object>> fromJson = new ArrayList<>();
        for (int i = 0; i < 5; i++) {
            if (i == 1 || i == 2) {
                a.inventory.getFirst().setAmount(a.inventory.getFirst().amount + 1);
            }
            if (i == 3) {
                a.bank.getFirst().setAmount(301);
            }
            sample();
            fromJson.addAll(details(frames(json)));
            for (byte[] f; (f = binary.frames.poll()) != null; ) {
                read.apply(f);
            }
        }
        assertEquals(4, fromJson.size(), "the first copy, two inventory changes, the bank's");
        assertEquals(List.of(List.of("inv", "bank"), List.of("inv"), List.of("inv"), List.of("bank")),
                fromJson.stream().map(d -> ((List<Map<String, Object>>) d.get("players")).getFirst().keySet().stream()
                        .filter(k -> k.equals("inv") || k.equals("bank")).toList()).toList(),
                "a JSON record leaves out the list its sample did not change");
        assertEquals(3, read.listsLeftOut, "the bank twice, then the inventory");
        assertEquals(fromJson.size(), read.details.size());
    }

    /**
     * Watching only reads: a sample's players, NPCs, items, chat and bubbles are the same with a watch as without, the
     * bytes the players are sent are, and so are their inventories and banks.
     */
    @Test
    void watchingChangesNothingElse() throws Exception {
        assertEquals(watchedWalk(false), watchedWalk(true));
    }

    private List<Object> watchedWalk(boolean watched) throws Exception {
        GameWorld w = TestWorld.of("uranium.conf");
        WorldFeed f = new WorldFeed(new WorldFeed.Identity(1, "radium", "1", 1), log::add);
        FeedRecorder rec = f.recorder(w);
        w.feed = rec;
        Player a = TestWorld.player(w, "Alpha", 0, 120, 648);
        Player b = TestWorld.player(w, "Bravo", 1, 123, 650);
        a.inventory.add(new Item(COINS, 25, false, false));
        b.bank.add(new Item(BRONZE_ARROWS, 300, false, false));
        WorldFeed.Reader r = f.subscribe(64);
        if (watched) {
            f.watch(r, new int[] {0, 1});
        }
        FeedJson.Model copy = new FeedJson.Model();
        fastrsc.server.player.Walking walking = new fastrsc.server.player.Walking(w);
        List<String> bytes = new ArrayList<>();
        int detailFrames = 0;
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
            for (Map<String, Object> frame : frames(r)) {
                copy.apply(frame);
                detailFrames += "details".equals(frame.get("e")) ? 1 : 0;
            }
            a.x++;
            a.inventory.getFirst().setAmount(a.inventory.getFirst().amount + 1);
            walking.teleport(b, 130 + t, 660, true);
            bytes.add(java.util.HexFormat.of().formatHex(a.out.take()) + "/" + java.util.HexFormat.of().formatHex(b.out.take()));
        }
        assertEquals(watched ? 6 : 0, detailFrames, "the premise: a watch sends details");
        return List.of(copy.classes, copy.chat, copy.bubbles, bytes, items(a), items(b));
    }

    private static List<List<Object>> items(Player p) {
        List<List<Object>> out = new ArrayList<>();
        for (List<Item> list : List.of(p.inventory, p.bank)) {
            for (Item i : list) {
                out.add(List.of(i.id, i.amount, i.noted, i.wielded));
            }
        }
        return out;
    }

    /**
     * A watched player's skills, quests, cache and fatigue come with the first sample after the watch, whole, and after
     * that each only in a sample that changed it; the cache as a save writes it, without the user's flags. A world
     * without the equipment tab sends no equipment.
     */
    @Test
    @SuppressWarnings("unchecked")
    void aWatchedPlayersOtherPartsComeWithTheNextSampleThenEachOnlyOnAChange() {
        Player a = join("Alpha", 0, 120, 648);
        a.inventory.add(new Item(COINS, 25, false, false));
        a.setQuestStage(2, 1);
        a.cache.put("ticket", 5);
        a.cache.put("mute_expires", 1L);
        a.fatigue = 1_200;
        a.xp[0] = 400;
        WorldFeed.Reader r = feed.subscribe(64);
        sample();
        frames(r);

        feed.watch(r, new int[] {0});
        feed.answerWatches();
        Map<String, Object> first = records(frames(r)).getFirst();
        assertEquals(List.of("key", "name", "inv", "bank"), List.copyOf(first.keySet()), "the lists kept, at once");

        sample();
        List<Map<String, Object>> sent = records(frames(r));
        assertEquals(1, sent.size());
        Map<String, Object> more = sent.getFirst();
        assertEquals(List.of("key", "name", "skills", "quests", "cache", "fatigue"), List.copyOf(more.keySet()),
                "the rest with the next sample, the lists unchanged left out");
        List<List<Long>> skills = (List<List<Long>>) more.get("skills");
        assertEquals(a.level.length, skills.size());
        assertEquals(List.of((long) a.level[0], (long) a.maxLevel[0], 400L), skills.getFirst());
        assertEquals(List.of(List.of(2L, 1L)), more.get("quests"));
        assertEquals(List.of(List.of("last_spell_cast", 3L, 0L), List.of("ticket", 0L, 5L)), more.get("cache"),
                "no user flag; the last spell's time a save writes");
        assertEquals(1_200L, more.get("fatigue"));

        sample();
        assertEquals(List.of(), records(frames(r)), "nothing changed");
        a.level[3]--;
        sample();
        assertEquals(List.of("key", "name", "skills"), List.copyOf(records(frames(r)).getFirst().keySet()), "a level");
        a.xp[1] += 4;
        sample();
        assertEquals(List.of("key", "name", "skills"), List.copyOf(records(frames(r)).getFirst().keySet()), "experience");
        a.setQuestStage(2, -1);
        sample();
        assertEquals(List.of(List.of(2L, -1L)), records(frames(r)).getFirst().get("quests"), "a quest's stage");
        a.setQuestStage(2, -1);
        sample();
        assertEquals(List.of(), records(frames(r)), "a stage set as it was");
        a.cache.put("ticket", 6);
        sample();
        assertEquals(List.of(List.of("last_spell_cast", 3L, 0L), List.of("ticket", 0L, 6L)),
                records(frames(r)).getFirst().get("cache"), "a cache value");
        a.cache.put("global_mute", 9L);
        sample();
        assertEquals(List.of(), records(frames(r)), "a user flag alone");
        a.lastSpellCast = 77;
        sample();
        assertEquals(List.of(List.of("last_spell_cast", 3L, 77L), List.of("ticket", 0L, 6L)),
                records(frames(r)).getFirst().get("cache"), "a spell cast");
        a.fatigue = 1_300;
        sample();
        assertEquals(List.of(Map.of("key", 0L, "name", "Alpha", "fatigue", 1_300L)), records(frames(r)), "fatigue");
    }

    /** A player nobody watches has none of its other parts copied; one unwatched and watched again is copied afresh. */
    @Test
    void onlyAWatchedPlayersOtherPartsAreCopied() {
        Player a = join("Alpha", 0, 120, 648);
        join("Bravo", 1, 123, 650);
        WorldFeed.Reader r = feed.subscribe(64);
        feed.watch(r, new int[] {0});
        tick();
        FeedTick t = feed.readyForTest();
        assertEquals(2, t.details, "both players' lists");
        assertTrue(t.detailMore[0] != null && t.detail[t.detailAt[0] + FeedTick.D_INDEX] == 0, "Alpha's other parts");
        assertEquals(null, t.detailMore[1], "not Bravo's");
        feed.applyForTest(t);
        frames(r);

        feed.watch(r, new int[] {});
        a.fatigue = 5;
        sample();
        assertEquals(List.of(), records(frames(r)));
        tick();
        t = feed.readyForTest();
        assertEquals(0, t.details, "Alpha is no longer probed");
        feed.applyForTest(t);

        feed.watch(r, new int[] {0});
        sample();
        List<Map<String, Object>> sent = records(frames(r));
        assertEquals(2, sent.size(), "the lists at once, the rest with the sample: " + sent);
        assertEquals(List.of("key", "name", "inv", "bank"), List.copyOf(sent.getFirst().keySet()));
        assertTrue(sent.get(1).keySet().containsAll(List.of("skills", "quests", "cache", "fatigue")), "whole again: " + sent);
        assertEquals(5L, sent.get(1).get("fatigue"));
    }

    /**
     * On a world with the equipment tab a watched player's equipment comes too, each item at its slot, and again when
     * an amount changes; the binary frames carry the same.
     */
    @Test
    void onATabWorldTheEquipmentComes() throws Exception {
        world = TestWorld.of("rsccoleslaw.conf");
        assertTrue(world.config.custom().wantEquipmentTab());
        feed = new WorldFeed(new WorldFeed.Identity(1, "coleslaw", "1", 1), log::add);
        recorder = feed.recorder(world);
        Player a = join("Alpha", 0, 120, 648);
        a.equipment[4] = new Item(IRON_SHORT_SWORD, 1, false, false);
        a.equipment[12] = new Item(BRONZE_ARROWS, 250, false, false);
        WorldFeed.Reader json = feed.subscribe(64);
        WorldFeed.Reader binary = feed.subscribe(64, true);
        feed.watch(json, new int[] {0});
        feed.watch(binary, new int[] {0});
        FeedBinary read = new FeedBinary();
        List<Map<String, Object>> fromJson = new ArrayList<>();
        for (int i = 0; i < 4; i++) {
            if (i == 2) {
                a.equipment[12].setAmount(249);
            }
            sample();
            fromJson.addAll(details(frames(json)));
            for (byte[] f; (f = binary.frames.poll()) != null; ) {
                read.apply(f);
            }
        }
        assertEquals(2, fromJson.size(), "the first copy, the arrow spent");
        List<Map<String, Object>> recs = records(List.of(Map.of("e", "details", "d", fromJson.getFirst())));
        assertEquals(List.of(List.of(4L, (long) IRON_SHORT_SWORD, 1L, 0L), List.of(12L, (long) BRONZE_ARROWS, 250L, 0L)),
                recs.getFirst().get("equipment"));
        recs = records(List.of(Map.of("e", "details", "d", fromJson.get(1))));
        assertEquals(List.of("key", "name", "equipment"), List.copyOf(recs.getFirst().keySet()));
        assertEquals(fromJson, read.details);
    }
}
