package fastrsc.server.persist;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;
import org.junit.jupiter.api.Test;

/**
 * A save writes only what changed since the character was last read or written, and what a load then reads is what
 * was saved: random changes to every container, several saves between loads, so an image that drifted from the
 * stored rows would show in the rows themselves. Each row's writing transaction ({@code xmin}) tells what a save wrote.
 */
class SaveRoundTripTest {

    private static final int SKILLS = 18;

    @Test
    void random_saves_read_back_as_saved() {
        try (OneWorld.Offline world = OneWorld.offline(TestPostgres.scratch("delta"))) {
            roundTrips(world.store(), 1);
        }
    }

    @Test
    void random_saves_read_back_as_saved_from_the_database_reopened() {
        Database.Config database = TestPostgres.scratch("delta");
        CharacterRow last;
        try (OneWorld.Offline world = OneWorld.offline(database)) {
            last = roundTrips(world.store(), 2);
        }
        try (OneWorld.Offline world = OneWorld.offline(database)) {
            same(last, world.store().load(last.username()).join().orElseThrow());
        }
    }

    /** A save rewrites the head row for its stamp, the time of the character's last save, and what changed beside it. */
    @Test
    void an_unchanged_save_writes_its_stamp_alone_and_a_moved_quest_rewrites_them_in_order() throws Exception {
        try (OneWorld.Offline world = OneWorld.offline(TestPostgres.scratch("delta"))) {
            CharacterStore store = world.store();
            CharacterRow made = claimed(store, store.create(new NewCharacter("quester", "pw", "1.2.3.4", "1.2.3.4", 10, 120, 648, 0, 0,
                    new int[SKILLS], new int[SKILLS])).join());
            Map<Integer, Integer> quests = new LinkedHashMap<>();
            quests.put(5, 1);
            quests.put(2, -1);
            CharacterRow a = with(made, quests, made.inventory());
            store.save(a).join();
            Map<String, Long> before = writers(world, made.id());
            store.save(a).join();
            Map<String, Long> unchanged = writers(world, made.id());
            assertEquals(List.of("character"), rewritten(before, unchanged), "an unchanged save writes its stamp alone");
            Map<Integer, Integer> moved = new LinkedHashMap<>();
            moved.put(2, -1);
            moved.put(5, 1);
            store.save(with(made, moved, made.inventory())).join();
            assertEquals(List.of(2, 5), new ArrayList<>(store.load("quester").join().orElseThrow().quests().keySet()));
            assertEquals(List.of("character"), rewritten(unchanged, writers(world, made.id())), "the quests are the character's row's");
            Map<Integer, Integer> staged = new LinkedHashMap<>(moved);
            staged.put(5, 2);
            Map<String, Long> movedRows = writers(world, made.id());
            store.save(with(made, staged, made.inventory())).join();
            assertEquals(List.of("character"), rewritten(movedRows, writers(world, made.id())), "a stage changed in place");
            assertEquals(staged, store.load("quester").join().orElseThrow().quests());
        }
    }

    @Test
    void one_inventory_slot_changed_writes_the_characters_row_alone() throws Exception {
        List<CharacterRow.Slot> before = List.of(new CharacterRow.Slot(0, 10, 100, false, false), new CharacterRow.Slot(1, 20, 1, false,
                true), new CharacterRow.Slot(2, 30, 1, false, false));
        List<CharacterRow.Slot> after = List.of(new CharacterRow.Slot(0, 10, 99, false, false), new CharacterRow.Slot(1, 20, 1, false,
                true));
        try (OneWorld.Offline world = OneWorld.offline(TestPostgres.scratch("delta"))) {
            CharacterStore store = world.store();
            CharacterRow made = claimed(store, store.create(new NewCharacter("a", "pw", "1.2.3.4", "1.2.3.4", 10, 120, 648, 0, 0,
                    new int[SKILLS], new int[SKILLS])).join());
            store.save(with(made, made.quests(), before)).join();
            Map<String, Long> rows = writers(world, made.id());
            store.save(with(made, made.quests(), after)).join();
            Map<String, Long> now = writers(world, made.id());
            assertEquals(List.of("character"), rewritten(rows, now), "the inventory is the character's row's; the bank is left");
            assertEquals(after, store.load("a").join().orElseThrow().inventory(), "the slot taken out is gone");
        }
    }

