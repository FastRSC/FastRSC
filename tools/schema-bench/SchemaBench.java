package fastrsc.backbone.store;

import fastrsc.backbone.Database;
import fastrsc.backbone.Partitions;
import fastrsc.server.login.Logins;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterRow.Appearance;
import fastrsc.server.persist.CharacterRow.Counts;
import fastrsc.server.persist.CharacterRow.Friend;
import fastrsc.server.persist.CharacterRow.Ignore;
import fastrsc.server.persist.CharacterRow.Settings;
import fastrsc.server.persist.CharacterRow.Slot;
import fastrsc.server.persist.GameLogRow;
import java.io.IOException;
import java.lang.management.ManagementFactory;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.OptionalInt;
import java.util.Properties;
import java.util.Set;
import java.util.SplittableRandom;
import java.util.TreeMap;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicLong;

/**
 * The schema's bench (docs/schema.md §6): the schema the deployment's migrations make, seeded with the persistence
 * bench's characters by the store's own inserts, then a stream of saves, one save at a time, the login's read and the
 * game logs, each written and read by the store's own code as {@link PgCharacterStore} runs it, on one scratch Postgres,
 * with Postgres's own counters before and after.
 *
 * <pre>
 * seed   db n big
 * stream db n intervalSec seconds lanes intensity lazy
 * micro  db
 * login  db samples
 * logs   db worlds seconds drainMs scale prefill
 * </pre>
 */
public final class SchemaBench {

    static String host = System.getProperty("pg.host", "127.0.0.1");
    static int port = Integer.getInteger("pg.port", 43391);
    /** The cluster's data directory: -Dpg.data (run.sh passes it), read when the bench first needs it. */
    static Path pgData() {
        String d = System.getProperty("pg.data");
        if (d == null) {
            throw new IllegalArgumentException("give -Dpg.data=<the cluster's data directory> (run.sh does)");
        }
        return Path.of(d);
    }
    static final int SKILLS = 18;
    static final String REALM = "radium";
    static final int WORLD = 1;
    static final long INSTANCE = 1;
    /** The session epoch every seeded character is held at by {@link #WORLD}, and its holder. */
    static final long EPOCH = 1;
    /** The characters with banks of 1,200 a seed makes after the others, the last ids. */
    static final int BIG = 200;
    /** The wall second the game logs start at. */
    static final long WALL = 1_790_000_000L;

    public static void main(String[] a) throws Exception {
        String db = a[1];
        switch (a[0]) {
            case "seed" -> seed(db, Integer.parseInt(a[2]), Integer.parseInt(a[3]));
            case "stream" -> stream(db, Integer.parseInt(a[2]), Integer.parseInt(a[3]), Integer.parseInt(a[4]), Integer.parseInt(a[5]),
                    Double.parseDouble(a[6]), Boolean.parseBoolean(a[7]));
            case "micro" -> micro(db);
            case "login" -> login(db, Integer.parseInt(a[2]));
            case "logs" -> logs(db, Integer.parseInt(a[2]), Integer.parseInt(a[3]), Integer.parseInt(a[4]), Double.parseDouble(a[5]),
                    Boolean.parseBoolean(a[6]));
            default -> throw new IllegalArgumentException(a[0]);
        }
    }

    static String url(String db) {
        return "jdbc:postgresql://" + host + ":" + port + "/" + db;
    }

    /**
     * A connection with the store's driver settings ({@code Database}'s), auto-commit off; {@code lazy}, its transactions
     * commit without waiting for the flush unless they say otherwise, as a save lane's and the game logs' do.
     */
    static Connection connect(String db, boolean lazy) throws SQLException {
        Properties p = new Properties();
        p.setProperty("user", "postgres");
        p.setProperty("prepareThreshold", "3");
        p.setProperty("preparedStatementCacheQueries", "512");
        p.setProperty("reWriteBatchedInserts", "true");
        p.setProperty("ApplicationName", "schemabench");
        if (lazy) {
            p.setProperty("options", "-c synchronous_commit=off");
        }
        Connection c = DriverManager.getConnection(url(db), p);
        c.setAutoCommit(false);
        return c;
    }

