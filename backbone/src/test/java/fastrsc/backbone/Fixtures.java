package fastrsc.backbone;

import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.MemoryBus;
import fastrsc.backbone.bus.PgBus;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.NewCharacter;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/** What the tests build deployments, worlds and characters from. */
public final class Fixtures {

    public static final String AUTHENTIC = "authentic";
    public static final String CABBAGE = "cabbage";
    public static final Duration EXPIRY = Duration.ofSeconds(30);

    private Fixtures() {}

    /** A deployment on {@code url} with both realms declared, its bus in the database. */
    public static Deployment pg(String url, String name, Endpoint.Mode mode) {
        Database db = Pg.open(url, name);
        Deployment d = new Deployment(db, new PgBus(db, mode, Duration.ofMillis(200)), EXPIRY, Duration.ofMinutes(10));
        d.defineRealm(AUTHENTIC);
        d.defineRealm(CABBAGE);
        return d;
    }

    /** A deployment on {@code url} whose worlds share {@code bus}, in this JVM. */
    public static Deployment memory(String url, String name, MemoryBus bus) {
        Database db = Pg.open(url, name);
        Deployment d = new Deployment(db, bus, EXPIRY, Duration.ofMinutes(10));
        d.defineRealm(AUTHENTIC);
        d.defineRealm(CABBAGE);
        return d;
    }

    /** The authentic eighteen skills at their starting levels, hits 10 with upstream's 4,000 experience. */
    public static PgCharacterStore.RealmDefaults defaults() {
        int[] level = new int[18];
        int[] xp = new int[18];
        for (int i = 0; i < 18; i++) {
            level[i] = i == 3 ? 10 : 1;
            xp[i] = i == 3 ? 4000 : 0;
        }
        return new PgCharacterStore.RealmDefaults(216, 451, level, xp);
    }

    public static NewCharacter registration(String username, String password) {
        PgCharacterStore.RealmDefaults d = defaults();
        return new NewCharacter(username, password, "10.0.0.1", "0.0.0.0", 10, 216, 451, 1_000, 0, d.level(), d.xp());
    }

    /** {@code row} after some play: moved, levelled, items in every container, cache keys, quests, kills, socials. */
    public static CharacterRow played(CharacterRow row, int seed) {
        int[] level = row.level().clone();
        int[] max = row.maxLevel().clone();
        long[] xp = row.xp().clone();
        level[0] = 5 + seed;
        max[0] = 5 + seed;
        xp[0] = 1_552 + seed;
        level[3] = 9;
        List<CharacterRow.Slot> inv = new ArrayList<>();
        for (int i = 0; i < 5; i++) {
            inv.add(new CharacterRow.Slot(i, 10 + i + seed, 1 + i, i == 2, false));
        }
        List<CharacterRow.Slot> eq = List.of(new CharacterRow.Slot(4, 81, 1, false, true));
        List<CharacterRow.Slot> bank = new ArrayList<>();
        for (int i = 0; i < 30; i++) {
            bank.add(new CharacterRow.Slot(i, 100 + i, 1_000 + i * seed, false, false));
        }
        Map<String, Object> cache = new TreeMap<>(row.cache());
        cache.put("tutorial", 1);
        cache.put("last_spell_cast", 123_456_789L + seed);
        cache.put("setting_block_global_friend", false);
        cache.put("death_location", "x" + seed);
        Map<Integer, Integer> quests = new LinkedHashMap<>();
        quests.put(7, 3);
        quests.put(2, -1);
        quests.put(15, 1 + seed);
        Map<Integer, Integer> kills = new TreeMap<>();
        kills.put(11, 4);
        kills.put(3, 1 + seed);
        List<CharacterRow.Friend> friends = List.of(new CharacterRow.Friend(1234L, "Someone", ""),
                new CharacterRow.Friend(99L, "Other", "Formerly"));
        List<CharacterRow.Ignore> ignores = List.of(new CharacterRow.Ignore(555L, 0L), new CharacterRow.Ignore(555L, 0L));
        // The second preset saved, the first never: a coin stack and a noted item to load, a sword to wield.
        List<CharacterRow.Preset> presets = List.of(CharacterRow.Preset.EMPTY, new CharacterRow.Preset(
                List.of(new CharacterRow.Slot(0, 10, 500 + seed, false, false), new CharacterRow.Slot(3, 546, 2, true, false)),
                List.of(new CharacterRow.Slot(4, 81, 1, false, false))));
        return new CharacterRow(row.id(), row.username(), row.password(), row.groupId(), 120 + seed, 640, row.createdAt(), 5_000 + seed,
                "10.1.1." + seed, 7_500, 2, 4, level, max, xp, inv, eq, bank, cache, quests, kills,
                new CharacterRow.Appearance(3, 9, 15, 1, 2, 5, false), new CharacterRow.Counts(1, 2, 30 + seed),
                new CharacterRow.Settings(1, 2, 0, 1, false, true, false), new CharacterRow.IronMan(1, 0, 0), friends, ignores, presets);
    }
}
