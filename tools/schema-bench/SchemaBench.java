package fastrsc.backbone.store;

import fastrsc.server.login.Logins;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterRow.Appearance;
import fastrsc.server.persist.CharacterRow.Counts;
import fastrsc.server.persist.CharacterRow.Friend;
import fastrsc.server.persist.CharacterRow.Ignore;
import fastrsc.server.persist.CharacterRow.Settings;
import fastrsc.server.persist.CharacterRow.Slot;
import java.io.IOException;
import java.lang.management.ManagementFactory;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Array;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Properties;
import java.util.SplittableRandom;
import java.util.TreeMap;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicLong;

/**
 * The schema redesign's bench (docs/schema.md): the same characters and the same save stream against main's schema (V1
 * to V13, written by main's own {@link Writes} and session check, as {@link PgCharacterStore#commit} runs them) and
 * against the prototype (new.sql), on one scratch Postgres, with Postgres's own counters before and after.
 *
 * <pre>
 * seed   db old|arr|rows n bigBankEvery
 * stream db old|arr|rows n intervalSec seconds lanes intensity lazy
 * micro  db old|arr|rows
 * login  db old|arr|rows samples
 * </pre>
 */
public final class SchemaBench {

    static String host = System.getProperty("pg.host", "127.0.0.1");
    static int port = Integer.getInteger("pg.port", 43391);
    static Path pgData = Path.of(System.getProperty("pg.data", System.getProperty("user.home") + "/projects/openrsc/fastrsc-data/scratch/schema/pgdata"));
    static final int SKILLS = 18;
    static final int WORLD = 1;
    static final long INSTANCE = 1;
    static final long EPOCH = 1;

    public static void main(String[] a) throws Exception {
        String db = a[1];
        String schema = a[2];
        switch (a[0]) {
            case "seed" -> seed(db, schema, Integer.parseInt(a[3]), Integer.parseInt(a[4]));
            case "stream" -> stream(db, schema, Integer.parseInt(a[3]), Integer.parseInt(a[4]), Integer.parseInt(a[5]),
                    Integer.parseInt(a[6]), Double.parseDouble(a[7]), Boolean.parseBoolean(a[8]));
            case "micro" -> micro(db, schema);
            case "login" -> login(db, schema, Integer.parseInt(a[3]));
            case "logs" -> logs(db, schema, Integer.parseInt(a[3]), Integer.parseInt(a[4]), Integer.parseInt(a[5]), Double.parseDouble(a[6]),
                    a.length > 7 ? Boolean.parseBoolean(a[7]) : !schema.equals("old"));
            default -> throw new IllegalArgumentException(a[0]);
        }
    }

    static Connection connect(String db, boolean lazyDefault) throws SQLException {
        Properties p = new Properties();
        p.setProperty("user", "postgres");
        p.setProperty("prepareThreshold", "3");
        p.setProperty("preparedStatementCacheQueries", "512");
        p.setProperty("reWriteBatchedInserts", "true");
        p.setProperty("ApplicationName", "schemabench");
        if (lazyDefault) {
            p.setProperty("options", "-c synchronous_commit=off");
        }
        Connection c = DriverManager.getConnection("jdbc:postgresql://" + host + ":" + port + "/" + db, p);
        c.setAutoCommit(false);
        return c;
    }

    // ---- the characters ----

    static String name(long id) {
        return "c" + id;
    }

    static int xpFor(int level) {
        double points = 0;
        int out = 0;
        for (int l = 1; l < level; l++) {
            points += Math.floor(l + 300 * Math.pow(2, l / 7.0));
            out = (int) Math.floor(points / 4);
        }
        return out;
    }

    static final Map<String, Short> KEY_IDS = new ConcurrentHashMap<>();

    /** A cache key's id in cache_keys, which the store keeps in memory: seeded in the order of CACHE_KEYS, from 1. */
    static short keyId(String key) {
        return KEY_IDS.computeIfAbsent(key, k -> {
            for (int i = 0; i < CACHE_KEYS.length; i++) {
                if (CACHE_KEYS[i].equals(k)) {
                    return (short) (i + 1);
                }
            }
            throw new IllegalArgumentException(k);
        });
    }

    static final String[] CACHE_KEYS = {"tutorial", "bank_pin", "bankpin_optin", "last_spell_cast", "pair_token", "return_x",
            "return_y", "is_jailed", "invisible", "invulnerable", "dwarf_ring_tele", "kills_since_death", "elemental_attempts",
            "lady_of_lake", "cooks_assistant_npc", "imp_catcher_beads", "sheep_herder_used", "vampire_garlic", "shield_of_arrav",
            "witches_house_ball"};

    /** The character with that id, as seeded: the persist bench's shape (docs/persistence-bench.md, The accounts). */
    static CharacterRow gen(long id, boolean bigBank) {
        SplittableRandom r = new SplittableRandom(id * 0x9E3779B97F4A7C15L + 17);
        int[] level = new int[SKILLS];
        int[] max = new int[SKILLS];
        long[] xp = new long[SKILLS];
        for (int k = 0; k < SKILLS; k++) {
            max[k] = k == 3 ? 10 + r.nextInt(60) : 1 + r.nextInt(70);
            level[k] = max[k];
            xp[k] = xpFor(max[k]) + r.nextInt(400);
        }
        List<Slot> inv = new ArrayList<>();
        int n = 20 + r.nextInt(11);
        for (int i = 0; i < n; i++) {
            boolean stack = r.nextInt(4) == 0;
            inv.add(new Slot(i, 1 + r.nextInt(1200), stack ? 1 + r.nextInt(5000) : 1, false, i < 4));
        }
        List<Slot> bank = new ArrayList<>();
        int m = bigBank ? 1200 : 40 + r.nextInt(121);
        for (int i = 0; i < m; i++) {
            bank.add(new Slot(i, 1 + i * 3 + r.nextInt(3), 1 + r.nextInt(r.nextInt(4) == 0 ? 100_000 : 60), false, false));
        }
        Map<String, Object> cache = new TreeMap<>();
        for (int i = 0; i < CACHE_KEYS.length; i++) {
            String k = CACHE_KEYS[i];
            cache.put(k, switch (i % 4) {
                case 0 -> r.nextInt(100);
                case 1 -> 1_790_000_000_000L + r.nextInt(1_000_000_000);
                case 2 -> r.nextBoolean();
                default -> "v" + r.nextInt(100_000);
            });
        }
        Map<Integer, Integer> quests = new LinkedHashMap<>();
        int q = 6 + r.nextInt(13);
        while (quests.size() < q) {
            quests.put(r.nextInt(60), r.nextInt(3) == 0 ? -1 : 1 + r.nextInt(6));
        }
        Map<Integer, Integer> kills = new TreeMap<>();
        int kc = 3 + r.nextInt(10);
        while (kills.size() < kc) {
            kills.put(r.nextInt(800), 1 + r.nextInt(2000));
        }
        List<Friend> friends = new ArrayList<>();
        int f = r.nextInt(11);
        for (int i = 0; i < f; i++) {
            long other = 1 + r.nextInt(20_000);
            if (other != id && friends.stream().noneMatch(x -> x.hash() == Logins.usernameToHash(name(other)))) {
                friends.add(new Friend(Logins.usernameToHash(name(other)), name(other), ""));
            }
        }
        List<Ignore> ignores = new ArrayList<>();
        int g = r.nextInt(3);
        for (int i = 0; i < g; i++) {
            long h = Logins.usernameToHash("x" + (id * 7 + i));
            ignores.add(new Ignore(h, 0));
        }
        return new CharacterRow(id, name(id), "x", 10, 120 + r.nextInt(200), 500 + r.nextInt(300), 1_790_000_000L, 1_790_000_000L,
                "127.0.0.1", r.nextInt(150_000), 0, r.nextInt(60), level, max, xp, inv, List.of(), bank, cache, quests, kills,
                new Appearance(2, 8, 14, 0, 1, 2, true), new Counts(0, 0, r.nextInt(500)), Settings.DEFAULT, null, friends, ignores,
                null);
    }