    /** The store's pool on {@code db}, migrating nothing: for {@link CacheKeys} and {@link Partitions}. */
    static Database pool(String db) {
        return Database.reader(Database.Config.of(url(db), "postgres", null, "schemabench").withPool(2));
    }

    /** The cache key dictionary with every key the characters name known, as a world's is once it has saved them. */
    static CacheKeys keys(Database pool) {
        CacheKeys keys = new CacheKeys(pool);
        keys.add(List.of(CACHE_KEYS));
        return keys;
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
     * What a character's play changes between two saves, the same in every run: {@code (id, seq)} seeds it. An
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

    /**
     * The realm, its world, and {@code n} characters with banks of 40 to 160 then {@code big} with banks of 1,200, each
     * an account of a user of its own, made by the store's inserts ({@link PgCharacterStore#insertAccount},
     * {@link CharacterRows#insert}, the socials by {@link CharacterRows.Batch}); then every session held by the world at
     * {@link #EPOCH}, each character's holder that epoch. One connection, in order, so a character's id, its account's
     * and its user's are its number.
     */
    static void seed(String db, int n, int big) throws Exception {
        long t0 = System.nanoTime();
        try (Database pool = pool(db); Connection c = connect(db, true)) {
            CacheKeys keys = keys(pool);
            exec(c, "INSERT INTO realms (name) VALUES ('" + REALM + "')");
            exec(c, "INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT " + WORLD + ", id, 'W1', "
                    + INSTANCE + ", true, now(), now() FROM realms WHERE name = '" + REALM + "'");
            c.commit();
            short realm = PgCharacterStore.realmId(c, REALM);
            CharacterRows.Batch socials = new CharacterRows.Batch(keys);
            for (long id = 1; id <= n + big; id++) {
                CharacterRow r = gen(id, id > n);
                long account = PgCharacterStore.insertAccount(c, r.username(), Logins.usernameToHash(r.username()), r.password(),
                        r.groupId(), r.createdAt(), r.lastIp());
                long character = CharacterRows.insert(c, account, realm, r, EPOCH, keys);
                if (account != id || character != id) {
                    throw new IllegalStateException("character " + id + " made as account " + account + ", character " + character);
                }
                socials.socials(id, account, List.of(), r.friends(), List.of(), r.ignores());
                if (id % 200 == 0 || id == n + big) {
                    socials.flushDependents(c, Set.of());
                    socials = new CharacterRows.Batch(keys);
                    c.commit();
                }
            }
            exec(c, "UPDATE game_sessions SET epoch = " + EPOCH + ", world = " + WORLD + ", instance = " + INSTANCE + ", claimed_at = now()");
            c.commit();
        }
        System.out.printf("seeded %d characters in %.1f s%n", n + big, (System.nanoTime() - t0) / 1e9);
        try (Connection c = connect(db, false)) {
            c.setAutoCommit(true);
            exec(c, "VACUUM (ANALYZE)");
            exec(c, "CHECKPOINT");
        }
    }

    // ---- a save ----

    /**
     * One transaction of saves of characters held at {@link #EPOCH}, as {@code PgCharacterStore.commit} runs a lane's
     * pass of them with no hand-over and no final save: the keys they name added, the wait for the flush asked unless
     * they are autosaves alone ({@code lazy}), the characters' rows in one batch, their dependent rows, the commit. Each
     * character's account is its id ({@link #seed}); {@code seq} holds each one's save sequence, moved on by the commit.
     */
    static void transaction(Connection c, CacheKeys keys, List<CharacterRow> before, List<CharacterRow> next, long[] seq, boolean lazy)
            throws SQLException {
        Set<String> named = new HashSet<>();
        for (CharacterRow r : next) {
            named.addAll(CharacterRows.Batch.keysOf(r));
        }
        keys.add(named);
        if (!lazy) {
            exec(c, "SET LOCAL synchronous_commit = on");
        }
        CharacterRows.Batch rows = new CharacterRows.Batch(keys);
        for (int i = 0; i < next.size(); i++) {
            long id = next.get(i).id();
            rows.add(id, EPOCH, seq[(int) id], false, before.get(i), next.get(i));
        }
        Set<Long> missed = rows.flushCharacters(c);
        if (!missed.isEmpty()) {
            // The bench is the only writer, so a save the batch did not write is the bench's bug.
            throw new IllegalStateException("saves not written, their holder or save sequence moved: " + missed);
        }
        rows.flushDependents(c, Set.of());
        c.commit();
        for (CharacterRow r : next) {
            seq[(int) r.id()]++;
        }
    }

    // ---- the stream ----

    record Save(long id, int seq, long due) {}

    static void stream(String db, int n, int intervalSec, int seconds, int lanes, double intensity, boolean lazy) throws Exception {
        Map<Long, CharacterRow> image = new ConcurrentHashMap<>();
        for (long id = 1; id <= n; id++) {
            image.put(id, gen(id, false));
        }
        long[] saveSeq = new long[n + 1];
        long[] played = new long[n + 1];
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
        Database pool = pool(db);
        CacheKeys keys = keys(pool);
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
                try (Connection c = connect(db, true)) {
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
                        transaction(c, keys, before, next, saveSeq, lazy);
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
                queues.get((int) (id % lanes)).put(new Save(id, (int) played[(int) id]++, due));
                submitted++;
            }
        }
        finished.await();
        pool.close();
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
            System.out.printf("stream: %d characters, a save each %d s, %d s, %d lanes, intensity %.2f, lazy %s%n", n, intervalSec, seconds,
                    lanes, intensity, lazy);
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
        long pm = Long.parseLong(Files.readAllLines(pgData().resolve("postmaster.pid")).getFirst().trim());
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

    static void micro(String db) throws Exception {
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
        int total;
        try (Connection c = connect(db, false); Statement st = c.createStatement(); ResultSet rs = st.executeQuery("SELECT count(*) FROM characters")) {
            rs.next();
            total = rs.getInt(1);
        }
        // On a copy of the stream's database: 200 characters spread evenly over those with banks of 40 to 160, each on
        // pages of its own, and the 200 with banks of 1,200.
        int n = total - BIG;
        Map<Long, CharacterRow> image = new HashMap<>();
        List<Long> small = new ArrayList<>();
        List<Long> big = new ArrayList<>();
        long step = Math.max(1, n / 200);
        for (long id = step; id <= n; id += step) {
            small.add(id);
            image.put(id, gen(id, false));
        }
        for (long id = n + 1; id <= total; id++) {
            big.add(id);
            image.put(id, gen(id, true));
        }
        long[] seq = new long[total + 1];
        Map<String, String> pages = new LinkedHashMap<>();
        System.out.println("kind\tWAL after a checkpoint (bytes a save)\tFPIs a save\tWAL again, pages already dirty\tstatements a save\tdead tuples a save\tms a save (durable)");
        try (Database pool = pool(db); Connection c = connect(db, true); Connection m = connect(db, false)) {
            CacheKeys keys = keys(pool);
            m.setAutoCommit(true);
            for (Kind k : kinds) {
                List<Long> who = k.big() ? big : small;
                double saves = who.size();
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
                        transaction(c, keys, List.of(b), List.of(nx), seq, false);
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
                            StringBuilder sb = new StringBuilder("  pages (distinct / FPIs, " + who.size() + " saves):");
                            while (rs.next()) {
                                sb.append(' ').append(rs.getString(1)).append(' ').append(rs.getLong(2)).append('/').append(rs.getLong(3));
                            }
                            pages.put(k.name(), sb.toString());
                        }
                    } else {
                        warm = got;
                    }
                }
                System.out.printf("%s\t%.0f\t%.2f\t%.0f\t%.2f\t%.2f\t%.2f%n", k.name(), cold[0] / saves, cold[1] / saves, warm[0] / saves,
                        cold[2] / saves, cold[3] / saves, (cold[4] + warm[4]) / (2 * saves));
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
     * persist bench rates a world (chat 26 a second, private messages 1, generic lines 1.3, trades 0.6), each drain's
     * written by {@link GameLogs#write} in a transaction that does not wait for the flush, as the store's game log line
     * runs it. The day's partition and its GINs are made first by the partitions' upkeep ({@link Partitions#upkeep});
     * with {@code prefill}, the day then holds four hours of lines at those rates, as a live day's does by its afternoon.
     */
    static void logs(String db, int worlds, int seconds, int drainMs, double scale, boolean prefill) throws Exception {
        try (Database pool = pool(db)) {
            Partitions.Pass pass = Partitions.upkeep(pool, WALL, OptionalInt.empty(), System.out::println);
            System.out.println("partitions made " + pass.made() + ", indexed " + pass.indexed());
        }
        if (prefill) {
            prefill(db);
        }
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
                try (Connection c = connect(db, true)) {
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
                        long at = WALL + (System.nanoTime() - start) / 1_000_000_000L;
                        GameLogs.write(c, world, logRows(at, n, g));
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
            System.out.printf("logs: %d worlds, a drain each %d ms, %d s: %d rows (%.0f/s), %d transactions (%.1f/s)%n", worlds, drainMs,
                    seconds, rows.get(), rows.get() / secs, txs.get(), txs.get() / secs);
            s1.report(s0, rows.get(), secs, m);
        }
    }

    /** A drain's rows of one world: {@code n} chat lines, private messages, generic lines and trades, by characters seeded. */
    static List<GameLogRow> logRows(long at, int[] n, SplittableRandom g) {
        List<GameLogRow> out = new ArrayList<>();
        for (int i = 0; i < n[0]; i++) {
            long actor = 1 + g.nextInt(20_000);
            out.add(GameLogRow.of(GameLogRow.Table.CHAT_LOGS, at, actor, 0, name(actor), line(g)));
        }
        for (int i = 0; i < n[1]; i++) {
            long actor = 1 + g.nextInt(20_000);
            long target = 1 + g.nextInt(20_000);
            out.add(GameLogRow.of(GameLogRow.Table.PRIVATE_MESSAGE_LOGS, at, actor, target, name(actor), line(g), name(target)));
        }
        for (int i = 0; i < n[2]; i++) {
            long actor = 1 + g.nextInt(20_000);
            out.add(GameLogRow.of(GameLogRow.Table.GENERIC_LOGS, at, actor, 0, name(actor) + " picked up 1 x Bones at 120, 650"));
        }
        for (int i = 0; i < n[3]; i++) {
            long actor = 1 + g.nextInt(20_000);
            long target = 1 + g.nextInt(20_000);
            out.add(GameLogRow.of(GameLogRow.Table.TRADE_LOGS, at, actor, target, name(actor), name(target), "373:5,10:1000", "150:20",
                    "10.0.0." + g.nextInt(250), "10.0.0." + g.nextInt(250)));
        }
        return out;
    }

    /**
     * Four hours of ten worlds' lines before {@link #WALL}, at {@link #logs}' rates, a chunk a world, kind and second as
     * the writers' drains of a second write them; then the database vacuumed and analysed.
     */
    static void prefill(String db) throws SQLException {
        long from = WALL - 4 * 3600;
        try (Connection c = connect(db, false)) {
            c.setAutoCommit(true);
            exec(c, "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, target, message, detail)"
                    + " SELECT t, t, w, k.kind::log_kind, array_fill(t, ARRAY[k.n]),"
                    + " ARRAY(SELECT 1 + abs(hashint4((((t - " + from + ")::int * 10 + w) * 64 + k.o + i))) % 20000 FROM generate_series(1, k.n) i)::bigint[],"
                    + " CASE WHEN k.kind IN ('private', 'trade') THEN ARRAY(SELECT 1 + abs(hashint4((((t - " + from + ")::int * 10 + w) * 64 + 32 + k.o + i)))"
                    + " % 20000 FROM generate_series(1, k.n) i)::bigint[] END,"
                    + " CASE WHEN k.kind <> 'trade' THEN array_fill(k.msg, ARRAY[k.n]) END,"
                    + " CASE WHEN k.kind = 'trade' THEN array_fill('{\"player1_items\": \"373:5,10:1000\", \"player2_items\": \"150:20\","
                    + " \"player1_ip\": \"10.0.0.1\", \"player2_ip\": \"10.0.0.2\"}'::jsonb, ARRAY[k.n]) END"
                    + " FROM generate_series(" + from + "::bigint, " + (WALL - 1) + ") t, generate_series(1, 10) w,"
                    + " LATERAL (VALUES ('chat', 26, 0, 'selling lobs noted gf'::text), ('private', 1, 26, 'where is the bank'),"
                    + " ('generic', 1 + (t % 10 < 3)::int, 27, 'picked up 1 x Bones at 120, 650'), ('trade', (t % 10 < 6)::int, 29, NULL))"
                    + " k (kind, n, o, msg) WHERE k.n > 0");
            exec(c, "VACUUM ANALYZE");
            try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery("SELECT pg_size_pretty(pg_database_size(current_database())),"
                    + " (SELECT count(*) FROM game_log_chunks), (SELECT sum(cardinality(at_ws)) FROM game_log_chunks)")) {
                rs.next();
                System.out.println("prefilled: " + rs.getLong(2) + " chunks, " + rs.getLong(3) + " lines; database " + rs.getString(1));
            }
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

    // ---- the login's read ----

    /** The store's read of an account for a login, its one statement: {@code PgCharacterStore.readAccount}. */
    static final Method READ_ACCOUNT;
    /** That statement, {@code PgCharacterStore.READ}, for its plan. */
    static final String READ;

    static {
        try {
            READ_ACCOUNT = PgCharacterStore.class.getDeclaredMethod("readAccount", Connection.class, short.class, String.class, byte[].class,
                    CacheKeys.class);
            READ_ACCOUNT.setAccessible(true);
            var f = PgCharacterStore.class.getDeclaredField("READ");
            f.setAccessible(true);
            READ = (String) f.get(null);
        } catch (ReflectiveOperationException e) {
            throw new ExceptionInInitializerError(e);
        }
    }

    /** {@code samples} reads of random characters as a login reads them, after a warm pass; then two plans. */
    static void login(String db, int samples) throws Exception {
        var threads = (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();
        int n;
        try (Database pool = pool(db); Connection c = connect(db, false)) {
            CacheKeys keys = keys(pool);
            try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery("SELECT count(*) FROM characters")) {
                rs.next();
                n = rs.getInt(1);
            }
            short realm = PgCharacterStore.realmId(c, REALM);
            c.commit();
            c.setAutoCommit(true);
            CharacterRow seven = PgCharacterStore.readCharacter(c, REALM, name(7), keys);
            if (seven == null || seven.id() != 7 || !seven.bank().equals(gen(7, false).bank())) {
                throw new IllegalStateException("character 7 read back as " + seven);
            }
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
                    Object got = READ_ACCOUNT.invoke(null, c, realm, name(id), null, keys);
                    t[i] = System.nanoTime() - t0;
                    if (warm == 1) {
                        alloc += threads.getCurrentThreadAllocatedBytes() - a0;
                        cpu += threads.getCurrentThreadCpuTime() - c0;
                    }
                    Objects.requireNonNull(got);
                }
            }
            Arrays.sort(t);
            System.out.printf("login read of %d random characters of %d: p50 %.3f ms, p99 %.3f ms; JVM %.0f bytes allocated, %.1f us CPU a read%n",
                    samples, n, t[samples / 2] / 1e6, t[samples * 99 / 100] / 1e6, (double) alloc / samples, cpu / 1e3 / samples);
            for (long id : new long[] {7, 10_000}) {
                try (PreparedStatement p = c.prepareStatement("EXPLAIN (ANALYZE, BUFFERS, SUMMARY ON) " + READ)) {
                    p.setBytes(1, null);
                    p.setShort(2, realm);
                    p.setString(3, name(id));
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
}
