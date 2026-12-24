import fastrsc.map.FeedWorld;
import fastrsc.map.MapHub;
import fastrsc.map.StaffScope;
import fastrsc.map.ViewScope;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.function.Consumer;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * Writes the map hub's vectors (hub-vectors.txt): two worlds fed made-up JSON feed frames (players, NPCs, ground items,
 * scenery, chat, bubbles, projectiles, ticks timed, memory, details, full snapshots, a lost feed and a few frames
 * refused), watched by viewers of every audience (anonymous, staff of every reach, owners, a staff member's own chat,
 * nothing) that join, move between worlds, inspect, peek, follow and leave; each step, then what each viewer was sent.
 * The public ids are fixed (the hub's {@code PublicIds}, set by reflection). Run against the server's jar:
 *
 * <pre>java -cp fastrsc-server.jar rust/map/tests/vectors/HubVectors.java SEED TICKS &gt; rust/map/tests/vectors/hub-vectors.txt</pre>
 *
 * Lines are tab-separated: {@code op ...} a step (its arguments as the Rust test replays them), then {@code event SINK
 * NAME DATA}, {@code frame SINK BASE64} and {@code end SINK CODE MSG} for what the step sent; {@code bad WORLD} for a
 * frame its world refused; {@code log LINE} what the hub logged, its first two lines.
 */
public class HubVectors {

    private static final ObjectMapper M = JsonMapper.builder().build();
    private static final List<String> COLUMNS = FeedWorld.COLUMNS;
    private static final int W = COLUMNS.size();
    private static final long[] ROUND_KEYS = {0x1234_5678_9abc_def0L, -0x0fed_cba9_8765_4321L, 0x0bad_cafe_dead_beefL, 42};
    private static final long BLOCK = 777;

    static final class Sink implements MapHub.Sink {
        final String name;

        Sink(String name) {
            this.name = name;
        }

        @Override
        public void event(String event, String data) {
            if (event.equals("serverTime")) {
                data = "0";
            }
            System.out.println("event\t" + name + "\t" + event + "\t" + data);
        }

        @Override
        public void frame(byte[] frame) {
            System.out.println("frame\t" + name + "\t" + Base64.getEncoder().encodeToString(frame));
        }

        @Override
        public void end(int code, String msg) {
            System.out.println("end\t" + name + "\t" + code + "\t" + msg);
        }
    }

    final Random rnd;
    final MapHub hub;
    final Map<Integer, FeedWorld> worlds = new LinkedHashMap<>();
    final Map<Integer, Feed> feeds = new LinkedHashMap<>();
    final Map<String, MapHub.Watcher> viewers = new LinkedHashMap<>();
    final Map<String, String> kinds = new LinkedHashMap<>();
    long now = 1_000_000;

    HubVectors(long seed) throws Exception {
        rnd = new Random(seed);
        Class<?> idsClass = Class.forName("fastrsc.map.PublicIds");
        Constructor<?> idsMake = idsClass.getDeclaredConstructor();
        idsMake.setAccessible(true);
        Object ids = idsMake.newInstance();
        Field keys = idsClass.getDeclaredField("roundKeys");
        keys.setAccessible(true);
        System.arraycopy(ROUND_KEYS, 0, (long[]) keys.get(ids), 0, 4);
        Field block = idsClass.getDeclaredField("block");
        block.setAccessible(true);
        block.setLong(ids, BLOCK);
        Constructor<MapHub> make = MapHub.class.getDeclaredConstructor(
                List.class, ViewScope.class, ObjectMapper.class, idsClass, Consumer.class);
        make.setAccessible(true);
        Consumer<String> log = l -> System.out.println("log\t" + l.lines().limit(2).reduce((a, b) -> a + " | " + b).orElse(""));
        hub = make.newInstance(List.of(), ViewScope.PUBLIC, M, ids, log);
    }

    /** One world's made-up feed. */
    final class Feed {
        final int number;
        long tick = 1;
        final Map<String, Map<Long, Object[]>> rows = new LinkedHashMap<>();
        int names;
        long nextGround = 1000;
        long nextObject = 5000;

        Feed(int number) {
            this.number = number;
            for (String cls : FeedWorld.CLASSES) {
                rows.put(cls, new LinkedHashMap<>());
            }
        }

        String hello() {
            return "{\"e\":\"hello\",\"d\":{\"world\":" + number + ",\"realm\":\"r\",\"name\":\"W" + number
                    + "\",\"interval\":1,\"tickMs\":640,\"columns\":" + M.writeValueAsString(COLUMNS) + "}}";
        }

        int col(String name) {
            return COLUMNS.indexOf(name);
        }

        int[] tile() {
            int x = 30 + rnd.nextInt(340);
            int z = 60 + rnd.nextInt(420) + (rnd.nextInt(6) == 0 ? 944 * (1 + rnd.nextInt(2)) : 0);
            return new int[] {x, z};
        }

        Object[] player(long key) {
            Object[] r = new Object[W];
            int[] t = tile();
            r[0] = key;
            r[1] = 0L;
            r[2] = (long) t[0];
            r[3] = (long) t[1];
            r[4] = "P" + (rnd.nextInt(8) == 0 ? rnd.nextInt(6) : names++);
            r[col("dir")] = (long) rnd.nextInt(8);
            r[col("hp")] = 10L;
            r[col("maxHp")] = 10L;
            r[col("combatLvl")] = (long) (3 + rnd.nextInt(90));
            r[col("appearance")] = "1,2,3|" + key;
            if (rnd.nextInt(5) == 0) {
                r[col("skulled")] = 1L;
            }
            int f = rnd.nextInt(10) == 0 ? 2 : 0;
            if (rnd.nextInt(10) == 0) {
                f |= 4;
                r[col("group|amount")] = (long) rnd.nextInt(8);
            }
            if (r[3] instanceof Long z && (z % 944) < 430 && (long) r[2] < 336 && rnd.nextInt(4) != 0) {
                f |= 1;
            }
            r[col("flags")] = f == 0 ? null : (long) f;
            if (rnd.nextBoolean()) {
                r[col("worn")] = rnd.nextInt(3) + ":" + rnd.nextInt(1300) + ":1";
            }
            return r;
        }

        Object[] npc(long key) {
            Object[] r = new Object[W];
            int[] t = tile();
            r[0] = key;
            r[1] = (long) rnd.nextInt(800);
            r[2] = (long) t[0];
            r[3] = (long) t[1];
            r[4] = "N" + key;
            r[col("dir")] = (long) rnd.nextInt(8);
            r[col("hp")] = 5L + rnd.nextInt(20);
            r[col("maxHp")] = 25L;
            r[col("combatLvl")] = 2L + rnd.nextInt(60);
            return r;
        }

        Object[] ground(long key) {
            Object[] r = new Object[W];
            int[] t = tile();
            r[0] = key;
            r[1] = (long) rnd.nextInt(1300);
            r[2] = (long) t[0];
            r[3] = (long) t[1];
            r[col("flags")] = rnd.nextInt(3) == 0 ? null : 32L;
            r[col("group|amount")] = 1L + rnd.nextInt(5000);
            if (rnd.nextInt(4) == 0) {
                r[col("noted")] = 1L;
            }
            return r;
        }

        Object[] scenery(long key) {
            Object[] r = new Object[W];
            int[] t = tile();
            r[0] = key;
            r[1] = rnd.nextInt(6) == 0 ? -1L : (long) rnd.nextInt(1200);
            r[2] = (long) t[0];
            r[3] = (long) t[1];
            r[4] = rnd.nextBoolean() ? "Fire" : null;
            r[5] = (long) rnd.nextInt(4);
            return r;
        }

        List<Object> list(Object[] r) {
            int n = r.length;
            while (n > 1 && r[n - 1] == null) {
                n--;
            }
            List<Object> out = new ArrayList<>();
            for (int i = 0; i < n; i++) {
                out.add(r[i]);
            }
            return out;
        }

        /** One tick frame: moves, hits, lines, logins and logouts; every class's rows when {@code full}. */
        String tick(boolean full) {
            tick += 1 + (rnd.nextInt(10) == 0 ? 2 : 0);
            Map<String, Object> d = new LinkedHashMap<>();
            d.put("tick", tick);
            if (full) {
                d.put("full", true);
            }
            for (String cls : FeedWorld.CLASSES) {
                Map<Long, Object[]> pool = rows.get(cls);
                List<Object> u = new ArrayList<>();
                List<Object> p = new ArrayList<>();
                List<Object> r = new ArrayList<>();
                int most = switch (cls) {
                    case "players" -> 24;
                    case "npcs" -> 16;
                    case "ground" -> 12;
                    default -> 6;
                };
                for (Long key : new ArrayList<>(pool.keySet())) {
                    Object[] row = pool.get(key);
                    int roll = rnd.nextInt(100);
                    if (roll < 4) {
                        pool.remove(key);
                        r.add(key);
                        continue;
                    }
                    if (roll < 6 && cls.equals("players")) {
                        Object[] again = player(key);
                        pool.put(key, again);
                        u.add(list(again));
                        continue;
                    }
                    List<Object> patch = new ArrayList<>();
                    patch.add(key);
                    if (!cls.equals("objects") && !cls.equals("walls") && rnd.nextInt(3) == 0) {
                        long x = Math.max(0, (long) row[2] + rnd.nextInt(3) - 1);
                        long z = Math.max(0, (long) row[3] + rnd.nextInt(3) - 1);
                        if (rnd.nextInt(40) == 0) {
                            z += 944;
                        }
                        set(row, patch, 2, x);
                        set(row, patch, 3, z);
                        set(row, patch, col("dir"), (long) rnd.nextInt(8));
                    }
                    if ((cls.equals("players") || cls.equals("npcs")) && rnd.nextInt(8) == 0) {
                        long hp = Math.max(0, (long) row[col("hp")] - rnd.nextInt(4));
                        set(row, patch, col("hp"), hp);
                        set(row, patch, col("dmg"), (long) rnd.nextInt(5));
                        set(row, patch, col("dmgTick"), tick);
                        set(row, patch, col("inCombat"), rnd.nextBoolean() ? 1L : null);
                    }
                    if ((cls.equals("players") || cls.equals("npcs")) && rnd.nextInt(12) == 0) {
                        set(row, patch, col("msg"), rnd.nextBoolean() ? "hello " + key : "P1 is here");
                        set(row, patch, col("msgTick"), tick);
                        long f = row[col("flags")] instanceof Long l ? l : 0;
                        f = (f & ~(8L | 16L)) | (rnd.nextBoolean() ? 8 : 0) | (rnd.nextInt(3) == 0 ? 16 : 0);
                        set(row, patch, col("flags"), f == 0 ? null : f);
                    }
                    if (cls.equals("players") && rnd.nextInt(20) == 0) {
                        set(row, patch, col("bubble"), (long) rnd.nextInt(1300));
                        set(row, patch, col("bubbleTick"), tick);
                    }
                    if (cls.equals("players") && rnd.nextInt(25) == 0) {
                        long f = row[col("flags")] instanceof Long l ? l : 0;
                        f ^= rnd.nextBoolean() ? 2 : 4;
                        set(row, patch, col("flags"), f == 0 ? null : f);
                        if ((f & 4) != 0) {
                            set(row, patch, col("group|amount"), (long) rnd.nextInt(8));
                        }
                    }
                    if (cls.equals("ground") && rnd.nextInt(10) == 0) {
                        set(row, patch, col("flags"), 32L);
                    }
                    if (cls.equals("players") && rnd.nextInt(30) == 0) {
                        set(row, patch, col("worn"), rnd.nextInt(5) + ":" + rnd.nextInt(1300) + ":1," + "7:1:1");
                    }
                    if (patch.size() > 1) {
                        p.add(patch);
                    }
                }
                int born = rnd.nextInt(pool.size() < most / 2 ? 3 : 2);
                for (int i = 0; i < born && pool.size() < most; i++) {
                    long key = switch (cls) {
                        case "players", "npcs" -> {
                            long k;
                            do {
                                k = rnd.nextInt(most * 2);
                            } while (pool.containsKey(k));
                            yield k;
                        }
                        case "ground" -> nextGround++;
                        default -> nextObject++;
                    };
                    if (r.contains(key)) {
                        continue;
                    }
                    Object[] row = switch (cls) {
                        case "players" -> player(key);
                        case "npcs" -> npc(key);
                        case "ground" -> ground(key);
                        default -> scenery(key);
                    };
                    pool.put(key, row);
                    u.add(list(row));
                }
                Map<String, Object> c = new LinkedHashMap<>();
                if (full) {
                    List<Object> all = new ArrayList<>();
                    for (Object[] row : pool.values()) {
                        all.add(list(row));
                    }
                    c.put("u", all);
                } else {
                    if (!u.isEmpty()) {
                        c.put("u", u);
                    }
                    if (!p.isEmpty()) {
                        c.put("p", p);
                    }
                    if (!r.isEmpty()) {
                        c.put("r", r);
                    }
                }
                if (!c.isEmpty()) {
                    d.put(cls, c);
                }
            }
            List<Long> players = new ArrayList<>(rows.get("players").keySet());
            List<Long> npcs = new ArrayList<>(rows.get("npcs").keySet());
            List<Object> chat = new ArrayList<>();
            for (int i = rnd.nextInt(3); i > 0 && !players.isEmpty(); i--) {
                long from = players.get(rnd.nextInt(players.size()));
                String kind = List.of("public", "private", "clan", "global").get(rnd.nextInt(4));
                Map<String, Object> line = new LinkedHashMap<>();
                line.put("k", kind);
                line.put("f", rows.get("players").get(from)[4]);
                if (rnd.nextInt(6) != 0) {
                    line.put("i", rnd.nextInt(10) == 0 ? 999 : from);
                }
                if (kind.equals("private") || kind.equals("clan")) {
                    line.put("t", rnd.nextInt(5) == 0 ? null : "P" + rnd.nextInt(names + 1));
                }
                line.put("m", "line " + tick + " " + i);
                List<Long> heard = new ArrayList<>();
                for (int h = rnd.nextInt(4); h > 0; h--) {
                    heard.add(players.get(rnd.nextInt(players.size())));
                }
                line.put("h", heard);
                chat.add(line);
            }
            if (!chat.isEmpty()) {
                d.put("chat", chat);
            }
            if (rnd.nextInt(6) == 0) {
                List<Object> bubbles = new ArrayList<>();
                int[] t = tile();
                for (int i = 1 + rnd.nextInt(3); i > 0; i--) {
                    int[] about = rnd.nextBoolean() ? t : tile();
                    bubbles.add(List.of(t[0], t[1], rnd.nextInt(2), List.of(0, 1, 2, 4).get(rnd.nextInt(4)), about[0], about[1]));
                }
                d.put("bubbles", bubbles);
            }
            if (rnd.nextInt(5) == 0 && !players.isEmpty() && !npcs.isEmpty()) {
                List<Object> shots = new ArrayList<>();
                boolean fromNpc = rnd.nextBoolean();
                boolean toNpc = rnd.nextBoolean();
                long from = fromNpc ? npcs.get(rnd.nextInt(npcs.size())) : players.get(rnd.nextInt(players.size()));
                long to = toNpc ? npcs.get(rnd.nextInt(npcs.size())) : players.get(rnd.nextInt(players.size()));
                shots.add(List.of(fromNpc ? "npcs" : "players", from, toNpc ? "npcs" : "players", to, 1 + rnd.nextInt(3)));
                d.put("projectiles", shots);
            }
            List<Object> times = new ArrayList<>();
            times.add(java.util.Arrays.asList(tick, 1000 + rnd.nextInt(9000), rnd.nextInt(300),
                    rnd.nextInt(4) == 0 ? null : (Object) (long) rnd.nextInt(5000),
                    rnd.nextInt(4) == 0 ? null : (Object) (long) players.size()));
            d.put("ticks", times);
            if (tick % 3 == 0) {
                d.put("memory", List.of(java.util.Arrays.asList(tick, 100_000 + rnd.nextInt(1000), 200_000, rnd.nextInt(3),
                        rnd.nextInt(20), rnd.nextBoolean() ? null : (Object) 7L)));
            }
            return "{\"e\":\"tick\",\"d\":" + M.writeValueAsString(d) + "}";
        }

        void set(Object[] row, List<Object> patch, int col, Object v) {
            row[col] = v;
            patch.add(col);
            patch.add(v);
        }

        /** A details frame of some of the players the world watches, and one gone. */
        String details(Set<Long> watched) {
            List<Object> players = new ArrayList<>();
            for (long key : watched) {
                if (rnd.nextInt(3) == 0) {
                    continue;
                }
                Object[] row = rows.get("players").get(key);
                Map<String, Object> p = new LinkedHashMap<>();
                p.put("key", key);
                if (row == null || rnd.nextInt(15) == 0) {
                    p.put("name", null);
                    players.add(p);
                    continue;
                }
                p.put("name", row[4]);
                boolean all = rnd.nextInt(3) == 0;
                if (all || rnd.nextBoolean()) {
                    p.put("inv", List.of(List.of(rnd.nextInt(1300), 1 + rnd.nextInt(10), rnd.nextInt(4))));
                }
                if (all || rnd.nextBoolean()) {
                    p.put("bank", List.of(List.of(10, 1000 + rnd.nextInt(10), 0), List.of(546, 3, 1)));
                }
                if (all || rnd.nextInt(3) == 0) {
                    p.put("skills", List.of(List.of(10, 10, 4000), List.of(1, 1, 0)));
                    p.put("quests", List.of(List.of(0, -1), List.of(3, rnd.nextInt(4))));
                    p.put("cache", List.of(List.of("zeta", 0, 5), List.of("alpha", 2, true), List.of("Mid", 1, "x"),
                            List.of("long", 3, 1L << 40)));
                    p.put("fatigue", rnd.nextInt(750));
                    p.put("equipment", List.of(List.of(0, 1, 1, 0), List.of(4, 2, 1, 1)));
                }
                players.add(p);
            }
            return "{\"e\":\"details\",\"d\":{\"tick\":" + tick + ",\"players\":" + M.writeValueAsString(players) + "}}";
        }
    }

    void op(String... parts) {
        System.out.println("op\t" + String.join("\t", parts));
    }

    void publish(int number, String json) {
        op("publish", String.valueOf(number), String.valueOf(now), json);
        FeedWorld w = worlds.get(number);
        FeedWorld.Change change;
        try {
            change = w.apply(M.readTree(json), now);
        } catch (RuntimeException e) {
            System.out.println("bad\t" + number);
            return;
        }
        hub.publish(w, change);
    }

    void join(String sink, String kind, int world, String... args) {
        List<String> a = new ArrayList<>(List.of("join", sink, kind, String.valueOf(world)));
        a.addAll(List.of(args));
        op(a.toArray(new String[0]));
        Sink s = new Sink(sink);
        MapHub.Watcher w = switch (kind) {
            case "anonymous" -> hub.joinAnonymous(s, world);
            case "everything" -> hub.join(s, ViewScope.EVERYTHING, world);
            case "nothing" -> hub.join(s, ViewScope.NOTHING, world);
            case "staff" -> hub.join(s, StaffScope.of(Integer.parseInt(args[0]), args[1].equals("1"), args[2].equals("1"),
                    args[3].equals("1")), world);
            case "ownchat" -> hub.join(s, ViewScope.staff(StaffScope.of(Integer.parseInt(args[0]), args[1].equals("1"),
                    args[2].equals("1"), args[3].equals("1")), Set.of(args[4].split(","))), world);
            case "owner" -> hub.joinOwner(s, List.of(args[0].split(",")), world);
            default -> throw new IllegalArgumentException(kind);
        };
        viewers.put(sink, w);
        kinds.put(sink, kind);
    }

    /** The key {@code sink}'s audience holds the feed's player {@code key} under, -1 for none. */
    long heldKey(String sink, long key) throws Exception {
        MapHub.Watcher w = viewers.get(sink);
        FeedWorld world = worlds.get(w.world());
        if (world == null) {
            return -1;
        }
        Field af = MapHub.class.getDeclaredField("audiences");
        af.setAccessible(true);
        Map<?, ?> all = (Map<?, ?>) ((Map<?, ?>) af.get(hub)).get(world);
        Field sf = MapHub.Watcher.class.getDeclaredField("audience");
        sf.setAccessible(true);
        Object audience = all.get(sf.get(w));
        if (audience == null) {
            return -1;
        }
        Method pool = audience.getClass().getDeclaredMethod("pool");
        pool.setAccessible(true);
        Object p = pool.invoke(audience);
        Method k = p.getClass().getDeclaredMethod("key", String.class, long.class);
        k.setAccessible(true);
        return (long) k.invoke(p, "players", key);
    }

    void run(int ticks) throws Exception {
        for (int n : new int[] {1, 2}) {
            FeedWorld w = new FeedWorld(n, false);
            worlds.put(n, w);
            feeds.put(n, new Feed(n));
            op("attach", String.valueOf(n));
            hub.attach(w);
        }
        join("s0", "anonymous", 1);
        join("s1", "everything", 1);
        join("s2", "staff", 1, "5", "0", "1", "0");
        join("s3", "owner", 1, "P1,P2,P3");
        for (int n : new int[] {1, 2}) {
            publish(n, feeds.get(n).hello());
            publish(n, feeds.get(n).tick(true));
        }
        join("s4", "ownchat", 1, "3", "1", "0", "1", "P4,P0");
        join("s5", "nothing", 1);
        join("s6", "anonymous", 2);
        join("s7", "everything", 99);
        join("s8", "staff", 2, "0", "1", "1", "0");
        join("s9", "owner", 2, "P5,P6");
        int sinks = 10;
        for (int t = 0; t < ticks; t++) {
            now += 600 + rnd.nextInt(100) + (rnd.nextInt(20) == 0 ? 4000 : 0);
            for (int n : new int[] {1, 2}) {
                Feed f = feeds.get(n);
                int roll = rnd.nextInt(200);
                if (roll == 0) {
                    op("lost", String.valueOf(n));
                    hub.publish(worlds.get(n), worlds.get(n).lost());
                    publish(n, f.hello());
                    publish(n, f.tick(true));
                } else if (roll == 1) {
                    publish(n, "{\"e\":\"tick\",\"d\":{\"tick\":5,\"players\":{\"p\":[[123456,2,5]]}}}");
                } else {
                    publish(n, f.tick(rnd.nextInt(25) == 0));
                }
                Set<Long> watched = worlds.get(n).watched();
                if (!watched.isEmpty() && rnd.nextBoolean()) {
                    publish(n, f.details(watched));
                }
            }
            for (int i = rnd.nextInt(3); i > 0; i--) {
                List<String> names = new ArrayList<>(viewers.keySet());
                String s = names.get(rnd.nextInt(names.size()));
                MapHub.Watcher w = viewers.get(s);
                int world = w.world();
                List<Long> keys = world < 0 ? List.of() : new ArrayList<>(feeds.get(world).rows.get("players").keySet());
                long feedKey = keys.isEmpty() ? -1 : keys.get(rnd.nextInt(keys.size()));
                switch (rnd.nextInt(9)) {
                    case 0, 1 -> {
                        long key = heldKey(s, feedKey);
                        if (rnd.nextInt(8) == 0) {
                            key = rnd.nextInt(5) == 0 ? -1 : 123_456;
                        }
                        op("inspect", s, String.valueOf(key));
                        hub.inspect(w, key);
                    }
                    case 2 -> {
                        String name = rnd.nextBoolean() ? "P" + rnd.nextInt(7) : "p" + rnd.nextInt(7);
                        op("inspectNamed", s, name);
                        hub.inspectNamed(w, name);
                    }
                    case 3, 4 -> {
                        long key = rnd.nextInt(4) == 0 ? -1 : heldKey(s, feedKey);
                        op("peek", s, String.valueOf(key));
                        hub.peek(w, key);
                    }
                    case 5 -> {
                        int to = 1 + rnd.nextInt(3);
                        op("watch", s, String.valueOf(to));
                        hub.watch(w, to);
                    }
                    case 6 -> {
                        String name = rnd.nextInt(4) == 0 ? null : "P" + rnd.nextInt(8);
                        int group = rnd.nextInt(3);
                        op("follow", s, name == null ? "-" : name, String.valueOf(group));
                        hub.follow(w, name, group);
                    }
                    case 7 -> {
                        op("broadcast");
                        hub.broadcastWorlds();
                    }
                    default -> {
                        op("leave", s);
                        hub.leave(w);
                        viewers.remove(s);
                        String kind = kinds.get(s);
                        String fresh = "s" + sinks++;
                        int to = 1 + rnd.nextInt(2);
                        switch (kind) {
                            case "staff" -> join(fresh, kind, to, String.valueOf(rnd.nextInt(6)), rnd.nextBoolean() ? "1" : "0",
                                    rnd.nextBoolean() ? "1" : "0", rnd.nextBoolean() ? "1" : "0");
                            case "ownchat" -> join(fresh, kind, to, String.valueOf(rnd.nextInt(6)), "1", "1", "1", "P" + rnd.nextInt(6));
                            case "owner" -> join(fresh, kind, to, "P" + rnd.nextInt(6) + ",P" + rnd.nextInt(6));
                            default -> join(fresh, kind, to);
                        }
                    }
                }
            }
        }
    }

    public static void main(String[] args) throws Exception {
        new HubVectors(Long.parseLong(args[0])).run(Integer.parseInt(args[1]));
    }
}