    static CharacterRow with(CharacterRow r, int x, int y, int fatigue, int[] level, int[] max, long[] xp, List<Slot> inv,
            List<Slot> bank, Map<String, Object> cache, Map<Integer, Integer> quests, Map<Integer, Integer> kills, Counts counts,
            List<Friend> friends) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), x, y, r.createdAt(), r.lastLogin(), r.lastIp(),
                fatigue, r.combatStyle(), r.questPoints(), level, max, xp, inv, r.equipment(), bank, cache, quests, kills,
                r.appearance(), counts, r.settings(), r.ironMan(), friends, r.ignores(), r.presets());
    }

    static List<Slot> renumber(List<Slot> in) {
        List<Slot> out = new ArrayList<>(in.size());
        for (int i = 0; i < in.size(); i++) {
            Slot s = in.get(i);
            out.add(s.slot() == i ? s : new Slot(i, s.id(), s.amount(), s.noted(), s.wielded()));
        }
        return out;
    }

    static final int ORE = 150;
    static final int FOOD = 373;
    static final int COINS = 10;

    /**
     * What a character's play changes between two saves, the same on every schema: {@code (id, seq)} seeds it. An
     * archetype per character (by id): 35% walk and chat, 30% gather and bank, 20% fight and eat, 10% thieve, 5% quest
     * and trade; {@code intensity} scales every event's chance.
     */
    static CharacterRow play(CharacterRow r, long id, int seq, double intensity) {
        SplittableRandom g = new SplittableRandom((id * 1_000_003L + seq) * 0xBF58476D1CE4E5B9L);
        int arche = (int) (id % 20);
        int x = r.x();
        int y = r.y();
        if (g.nextDouble() < 0.95) {
            x += g.nextInt(21) - 10;
            y += g.nextInt(21) - 10;
        }
        int fatigue = r.fatigue();
        int[] level = r.level();
        int[] max = r.maxLevel();
        long[] xp = r.xp();
        List<Slot> inv = r.inventory();
        List<Slot> bank = r.bank();
        Map<String, Object> cache = r.cache();
        Map<Integer, Integer> quests = r.quests();
        Map<Integer, Integer> kills = r.kills();
        Counts counts = r.counts();
        List<Friend> friends = r.friends();
        boolean gatherer = arche >= 7 && arche <= 12;
        boolean fighter = arche >= 13 && arche <= 16;
        boolean thief = arche == 17 || arche == 18;
        boolean quester = arche == 19;
        // experience
        int skillsHit = gatherer ? 1 + g.nextInt(2) : fighter ? 3 + g.nextInt(2) : thief ? 1 : quester ? 1 : 0;
        if (skillsHit > 0 && g.nextDouble() < Math.min(1, 0.27 * intensity)) {
            xp = xp.clone();
            max = max.clone();
            level = level.clone();
            for (int k = 0; k < skillsHit; k++) {
                int s = fighter ? k : gatherer ? 10 + (int) (id % 4) + k : thief ? 17 : (int) (id % SKILLS);
                xp[s] += 20 + g.nextInt(400);
                if (g.nextInt(8) == 0) {
                    max[s]++;
                    level[s] = max[s];
                }
            }
            fatigue += 100 + g.nextInt(2000);
        }
        // the inventory
        if (gatherer && g.nextDouble() < Math.min(1, 0.5 * intensity)) {
            if (inv.size() >= 26 && g.nextBoolean()) {
                // a deposit of the gathered ore: every ore slot out of the inventory, onto its stack in the bank
                List<Slot> next = new ArrayList<>();
                int count = 0;
                for (Slot s : inv) {
                    if (s.id() == ORE) {
                        count++;
                    } else {
                        next.add(s);
                    }
                }
                inv = renumber(next);
                if (count > 0) {
                    bank = depositInto(bank, ORE, count);
                }
            } else {
                List<Slot> next = new ArrayList<>(inv);
                int k = 1 + g.nextInt(8);
                for (int i = 0; i < k && next.size() < 30; i++) {
                    next.add(new Slot(next.size(), ORE, 1, false, false));
                }
                inv = next;
            }
        }
        if (fighter && g.nextDouble() < Math.min(1, 0.45 * intensity)) {
            List<Slot> next = new ArrayList<>(inv);
            int eaten = 1 + g.nextInt(3);
            for (int i = 0; i < eaten; i++) {
                int at = -1;
                for (int j = 0; j < next.size(); j++) {
                    if (next.get(j).id() == FOOD) {
                        at = j;
                        break;
                    }
                }
                if (at < 0) {
                    at = Math.min(next.size() - 1, 4 + g.nextInt(Math.max(1, next.size() - 4)));
                }
                if (at >= 0) {
                    next.remove(at);
                }
            }
            int loot = g.nextInt(3);
            for (int i = 0; i < loot && next.size() < 30; i++) {
                next.add(new Slot(next.size(), 20 + g.nextInt(50), 1, false, false));
            }
            if (g.nextInt(6) == 0) {
                // a bank trip for food: the stack down, the food into the inventory
                int want = Math.max(0, 30 - next.size());
                if (want > 0) {
                    bank = withdrawFrom(bank, want);
                    for (int i = 0; i < want; i++) {
                        next.add(new Slot(next.size(), FOOD, 1, false, false));
                    }
                }
            }
            inv = renumber(next);
            level = level.clone();
            level[3] = Math.max(1, max[3] - g.nextInt(Math.max(1, max[3] / 2)));
            kills = new TreeMap<>(kills);
            int npc = (int) (id % 50) * 3;
            kills.merge(npc, 1 + g.nextInt(3), Integer::sum);
            counts = new Counts(counts.pkKills(), counts.pkDeaths(), counts.npcKills() + 1 + g.nextInt(3));
        }
        if (thief && g.nextDouble() < Math.min(1, 0.5 * intensity)) {
            List<Slot> next = new ArrayList<>(inv);
            int at = -1;
            for (int j = 0; j < next.size(); j++) {
                if (next.get(j).id() == COINS) {
                    at = j;
                }
            }
            if (at < 0 && next.size() < 30) {
                next.add(new Slot(next.size(), COINS, 10, false, false));
            } else if (at >= 0) {
                Slot s = next.get(at);
                next.set(at, new Slot(s.slot(), s.id(), s.amount() + 3 + g.nextInt(60), false, false));
            }
            inv = next;
        }
        if (quester && g.nextDouble() < Math.min(1, 0.3 * intensity)) {
            quests = new LinkedHashMap<>(quests);
            int qid = 60 + g.nextInt(10);
            quests.merge(qid, 1, Integer::sum);
            List<Slot> next = new ArrayList<>(inv);
            if (!next.isEmpty()) {
                next.remove(g.nextInt(next.size()));
            }
            next.add(new Slot(next.size(), 1 + g.nextInt(1200), 1, false, false));
            inv = renumber(next);
        }
        if (g.nextDouble() < Math.min(1, 0.5 * intensity)) {
            cache = new TreeMap<>(cache);
            String k = CACHE_KEYS[g.nextInt(CACHE_KEYS.length)];
            Object was = cache.get(k);
            cache.put(k, switch (was) {
                case Integer i -> i + 1;
                case Long l -> l + 1000;
                case Boolean b -> !b;
                default -> "v" + g.nextInt(100_000);
            });
        }
        if (g.nextDouble() < Math.min(1, 0.01 * intensity)) {
            friends = new ArrayList<>(friends);
            long other = 1 + g.nextInt(20_000);
            long h = Logins.usernameToHash(name(other));
            if (other != id && friends.stream().noneMatch(f -> f.hash() == h) && friends.size() < 100) {
                friends.add(new Friend(h, name(other), ""));
            }
        }
        return with(r, x, y, fatigue, level, max, xp, inv, bank, cache, quests, kills, counts, friends);
    }

    static List<Slot> depositInto(List<Slot> bank, int item, int count) {
        List<Slot> out = new ArrayList<>(bank);
        for (int i = 0; i < out.size(); i++) {
            Slot s = out.get(i);
            if (s.id() == item) {
                out.set(i, new Slot(i, item, s.amount() + count, false, false));
                return out;
            }
        }
        out.add(new Slot(out.size(), item, count, false, false));
        return out;
    }

    /** A withdrawal of food: its stack down, or the slot gone and every later slot moved up when it runs out. */
    static List<Slot> withdrawFrom(List<Slot> bank, int want) {
        List<Slot> out = new ArrayList<>(bank);
        for (int i = 0; i < out.size(); i++) {
            Slot s = out.get(i);
            if (s.id() == FOOD) {
                if (s.amount() > want) {
                    out.set(i, new Slot(i, FOOD, s.amount() - want, false, false));
                    return out;
                }
                out.remove(i);
                return renumber(out);
            }
        }
        out.add(new Slot(out.size(), FOOD, 500, false, false));
        return out;
    }

    // ---- seeding ----

    /** Has this backend's pending statistics flushed now, so a monitor's next read counts them. */
    static void flushStats(Connection c) throws SQLException {
        exec(c, "SELECT pg_stat_force_next_flush()");
        c.commit();
    }

    static void exec(Connection c, String sql) throws SQLException {
        try (Statement s = c.createStatement()) {
            s.execute(sql);
        }
    }

    static void seed(String db, String schema, int n, int bigBankEvery) throws Exception {
        try (Connection c = connect(db, false)) {
            if (schema.equals("old")) {
                exec(c, "INSERT INTO realms (name) VALUES ('authentic')");
                exec(c, "INSERT INTO worlds (number, name, realm, instance, up, heartbeat, booted_at) VALUES (1, 'W1', 'authentic', 1, true, now(), now())");
            } else {
                exec(c, "INSERT INTO realms (id, name) VALUES (1, 'authentic')");
                exec(c, "INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) VALUES (1, 1, 'W1', 1, true, now(), now())");
                for (String k : CACHE_KEYS) {
                    exec(c, "INSERT INTO cache_keys (name) VALUES ('" + k + "')");
                }
            }
            c.commit();
        }
        int threads = 8;
        CountDownLatch done = new CountDownLatch(threads);
        AtomicLong next = new AtomicLong(1);
        long t0 = System.nanoTime();
        for (int t = 0; t < threads; t++) {
            Thread.ofPlatform().start(() -> {
                try (Connection c = connect(db, true)) {
                    while (true) {
                        long from = next.getAndAdd(200);
                        if (from > n) {
                            break;
                        }
                        long to = Math.min(n, from + 199);
                        List<CharacterRow> rows = new ArrayList<>();
                        for (long id = from; id <= to; id++) {
                            rows.add(gen(id, bigBankEvery > 0 ? id % bigBankEvery == 0 : bigBankEvery < 0 && id > -bigBankEvery));
                        }
                        if (schema.equals("old")) {
                            seedOld(c, rows);
                        } else {
                            seedNew(c, rows, schema.equals("rows"));
                        }
                        c.commit();
                    }
                } catch (Exception e) {
                    e.printStackTrace();
                    System.exit(1);
                } finally {
                    done.countDown();
                }
            });
        }
        done.await();
        System.out.printf("seeded %d characters in %.1f s%n", n, (System.nanoTime() - t0) / 1e9);
        try (Connection c = connect(db, false)) {
            c.setAutoCommit(true);
            exec(c, "VACUUM (ANALYZE)");
            exec(c, "CHECKPOINT");
        }
    }

    static void seedOld(Connection c, List<CharacterRow> rows) throws SQLException {
        try (PreparedStatement i = c.prepareStatement("INSERT INTO identities (id, username, username_hash, password, created_at, creation_ip)"
                + " OVERRIDING SYSTEM VALUE VALUES (?, ?, ?, ?, ?, '127.0.0.1')");
                PreparedStatement s = c.prepareStatement("INSERT INTO sessions (identity_id, epoch, world, instance) VALUES (?, 1, 1, 1)");
                PreparedStatement ch = c.prepareStatement("INSERT INTO characters (id, identity_id, realm, group_id, x, y, created_at, creation_ip,"
                        + " last_login, last_ip, fatigue, combat_style, quest_points, npc_kills) OVERRIDING SYSTEM VALUE"
                        + " VALUES (?, ?, 'authentic', 10, ?, ?, ?, '127.0.0.1', ?, ?, ?, ?, ?, ?)")) {
            for (CharacterRow r : rows) {
                i.setLong(1, r.id());
                i.setString(2, r.username());
                i.setLong(3, Logins.usernameToHash(r.username()));
                i.setString(4, r.password());
                i.setLong(5, r.createdAt());
                i.addBatch();
                s.setLong(1, r.id());
                s.addBatch();
                ch.setLong(1, r.id());
                ch.setLong(2, r.id());
                ch.setInt(3, r.x());
                ch.setInt(4, r.y());
                ch.setLong(5, r.createdAt());
                ch.setLong(6, r.lastLogin());
                ch.setString(7, r.lastIp());
                ch.setInt(8, r.fatigue());
                ch.setInt(9, r.combatStyle());
                ch.setInt(10, r.questPoints());
                ch.setInt(11, r.counts().npcKills());
                ch.addBatch();
            }
            i.executeBatch();
            s.executeBatch();
            ch.executeBatch();
        }
        Writes w = new Writes(false);
        for (CharacterRow r : rows) {
            w.add(r.id(), blank(r), r);
        }
        w.flush(c);
    }

    /** {@code r}'s head with nothing else, its settings unlike any so the settings row is written. */
    static CharacterRow blank(CharacterRow r) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), new int[0], new int[0], new long[0], List.of(), List.of(), List.of(),
                new TreeMap<>(), new LinkedHashMap<>(), new TreeMap<>(), r.appearance(), r.counts(),
                new Settings(9, 9, 9, 9, false, false, false), null, List.of(), List.of(), null);
    }

    static void seedNew(Connection c, List<CharacterRow> rows, boolean bankRows) throws SQLException {
        try (PreparedStatement a = c.prepareStatement("INSERT INTO accounts (id, username, username_hash, password, created_ws, creation_ip)"
                + " OVERRIDING SYSTEM VALUE VALUES (?, ?, ?, ?, ?, '127.0.0.1')");
                PreparedStatement s = c.prepareStatement("INSERT INTO sessions (account_id, epoch, world, instance) VALUES (?, 1, 1, 1)");
                PreparedStatement ch = c.prepareStatement(INSERT_CHARACTER)) {
            for (CharacterRow r : rows) {
                a.setLong(1, r.id());
                a.setString(2, r.username());
                a.setLong(3, Logins.usernameToHash(r.username()));
                a.setString(4, r.password());
                a.setLong(5, r.createdAt());
                a.addBatch();
                s.setLong(1, r.id());
                s.addBatch();
                bindInsert(ch, r);
                ch.addBatch();
            }
            a.executeBatch();
            s.executeBatch();
            ch.executeBatch();
        }
        if (bankRows) {
            try (PreparedStatement b = c.prepareStatement("INSERT INTO bank_slots (character_id, slot, item, amount, noted) VALUES (?, ?, ?, ?, ?)")) {
                for (CharacterRow r : rows) {
                    for (Slot x : r.bank()) {
                        b.setLong(1, r.id());
                        b.setInt(2, x.slot());
                        b.setInt(3, x.id());
                        b.setInt(4, x.amount());
                        b.setBoolean(5, x.noted());
                        b.addBatch();
                    }
                }
                b.executeBatch();
            }
        } else {
            try (PreparedStatement b = c.prepareStatement("INSERT INTO character_banks (character_id, item, amount, noted) VALUES (?, ?, ?, ?)")) {
                for (CharacterRow r : rows) {
                    b.setLong(1, r.id());
                    b.setObject(2, ids(r.bank()));
                    b.setObject(3, amounts(r.bank()));
                    b.setObject(4, noted(r.bank()));
                    b.addBatch();
                }
                b.executeBatch();
            }
        }
        NewWrites w = new NewWrites(bankRows);
        for (CharacterRow r : rows) {
            w.socials(r.id(), List.of(), r.friends(), List.of(), r.ignores());
        }
        w.flushDependents(c);
    }

    static final String INSERT_CHARACTER = "INSERT INTO characters (id, account_id, realm, holder, created_ws, creation_ip, last_login_ws,"
            + " last_ip, hair_colour, top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private,"
            + " block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id, quest_stage,"
            + " kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted, inv_worn, skill_cur,"
            + " skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style, fatigue, x, y)"
            + " OVERRIDING SYSTEM VALUE VALUES (?, ?, 1, 1, ?, '127.0.0.1', ?, ?" + ", ?".repeat(40) + ")";

    static void bindInsert(PreparedStatement p, CharacterRow r) throws SQLException {
        int i = 1;
        p.setLong(i++, r.id());
        p.setLong(i++, r.id());
        p.setLong(i++, r.createdAt());
        p.setLong(i++, r.lastLogin());
        p.setString(i++, r.lastIp());
        Appearance ap = r.appearance();
        p.setInt(i++, ap.hairColour());
        p.setInt(i++, ap.topColour());
        p.setInt(i++, ap.trouserColour());
        p.setInt(i++, ap.skinColour());
        p.setInt(i++, ap.headSprite());
        p.setInt(i++, ap.bodySprite());
        p.setBoolean(i++, ap.male());
        Settings st = r.settings();
        p.setInt(i++, st.blockChat());
        p.setInt(i++, st.blockPrivate());
        p.setInt(i++, st.blockTrade());
        p.setInt(i++, st.blockDuel());
        p.setBoolean(i++, st.cameraAuto());
        p.setBoolean(i++, st.oneMouse());
        p.setBoolean(i++, st.soundOff());
        Cache cc = cache(r.cache());
        p.setObject(i++, cc.keys);
        p.setObject(i++, cc.types);
        p.setObject(i++, cc.values);
        p.setObject(i++, keys(r.quests()));
        p.setObject(i++, values(r.quests()));
        p.setObject(i++, keys(r.kills()));
        p.setObject(i++, values(r.kills()));
        p.setObject(i++, slots(r.equipment()));
        p.setObject(i++, ids(r.equipment()));
        p.setObject(i++, amounts(r.equipment()));
        p.setObject(i++, noted(r.equipment()));
        p.setObject(i++, ids(r.inventory()));
        p.setObject(i++, amounts(r.inventory()));
        p.setObject(i++, noted(r.inventory()));
        p.setObject(i++, worn(r.inventory()));
        p.setObject(i++, r.level());
        p.setObject(i++, r.maxLevel());
        p.setObject(i++, r.xp());
        p.setInt(i++, r.questPoints());
        p.setInt(i++, r.counts().pkKills());
        p.setInt(i++, r.counts().pkDeaths());
        p.setInt(i++, r.counts().npcKills());
        p.setInt(i++, r.combatStyle());
        p.setInt(i++, r.fatigue());
        p.setInt(i++, r.x());
        p.setInt(i++, r.y());
    }

    static int[] ids(List<Slot> s) {
        int[] out = new int[s.size()];
        for (int i = 0; i < out.length; i++) {
            out[i] = s.get(i).id();
        }
        return out;
    }

    static int[] slots(List<Slot> s) {
        int[] out = new int[s.size()];
        for (int i = 0; i < out.length; i++) {
            out[i] = s.get(i).slot();
        }
        return out;
    }

    static int[] amounts(List<Slot> s) {
        int[] out = new int[s.size()];
        for (int i = 0; i < out.length; i++) {
            out[i] = s.get(i).amount();
        }
        return out;
    }

    static boolean[] noted(List<Slot> s) {
        boolean[] out = new boolean[s.size()];
        for (int i = 0; i < out.length; i++) {
            out[i] = s.get(i).noted();
        }
        return out;
    }

    static boolean[] worn(List<Slot> s) {
        boolean[] out = new boolean[s.size()];
        for (int i = 0; i < out.length; i++) {
            out[i] = s.get(i).wielded();
        }
        return out;
    }

    static int[] keys(Map<Integer, Integer> m) {
        int[] out = new int[m.size()];
        int i = 0;
        for (int k : m.keySet()) {
            out[i++] = k;
        }
        return out;
    }

    static int[] values(Map<Integer, Integer> m) {
        int[] out = new int[m.size()];
        int i = 0;
        for (int v : m.values()) {
            out[i++] = v;
        }
        return out;
    }

    record Cache(short[] keys, short[] types, String[] values) {}

    static Cache cache(Map<String, Object> m) {
        short[] k = new short[m.size()];
        short[] t = new short[m.size()];
        String[] v = new String[m.size()];
        int i = 0;
        for (Map.Entry<String, Object> e : m.entrySet()) {
            k[i] = keyId(e.getKey());
            t[i] = (short) PgCharacterStore.cacheType(e.getValue());
            v[i] = String.valueOf(e.getValue());
            i++;
        }
        return new Cache(k, t, v);
    }

    // ---- the new schema's writes ----

    /**
     * A transaction's writes on the prototype: every character's row in one batch of one statement shape, which checks
     * the holder and takes the row's lock; then, for the characters it wrote, the bank, the friends and the ignores that
     * differ, one batch a kind.
     */
    static final class NewWrites {
        static final String UPDATE = "UPDATE characters SET holder = CASE WHEN ? THEN 0 ELSE holder END, last_login_ws = ?, last_ip = ?,"
                + " hair_colour = ?, top_colour = ?, trouser_colour = ?, skin_colour = ?, head_sprite = ?, body_sprite = ?, male = ?,"
                + " block_chat = ?, block_private = ?, block_trade = ?, block_duel = ?, camera_auto = ?, one_mouse = ?, sound_off = ?,"
                + " iron_mode = coalesce(?, iron_mode), iron_restriction = coalesce(?, iron_restriction),"
                + " iron_hc_death = coalesce(?, iron_hc_death),"
                + " cache_key = coalesce(?::int2[], cache_key), cache_type = coalesce(?::int2[], cache_type),"
                + " cache_value = coalesce(?::text[], cache_value),"
                + " quest_id = coalesce(?::int4[], quest_id), quest_stage = coalesce(?::int4[], quest_stage),"
                + " kill_npc = coalesce(?::int4[], kill_npc), kill_count = coalesce(?::int4[], kill_count),"
                + " eq_slot = coalesce(?::int4[], eq_slot), eq_item = coalesce(?::int4[], eq_item),"
                + " eq_amount = coalesce(?::int4[], eq_amount), eq_noted = coalesce(?::bool[], eq_noted),"
                + " inv_item = coalesce(?::int4[], inv_item), inv_amount = coalesce(?::int4[], inv_amount),"
                + " inv_noted = coalesce(?::bool[], inv_noted), inv_worn = coalesce(?::bool[], inv_worn),"
                + " skill_cur = coalesce(?::int4[], skill_cur), skill_max = coalesce(?::int4[], skill_max),"
                + " skill_xp = coalesce(?::int8[], skill_xp),"
                + " quest_points = ?, pk_kills = ?, pk_deaths = ?, npc_kills = ?, combat_style = ?, fatigue = ?, x = ?, y = ?,"
                + " saved_at = now() WHERE id = ? AND holder = ?";

        static final int PARAMS = (int) UPDATE.chars().filter(ch -> ch == '?').count();

        final boolean bankRows;
        final List<Object[]> heads = new ArrayList<>();
        final List<Long> ids = new ArrayList<>();
        final List<Object[]> banks = new ArrayList<>();
        final List<Object[]> slotsGone = new ArrayList<>();
        final List<Object[]> slotsPut = new ArrayList<>();
        final List<Object[]> friendsGone = new ArrayList<>();
        final List<Object[]> friendsPut = new ArrayList<>();
        final List<Object[]> ignoresGone = new ArrayList<>();
        final List<Object[]> ignoresPut = new ArrayList<>();
        /** Which character each dependent row is about, so a character whose holder check failed writes none of them. */
        final List<Long> bankOf = new ArrayList<>();
        final List<Long> goneOf = new ArrayList<>();
        final List<Long> putOf = new ArrayList<>();
        final List<Long> fgOf = new ArrayList<>();
        final List<Long> fpOf = new ArrayList<>();
        final List<Long> igOf = new ArrayList<>();
        final List<Long> ipOf = new ArrayList<>();

        NewWrites(boolean bankRows) {
            this.bankRows = bankRows;
        }

        void add(long epoch, boolean release, CharacterRow b, CharacterRow n) {
            Object[] p = new Object[PARAMS];
            int i = 0;
            p[i++] = release;
            p[i++] = n.lastLogin();
            p[i++] = n.lastIp();
            Appearance ap = n.appearance();
            p[i++] = ap.hairColour();
            p[i++] = ap.topColour();
            p[i++] = ap.trouserColour();
            p[i++] = ap.skinColour();
            p[i++] = ap.headSprite();
            p[i++] = ap.bodySprite();
            p[i++] = ap.male();
            Settings st = n.settings();
            p[i++] = st.blockChat();
            p[i++] = st.blockPrivate();
            p[i++] = st.blockTrade();
            p[i++] = st.blockDuel();
            p[i++] = st.cameraAuto();
            p[i++] = st.oneMouse();
            p[i++] = st.soundOff();
            p[i++] = n.ironMan() == null ? null : n.ironMan().mode();
            p[i++] = n.ironMan() == null ? null : n.ironMan().restriction();
            p[i++] = n.ironMan() == null ? null : n.ironMan().hcDeath();
            if (!sameCache(b.cache(), n.cache())) {
                Cache c = cache(n.cache());
                p[i++] = c.keys;
                p[i++] = c.types;
                p[i++] = c.values;
            } else {
                i += 3;
            }
            if (!b.quests().equals(n.quests()) || !sameOrder(b.quests(), n.quests())) {
                p[i++] = keys(n.quests());
                p[i++] = values(n.quests());
            } else {
                i += 2;
            }
            if (!b.kills().equals(n.kills())) {
                p[i++] = keys(n.kills());
                p[i++] = values(n.kills());
            } else {
                i += 2;
            }
            if (!b.equipment().equals(n.equipment())) {
                p[i++] = slots(n.equipment());
                p[i++] = ids(n.equipment());
                p[i++] = amounts(n.equipment());
                p[i++] = noted(n.equipment());
            } else {
                i += 4;
            }
            if (!b.inventory().equals(n.inventory())) {
                p[i++] = ids(n.inventory());
                p[i++] = amounts(n.inventory());
                p[i++] = noted(n.inventory());
                p[i++] = worn(n.inventory());
            } else {
                i += 4;
            }
            if (!Arrays.equals(b.level(), n.level()) || !Arrays.equals(b.maxLevel(), n.maxLevel()) || !Arrays.equals(b.xp(), n.xp())) {
                p[i++] = n.level();
                p[i++] = n.maxLevel();
                p[i++] = n.xp();
            } else {
                i += 3;
            }
            p[i++] = n.questPoints();
            p[i++] = n.counts().pkKills();
            p[i++] = n.counts().pkDeaths();
            p[i++] = n.counts().npcKills();
            p[i++] = n.combatStyle();
            p[i++] = n.fatigue();
            p[i++] = n.x();
            p[i++] = n.y();
            p[i++] = n.id();
            p[i++] = epoch;
            heads.add(p);
            ids.add(n.id());
            if (!b.bank().equals(n.bank())) {
                if (bankRows) {
                    Map<Integer, Slot> had = new HashMap<>();
                    for (Slot s : b.bank()) {
                        had.put(s.slot(), s);
                    }
                    for (Slot s : n.bank()) {
                        if (!s.equals(had.remove(s.slot()))) {
                            slotsPut.add(new Object[] {n.id(), s.slot(), s.id(), s.amount(), s.noted()});
                            putOf.add(n.id());
                        }
                    }
                    for (int slot : had.keySet()) {
                        slotsGone.add(new Object[] {n.id(), slot});
                        goneOf.add(n.id());
                    }
                } else {
                    banks.add(new Object[] {ids(n.bank()), amounts(n.bank()), noted(n.bank()), n.id()});
                    bankOf.add(n.id());
                }
            }
            socials(n.id(), b.friends(), n.friends(), b.ignores(), n.ignores());
        }

        /** Friends and ignores entry by entry, keyed by the other's hash (docs/account-changes.md §4.5). */
        void socials(long id, List<Friend> fb, List<Friend> fn, List<Ignore> ib, List<Ignore> in) {
            if (!fb.equals(fn)) {
                Map<Long, Integer> at = new HashMap<>();
                for (int k = 0; k < fb.size(); k++) {
                    at.put(fb.get(k).hash(), k);
                }
                for (int k = 0; k < fn.size(); k++) {
                    Friend f = fn.get(k);
                    Integer was = at.remove(f.hash());
                    if (was == null || was != k || !fb.get(was).equals(f)) {
                        friendsPut.add(new Object[] {id, f.hash(), k, f.name(), f.formerName() == null ? "" : f.formerName()});
                        fpOf.add(id);
                    }
                }
                for (long h : at.keySet()) {
                    friendsGone.add(new Object[] {id, h});
                    fgOf.add(id);
                }
            }
            if (!ib.equals(in)) {
                Map<Long, Integer> at = new HashMap<>();
                for (int k = 0; k < ib.size(); k++) {
                    at.put(ib.get(k).hash(), k);
                }
                for (int k = 0; k < in.size(); k++) {
                    Ignore g = in.get(k);
                    Integer was = at.remove(g.hash());
                    if (was == null || was != k || !ib.get(was).equals(g)) {
                        ignoresPut.add(new Object[] {id, g.hash(), k, g.formerHash()});
                        ipOf.add(id);
                    }
                }
                for (long h : at.keySet()) {
                    ignoresGone.add(new Object[] {id, h});
                    igOf.add(id);
                }
            }
        }

        /** The characters' rows; the ids whose holder check failed. */
        java.util.Set<Long> flushHeads(Connection c) throws SQLException {
            java.util.Set<Long> lost = new java.util.HashSet<>();
            if (heads.isEmpty()) {
                return lost;
            }
            try (PreparedStatement p = c.prepareStatement(UPDATE)) {
                for (Object[] row : heads) {
                    bind(p, row);
                    if (heads.size() == 1) {
                        if (p.executeUpdate() == 0) {
                            lost.add(ids.getFirst());
                        }
                        return lost;
                    }
                    p.addBatch();
                }
                int[] n = p.executeBatch();
                for (int k = 0; k < n.length; k++) {
                    if (n[k] == 0) {
                        lost.add(ids.get(k));
                    }
                }
            }
            return lost;
        }

        void flushDependents(Connection c) throws SQLException {
            flushDependents(c, java.util.Set.of());
        }

        void flushDependents(Connection c, java.util.Set<Long> lost) throws SQLException {
            run(c, "UPDATE character_banks SET item = ?, amount = ?, noted = ? WHERE character_id = ?", banks, bankOf, lost);
            run(c, "DELETE FROM bank_slots WHERE character_id = ? AND slot = ?", slotsGone, goneOf, lost);
            run(c, "INSERT INTO bank_slots (character_id, slot, item, amount, noted) VALUES (?, ?, ?, ?, ?) ON CONFLICT (character_id, slot)"
                    + " DO UPDATE SET item = EXCLUDED.item, amount = EXCLUDED.amount, noted = EXCLUDED.noted", slotsPut, putOf, lost);
            run(c, "DELETE FROM account_friends WHERE account_id = ? AND hash = ?", friendsGone, fgOf, lost);
            run(c, "INSERT INTO account_friends (account_id, hash, ord, name, former_name) VALUES (?, ?, ?, ?, ?) ON CONFLICT (account_id, hash)"
                    + " DO UPDATE SET ord = EXCLUDED.ord, name = EXCLUDED.name, former_name = EXCLUDED.former_name", friendsPut, fpOf, lost);
            run(c, "DELETE FROM account_ignores WHERE account_id = ? AND hash = ?", ignoresGone, igOf, lost);
            run(c, "INSERT INTO account_ignores (account_id, hash, ord, former_hash) VALUES (?, ?, ?, ?) ON CONFLICT (account_id, hash)"
                    + " DO UPDATE SET ord = EXCLUDED.ord, former_hash = EXCLUDED.former_hash", ignoresPut, ipOf, lost);
        }

        static void run(Connection c, String sql, List<Object[]> rows, List<Long> of, java.util.Set<Long> lost) throws SQLException {
            if (rows.isEmpty()) {
                return;
            }
            try (PreparedStatement p = c.prepareStatement(sql)) {
                int n = 0;
                for (int k = 0; k < rows.size(); k++) {
                    if (lost.contains(of.get(k))) {
                        continue;
                    }
                    bind(p, rows.get(k));
                    p.addBatch();
                    n++;
                }
                if (n > 0) {
                    p.executeBatch();
                }
            }
        }

        static void bind(PreparedStatement p, Object[] row) throws SQLException {
            for (int k = 0; k < row.length; k++) {
                if (row[k] == null) {
                    p.setNull(k + 1, java.sql.Types.OTHER);
                } else {
                    p.setObject(k + 1, row[k]);
                }
            }
        }
    }

    static boolean sameCache(Map<String, Object> a, Map<String, Object> b) {
        if (a.size() != b.size()) {
            return false;
        }
        for (Map.Entry<String, Object> e : b.entrySet()) {
            Object was = a.get(e.getKey());
            if (was == null || PgCharacterStore.cacheType(was) != PgCharacterStore.cacheType(e.getValue())
                    || !String.valueOf(was).equals(String.valueOf(e.getValue()))) {
                return false;
            }
        }
        return true;
    }

    static boolean sameOrder(Map<Integer, Integer> a, Map<Integer, Integer> b) {
        return new ArrayList<>(a.keySet()).equals(new ArrayList<>(b.keySet()));
    }

    // ---- the old schema's writes: main's own, as PgCharacterStore.commit runs them ----

    static final String CHECK = "WITH h AS (SELECT * FROM unnest(?::bigint[], ?::bigint[], ?::boolean[]) AS h (identity_id, epoch, release)),"
            + " kept AS (SELECT s.identity_id FROM sessions s JOIN h ON h.identity_id = s.identity_id AND h.epoch = s.epoch"
            + " WHERE s.world = ? AND s.instance = ? AND NOT h.release FOR SHARE OF s),"
            + " freed AS (UPDATE sessions s SET world = NULL, instance = NULL FROM h WHERE h.identity_id = s.identity_id"
            + " AND h.epoch = s.epoch AND s.world = ? AND s.instance = ? AND h.release RETURNING s.identity_id)"
            + " SELECT identity_id FROM kept UNION ALL SELECT identity_id FROM freed";

    record Save(long id, int seq, long due) {}

    record Done(long id, CharacterRow next) {}

    /** One transaction of saves on {@code c}: main's store on the old schema, the prototype's on the new. */
    static void transaction(Connection c, String schema, List<CharacterRow> before, List<CharacterRow> next, boolean lazy,
            boolean release) throws SQLException {
        if (schema.equals("old")) {
            if (lazy) {
                exec(c, "SET LOCAL synchronous_commit = off");
            }
            Long[] identities = new Long[next.size()];
            Long[] held = new Long[next.size()];
            Boolean[] rel = new Boolean[next.size()];
            for (int i = 0; i < next.size(); i++) {
                identities[i] = next.get(i).id();
                held[i] = EPOCH;
                rel[i] = release;
            }
            try (PreparedStatement p = c.prepareStatement(CHECK)) {
                p.setArray(1, c.createArrayOf("bigint", identities));
                p.setArray(2, c.createArrayOf("bigint", held));
                p.setArray(3, c.createArrayOf("boolean", rel));
                p.setInt(4, WORLD);
                p.setLong(5, INSTANCE);
                p.setInt(6, WORLD);
                p.setLong(7, INSTANCE);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        rs.getLong(1);
                    }
                }
            }
            Writes w = new Writes(true);
            for (int i = 0; i < next.size(); i++) {
                w.add(next.get(i).id(), before.get(i), next.get(i));
            }
            w.flush(c);
        } else {
            if (!lazy) {
                exec(c, "SET LOCAL synchronous_commit = on");
            }
            NewWrites w = new NewWrites(schema.equals("rows"));
            for (int i = 0; i < next.size(); i++) {
                w.add(EPOCH, release, before.get(i), next.get(i));
            }
            java.util.Set<Long> lost = w.flushHeads(c);
            w.flushDependents(c, lost);
            if (release) {
                try (PreparedStatement p = c.prepareStatement("UPDATE sessions SET world = NULL, instance = NULL"
                        + " WHERE account_id = ? AND epoch = ? AND world = ? AND instance = ?")) {
                    for (CharacterRow r : next) {
                        p.setLong(1, r.id());
                        p.setLong(2, EPOCH);
                        p.setInt(3, WORLD);
                        p.setLong(4, INSTANCE);
                        p.addBatch();
                    }
                    p.executeBatch();
                }
            }
        }
        c.commit();
    }

    // ---- the stream ----

    static void stream(String db, String schema, int n, int intervalSec, int seconds, int lanes, double intensity, boolean lazy)
            throws Exception {
        Map<Long, CharacterRow> image = new ConcurrentHashMap<>();
        for (long id = 1; id <= n; id++) {
            image.put(id, gen(id, false));
        }
        long[] seqOf = new long[n + 1];
        List<BlockingQueue<Save>> queues = new ArrayList<>();
        List<long[]> latencies = new ArrayList<>();
        List<long[]> txLatencies = new ArrayList<>();
        int[] counts = new int[lanes];
        int[] txCounts = new int[lanes];
        long[] allocated = new long[lanes];
        long[] cpu = new long[lanes];
        long expected = (long) n * seconds / intervalSec + n;
        CountDownLatch finished = new CountDownLatch(lanes);
        var threads = (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();
        Snapshot s0;
        try (Connection m = connect(db, false)) {
            m.setAutoCommit(true);
            exec(m, "CHECKPOINT");
            exec(m, "SELECT pg_stat_statements_reset()");
            s0 = Snapshot.take(m);
        }
        long start = System.nanoTime();
        long end = start + seconds * 1_000_000_000L;
        for (int l = 0; l < lanes; l++) {
            BlockingQueue<Save> q = new ArrayBlockingQueue<>(100_000);
            queues.add(q);
            long[] lat = new long[(int) (expected / lanes * 2 + 1000)];
            long[] tlat = new long[(int) (expected / lanes * 2 + 1000)];
            latencies.add(lat);
            txLatencies.add(tlat);
            int lane = l;
            Thread.ofPlatform().name("lane " + l).start(() -> {
                try (Connection c = connect(db, lazy && !schema.equals("old"))) {
                    List<Save> batch = new ArrayList<>();
                    while (true) {
                        Save first = q.poll(200, TimeUnit.MILLISECONDS);
                        if (first == null) {
                            if (System.nanoTime() > end + 2_000_000_000L) {
                                break;
                            }
                            continue;
                        }
                        batch.clear();
                        batch.add(first);
                        q.drainTo(batch, 255);
                        List<CharacterRow> before = new ArrayList<>(batch.size());
                        List<CharacterRow> next = new ArrayList<>(batch.size());
                        for (Save s : batch) {
                            CharacterRow b = image.get(s.id());
                            before.add(b);
                            next.add(play(b, s.id(), s.seq(), intensity));
                        }
                        long a0 = threads.getCurrentThreadAllocatedBytes();
                        long c0 = threads.getCurrentThreadCpuTime();
                        long t0 = System.nanoTime();
                        transaction(c, schema, before, next, lazy, false);
                        long t1 = System.nanoTime();
                        allocated[lane] += threads.getCurrentThreadAllocatedBytes() - a0;
                        cpu[lane] += threads.getCurrentThreadCpuTime() - c0;
                        for (int k = 0; k < batch.size(); k++) {
                            image.put(batch.get(k).id(), next.get(k));
                            if (counts[lane] < lat.length) {
                                lat[counts[lane]++] = t1 - batch.get(k).due();
                            }
                        }
                        if (txCounts[lane] < tlat.length) {
                            tlat[txCounts[lane]++] = t1 - t0;
                        }
                    }
                    flushStats(c);
                } catch (Exception e) {
                    e.printStackTrace();
                    System.exit(1);
                } finally {
                    finished.countDown();
                }
            });
        }
        // Each character saves every interval, its first at a phase of its own, so the interval's saves spread evenly.
        long periodNs = intervalSec * 1_000_000_000L;
        long submitted = 0;
        long gapNs = periodNs / n;
        outer:
        for (long round = 0; ; round++) {
            for (long id = 1; id <= n; id++) {
                long due = start + round * periodNs + (id - 1) * gapNs;
                if (due >= end) {
                    break outer;
                }
                long wait = due - System.nanoTime();
                if (wait > 200_000) {
                    Thread.sleep(wait / 1_000_000, (int) (wait % 1_000_000));
                }
                queues.get((int) (id % lanes)).put(new Save(id, (int) seqOf[(int) id]++, due));
                submitted++;
            }
        }
        finished.await();
        double secs = (System.nanoTime() - start) / 1e9;
        Snapshot s1;
        try (Connection m = connect(db, false)) {
            m.setAutoCommit(true);
            s1 = Snapshot.take(m);
            long saves = 0;
            long txs = 0;
            for (int l = 0; l < lanes; l++) {
                saves += counts[l];
                txs += txCounts[l];
            }
            System.out.printf("schema %s: %d characters, a save each %d s, %d s, %d lanes, intensity %.2f, lazy %s%n", schema, n, intervalSec,
                    seconds, lanes, intensity, lazy);
            System.out.printf("saves %d (%.1f/s, %d submitted), transactions %d (%.2f saves each)%n", saves, saves / secs, submitted, txs,
                    (double) saves / txs);
            System.out.printf("save latency p50 %.2f ms, p99 %.2f ms, max %.2f ms%n", pct(latencies, counts, 50), pct(latencies, counts, 99),
                    pct(latencies, counts, 100));
            System.out.printf("transaction p50 %.2f ms, p99 %.2f ms%n", pct(txLatencies, txCounts, 50), pct(txLatencies, txCounts, 99));
            long alloc = Arrays.stream(allocated).sum();
            long cpuNs = Arrays.stream(cpu).sum();
            System.out.printf("lane JVM per save: %.0f bytes allocated, %.1f us CPU (the write: diff, bind, driver, commit wait excluded)%n",
                    (double) alloc / saves, cpuNs / 1e3 / saves);
            s1.report(s0, saves, secs, m);
        }
    }

    static double pct(List<long[]> arrays, int[] counts, int p) {
        int total = 0;
        for (int c : counts) {
            total += c;
        }
        long[] all = new long[total];
        int at = 0;
        for (int i = 0; i < arrays.size(); i++) {
            System.arraycopy(arrays.get(i), 0, all, at, counts[i]);
            at += counts[i];
        }
        Arrays.sort(all);
        if (all.length == 0) {
            return 0;
        }
        int idx = Math.min(all.length - 1, (int) Math.ceil(p / 100.0 * all.length) - 1);
        return all[Math.max(0, idx)] / 1e6;
    }

    // ---- Postgres's counters ----

    static final class Snapshot {
        final Map<String, Long> v = new TreeMap<>();
        final Map<String, long[]> tables = new TreeMap<>();
        String lsn;
        long cpuTicks;

        static Snapshot take(Connection c) throws Exception {
            Snapshot s = new Snapshot();
            Thread.sleep(300);
            exec(c, "SELECT pg_stat_clear_snapshot()");
            try (Statement st = c.createStatement()) {
                try (ResultSet rs = st.executeQuery("SELECT wal_records, wal_fpi, wal_bytes, wal_buffers_full FROM pg_stat_wal")) {
                    rs.next();
                    s.v.put("wal_records", rs.getLong(1));
                    s.v.put("wal_fpi", rs.getLong(2));
                    s.v.put("wal_bytes", rs.getLong(3));
                    s.v.put("wal_buffers_full", rs.getLong(4));
                }
                try (ResultSet rs = st.executeQuery("SELECT object, coalesce(sum(writes), 0), coalesce(sum(write_bytes), 0), coalesce(sum(fsyncs), 0)"
                        + " FROM pg_stat_io GROUP BY object")) {
                    while (rs.next()) {
                        s.v.put("io." + rs.getString(1) + ".writes", rs.getLong(2));
                        s.v.put("io." + rs.getString(1) + ".write_bytes", rs.getLong(3));
                        s.v.put("io." + rs.getString(1) + ".fsyncs", rs.getLong(4));
                    }
                }
                try (ResultSet rs = st.executeQuery("SELECT xact_commit, tup_inserted, tup_updated, tup_deleted, blks_hit, blks_read"
                        + " FROM pg_stat_database WHERE datname = current_database()")) {
                    rs.next();
                    s.v.put("db.commits", rs.getLong(1));
                    s.v.put("db.inserted", rs.getLong(2));
                    s.v.put("db.updated", rs.getLong(3));
                    s.v.put("db.deleted", rs.getLong(4));
                    s.v.put("db.blks_hit", rs.getLong(5));
                    s.v.put("db.blks_read", rs.getLong(6));
                }
                try (ResultSet rs = st.executeQuery("SELECT num_timed + num_requested, buffers_written FROM pg_stat_checkpointer")) {
                    rs.next();
                    s.v.put("checkpoints", rs.getLong(1));
                    s.v.put("checkpoint_buffers", rs.getLong(2));
                }
                try (ResultSet rs = st.executeQuery("SELECT relname, n_tup_ins, n_tup_upd, n_tup_hot_upd, n_tup_del, n_dead_tup, autovacuum_count,"
                        + " coalesce(total_autovacuum_time, 0)::bigint, pg_total_relation_size(relid), n_tup_newpage_upd FROM pg_stat_user_tables")) {
                    while (rs.next()) {
                        s.tables.put(rs.getString(1), new long[] {rs.getLong(2), rs.getLong(3), rs.getLong(4), rs.getLong(5), rs.getLong(6),
                                rs.getLong(7), rs.getLong(8), rs.getLong(9), rs.getLong(10)});
                    }
                }
                try (ResultSet rs = st.executeQuery("SELECT pg_current_wal_insert_lsn()::text, pg_wal_lsn_diff(pg_current_wal_insert_lsn(), '0/0')::bigint")) {
                    rs.next();
                    s.lsn = rs.getString(1);
                    s.v.put("lsn", rs.getLong(2));
                }
            }
            s.cpuTicks = pgCpuTicks();
            return s;
        }

        void report(Snapshot b, long saves, double secs, Connection c) throws SQLException {
            Map<String, Long> d = new TreeMap<>();
            v.forEach((k, x) -> d.put(k, x - b.v.getOrDefault(k, 0L)));
            System.out.printf("WAL %d bytes (%.0f a save, %.2f MB/s), %d records, %d full-page images (%.2f a save), buffers full %d%n",
                    d.get("lsn"), (double) d.get("lsn") / saves, d.get("lsn") / secs / 1e6, d.get("wal_records"),
                    d.get("wal_fpi"), (double) d.get("wal_fpi") / saves, d.get("wal_buffers_full"));
            System.out.printf("pg_stat_io writes: relation %d bytes (%.2f MB/s), wal %d bytes (%.2f MB/s), wal fsyncs %d%n",
                    d.getOrDefault("io.relation.write_bytes", 0L), d.getOrDefault("io.relation.write_bytes", 0L) / secs / 1e6,
                    d.getOrDefault("io.wal.write_bytes", 0L), d.getOrDefault("io.wal.write_bytes", 0L) / secs / 1e6,
                    d.getOrDefault("io.wal.fsyncs", 0L));
            System.out.printf("checkpoints %d, buffers written by them %d; commits %d; tuples inserted %d, updated %d, deleted %d; hits %d, reads %d%n",
                    d.get("checkpoints"), d.get("checkpoint_buffers"), d.get("db.commits"), d.get("db.inserted"), d.get("db.updated"),
                    d.get("db.deleted"), d.get("db.blks_hit"), d.get("db.blks_read"));
            System.out.printf("Postgres CPU %.2f s (%.1f us a save, %.3f cores)%n", (cpuTicks - b.cpuTicks) / 100.0,
                    (cpuTicks - b.cpuTicks) * 10_000.0 / saves, (cpuTicks - b.cpuTicks) / 100.0 / secs);
            System.out.println("table\tins\tupd\thot\tdel\tnewpage\tdead now\tautovac\tavac ms\tsize MB\tdead/min");
            long dead = 0;
            for (Map.Entry<String, long[]> e : tables.entrySet()) {
                long[] x = e.getValue();
                long[] y = b.tables.getOrDefault(e.getKey(), new long[9]);
                long ins = x[0] - y[0];
                long upd = x[1] - y[1];
                long hot = x[2] - y[2];
                long del = x[3] - y[3];
                if (ins + upd + del == 0) {
                    continue;
                }
                dead += upd + del;
                System.out.printf("%s\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t%.1f\t%.0f%n", e.getKey(), ins, upd, hot, del, x[8] - y[8], x[4], x[5] - y[5],
                        x[6] - y[6], x[7] / 1e6, (upd + del) / secs * 60);
            }
            System.out.printf("dead tuples made: %d (%.0f a minute, %.2f a save)%n", dead, dead / secs * 60, (double) dead / saves);
            try (Statement st = c.createStatement()) {
                try (ResultSet rs = st.executeQuery("SELECT \"resource_manager/record_type\", count, record_size, fpi_size, combined_size"
                        + " FROM pg_get_wal_stats('" + b.lsn + "', '" + lsn + "', false) WHERE count > 0 ORDER BY combined_size DESC")) {
                    System.out.println("rmgr\trecords\trecord bytes\tfpi bytes\ttotal");
                    while (rs.next()) {
                        System.out.printf("%s\t%d\t%d\t%d\t%d%n", rs.getString(1), rs.getLong(2), rs.getLong(3), rs.getLong(4), rs.getLong(5));
                    }
                } catch (SQLException e) {
                    System.out.println("walinspect: " + e.getMessage());
                }
                try (ResultSet rs = st.executeQuery("SELECT calls, rows, round(total_exec_time::numeric, 1), wal_bytes, wal_fpi, shared_blks_dirtied,"
                        + " left(regexp_replace(query, '\\s+', ' ', 'g'), 90) FROM pg_stat_statements WHERE dbid = (SELECT oid FROM pg_database"
                        + " WHERE datname = current_database()) ORDER BY wal_bytes DESC LIMIT 14")) {
                    System.out.println("calls\trows\tms\twal\tfpi\tdirtied\tquery");
                    while (rs.next()) {
                        System.out.printf("%d\t%d\t%s\t%d\t%d\t%d\t%s%n", rs.getLong(1), rs.getLong(2), rs.getString(3), rs.getLong(4),
                                rs.getLong(5), rs.getLong(6), rs.getString(7));
                    }
                }
            }
        }
    }

    /** Every Postgres process's CPU, in clock ticks: the postmaster's own and its reaped children's, and each live child's. */
    static long pgCpuTicks() throws IOException {
        long pm = Long.parseLong(Files.readAllLines(pgData.resolve("postmaster.pid")).getFirst().trim());
        long total = 0;
        try (var dirs = Files.list(Path.of("/proc"))) {
            for (Path p : (Iterable<Path>) dirs::iterator) {
                String n = p.getFileName().toString();
                if (!n.chars().allMatch(Character::isDigit)) {
                    continue;
                }
                try {
                    String stat = Files.readString(p.resolve("stat"));
                    String[] f = stat.substring(stat.lastIndexOf(')') + 2).split(" ");
                    long pid = Long.parseLong(n);
                    long ppid = Long.parseLong(f[1]);
                    if (pid == pm) {
                        total += Long.parseLong(f[11]) + Long.parseLong(f[12]) + Long.parseLong(f[13]) + Long.parseLong(f[14]);
                    } else if (ppid == pm) {
                        total += Long.parseLong(f[11]) + Long.parseLong(f[12]);
                    }
                } catch (IOException | RuntimeException e) {
                    // a process gone while read
                }
            }
        }
        return total;
    }

    // ---- one save at a time ----

    record Kind(String name, java.util.function.UnaryOperator<CharacterRow> change, boolean big) {}

    static void micro(String db, String schema) throws Exception {
        List<Kind> kinds = List.of(
                new Kind("nothing changed (the stamp)", r -> r, false),
                new Kind("the tile only", r -> with(r, r.x() + 1, r.y(), r.fatigue(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.bank(),
                        r.cache(), r.quests(), r.kills(), r.counts(), r.friends()), false),
                new Kind("one inventory slot's amount", r -> with(r, r.x() + 1, r.y(), r.fatigue(), r.level(), r.maxLevel(), r.xp(),
                        setAmount(r.inventory(), 5), r.bank(), r.cache(), r.quests(), r.kills(), r.counts(), r.friends()), false),
                new Kind("an item eaten (slot 4 of the inventory removed)", r -> with(r, r.x() + 1, r.y(), r.fatigue(), r.level(),
                        r.maxLevel(), r.xp(), remove(r.inventory(), 4), r.bank(), r.cache(), r.quests(), r.kills(), r.counts(),
                        r.friends()), false),
                new Kind("one skill's experience", r -> with(r, r.x() + 1, r.y(), r.fatigue(), r.level(), r.maxLevel(), bump(r.xp(), 7),
                        r.inventory(), r.bank(), r.cache(), r.quests(), r.kills(), r.counts(), r.friends()), false),
                new Kind("a fight (four skills, hits, a kill count, an item eaten)", r -> with(r, r.x() + 1, r.y(), r.fatigue() + 500,
                        bump(r.level(), 3), r.maxLevel(), bump(bump(bump(bump(r.xp(), 0), 1), 2), 3), remove(r.inventory(), 6),
                        r.bank(), r.cache(), r.quests(), bumpKill(r.kills()), r.counts(), r.friends()), false),
                new Kind("one cache key", r -> with(r, r.x() + 1, r.y(), r.fatigue(), r.level(), r.maxLevel(), r.xp(), r.inventory(),
                        r.bank(), bumpCache(r.cache()), r.quests(), r.kills(), r.counts(), r.friends()), false),
                new Kind("one quest stage", r -> with(r, r.x() + 1, r.y(), r.fatigue(), r.level(), r.maxLevel(), r.xp(), r.inventory(),
                        r.bank(), r.cache(), bumpQuest(r.quests()), r.kills(), r.counts(), r.friends()), false),
                new Kind("a friend added", r -> with(r, r.x() + 1, r.y(), r.fatigue(), r.level(), r.maxLevel(), r.xp(), r.inventory(),
                        r.bank(), r.cache(), r.quests(), r.kills(), r.counts(), addFriend(r)), false),
                new Kind("one bank slot's amount, bank of 40-160", r -> with(r, r.x() + 1, r.y(), r.fatigue(), r.level(), r.maxLevel(), r.xp(),
                        r.inventory(), setAmount(r.bank(), 20), r.cache(), r.quests(), r.kills(), r.counts(), r.friends()), false),
                new Kind("a deposit (10 slots out, 10 stacks up), bank of 40-160", SchemaBench::deposit, false),
                new Kind("a withdrawal emptying bank slot 5, bank of 40-160", r -> with(r, r.x() + 1, r.y(), r.fatigue(), r.level(),
                        r.maxLevel(), r.xp(), r.inventory(), remove(r.bank(), 5), r.cache(), r.quests(), r.kills(), r.counts(),
                        r.friends()), false),
                new Kind("one bank slot's amount, bank of 1,200", r -> with(r, r.x() + 1, r.y(), r.fatigue(), r.level(), r.maxLevel(), r.xp(),
                        r.inventory(), setAmount(r.bank(), 20), r.cache(), r.quests(), r.kills(), r.counts(), r.friends()), true),
                new Kind("a deposit, bank of 1,200", SchemaBench::deposit, true),
                new Kind("a withdrawal emptying bank slot 5, bank of 1,200", r -> with(r, r.x() + 1, r.y(), r.fatigue(), r.level(),
                        r.maxLevel(), r.xp(), r.inventory(), remove(r.bank(), 5), r.cache(), r.quests(), r.kills(), r.counts(),
                        r.friends()), true));
        // On a copy of the stream's database: every 100th of characters 1-20,000 (banks of 40 to 160), each on pages of its
        // own, and characters 20,001-20,200 (banks of 1,200).
        Map<Long, CharacterRow> image = new HashMap<>();
        List<Long> small = new ArrayList<>();
        List<Long> big = new ArrayList<>();
        for (long id = 100; id <= 20_000; id += 100) {
            small.add(id);
            image.put(id, gen(id, false));
        }
        for (long id = 20_001; id <= 20_200; id++) {
            big.add(id);
            image.put(id, gen(id, true));
        }
        Map<String, String> pages = new LinkedHashMap<>();
        System.out.println("kind\tWAL after a checkpoint (bytes a save)\tFPIs a save\tWAL again, pages already dirty\tstatements a save\tdead tuples a save\tms a save (durable)");
        try (Connection c = connect(db, false); Connection m = connect(db, false)) {
            m.setAutoCommit(true);
            for (Kind k : kinds) {
                List<Long> who = k.big() ? big : small;
                long[] cold = null;
                long[] warm = null;
                for (int pass = 0; pass < 2; pass++) {
                    if (pass == 0) {
                        // autovacuum is off on these tables: their dead tuples go now, so no vacuum dirties a page between
                        // the checkpoint and the saves
                        exec(m, "VACUUM");
                        exec(m, "CHECKPOINT");
                    }
                    exec(m, "SELECT pg_stat_statements_reset()");
                    Snapshot s0 = Snapshot.take(m);
                    long t0 = System.nanoTime();
                    for (long id : who) {
                        CharacterRow b = image.get(id);
                        CharacterRow nx = k.change().apply(b);
                        transaction(c, schema, List.of(b), List.of(nx), false, false);
                        image.put(id, nx);
                    }
                    long ms = (System.nanoTime() - t0) / 1_000_000;
                    flushStats(c);
                    Snapshot s1 = Snapshot.take(m);
                    long statements;
                    try (Statement st = m.createStatement(); ResultSet rs = st.executeQuery("SELECT coalesce(sum(calls), 0) FROM pg_stat_statements"
                            + " WHERE dbid = (SELECT oid FROM pg_database WHERE datname = current_database()) AND query NOT LIKE '%pg_stat%'"
                            + " AND query NOT IN ('COMMIT', 'BEGIN') AND query NOT LIKE 'SET %'")) {
                        rs.next();
                        statements = rs.getLong(1);
                    }
                    long dead = 0;
                    for (Map.Entry<String, long[]> e : s1.tables.entrySet()) {
                        long[] y = s0.tables.getOrDefault(e.getKey(), new long[9]);
                        dead += e.getValue()[1] - y[1] + e.getValue()[3] - y[3];
                    }
                    long[] got = {s1.v.get("lsn") - s0.v.get("lsn"), s1.v.get("wal_fpi") - s0.v.get("wal_fpi"), statements, dead, ms};
                    if (pass == 0) {
                        cold = got;
                        try (Statement st = m.createStatement(); ResultSet rs = st.executeQuery("SELECT coalesce(c.relname, b.relfilenode::text)"
                                + " || CASE b.relforknumber WHEN 0 THEN '' WHEN 2 THEN '.vm' ELSE '.' || b.relforknumber END, count(DISTINCT"
                                + " b.relblocknumber), count(*) FILTER (WHERE b.block_fpi_length > 0) FROM pg_get_wal_block_info('" + s0.lsn
                                + "', '" + s1.lsn + "', false) b LEFT JOIN pg_class c ON c.relfilenode = b.relfilenode GROUP BY 1 ORDER BY 3 DESC")) {
                            StringBuilder sb = new StringBuilder("  pages (distinct / FPIs, 200 saves):");
                            while (rs.next()) {
                                sb.append(' ').append(rs.getString(1)).append(' ').append(rs.getLong(2)).append('/').append(rs.getLong(3));
                            }
                            pages.put(k.name(), sb.toString());
                        }
                    } else {
                        warm = got;
                    }
                }
                System.out.printf("%s\t%.0f\t%.2f\t%.0f\t%.2f\t%.2f\t%.2f%n", k.name(), cold[0] / 200.0, cold[1] / 200.0, warm[0] / 200.0,
                        cold[2] / 200.0, cold[3] / 200.0, (cold[4] + warm[4]) / 400.0);
                System.out.println(pages.get(k.name()));
            }
        }
    }

    static List<Slot> setAmount(List<Slot> in, int at) {
        List<Slot> out = new ArrayList<>(in);
        Slot s = out.get(Math.min(at, out.size() - 1));
        out.set(s.slot(), new Slot(s.slot(), s.id(), s.amount() + 1, s.noted(), s.wielded()));
        return out;
    }

    static List<Slot> remove(List<Slot> in, int at) {
        List<Slot> out = new ArrayList<>(in);
        out.remove(Math.min(at, out.size() - 1));
        out.add(new Slot(out.size(), 999, 1, false, false));
        return renumber(out);
    }

    static int[] bump(int[] a, int k) {
        int[] o = a.clone();
        o[k] += 37;
        return o;
    }

    static long[] bump(long[] a, int k) {
        long[] o = a.clone();
        o[k] += 37;
        return o;
    }

    static Map<Integer, Integer> bumpKill(Map<Integer, Integer> m) {
        Map<Integer, Integer> o = new TreeMap<>(m);
        o.merge(o.keySet().iterator().next(), 1, Integer::sum);
        return o;
    }

    static Map<String, Object> bumpCache(Map<String, Object> m) {
        Map<String, Object> o = new TreeMap<>(m);
        o.put("tutorial", ((Number) o.getOrDefault("tutorial", 0)).intValue() + 1);
        return o;
    }

    static Map<Integer, Integer> bumpQuest(Map<Integer, Integer> m) {
        Map<Integer, Integer> o = new LinkedHashMap<>(m);
        Integer k = o.keySet().iterator().next();
        o.put(k, o.get(k) + 1);
        return o;
    }

    static List<Friend> addFriend(CharacterRow r) {
        List<Friend> o = new ArrayList<>(r.friends());
        long other = 30_000 + r.id() * 3 + o.size();
        o.add(new Friend(Logins.usernameToHash(name(other)), name(other), ""));
        return o;
    }

    /** Ten inventory slots deposited onto ten bank stacks: the inventory's last ten out, the bank's first ten up. */
    static CharacterRow deposit(CharacterRow r) {
        List<Slot> inv = new ArrayList<>(r.inventory());
        List<Slot> bank = new ArrayList<>(r.bank());
        for (int k = 0; k < 10 && inv.size() > 4; k++) {
            inv.removeLast();
            Slot s = bank.get(k * 3);
            bank.set(s.slot(), new Slot(s.slot(), s.id(), s.amount() + 1, false, false));
        }
        for (int k = 0; k < 10; k++) {
            inv.add(new Slot(inv.size(), ORE, 1, false, false));
        }
        return with(r, r.x() + 1, r.y(), r.fatigue(), r.level(), r.maxLevel(), r.xp(), renumber(inv), bank, r.cache(), r.quests(),
                r.kills(), r.counts(), r.friends());
    }

    // ---- the game logs ----

    /**
     * {@code worlds} worlds' game log writers for {@code seconds}, each draining every {@code drainMs}: rows at main's
     * persist bench rates a world (chat 26 a second, private messages 1, generic lines 1.3, trades 0.6). On the old schema
     * as {@link PgCharacterStore#gameLogs} writes them, a durable transaction a drain into upstream's tables; on the new one
     * into the one partitioned game_log, a transaction a drain that does not wait for the flush.
     */
    static void logs(String db, String schema, int worlds, int seconds, int drainMs, double scale, boolean lazy) throws Exception {
        boolean old = schema.equals("old");
        double[] rate = {26 * scale, 1 * scale, 1.3 * scale, 0.6 * scale};
        Snapshot s0;
        try (Connection m = connect(db, false)) {
            m.setAutoCommit(true);
            exec(m, "CHECKPOINT");
            exec(m, "SELECT pg_stat_statements_reset()");
            s0 = Snapshot.take(m);
        }
        long start = System.nanoTime();
        long end = start + seconds * 1_000_000_000L;
        AtomicLong rows = new AtomicLong();
        AtomicLong txs = new AtomicLong();
        CountDownLatch done = new CountDownLatch(worlds);
        for (int w = 1; w <= worlds; w++) {
            int world = w;
            Thread.ofPlatform().start(() -> {
                SplittableRandom g = new SplittableRandom(world);
                double[] owed = new double[4];
                try (Connection c = connect(db, lazy)) {
                    long next = System.nanoTime();
                    while (System.nanoTime() < end) {
                        next += drainMs * 1_000_000L;
                        long wait = next - System.nanoTime();
                        if (wait > 0) {
                            Thread.sleep(wait / 1_000_000, (int) (wait % 1_000_000));
                        }
                        int[] n = new int[4];
                        int total = 0;
                        for (int k = 0; k < 4; k++) {
                            owed[k] += rate[k] * drainMs / 1000.0;
                            n[k] = (int) owed[k];
                            owed[k] -= n[k];
                            total += n[k];
                        }
                        if (total == 0) {
                            continue;
                        }
                        long at = 1_790_000_000L + (System.nanoTime() - start) / 1_000_000_000L;
                        if (old) {
                            oldLogs(c, world, at, n, g);
                        } else {
                            newLogs(c, world, at, n, g);
                        }
                        c.commit();
                        rows.addAndGet(total);
                        txs.incrementAndGet();
                    }
                    flushStats(c);
                } catch (Exception e) {
                    e.printStackTrace();
                    System.exit(1);
                } finally {
                    done.countDown();
                }
            });
        }
        done.await();
        double secs = (System.nanoTime() - start) / 1e9;
        try (Connection m = connect(db, false)) {
            m.setAutoCommit(true);
            Snapshot s1 = Snapshot.take(m);
            System.out.printf("logs %s: %d worlds, a drain each %d ms, lazy %s, %d s: %d rows (%.0f/s), %d transactions (%.1f/s)%n", schema,
                    worlds, drainMs, lazy, seconds, rows.get(), rows.get() / secs, txs.get(), txs.get() / secs);
            s1.report(s0, rows.get(), secs, m);
        }
    }

    static final String[] WORDS = {"hello", "anyone", "selling", "buying", "lobs", "noted", "gf", "wildy", "trade", "me", "nice", "lol",
            "where", "is", "the", "bank", "mining", "guild", "fally", "varrock"};

    static String line(SplittableRandom g) {
        StringBuilder b = new StringBuilder();
        int n = 2 + g.nextInt(7);
        for (int i = 0; i < n; i++) {
            if (i > 0) {
                b.append(' ');
            }
            b.append(WORDS[g.nextInt(WORDS.length)]);
        }
        return b.toString();
    }

    static void oldLogs(Connection c, int world, long at, int[] n, SplittableRandom g) throws SQLException {
        try (PreparedStatement chat = c.prepareStatement("INSERT INTO chat_logs (world, time, sender, message) VALUES (?, ?, ?, ?)");
                PreparedStatement pm = c.prepareStatement("INSERT INTO private_message_logs (world, time, sender, message, reciever) VALUES (?, ?, ?, ?, ?)");
                PreparedStatement gen = c.prepareStatement("INSERT INTO generic_logs (world, time, message) VALUES (?, ?, ?)");
                PreparedStatement tr = c.prepareStatement("INSERT INTO trade_logs (world, time, player1, player2, player1_items, player2_items,"
                        + " player1_ip, player2_ip) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")) {
            for (int i = 0; i < n[0]; i++) {
                chat.setInt(1, world);
                chat.setLong(2, at);
                chat.setString(3, name(1 + g.nextInt(20_000)));
                chat.setString(4, line(g));
                chat.addBatch();
            }
            for (int i = 0; i < n[1]; i++) {
                pm.setInt(1, world);
                pm.setLong(2, at);
                pm.setString(3, name(1 + g.nextInt(20_000)));
                pm.setString(4, line(g));
                pm.setString(5, name(1 + g.nextInt(20_000)));
                pm.addBatch();
            }
            for (int i = 0; i < n[2]; i++) {
                gen.setInt(1, world);
                gen.setLong(2, at);
                gen.setString(3, name(1 + g.nextInt(20_000)) + " picked up 1 x Bones at 120, 650");
                gen.addBatch();
            }
            for (int i = 0; i < n[3]; i++) {
                tr.setInt(1, world);
                tr.setLong(2, at);
                tr.setString(3, name(1 + g.nextInt(20_000)));
                tr.setString(4, name(1 + g.nextInt(20_000)));
                tr.setString(5, "373:5,10:1000");
                tr.setString(6, "150:20");
                tr.setString(7, "10.0.0." + g.nextInt(250));
                tr.setString(8, "10.0.0." + g.nextInt(250));
                tr.addBatch();
            }
            if (n[0] > 0) {
                chat.executeBatch();
            }
            if (n[1] > 0) {
                pm.executeBatch();
            }
            if (n[2] > 0) {
                gen.executeBatch();
            }
            if (n[3] > 0) {
                tr.executeBatch();
            }
        }
    }

    static void newLogs(Connection c, int world, long at, int[] n, SplittableRandom g) throws SQLException {
        int total = n[0] + n[1] + n[2] + n[3];
        long[] ats = new long[total];
        short[] worlds = new short[total];
        String[] kinds = new String[total];
        Long[] actors = new Long[total];
        Long[] targets = new Long[total];
        String[] messages = new String[total];
        String[] details = new String[total];
        int i = 0;
        for (int k = 0; k < 4; k++) {
            for (int j = 0; j < n[k]; j++, i++) {
                ats[i] = at;
                worlds[i] = (short) world;
                actors[i] = (long) (1 + g.nextInt(20_000));
                switch (k) {
                    case 0 -> {
                        kinds[i] = "chat";
                        messages[i] = line(g);
                    }
                    case 1 -> {
                        kinds[i] = "private";
                        messages[i] = line(g);
                        targets[i] = (long) (1 + g.nextInt(20_000));
                    }
                    case 2 -> {
                        kinds[i] = "generic";
                        messages[i] = "picked up 1 x Bones at 120, 650";
                    }
                    default -> {
                        kinds[i] = "trade";
                        targets[i] = (long) (1 + g.nextInt(20_000));
                        details[i] = "{\"gave\": [[373, 5], [10, 1000]], \"got\": [[150, 20]], \"ips\": [\"10.0.0." + g.nextInt(250)
                                + "\", \"10.0.0." + g.nextInt(250) + "\"]}";
                    }
                }
            }
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO game_log (at_ws, world, kind, actor, target, message, detail)"
                + " SELECT * FROM unnest(?::int8[], ?::int2[], ?::log_kind[], ?::int8[], ?::int8[], ?::text[], ?::jsonb[])")) {
            p.setObject(1, ats);
            p.setObject(2, worlds);
            p.setArray(3, c.createArrayOf("text", kinds));
            p.setArray(4, c.createArrayOf("int8", actors));
            p.setArray(5, c.createArrayOf("int8", targets));
            p.setObject(6, messages);
            p.setArray(7, c.createArrayOf("text", details));
            p.executeUpdate();
        }
    }

    // ---- the login's read ----

    static final String NEW_READ = "SELECT a.id, a.username, a.password, a.password_salt, a.rank, a.version, a.banned_until_ms,"
            + " a.muted_until_ms, a.global_muted_until_ms, a.shadow_muted_until_ms, a.former_name, s.epoch, s.world IS NULL,"
            + " c.id, c.last_login_ws, c.last_ip, c.x, c.y, c.fatigue, c.combat_style, c.quest_points, c.skill_cur, c.skill_max, c.skill_xp,"
            + " c.inv_item, c.inv_amount, c.inv_noted, c.inv_worn, c.eq_slot, c.eq_item, c.eq_amount, c.eq_noted, c.cache_key,"
            + " c.cache_type, c.cache_value, c.quest_id, c.quest_stage, c.kill_npc, c.kill_count, c.hair_colour, c.top_colour,"
            + " c.trouser_colour, c.skin_colour, c.head_sprite, c.body_sprite, c.male, c.block_chat, c.block_private, c.block_trade,"
            + " c.block_duel, c.camera_auto, c.one_mouse, c.sound_off, c.iron_mode, c.iron_restriction, c.iron_hc_death, c.pk_kills,"
            + " c.pk_deaths, c.npc_kills, c.created_ws, b.item, b.amount, b.noted,"
            + " (SELECT array_agg(f.hash ORDER BY f.ord) FROM account_friends f WHERE f.account_id = a.id),"
            + " (SELECT array_agg(f.name ORDER BY f.ord) FROM account_friends f WHERE f.account_id = a.id),"
            + " (SELECT array_agg(f.former_name ORDER BY f.ord) FROM account_friends f WHERE f.account_id = a.id),"
            + " (SELECT array_agg(g.hash ORDER BY g.ord) FROM account_ignores g WHERE g.account_id = a.id),"
            + " (SELECT array_agg(g.former_hash ORDER BY g.ord) FROM account_ignores g WHERE g.account_id = a.id)"
            + " FROM accounts a LEFT JOIN sessions s ON s.account_id = a.id"
            + " LEFT JOIN characters c ON c.account_id = a.id AND c.realm = ? LEFT JOIN character_banks b ON b.character_id = c.id"
            + " WHERE lower(a.username) = lower(?)";

    static void login(String db, String schema, int samples) throws Exception {
        var threads = (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();
        int n;
        try (Connection c = connect(db, false)) {
            try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery("SELECT count(*) FROM characters")) {
                rs.next();
                n = rs.getInt(1);
            }
            c.commit();
            c.setAutoCommit(true);
            SplittableRandom r = new SplittableRandom(5);
            long[] t = new long[samples];
            long alloc = 0;
            long cpu = 0;
            for (int warm = 0; warm < 2; warm++) {
                for (int i = 0; i < samples; i++) {
                    long id = 1 + r.nextInt(n);
                    long a0 = threads.getCurrentThreadAllocatedBytes();
                    long c0 = threads.getCurrentThreadCpuTime();
                    long t0 = System.nanoTime();
                    Object got = schema.equals("old") ? PgCharacterStore.readCharacter(c, "authentic", name(id)) : readNew(c, name(id));
                    t[i] = System.nanoTime() - t0;
                    if (warm == 1) {
                        alloc += threads.getCurrentThreadAllocatedBytes() - a0;
                        cpu += threads.getCurrentThreadCpuTime() - c0;
                    }
                    Objects.requireNonNull(got);
                }
            }
            Arrays.sort(t);
            System.out.printf("schema %s: login read of %d random characters of %d: p50 %.3f ms, p99 %.3f ms; JVM %.0f bytes allocated, %.1f us CPU a read%n",
                    schema, samples, n, t[samples / 2] / 1e6, t[samples * 99 / 100] / 1e6, (double) alloc / samples, cpu / 1e3 / samples);
            for (long id : new long[] {7, 10_000}) {
                String sql = schema.equals("old") ? oldReadSql() : NEW_READ;
                try (PreparedStatement p = c.prepareStatement("EXPLAIN (ANALYZE, BUFFERS, SUMMARY ON) " + sql)) {
                    if (schema.equals("old")) {
                        p.setString(1, "authentic");
                        p.setString(2, "authentic");
                        p.setString(3, name(id));
                    } else {
                        p.setInt(1, 1);
                        p.setString(2, name(id));
                    }
                    try (ResultSet rs = p.executeQuery()) {
                        List<String> plan = new ArrayList<>();
                        while (rs.next()) {
                            plan.add(rs.getString(1));
                        }
                        System.out.println("character " + id + ": " + plan.getFirst().trim());
                        for (String l : plan) {
                            if (l.contains("Buffers") && plan.indexOf(l) < 3 || l.contains("Execution Time") || l.contains("Planning Time")) {
                                System.out.println("  " + l.trim());
                            }
                        }
                    }
                }
            }
        }
    }

    static String oldReadSql() throws Exception {
        var f = PgCharacterStore.class.getDeclaredField("READ");
        f.setAccessible(true);
        return (String) f.get(null);
    }

    static Object readNew(Connection c, String username) throws SQLException {
        try (PreparedStatement p = c.prepareStatement(NEW_READ)) {
            p.setInt(1, 1);
            p.setString(2, username);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return null;
                }
                List<Object> out = new ArrayList<>();
                int cols = rs.getMetaData().getColumnCount();
                for (int i = 1; i <= cols; i++) {
                    Object o = rs.getObject(i);
                    if (o instanceof Array arr) {
                        out.add(arr.getArray());
                        arr.free();
                    } else {
                        out.add(o);
                    }
                }
                return out;
            }
        }
    }
}
