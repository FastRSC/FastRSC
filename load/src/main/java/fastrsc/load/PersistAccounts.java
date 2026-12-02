package fastrsc.load;

import fastrsc.backbone.Database;
import fastrsc.backbone.store.CacheKeys;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.Logins;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.CharacterRow;
import fastrsc.world.defs.ItemDef;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The persistence bench's accounts, one {@link CharacterRow} each, the same rows for both stores: a played character's
 * size rather than a new one's. Skills at varied levels; 20 to 28 inventory items, four of them worn (a world without
 * the equipment tab keeps worn items in the inventory, flagged), a few stacks; a bank of 50 to 190 items; about twenty
 * cache keys; a dozen quest stages; a handful of kill counts; three friends among the other accounts. Each stands at a
 * town's banker or man, logged in once already.
 */
final class PersistAccounts {

    private PersistAccounts() {}

    static final String PREFIX = "pb";

    /** The ground-floor spawn tiles of the bankers (95, 268) and men (11), the bench's homes. */
    static List<int[]> homes(Path dataRoot) throws IOException {
        String json = Files.readString(dataRoot.resolve("conf/server/defs/locs/NpcLocs.json"));
        Pattern entry = Pattern.compile("\"id\":\\s*(\\d+),\\s*\"start\":\\s*\\{\\s*\"X\":\\s*(\\d+),\\s*\"Y\":\\s*(\\d+)");
        List<int[]> out = new ArrayList<>();
        Matcher m = entry.matcher(json);
        while (m.find()) {
            int id = Integer.parseInt(m.group(1));
            int y = Integer.parseInt(m.group(3));
            if ((id == 95 || id == 268 || id == 11) && y < 944) {
                out.add(new int[] {Integer.parseInt(m.group(2)), y});
            }
        }
        return out;
    }

    /** Pools of item ids by how a row may hold them. */
    record Pools(List<Integer> stackable, List<Integer> single, List<ItemDef> wearable) {
        static Pools of(List<ItemDef> items) {
            List<Integer> stackable = new ArrayList<>();
            List<Integer> single = new ArrayList<>();
            List<ItemDef> wearable = new ArrayList<>();
            for (ItemDef d : items) {
                if (d == null || d.name() == null || d.name().isBlank() || d.isUntradable()) {
                    continue;
                }
                if (d.isStackable()) {
                    stackable.add(d.id());
                } else if (d.isWearable()) {
                    wearable.add(d);
                } else {
                    single.add(d.id());
                }
            }
            return new Pools(stackable, single, wearable);
        }
    }

    static List<CharacterRow> rows(int count, String hash, List<int[]> homes, SkillTable skills, Pools pools, long seed) {
        List<CharacterRow> out = new ArrayList<>(count);
        for (int i = 0; i < count; i++) {
            out.add(row(i, count, hash, homes.get(i % homes.size()), skills, pools, new SplittableRandom(seed * 1_000_003L + i)));
        }
        return out;
    }

    static String name(int i) {
        return PREFIX + i;
    }

