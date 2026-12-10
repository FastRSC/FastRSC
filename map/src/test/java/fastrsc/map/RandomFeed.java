package fastrsc.map;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Random;
import java.util.Set;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A world's feed made up at random, in the frames fastrsc's feed sends: players, NPCs and ground items moving on and
 * across the wilderness's edges on every floor, players logging in and out, an index taken by another player in the
 * tick its last one left, opting out and in, invisible staff, overhead messages, hits, bubbles and chat, and a full
 * snapshot now and then. Every name, message and chat line holds {@link #SECRET}. A few players in the wilderness
 * have the wilderness flag left off, as a feed that failed to set it would send them. Ground items come public, or
 * private for some ticks before their flag turns public, or private for good. NPC 100000 moves every tick
 * outside the wilderness, so every audience is sent a frame each tick.
 *
 * <p>A calm feed's players instead mostly stand still, each hit now and then on its own, its hits otherwise steady:
 * rows a change does not touch while their hits' bars run out.
 */
final class RandomFeed {

    static final String SECRET = "SECRET";
    static final long CLOCK = 100_000;
    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final int WIDTH = FeedWorld.COLUMNS.size();

    /** A player as the made-up world holds it; {@code look} is unique to it, so a test can tell it on any map. */
    static final class Player {
        final int index;
        String name;
        String look;
        int x;
        int z;
        int dir;
        boolean optedOut;
        boolean hidden;
        boolean flagForgotten;
        int group;
        int hits = 10;
        int dmg;
        long hitAt = -1;

        @Nullable
        String msg;

        Player(int index, String name, String look, int x, int z, int group) {
            this.index = index;
            this.name = name;
            this.look = look;
            this.x = x;
            this.z = z;
            this.group = group;
        }

        boolean publiclyShown() {
            return !optedOut && !hidden && !AnonymousViewer.hiddenArea(x, z);
        }
    }

    private final int number;
    private final Random rnd;
    final @Nullable Player[] players;
    private final int[][] npcs;
    private final Map<Long, int[]> ground = new LinkedHashMap<>();
    private final Map<String, Map<Long, List<@Nullable Object>>> sent = new HashMap<>();
    private long nextGround = 1;
    private final Set<Integer> renewed = new HashSet<>();
    private int born;
    private final boolean calm;
    long tick;

    RandomFeed(int number, long seed, int playerSlots, int npcCount) {
        this(number, seed, playerSlots, npcCount, false);
    }

    RandomFeed(int number, long seed, int playerSlots, int npcCount, boolean calm) {
        this.calm = calm;
        this.number = number;
        this.rnd = new Random(seed);
        this.players = new Player[playerSlots];
        this.npcs = new int[npcCount][];
        for (String cls : FeedWorld.CLASSES) {
            sent.put(cls, new HashMap<>());
        }
        for (int i = 0; i < playerSlots; i++) {
            if (rnd.nextInt(3) > 0) {
                players[i] = born(i);
            }
        }
        for (int i = 0; i < npcCount; i++) {
            int[] at = hotspot();
            npcs[i] = new int[] {1 + rnd.nextInt(5), at[0], at[1]};
        }
    }

    String hello() {
        return "{\"e\":\"hello\",\"d\":{\"world\":" + number + ",\"realm\":\"r\",\"name\":\"W" + number
                + "\",\"interval\":1,\"columns\":" + MAPPER.writeValueAsString(FeedWorld.COLUMNS) + "}}";
    }

    /** The next tick's frame: a full snapshot when {@code full}. */
    JsonNode next(boolean full) {
        tick++;
        step();
        Map<String, Object> d = new LinkedHashMap<>();
        d.put("tick", tick);
        if (full) {
            d.put("full", true);
        }
        Map<Long, List<@Nullable Object>> p = new LinkedHashMap<>();
        Map<Long, Boolean> renewedPlayers = new HashMap<>();
        for (Player pl : players) {
            if (pl != null) {
                p.put((long) pl.index, playerRow(pl));
                renewedPlayers.put((long) pl.index, renewed.contains(pl.index));
            }
        }
        d.put("players", delta("players", p, renewedPlayers, full));
        Map<Long, List<@Nullable Object>> n = new LinkedHashMap<>();
        for (int i = 0; i < npcs.length; i++) {
            n.put((long) i, npcRow(i, npcs[i]));
        }
        n.put(CLOCK, npcRow(CLOCK, new int[] {9, 120 + (int) (tick % 2), 650}));
        d.put("npcs", delta("npcs", n, Map.of(), full));
        Map<Long, List<@Nullable Object>> g = new LinkedHashMap<>();
        for (Map.Entry<Long, int[]> e : ground.entrySet()) {
            g.put(e.getKey(), groundRow(e.getKey(), e.getValue(), tick));
        }
        d.put("ground", delta("ground", g, Map.of(), full));
        List<Map<String, Object>> chat = new ArrayList<>();
        for (Player pl : players) {
            if (pl != null && rnd.nextInt(20) == 0) {
                Map<String, Object> line = new LinkedHashMap<>();
                line.put("k", List.of("public", "private", "clan", "global").get(rnd.nextInt(4)));
                line.put("f", pl.name);
                line.put("i", pl.index);
                line.put("t", SECRET + "to" + rnd.nextInt(100));
                line.put("m", SECRET + " said " + tick);
                chat.add(line);
            }
        }
        if (!chat.isEmpty()) {
            d.put("chat", chat);
        }
        return MAPPER.valueToTree(Map.of("e", "tick", "d", d));
    }

    private void step() {
        renewed.clear();
        for (int i = 0; i < players.length; i++) {
            Player pl = players[i];
            int roll = rnd.nextInt(1000);
            if (pl == null) {
                if (roll < 30) {
                    players[i] = born(i);
                }
                continue;
            }
            if (roll < 15) {
                players[i] = null;
                continue;
            }
            if (roll < 25) {
                players[i] = born(i);
                renewed.add(i);
                continue;
            }
            if (calm) {
                if (rnd.nextInt(10) == 0) {
                    move(pl);
                }
                if (rnd.nextInt(25) == 0) {
                    pl.dmg = rnd.nextInt(4);
                    pl.hits = Math.max(1, pl.hits - pl.dmg);
                    pl.hitAt = tick;
                }
                continue;
            }
            move(pl);
            if (rnd.nextInt(100) == 0) {
                pl.optedOut = !pl.optedOut;
            }
            if (rnd.nextInt(300) == 0) {
                pl.hidden = !pl.hidden;
            }
            pl.flagForgotten = rnd.nextInt(20) == 0;
            pl.msg = rnd.nextInt(8) == 0 ? SECRET + " overhead " + tick : pl.msg;
        }
        for (int[] npc : npcs) {
            int[] at = {npc[1], npc[2]};
            if (rnd.nextInt(50) == 0) {
                at = hotspot();
            } else if (rnd.nextBoolean()) {
                at[rnd.nextInt(2)] += rnd.nextBoolean() ? 1 : -1;
            }
            npc[1] = at[0];
            npc[2] = at[1];
            if (rnd.nextInt(200) == 0) {
                npc[0] = 1 + rnd.nextInt(5);
            }
        }
        if (rnd.nextInt(3) == 0) {
            int[] at = hotspot();
            // From the tick it turns public: now, a few ticks on, or never.
            int publicFrom = switch (rnd.nextInt(3)) {
                case 0 -> 0;
                case 1 -> (int) tick + 1 + rnd.nextInt(8);
                default -> Integer.MAX_VALUE;
            };
            ground.put(nextGround++, new int[] {10 + rnd.nextInt(20), at[0], at[1], 1 + rnd.nextInt(100), publicFrom});
        }
        ground.entrySet().removeIf(e -> rnd.nextInt(40) == 0);
    }

    private Player born(int index) {
        int[] at = hotspot();
        born++;
        Player p = new Player(
                index,
                SECRET + "Name" + number + "x" + born,
                "look-" + number + "-" + born,
                at[0],
                at[1],
                rnd.nextInt(10) == 0 ? 3 : 10);
        p.optedOut = rnd.nextInt(10) == 0;
        p.hidden = p.group == 3 && rnd.nextBoolean();
        return p;
    }

    private void move(Player pl) {
        int roll = rnd.nextInt(100);
        if (roll < 2) {
            int[] at = hotspot();
            pl.x = at[0];
            pl.z = at[1];
        } else if (roll < 70) {
            if (rnd.nextBoolean()) {
                pl.x += rnd.nextBoolean() ? 1 : -1;
            } else {
                pl.z += rnd.nextBoolean() ? 1 : -1;
            }
            pl.dir = rnd.nextInt(8);
        }
    }

    /**
     * A tile near the south or west edge of the wilderness and of the drawn rectangle past it, on one of its floors,
     * near a corner where the two part, or well inside or outside it.
     */
    private int[] hotspot() {
        return switch (rnd.nextInt(8)) {
            case 0 -> new int[] {100 + rnd.nextInt(200), 423 + rnd.nextInt(12)};
            case 1 -> new int[] {332 + rnd.nextInt(8), 300 + rnd.nextInt(120)};
            case 2 -> new int[] {100 + rnd.nextInt(200), 944 + 423 + rnd.nextInt(12)};
            case 3 -> new int[] {100 + rnd.nextInt(200), 3 * 944 + 423 + rnd.nextInt(12)};
            case 4 -> new int[] {150 + rnd.nextInt(100), 200 + rnd.nextInt(100)};
            case 5 -> new int[] {20 + rnd.nextInt(40), 420 + rnd.nextInt(14)};
            case 6 -> new int[] {330 + rnd.nextInt(10), 85 + rnd.nextInt(15)};
            default -> new int[] {115 + rnd.nextInt(20), 640 + rnd.nextInt(20)};
        };
    }

    private List<@Nullable Object> playerRow(Player p) {
        @Nullable Object[] r = new Object[WIDTH];
        r[0] = (long) p.index;
        r[1] = 0L;
        r[2] = (long) p.x;
        r[3] = (long) p.z;
        r[4] = p.name;
        r[5] = (long) p.dir;
        r[6] = tick % 7 == 0 ? 1L : null;
        r[7] = 1 + tick % 10;
        if (calm) {
            r[6] = null;
            r[7] = (long) p.hits;
        }
        r[8] = 10L;
        r[9] = 3L;
        r[10] = p.look;
        r[11] = tick % 5 == 0 ? 1L : null;
        r[12] = tick % 3 == 0 ? tick % 9 : null;
        r[13] = tick % 3 == 0 ? tick : null;
        r[14] = p.msg;
        r[15] = p.msg != null ? tick : null;
        r[16] = tick % 4 == 0 ? 5L : null;
        r[17] = tick % 4 == 0 ? tick : null;
        if (calm) {
            r[11] = null;
            r[12] = p.hitAt >= 0 ? (long) p.dmg : null;
            r[13] = p.hitAt >= 0 ? p.hitAt : null;
            r[14] = null;
            r[15] = null;
            r[16] = null;
            r[17] = null;
        }
        long flags = (AnonymousViewer.inWilderness(p.x, p.z) && !p.flagForgotten ? 1 : 0)
                | (p.optedOut ? 2 : 0)
                | (p.hidden ? 4 : 0);
        r[18] = flags != 0 ? flags : null;
        r[19] = (long) p.group;
        return new ArrayList<>(Arrays.asList(r));
    }

    private List<@Nullable Object> npcRow(long key, int[] npc) {
        @Nullable Object[] r = new Object[WIDTH];
        r[0] = key;
        r[1] = (long) npc[0];
        r[2] = (long) npc[1];
        r[3] = (long) npc[2];
        r[4] = key == CLOCK ? "Clock" : "Goblin";
        r[5] = 0L;
        r[7] = 5L;
        r[8] = 5L;
        r[9] = 2L;
        r[14] = tick % 6 == 0 ? SECRET + " npc says " + tick : null;
        r[15] = tick % 6 == 0 ? tick : null;
        r[18] = AnonymousViewer.inWilderness(npc[1], npc[2]) ? 1L : null;
        return new ArrayList<>(Arrays.asList(r));
    }

    private static List<@Nullable Object> groundRow(long key, int[] g, long tick) {
        @Nullable Object[] r = new Object[WIDTH];
        r[0] = key;
        r[1] = (long) g[0];
        r[2] = (long) g[1];
        r[3] = (long) g[2];
        long flags = (AnonymousViewer.inWilderness(g[1], g[2]) ? 1L : 0) | (tick >= g[4] ? FeedWorld.PUBLIC_ITEM : 0);
        r[18] = flags != 0 ? flags : null;
        r[19] = (long) g[3];
        return new ArrayList<>(Arrays.asList(r));
    }

    /** {@code now} against what was last sent, as the feed's {@code u}, {@code p} and {@code r}. */
    private Map<String, Object> delta(
            String cls, Map<Long, List<@Nullable Object>> now, Map<Long, Boolean> renewedKeys, boolean full) {
        Map<Long, List<@Nullable Object>> was = sent.get(cls);
        List<List<@Nullable Object>> u = new ArrayList<>();
        List<List<@Nullable Object>> p = new ArrayList<>();
        List<Long> r = new ArrayList<>();
        for (Map.Entry<Long, List<@Nullable Object>> e : now.entrySet()) {
            List<@Nullable Object> before = was.get(e.getKey());
            List<@Nullable Object> row = e.getValue();
            if (full || before == null || renewedKeys.getOrDefault(e.getKey(), false)) {
                u.add(cut(row));
                continue;
            }
            List<@Nullable Object> patch = null;
            for (int c = 1; c < WIDTH; c++) {
                if (!Objects.equals(before.get(c), row.get(c))) {
                    if (patch == null) {
                        patch = new ArrayList<>();
                        patch.add(e.getKey());
                    }
                    patch.add((long) c);
                    patch.add(row.get(c));
                }
            }
            if (patch != null) {
                p.add(patch);
            }
        }
        if (!full) {
            for (long k : was.keySet()) {
                if (!now.containsKey(k)) {
                    r.add(k);
                }
            }
        }
        was.clear();
        was.putAll(now);
        Map<String, Object> out = new LinkedHashMap<>();
        if (!u.isEmpty()) {
            out.put("u", u);
        }
        if (!p.isEmpty()) {
            out.put("p", p);
        }
        if (!r.isEmpty()) {
            out.put("r", r);
        }
        return out;
    }

    private static List<@Nullable Object> cut(List<@Nullable Object> row) {
        int last = row.size() - 1;
        while (row.get(last) == null) {
            last--;
        }
        return new ArrayList<>(row.subList(0, last + 1));
    }

    /** The players a public viewer is to see, by look. */
    Map<String, Player> publicPlayers() {
        Map<String, Player> out = new HashMap<>();
        for (Player p : players) {
            if (p != null && p.publiclyShown()) {
                out.put(p.look, p);
            }
        }
        return out;
    }

    /** The NPC keys a public viewer is to see. */
    Set<Long> publicNpcs() {
        Set<Long> out = new HashSet<>();
        for (int i = 0; i < npcs.length; i++) {
            if (!AnonymousViewer.hiddenArea(npcs[i][1], npcs[i][2])) {
                out.add((long) i);
            }
        }
        out.add(CLOCK);
        return out;
    }

    /** The ground item keys a public viewer is to see. */
    Set<Long> publicGround() {
        Set<Long> out = new HashSet<>();
        for (Map.Entry<Long, int[]> e : ground.entrySet()) {
            if (!AnonymousViewer.hiddenArea(e.getValue()[1], e.getValue()[2]) && tick >= e.getValue()[4]) {
                out.add(e.getKey());
            }
        }
        return out;
    }

    /** How many players are online, staff included, but for those gone invisible. */
    int onlineCount() {
        int n = 0;
        for (Player p : players) {
            if (p != null && !p.hidden) {
                n++;
            }
        }
        return n;
    }
}