    /**
     * Experience is a bigint: a count past what an int holds, up to a long's top, is saved and loaded whole, and a new
     * character's starting count is stored as it is. A deliberate deviation (design §2, D-uncapped-experience).
     */
    @Test
    void experience_past_an_int_is_saved_and_loaded_whole() throws Exception {
        try (OneWorld.Offline world = OneWorld.offline(TestPostgres.scratch("delta"))) {
            CharacterStore store = world.store();
            int[] start = new int[SKILLS];
            start[3] = 4000;
            CharacterRow made = claimed(store, store.create(new NewCharacter("counter", "pw", "1.2.3.4", "1.2.3.4", 10, 120, 648, 0, 0,
                    new int[SKILLS], start)).join());
            assertEquals(4000, made.xp()[3]);
            long[] xp = made.xp().clone();
            xp[0] = Integer.MAX_VALUE;
            xp[1] = 1L << 31;
            xp[2] = (1L << 32) - 1;
            xp[4] = 1L << 32;
            xp[5] = (1L << 32) + 5;
            xp[6] = 400_000_000_000_000L;
            xp[7] = Long.MAX_VALUE;
            CharacterRow big = new CharacterRow(made.id(), made.username(), made.password(), made.groupId(), made.x(), made.y(),
                    made.createdAt(), made.lastLogin(), made.lastIp(), made.fatigue(), made.combatStyle(), made.questPoints(), made.level(),
                    made.maxLevel(), xp, made.inventory(), made.equipment(), made.bank(), made.cache(), made.quests(), made.kills(),
                    made.appearance(), made.counts(), made.settings(), made.ironMan(), made.friends(), made.ignores(), made.presets());
            store.save(big).join();
            assertArrayEquals(xp, store.load("counter").join().orElseThrow().xp());
            try (Connection c = world.deployment().db().connection(); Statement st = c.createStatement();
                    ResultSet rs = st.executeQuery("SELECT pg_typeof(skill_xp)::text, skill_xp[8]::text FROM characters WHERE id = "
                            + made.id())) {
                rs.next();
                assertEquals("bigint[]", rs.getString(1));
                assertEquals("9223372036854775807", rs.getString(2));
                c.commit();
            }
        }
    }

    private static CharacterRow claimed(CharacterStore store, CharacterRow made) {
        return store.claim(made).join().orElseThrow();
    }

    /** The rows present in both whose writing transaction moved, in key order. */
    private static List<String> rewritten(Map<String, Long> before, Map<String, Long> after) {
        List<String> out = new ArrayList<>();
        for (Map.Entry<String, Long> e : after.entrySet()) {
            if (before.containsKey(e.getKey()) && !e.getValue().equals(before.get(e.getKey()))) {
                out.add(e.getKey());
            }
        }
        return out;
    }

    /** Each of the character's rows' writing transaction, by what the row is. */
    private static Map<String, Long> writers(OneWorld.Offline world, long id) throws Exception {
        Map<String, Long> out = new TreeMap<>();
        try (Connection c = world.deployment().db().connection(); Statement s = c.createStatement()) {
            String[] queries = {
                "SELECT 'character', xmin::text::bigint FROM characters WHERE id = " + id,
                "SELECT 'bank', xmin::text::bigint FROM character_banks WHERE character_id = " + id,
                "SELECT 'preset:' || preset, xmin::text::bigint FROM character_presets WHERE character_id = " + id,
            };
            for (String q : queries) {
                try (ResultSet rs = s.executeQuery(q)) {
                    while (rs.next()) {
                        out.put(rs.getString(1), rs.getLong(2));
                    }
                }
            }
            c.commit();
        }
        return out;
    }