    private static CharacterRow row(int i, int count, String hash, int[] home, SkillTable skills, Pools pools, SplittableRandom r) {
        int n = skills.count();
        int[] level = new int[n];
        long[] xp = new long[n];
        for (int s = 0; s < n; s++) {
            int l = s == SkillTable.HITS ? r.nextInt(10, 90) : r.nextInt(1, 80);
            level[s] = l;
            xp[s] = Math.max(SkillTable.experienceForLevel(l), s == SkillTable.HITS ? SkillTable.NEW_HITS_XP : 0);
        }
        List<CharacterRow.Slot> inventory = new ArrayList<>();
        long usedMasks = 0;
        java.util.Set<Integer> usedSlots = new java.util.HashSet<>();
        for (int tries = 0; tries < 400 && inventory.size() < 4; tries++) {
            ItemDef d = pools.wearable.get(r.nextInt(pools.wearable.size()));
            int req = d.requiredSkillIndex() >= 0 && d.requiredSkillIndex() < n ? level[d.requiredSkillIndex()] : 99;
            if (d.requiredLevel() > req || usedSlots.contains(d.wornItemIndex()) || (usedMasks & d.wearableId()) != 0
                    || d.isFemaleOnly()) {
                continue;
            }
            usedSlots.add(d.wornItemIndex());
            usedMasks |= d.wearableId();
            inventory.add(new CharacterRow.Slot(inventory.size(), d.id(), 1, false, true));
        }
        int stacks = r.nextInt(2, 5);
        for (int k = 0; k < stacks; k++) {
            int id = k == 0 ? 10 : pools.stackable.get(r.nextInt(pools.stackable.size()));
            if (containsId(inventory, id)) {
                continue;
            }
            inventory.add(new CharacterRow.Slot(inventory.size(), id, r.nextInt(1, 50_000), false, false));
        }
        int target = r.nextInt(20, 29);
        while (inventory.size() < target) {
            inventory.add(new CharacterRow.Slot(inventory.size(), pools.single.get(r.nextInt(pools.single.size())), 1, false, false));
        }
        List<CharacterRow.Slot> bank = new ArrayList<>();
        int banked = r.nextInt(50, 191);
        java.util.Set<Integer> inBank = new java.util.HashSet<>();
        while (bank.size() < banked) {
            int id = switch (r.nextInt(3)) {
                case 0 -> pools.stackable.get(r.nextInt(pools.stackable.size()));
                case 1 -> pools.wearable.get(r.nextInt(pools.wearable.size())).id();
                default -> pools.single.get(r.nextInt(pools.single.size()));
            };
            if (inBank.add(id)) {
                bank.add(new CharacterRow.Slot(bank.size(), id, r.nextInt(1, 5000), false, false));
            }
        }
        Map<String, Object> cache = new TreeMap<>();
        int keys = r.nextInt(16, 25);
        for (int k = 0; k < keys; k++) {
            String key = "pb_key_" + k;
            cache.put(key, switch (k % 4) {
                case 0 -> Integer.valueOf(r.nextInt(0, 1000));
                case 1 -> "value " + r.nextInt(1000);
                case 2 -> Boolean.valueOf(r.nextBoolean());
                default -> Long.valueOf(r.nextLong(0, 1L << 40));
            });
        }
        Map<Integer, Integer> quests = new LinkedHashMap<>();
        int done = 0;
        while (quests.size() < 12) {
            int q = r.nextInt(0, 50);
            if (quests.containsKey(q)) {
                continue;
            }
            int stage = r.nextInt(4) == 0 ? -1 : r.nextInt(1, 7);
            quests.put(q, stage);
            if (stage == -1) {
                done++;
            }
        }
        Map<Integer, Integer> kills = new TreeMap<>();
        for (int k = 0; k < 5; k++) {
            kills.put(r.nextInt(0, 300), r.nextInt(1, 2000));
        }
        List<CharacterRow.Friend> friends = new ArrayList<>();
        for (int k = 0; k < 3 && count > 4; k++) {
            int j = r.nextInt(count);
            String f = name(j);
            if (j == i || friends.stream().anyMatch(x -> x.name().equals(f))) {
                continue;
            }
            friends.add(new CharacterRow.Friend(Logins.usernameToHash(f), f, ""));
        }
        return new CharacterRow(0, name(i), hash, 10, home[0], home[1], 0, 1, "127.0.0.1", 0, 0, done * 2, level, level.clone(),
                xp, inventory, List.of(), bank, cache, quests, kills, new CharacterRow.Appearance(2, 8, 14, 0, 1, 2, true),
                new CharacterRow.Counts(0, 0, kills.values().stream().mapToInt(Integer::intValue).sum()),
                CharacterRow.Settings.DEFAULT, null, friends, List.of(), null);
    }

    private static boolean containsId(List<CharacterRow.Slot> slots, int id) {
        for (CharacterRow.Slot s : slots) {
            if (s.id() == id) {
                return true;
            }
        }
        return false;
    }

    /** One more row: an administrator who can issue upstream's {@code ::shutdown} (Admins.java:87, :877-889). */
    static CharacterRow admin(String hash, int[] home, SkillTable skills) {
        int[] level = skills.minLevels().clone();
        return new CharacterRow(0, PREFIX + "admin", hash, 1, home[0], home[1], 0, 1, "127.0.0.1", 0, 0, 0, level, level.clone(),
                CharacterRow.xp(skills.newXp()), List.of(), List.of(), List.of(), new TreeMap<>(), new LinkedHashMap<>(), new TreeMap<>(),
                new CharacterRow.Appearance(2, 8, 14, 0, 1, 2, true), new CharacterRow.Counts(0, 0, 0), CharacterRow.Settings.DEFAULT,
                null, List.of(), List.of(), null);
    }

    /**
     * Into a deployment's Postgres, its schema migrated: the realm, then each account with its free session and its
     * character in the realm, as {@code PgCharacterStore}'s inserts write them.
     */
    static void postgres(String url, String user, String realm, List<CharacterRow> rows) throws SQLException {
        try (Database db = Database.open(Database.Config.of(url, user, "", "bench seed"));
                Connection c = DriverManager.getConnection(url, user, "")) {
            CacheKeys keys = new CacheKeys(db);
            c.setAutoCommit(false);
            try (PreparedStatement p = c.prepareStatement("INSERT INTO realms (name) VALUES (?) ON CONFLICT DO NOTHING")) {
                p.setString(1, realm);
                p.executeUpdate();
            }
            short realmId = PgCharacterStore.realmId(c, realm);
            int n = 0;
            for (CharacterRow row : rows) {
                long account = PgCharacterStore.insertAccount(c, row.username(), Logins.usernameToHash(row.username()), row.password(),
                        row.groupId(), 0, "127.0.0.1");
                PgCharacterStore.insertCharacter(c, account, realmId, row, "127.0.0.1", true, keys);
                if (++n % 200 == 0) {
                    c.commit();
                }
            }
            c.commit();
        }
    }

    static CharacterRow withId(CharacterRow r, long id) {
        return new CharacterRow(id, r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(),
                r.presets());
    }
}