    private static CharacterRow with(CharacterRow r, Map<Integer, Integer> quests, List<CharacterRow.Slot> inventory) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(),
                r.lastIp(), r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), inventory, r.equipment(),
                r.bank(), r.cache(), quests, r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(),
                r.ignores(), r.presets());
    }

    /** Three characters, 60 saves each in turn, a load of each every few saves compared with its last save. */
    private static CharacterRow roundTrips(CharacterStore store, long seed) {
        Random random = new Random(seed);
        List<CharacterRow> rows = new ArrayList<>();
        List<CharacterRow.IronMan> ironMen = new ArrayList<>();
        List<List<CharacterRow.Preset>> presets = new ArrayList<>();
        for (String name : List.of("alpha", "beta", "gamma")) {
            CharacterRow made = claimed(store, store.create(new NewCharacter(name, "pw", "1.2.3.4", "1.2.3.4", 10, 120, 648, 0, 0,
                    new int[SKILLS], new int[SKILLS])).join());
            rows.add(made);
            ironMen.add(null);
            presets.add(made.presets());
        }
        CharacterRow last = null;
        for (int step = 0; step < 180; step++) {
            int who = step % rows.size();
            CharacterRow next = mutate(rows.get(who), presets.get(who), random);
            store.save(next).join();
            if (next.ironMan() != null) {
                ironMen.set(who, next.ironMan());
            }
            if (next.presets() != null) {
                presets.set(who, next.presets());
            }
            rows.set(who, next);
            last = next;
            if (random.nextInt(4) == 0) {
                CharacterRow loaded = store.load(next.username()).join().orElseThrow();
                same(next, loaded);
                assertEquals(ironMen.get(who), loaded.ironMan());
                assertEquals(presets.get(who).toString(), loaded.presets().toString());
            }
        }
        for (int who = 0; who < rows.size(); who++) {
            CharacterRow loaded = store.load(rows.get(who).username()).join().orElseThrow();
            same(rows.get(who), loaded);
            assertEquals(ironMen.get(who), loaded.ironMan());
            assertEquals(presets.get(who).toString(), loaded.presets().toString());
        }
        return last;
    }

    /** What a load gives back for what was saved: everything a save writes, the quests in order. */
    private static void same(CharacterRow want, CharacterRow loaded) {
        assertEquals(want.groupId(), loaded.groupId());
        assertEquals(want.x(), loaded.x());
        assertEquals(want.y(), loaded.y());
        assertEquals(want.lastLogin(), loaded.lastLogin());
        assertEquals(want.lastIp(), loaded.lastIp());
        assertEquals(want.fatigue(), loaded.fatigue());
        assertEquals(want.combatStyle(), loaded.combatStyle());
        assertEquals(want.questPoints(), loaded.questPoints());
        assertArrayEquals(want.level(), loaded.level());
        assertArrayEquals(want.maxLevel(), loaded.maxLevel());
        assertArrayEquals(want.xp(), loaded.xp());
        assertEquals(want.inventory(), loaded.inventory());
        assertEquals(want.equipment(), loaded.equipment());
        assertEquals(want.bank(), loaded.bank());
        assertEquals(want.cache(), loaded.cache());
        assertEquals(new ArrayList<>(want.quests().entrySet()), new ArrayList<>(loaded.quests().entrySet()));
        assertEquals(want.kills(), loaded.kills());
        assertEquals(want.appearance(), loaded.appearance());
        assertEquals(want.counts(), loaded.counts());
        assertEquals(want.settings(), loaded.settings());
        assertEquals(want.friends(), loaded.friends());
        assertEquals(want.ignores(), loaded.ignores());
    }

    /**
     * {@code r} with a few of its containers changed at random, as a session between two saves changes them; its presets
     * changed from {@code stored}, kept, or none, as a world without them saves.
     */
    private static CharacterRow mutate(CharacterRow r, List<CharacterRow.Preset> stored, Random random) {
        int[] level = r.level().clone();
        int[] max = r.maxLevel().clone();
        long[] xp = r.xp().clone();
        if (random.nextBoolean()) {
            int s = random.nextInt(SKILLS);
            level[s] = random.nextInt(99);
            max[s] = random.nextInt(99);
            xp[s] = random.nextInt(1_000_000);
        }
        List<CharacterRow.Slot> inventory = random.nextInt(3) == 0 ? r.inventory() : packed(r.inventory(), 30, random);
        List<CharacterRow.Slot> bank = random.nextInt(3) == 0 ? r.bank() : packed(r.bank(), 200, random);
        List<CharacterRow.Slot> equipment = r.equipment();
        if (random.nextBoolean()) {
            Map<Integer, CharacterRow.Slot> worn = new TreeMap<>();
            for (CharacterRow.Slot s : r.equipment()) {
                worn.put(s.slot(), s);
            }
            int slot = random.nextInt(14);
            if (worn.containsKey(slot) && random.nextBoolean()) {
                worn.remove(slot);
            } else {
                worn.put(slot, new CharacterRow.Slot(slot, random.nextInt(1500), 1, false, true));
            }
            equipment = new ArrayList<>(worn.values());
        }
        Map<String, Object> cache = new TreeMap<>(r.cache());
        for (int i = random.nextInt(3); i > 0; i--) {
            String key = "key" + random.nextInt(8);
            switch (random.nextInt(5)) {
                case 0 -> cache.remove(key);
                case 1 -> cache.put(key, random.nextInt(10));
                case 2 -> cache.put(key, (long) random.nextInt(10));
                case 3 -> cache.put(key, random.nextBoolean());
                default -> cache.put(key, "v" + random.nextInt(10));
            }
        }
        Map<Integer, Integer> quests = new LinkedHashMap<>(r.quests());
        switch (random.nextInt(5)) {
            case 0 -> quests.put(random.nextInt(60), random.nextInt(10) - 1);
            case 1 -> {
                if (!quests.isEmpty()) {
                    quests.remove(quests.keySet().iterator().next());
                }
            }
            case 2 -> {
                List<Map.Entry<Integer, Integer>> entries = new ArrayList<>(quests.entrySet());
                Collections.shuffle(entries, random);
                quests = new LinkedHashMap<>();
                for (Map.Entry<Integer, Integer> e : entries) {
                    quests.put(e.getKey(), e.getValue());
                }
            }
            case 3 -> {
                for (Map.Entry<Integer, Integer> e : quests.entrySet()) {
                    if (random.nextBoolean()) {
                        e.setValue(random.nextInt(10));
                    }
                }
            }
            default -> {}
        }
        Map<Integer, Integer> kills = new TreeMap<>(r.kills());
        if (random.nextBoolean()) {
            int npc = random.nextInt(20);
            if (kills.containsKey(npc) && random.nextBoolean()) {
                kills.remove(npc);
            } else {
                kills.merge(npc, 1, Integer::sum);
            }
        }
        List<CharacterRow.Friend> friends = r.friends();
        if (random.nextInt(4) == 0) {
            friends = new ArrayList<>();
            for (int i = random.nextInt(4); i > 0; i--) {
                friends.add(new CharacterRow.Friend(random.nextInt(1000), "f" + i, random.nextBoolean() ? "" : "old" + i));
            }
        }
        List<CharacterRow.Ignore> ignores = r.ignores();
        if (random.nextInt(4) == 0) {
            ignores = new ArrayList<>();
            for (int i = random.nextInt(4); i > 0; i--) {
                long h = random.nextInt(5);
                ignores.add(new CharacterRow.Ignore(h, h * 7));
            }
        }
        CharacterRow.Settings settings = random.nextInt(4) == 0 ? new CharacterRow.Settings(random.nextInt(3), random.nextInt(3),
                random.nextInt(3), random.nextInt(3), random.nextBoolean(), random.nextBoolean(), random.nextBoolean()) : r.settings();
        CharacterRow.IronMan ironMan = switch (random.nextInt(3)) {
            case 0 -> null;
            case 1 -> r.ironMan();
            default -> new CharacterRow.IronMan(random.nextInt(4), random.nextInt(2), random.nextInt(2));
        };
        List<CharacterRow.Preset> presets = switch (random.nextInt(4)) {
            case 0 -> null;
            case 1 -> stored;
            default -> presetChanged(stored, random);
        };
        boolean moved = random.nextBoolean();
        // The group is the account's, which an account change writes and no save does (docs/account-changes.md §4.5).
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(),
                moved ? random.nextInt(900) : r.x(), moved ? random.nextInt(3800) : r.y(), r.createdAt(),
                random.nextInt(4) == 0 ? random.nextInt(1_000_000) : r.lastLogin(), random.nextInt(4) == 0 ? "10.0.0." + random.nextInt(9)
                        : r.lastIp(), random.nextBoolean() ? random.nextInt(150_000) : r.fatigue(), r.combatStyle(), r.questPoints(),
                level, max, xp, inventory, equipment, bank, cache, quests, kills, r.appearance(),
                random.nextInt(5) == 0 ? new CharacterRow.Counts(random.nextInt(9), random.nextInt(9), random.nextInt(99)) : r.counts(),
                settings, ironMan, friends, ignores, presets);
    }

    /** One slot of one preset's inventory (30) or equipment (14) filled, changed or emptied; the slots in order. */
    private static List<CharacterRow.Preset> presetChanged(List<CharacterRow.Preset> stored, Random random) {
        List<CharacterRow.Preset> out = new ArrayList<>(stored);
        int k = random.nextInt(out.size());
        boolean worn = random.nextBoolean();
        Map<Integer, CharacterRow.Slot> slots = new TreeMap<>();
        for (CharacterRow.Slot s : worn ? out.get(k).equipment() : out.get(k).inventory()) {
            slots.put(s.slot(), s);
        }
        int slot = random.nextInt(worn ? 14 : 30);
        if (slots.containsKey(slot) && random.nextBoolean()) {
            slots.remove(slot);
        } else {
            slots.put(slot, new CharacterRow.Slot(slot, random.nextInt(1500), 1 + random.nextInt(500), !worn && random.nextBoolean(), false));
        }
        List<CharacterRow.Slot> changed = new ArrayList<>(slots.values());
        out.set(k, worn ? new CharacterRow.Preset(out.get(k).inventory(), changed) : new CharacterRow.Preset(changed, out.get(k).equipment()));
        return out;
    }

    /** A packed container like the inventory or the bank: an item changed, taken out (the rest moving up) or added. */
    private static List<CharacterRow.Slot> packed(List<CharacterRow.Slot> slots, int capacity, Random random) {
        List<int[]> items = new ArrayList<>();
        for (CharacterRow.Slot s : slots) {
            items.add(new int[] {s.id(), s.amount(), s.noted() ? 1 : 0, s.wielded() ? 1 : 0});
        }
        switch (random.nextInt(4)) {
            case 0 -> {
                if (!items.isEmpty()) {
                    items.remove(random.nextInt(items.size()));
                }
            }
            case 1 -> {
                if (!items.isEmpty()) {
                    items.get(random.nextInt(items.size()))[1] = random.nextInt(1000);
                }
            }
            default -> {
                for (int i = random.nextInt(4); i > 0 && items.size() < capacity; i--) {
                    items.add(new int[] {random.nextInt(1500), 1 + random.nextInt(50), random.nextInt(2), random.nextInt(2)});
                }
            }
        }
        List<CharacterRow.Slot> out = new ArrayList<>();
        for (int i = 0; i < items.size(); i++) {
            int[] it = items.get(i);
            out.add(new CharacterRow.Slot(i, it[0], it[1], it[2] == 1, it[3] == 1));
        }
        return out;
    }
}
