import fastrsc.server.digest.Digest;
import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.Regions;
import fastrsc.server.model.Shop;
import fastrsc.server.model.player.ConcurrentHashOrder;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.ItemList;
import fastrsc.server.model.player.MenuHandler;
import fastrsc.server.model.player.Player;
import fastrsc.server.model.player.PlayerCache;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.NpcDef;
import fastrsc.world.spawn.NpcLoc;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.StringJoiner;

/**
 * Writes the player model's vectors from the Java server's own classes, each line an operation and, after {@code " = "},
 * what the Java class answered; tests/model.rs runs each operation on the Rust model and compares the answer. The areas:
 * {@code il} an {@code ItemList}'s operations and write counts, {@code cho} a {@code ConcurrentHashOrder}'s key order
 * through its resizes, {@code pc} a {@code PlayerCache}'s key order and write count, {@code dm} an NPC's damager maps'
 * orders, {@code rg} the regions' player lists under moves, {@code na} an impersonated NPC's shown colours, {@code sh}
 * a shop's stock, prices and sales, and {@code dg} the digest of worlds whose players are built field by field.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/ModelVectors.java <data root> >
 * rust/server/tests/vectors/model.txt}
 */
public final class ModelVectors {
    static PrintStream out;
    static final Random r = new Random(20261218L);

    static String hex(String s) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            sb.append(String.format("%04x", (int) s.charAt(i)));
        }
        return sb.length() == 0 ? "-" : sb.toString();
    }

    static String list(ItemList l) {
        StringJoiner j = new StringJoiner(",", "[", "]");
        for (Item i : l) {
            j.add(i.id + "*" + i.amount + (i.noted ? "n" : "") + (i.wielded ? "w" : ""));
        }
        return j.toString();
    }

    static void itemLists() {
        for (int round = 0; round < 12; round++) {
            out.println("il new");
            ItemList[] lists = {new ItemList(), new ItemList(), new ItemList()};
            Item[] items = new Item[8];
            for (int k = 0; k < 8; k++) {
                items[k] = new Item(r.nextInt(6), 1 + r.nextInt(9), r.nextBoolean(), r.nextBoolean());
                out.println("il item " + k + " " + items[k].id + " " + items[k].amount + " " + items[k].noted + " " + items[k].wielded);
            }
            for (int step = 0; step < 150; step++) {
                int l = r.nextInt(round < 4 ? 1 : 3);
                int k = r.nextInt(8);
                int size = lists[l].size();
                int idx = r.nextInt(size + 2) - (r.nextInt(12) == 0 ? 1 : 0);
                String op = "?";
                String result = "ok";
                try {
                    switch (r.nextInt(14)) {
                        case 0, 1, 2 -> {
                            op = "add " + l + " " + k;
                            lists[l].add(items[k]);
                        }
                        case 3 -> {
                            op = "addat " + l + " " + idx + " " + k;
                            lists[l].add(idx, items[k]);
                        }
                        case 4 -> {
                            op = "set " + l + " " + idx + " " + k;
                            lists[l].set(idx, items[k]);
                        }
                        case 5, 6 -> {
                            op = "rm " + l + " " + idx;
                            lists[l].remove(idx);
                        }
                        case 7 -> {
                            op = "rmitem " + l + " " + k;
                            result = String.valueOf(lists[l].remove(items[k]));
                        }
                        case 8 -> {
                            if (r.nextInt(4) == 0) {
                                op = "clear " + l;
                                lists[l].clear();
                            } else {
                                op = "sort " + l;
                                lists[l].sort(java.util.Comparator.comparingInt(i -> i.id));
                            }
                        }
                        case 9, 10 -> {
                            int v = r.nextInt(50);
                            op = "amount " + k + " " + v;
                            items[k].setAmount(v);
                        }
                        case 11 -> {
                            boolean b = r.nextBoolean();
                            op = "wield " + k + " " + b;
                            items[k].setWielded(b);
                        }
                        case 12 -> {
                            boolean b = r.nextBoolean();
                            op = "noted " + k + " " + b;
                            items[k].setNoted(b);
                        }
                        default -> {
                            int v = r.nextInt(6);
                            op = "id " + k + " " + v;
                            items[k].setId(v);
                        }
                    }
                } catch (RuntimeException e) {
                    result = e.toString().replace(' ', '_');
                }
                // writes() itself counts on a shared list, so it is read in a fixed order, once.
                out.println("il " + op + " = " + result + " " + lists[0].writes() + " " + lists[1].writes() + " " + lists[2].writes() + " "
                        + list(lists[0]) + " " + list(lists[1]) + " " + list(lists[2]));
            }
        }
    }

    static void hashOrders() {
        int[][] shapes = {{1, 60, 60}, {1, 200, 160}, {16, 4000, 9}, {1, 1000000, 300}, {32, 100000, 40}, {65536, 1 << 30, 30}, {1, 70, 70}};
        for (int[] shape : shapes) {
            out.println("cho new");
            ConcurrentHashOrder o = new ConcurrentHashOrder();
            java.util.Set<Integer> seen = new java.util.HashSet<>();
            for (int n = 0; n < shape[2]; n++) {
                int key = shape[0] * r.nextInt(shape[1]) - (shape[0] == 65536 ? 1 << 29 : 0);
                if (!seen.add(key)) {
                    continue;
                }
                String result;
                try {
                    o.putNew(key);
                    // A large order is written out every eighth put.
                    result = o.size() + (o.size() <= 48 || o.size() % 8 == 0 ? " " + o.order().toString().replace(", ", ",") : "");
                } catch (RuntimeException e) {
                    result = e.toString();
                }
                out.println("cho put " + key + " = " + result);
                if (result.startsWith("fastrsc")) {
                    break;
                }
            }
        }
    }

    static final String[] KEYS = {"a", "B", "aa", "ab", "A", "é", "z", "\uD83D\uDE00", "\uFFFF", "\uE000", "quest_1", "quest_10", "quest_2",
        "", "Z", "_", "mute_expires", "resumable_crossing", "\u00FFx", "a\uD83D\uDE00", "a\uFFFF"};

    static Object value(int type, Random r) {
        return switch (type) {
            case 0 -> r.nextInt(1000) - 500;
            case 1 -> KEYS[r.nextInt(KEYS.length)];
            case 2 -> r.nextBoolean();
            case 3 -> r.nextLong();
            case 4 -> (double) r.nextInt(100) + 0.5;
            default -> null;
        };
    }

    static String value(Object v) {
        return switch (v) {
            case null -> "n:~";
            case Integer i -> "i:" + i;
            case String s -> "s:" + hex(s);
            case Boolean b -> "b:" + b;
            case Long l -> "l:" + l;
            default -> "o:" + v;
        };
    }

    static String cache(PlayerCache c) {
        StringJoiner j = new StringJoiner(",", "[", "]");
        for (Map.Entry<String, Object> e : c.entrySet()) {
            j.add(hex(e.getKey()) + "=" + value(e.getValue()));
        }
        StringJoiner k = new StringJoiner(",", "[", "]");
        for (String key : c.keySet()) {
            k.add(hex(key));
        }
        return c.writes() + " " + c.size() + " " + k + " " + j;
    }

    static void caches() {
        for (int round = 0; round < 6; round++) {
            out.println("pc new");
            PlayerCache c = new PlayerCache();
            for (int step = 0; step < 120; step++) {
                String key = KEYS[r.nextInt(KEYS.length)];
                Object v = value(r.nextInt(round == 0 ? 5 : 6), r);
                String op;
                Object back = "-";
                switch (r.nextInt(12)) {
                    case 0, 1, 2, 3, 4 -> {
                        op = "put " + hex(key) + " " + value(v);
                        back = c.put(key, v);
                    }
                    case 5, 6 -> {
                        op = "rm " + hex(key);
                        back = c.remove(key);
                    }
                    case 7, 8 -> {
                        op = "pia " + hex(key) + " " + value(v);
                        back = c.putIfAbsent(key, v);
                    }
                    case 9 -> {
                        op = "rep " + hex(key) + " " + value(v);
                        back = c.replace(key, v);
                    }
                    case 10 -> {
                        String key2 = KEYS[r.nextInt(KEYS.length)];
                        Object v2 = value(r.nextInt(5), r);
                        // A sorted source into an empty TreeMap is built without a put; any other is put entry by entry.
                        boolean sorted = r.nextBoolean();
                        op = (sorted ? "alls " : "all ") + hex(key) + " " + value(v) + " " + hex(key2) + " " + value(v2);
                        Map<String, Object> m = sorted ? new java.util.TreeMap<>() : new java.util.LinkedHashMap<>();
                        m.put(key, v);
                        m.put(key2, v2);
                        c.putAll(m);
                    }
                    default -> {
                        if (r.nextInt(6) == 0) {
                            op = "clear";
                            c.clear();
                        } else {
                            op = "get " + hex(key);
                            back = c.get(key);
                        }
                    }
                }
                out.println("pc " + op + " = " + (back == "-" ? "-" : value(back)) + " " + cache(c));
            }
        }
    }

    static String damagers(java.util.HashMap<java.util.UUID, long[]> m) {
        StringJoiner j = new StringJoiner(",", "[", "]");
        for (Map.Entry<java.util.UUID, long[]> e : m.entrySet()) {
            j.add(e.getKey().getLeastSignificantBits() + ":" + e.getValue()[0] + ":" + e.getValue()[1]);
        }
        return j.toString();
    }

    static Npc npc(int index, int id, int x, int y) {
        NpcDef def = new NpcDef("n", "d", false, 1, true, false, 0, 0, 0, "", "", 1, 1, 0, 1, 0, 0, List.of(), 1, 1, 0, 0, 0, 0, 0, 0);
        return new Npc(index, new NpcLoc(id, x, y, x - 2, x + 2, y - 2, y + 2), def, new int[18]);
    }

    static void damagers() {
        for (int round = 0; round < 8; round++) {
            out.println("dm new");
            Npc n = npc(0, 1, 100, 500);
            long[] pool = new long[round < 4 ? 12 : 200];
            for (int i = 0; i < pool.length; i++) {
                pool[i] = switch (round % 4) {
                    case 0 -> r.nextInt(100000);
                    case 1 -> r.nextLong();
                    // Hashes that share a bin: the same low bits after the spread.
                    case 2 -> (long) r.nextInt(64) << 32 | (long) r.nextInt(64) << 16;
                    default -> (long) i << 20;
                };
            }
            for (int step = 0; step < (round < 4 ? 60 : 400); step++) {
                long hash = pool[r.nextInt(pool.length)];
                int damage = r.nextInt(30);
                int which = r.nextInt(3);
                // The large maps are written out every twelfth step.
                boolean shown = round < 4 || step % 12 == 11;
                if (which == 0) {
                    n.addCombatDamage(hash, damage);
                    out.println("dm c " + hash + " " + damage + (shown ? " = " + damagers(n.combatDamagers) : ""));
                } else if (which == 1) {
                    n.addRangeDamage(hash, damage);
                    out.println("dm r " + hash + " " + damage + (shown ? " = " + damagers(n.rangeDamagers) : ""));
                } else {
                    n.addMageDamage(hash, damage);
                    out.println("dm m " + hash + " " + damage + (shown ? " = " + damagers(n.mageDamagers) : ""));
                }
            }
        }
    }

    static void regions() {
        int[] xs = {140, 141, 143, 144, 145, 150};
        int[] ys = {524, 527, 528, 529};
        for (int round = 0; round < 6; round++) {
            out.println("rg new");
            Regions regions = new Regions();
            Player[] ps = new Player[7];
            for (int k = 0; k < ps.length; k++) {
                ps[k] = new Player("p" + k, 500 + k, 18, 14);
            }
            for (int step = 0; step < 200; step++) {
                int k = r.nextInt(ps.length);
                int x = xs[r.nextInt(xs.length)];
                int y = ys[r.nextInt(ys.length)];
                String op;
                String result = "";
                int kind = r.nextInt(10);
                if (kind < 6) {
                    op = "move " + k + " " + x + " " + y;
                    ps[k].x = x;
                    ps[k].y = y;
                    regions.moved(ps[k]);
                } else if (kind < 8) {
                    op = "rm " + k;
                    regions.remove(ps[k]);
                } else {
                    op = "at " + x + " " + y;
                    Player at = regions.playerAt(x, y);
                    Player odd = regions.playerAt(x, y, p -> p.usernameHash % 2 == 1);
                    result = (at == null ? "none" : at.username) + " " + (odd == null ? "none" : odd.username) + " "
                            + regions.playerMayStand(x, y) + " ";
                }
                StringBuilder sb = new StringBuilder(result);
                java.util.TreeSet<Integer> rs = new java.util.TreeSet<>();
                for (int a : xs) {
                    for (int b : ys) {
                        rs.add(Regions.regionOf(a, b));
                    }
                }
                for (int region : rs) {
                    sb.append(region).append(':');
                    Player first = regions.firstPlayer(region);
                    sb.append(first == null ? "none" : first.username).append('[');
                    for (Player p : regions.players(region)) {
                        sb.append(p.username).append(' ');
                    }
                    sb.append("] ");
                }
                for (Player p : ps) {
                    sb.append(p.region).append('/').append(p.countedTile).append('/').append(p.regionRemovals).append(' ');
                }
                out.println("rg " + op + " = " + sb.toString().trim());
            }
        }
    }

    static void appearances() {
        int[] odd = {0, 1, 5, 6, 0x303030, 0xffffff, 0xff0000, 0x604020, -1, Integer.MIN_VALUE, Integer.MAX_VALUE};
        for (int i = 0; i < 400; i++) {
            int[] c = new int[4];
            for (int k = 0; k < 4; k++) {
                c[k] = r.nextInt(5) == 0 ? odd[r.nextInt(odd.length)] : r.nextInt(1 << 24);
            }
            int limit = r.nextInt(4) == 0 ? Integer.MAX_VALUE : r.nextInt(50) - 2;
            fastrsc.server.model.player.NpcAppearance a = new fastrsc.server.model.player.NpcAppearance(c[0], c[1], c[2], c[3]);
            String skin;
            try {
                skin = String.valueOf(a.shownSkin(limit));
            } catch (RuntimeException e) {
                skin = e.toString();
            }
            out.println("na " + c[0] + " " + c[1] + " " + c[2] + " " + c[3] + " " + limit + " = " + a.shownHair() + " " + a.shownTop() + " "
                    + a.shownTrousers() + " " + skin);
        }
    }

    static String stock(Shop shop) {
        StringJoiner j = new StringJoiner(",", "[", "]");
        for (int i = 0; i < shop.getShopSize(); i++) {
            j.add(shop.getShopItem(i).id + "*" + shop.getShopItem(i).amount);
        }
        return j + " " + shop.priceReads + " " + shop.stockReads;
    }

    static void shops() {
        for (int round = 0; round < 14; round++) {
            boolean general = r.nextBoolean();
            int n = r.nextInt(6);
            Shop.Stock[] base = new Shop.Stock[n];
            StringJoiner j = new StringJoiner(",");
            for (int i = 0; i < n; i++) {
                base[i] = new Shop.Stock(r.nextInt(8), r.nextInt(6) == 0 ? 0 : r.nextInt(30));
                j.add(base[i].id + ":" + base[i].amount);
            }
            int buy = 80 + r.nextInt(60);
            int sell = 20 + r.nextInt(60);
            int price = r.nextInt(6);
            Shop shop = new Shop(general, 30000, buy, sell, price, base);
            out.println("sh new " + general + " " + buy + " " + sell + " " + price + " " + (n == 0 ? "-" : j.toString()));
            boolean cycled = round % 2 == 1;
            if (cycled) {
                int[] cycles = new int[n];
                StringJoiner c = new StringJoiner(",");
                for (int i = 0; i < n; i++) {
                    cycles[i] = 1 + r.nextInt(4);
                    c.add(String.valueOf(cycles[i]));
                }
                shop.onCycle(cycles);
                out.println("sh oncycle " + (n == 0 ? "-" : c.toString()));
            }
            Player[] ps = new Player[4];
            for (int k = 0; k < 4; k++) {
                ps[k] = new Player("s" + k, 900 + k, 18, 14);
                ps[k].databaseId = 100 + k;
            }
            long[] numbers = {0};
            long cycle = 0;
            long pass = 0;
            for (int step = 0; step < 220; step++) {
                int id = r.nextInt(9);
                int k = r.nextInt(4);
                String op;
                String result = "";
                switch (r.nextInt(22)) {
                    case 0, 1 -> {
                        int amount = r.nextInt(8) == 0 ? 30000 + r.nextInt(40000) : 1 + r.nextInt(6);
                        op = "add " + id + " " + amount;
                        shop.addShopItem(id, amount);
                    }
                    case 2, 3 -> {
                        int amount = 1 + r.nextInt(r.nextInt(5) == 0 ? 70000 : 8);
                        op = "remove " + id + " " + amount;
                        shop.removeShopItem(id, amount);
                    }
                    case 4, 5, 6 -> {
                        if (cycled) {
                            cycle += 1 + r.nextInt(2);
                            op = "cycle " + cycle;
                            shop.cycle(cycle);
                        } else {
                            op = "restock";
                            shop.restock();
                        }
                    }
                    case 7 -> {
                        op = "restock";
                        shop.restock();
                    }
                    case 8, 9 -> {
                        int def = r.nextInt(6) == 0 ? r.nextInt(Integer.MAX_VALUE) : r.nextInt(5000);
                        int total = r.nextInt(40);
                        boolean retro = r.nextInt(4) == 0;
                        op = "prices " + id + " " + def + " " + total + " " + retro;
                        result = shop.calcItemBuyPrice(id, def, total, retro) + " " + shop.calcItemSellPrice(id, def, total, retro) + " ";
                    }
                    case 10, 11 -> {
                        int total = r.nextInt(60);
                        int limit = 1 + r.nextInt(r.nextInt(3) == 0 ? 100000 : 60);
                        boolean retro = r.nextInt(6) == 0;
                        Shop.Pricing pr = shop.pricing(id);
                        op = "runs " + id + " " + total + " " + retro + " " + limit;
                        result = pr.count() + "/" + pr.buyBase() + "/" + pr.sellBase() + "/" + pr.stock() + " " + shop.buyRun(pr, total, retro, limit)
                                + " " + shop.sellRun(pr, total, retro, limit) + " ";
                    }
                    case 12 -> {
                        op = "reads " + id;
                        result = shop.canHoldItem(id) + " " + shop.shouldStock(id) + " " + shop.getItemCount(id) + " " + shop.getStock(id) + " "
                                + shop.getRetroStockOffset(id) + " " + shop.getFilteredSize(id - 1) + " ";
                    }
                    case 13, 14, 15, 16 -> {
                        int amount = 1 + r.nextInt(5);
                        if (r.nextInt(5) == 0) {
                            pass++;
                        }
                        op = "sold " + k + " " + id + " " + amount + " " + pass;
                        result = shop.sold(ps[k], id, amount, pass, () -> ++numbers[0]) + " ";
                        shop.addShopItem(id, amount);
                    }
                    case 17, 18, 19 -> {
                        int amount = 1 + r.nextInt(7);
                        op = "bought " + k + " " + id + " " + amount;
                        StringBuilder sb = new StringBuilder("links");
                        shop.bought(ps[k], id, amount, p -> sb.append(' ').append(p.username), (seller, number, part) -> sb.append(' ')
                                .append(seller).append(':').append(number).append(':').append(part));
                        shop.removeShopItem(id, amount);
                        result = sb.toString().replace(' ', '_') + " ";
                    }
                    default -> {
                        ps[k].removed = r.nextBoolean();
                        ps[k].departing = r.nextBoolean();
                        ps[k].committedPass = pass - r.nextInt(3);
                        op = "seller " + k + " " + ps[k].removed + " " + ps[k].departing + " " + ps[k].committedPass;
                    }
                }
                out.println("sh " + op + " = " + result + stock(shop));
            }
        }
    }

    static final class Timer extends GameEvent {
        Timer(Mob owner, String name, long ticks) {
            super(owner, name, Dedup.ALLOW_MULTIPLE, ticks);
        }

        @Override
        protected void run() {}
    }

    static String hashes(long[] h) {
        StringJoiner j = new StringJoiner(" ");
        for (long v : h) {
            j.add(Long.toHexString(v));
        }
        return j.toString();
    }

    static void op(String text) {
        out.println("dg " + text);
    }

    static Long maybeLong() {
        return r.nextInt(3) == 0 ? null : (Long) r.nextLong();
    }

    static void digests(Path dataRoot, String conf) throws Exception {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(20260112L), 1_750_000_000_000L,
                config.game().gameTick());
        Digest digest = new Digest();
        op("world " + conf);
        String[] names = {"zezima", "Abc", "abc", "\u00e9lan", "a b", "Z"};
        Player[] ps = new Player[names.length];
        List<Player> joined = new ArrayList<>();
        Npc[] npcs = new Npc[3];
        for (int i = 0; i < npcs.length; i++) {
            npcs[i] = world.registerNpc(new NpcLoc(1 + i, 120 + i, 500, 118, 125, 498, 503));
            op("npc " + (1 + i) + " " + (120 + i) + " 500");
        }
        for (int k = 0; k < ps.length; k++) {
            ps[k] = new Player(names[k], 7000 + 13 * k, 18, 14);
            op("player " + k + " " + hex(names[k]) + " " + (7000 + 13 * k));
        }
        for (int step = 0; step < 700; step++) {
            int k = r.nextInt(ps.length);
            Player p = ps[k];
            switch (r.nextInt(34)) {
                case 0 -> {
                    if (!joined.contains(p)) {
                        joined.add(p);
                        op("join " + k);
                    }
                }
                case 1 -> {
                    if (joined.size() > 2 && joined.remove(p)) {
                        op("leave " + k);
                    }
                }
                case 2, 3 -> {
                    p.index = r.nextInt(40) - 1;
                    p.x = r.nextInt(900);
                    p.y = r.nextInt(3700);
                    p.sprite = r.nextInt(10);
                    op("pos " + k + " " + p.index + " " + p.x + " " + p.y + " " + p.sprite);
                }
                case 4, 5 -> {
                    int s = r.nextInt(18);
                    p.level[s] = r.nextInt(120);
                    p.maxLevel[s] = r.nextInt(100);
                    p.xp[s] = r.nextInt(4) == 0 ? r.nextLong() : r.nextInt(20000000);
                    op("stat " + k + " " + s + " " + p.level[s] + " " + p.maxLevel[s] + " " + p.xp[s]);
                }
                case 6 -> {
                    p.fatigue = r.nextInt(150001);
                    p.combatStyle = r.nextInt(4);
                    op("vit " + k + " " + p.fatigue + " " + p.combatStyle);
                }
                case 7 -> {
                    int i = r.nextInt(14);
                    p.prayers[i] = !p.prayers[i];
                    op("pray " + k + " " + i);
                }
                case 8 -> {
                    if (r.nextInt(3) == 0) {
                        p.skullEvent = null;
                        op("skull " + k + " -");
                    } else {
                        long ticks = r.nextInt(2000) - 5;
                        p.skullEvent = new Timer(p, "Player Add Skull", ticks);
                        op("skull " + k + " " + ticks);
                    }
                }
                case 9, 10, 11 -> {
                    Item item = new Item(r.nextInt(1500), r.nextInt(5) == 0 ? r.nextInt(Integer.MAX_VALUE) : 1 + r.nextInt(100), r.nextBoolean(),
                            r.nextBoolean());
                    if (p.inventory.size() < 30) {
                        p.inventory.add(item);
                        op("inv " + k + " " + item.id + " " + item.amount + " " + item.noted + " " + item.wielded);
                    } else {
                        int i = r.nextInt(30);
                        p.inventory.remove(i);
                        op("invrm " + k + " " + i);
                    }
                }
                case 12 -> {
                    if (!p.inventory.isEmpty()) {
                        int i = r.nextInt(p.inventory.size());
                        p.inventory.remove(i);
                        op("invrm " + k + " " + i);
                    }
                }
                case 13, 14 -> {
                    int slot = r.nextInt(14);
                    if (r.nextInt(4) == 0) {
                        p.equipment[slot] = null;
                        op("worn " + k + " " + slot + " -");
                    } else {
                        p.equipment[slot] = new Item(r.nextInt(1500), 1 + r.nextInt(1000), false, true);
                        op("worn " + k + " " + slot + " " + p.equipment[slot].id + " " + p.equipment[slot].amount);
                    }
                }
                case 15, 16 -> {
                    Item item = new Item(r.nextInt(1500), 1 + r.nextInt(1 << 20), false, false);
                    p.bank.add(item);
                    op("bank " + k + " " + item.id + " " + item.amount);
                }
                case 17 -> {
                    int preset = r.nextInt(2);
                    boolean inv = r.nextBoolean();
                    int slot = r.nextInt(inv ? 30 : 14);
                    Item item = r.nextInt(5) == 0 ? null : new Item(r.nextInt(1500), 1 + r.nextInt(50), r.nextBoolean(), false);
                    (inv ? p.presetInventory : p.presetEquipment)[preset][slot] = item;
                    op("preset " + k + " " + preset + " " + (inv ? "i" : "e") + " " + slot + " "
                            + (item == null ? "-" : item.id + " " + item.amount + " " + item.noted));
                }
                case 18, 19 -> {
                    int id = r.nextInt(60);
                    int stage = r.nextInt(12) - 2;
                    p.setQuestStage(id, stage);
                    op("quest " + k + " " + id + " " + stage);
                }
                case 20 -> {
                    p.questPoints = r.nextInt(150);
                    op("qp " + k + " " + p.questPoints);
                }
                case 21 -> {
                    int id = r.nextInt(800);
                    int count = r.nextInt(5000);
                    p.putKills(id, count);
                    op("kills " + k + " " + id + " " + count);
                }
                case 22, 23, 24 -> {
                    String key = KEYS[r.nextInt(KEYS.length)];
                    Object v = value(r.nextInt(6), r);
                    p.cache.put(key, v);
                    op("cache " + k + " " + hex(key) + " " + value(v));
                }
                case 25 -> {
                    Long mute = maybeLong();
                    Long global = maybeLong();
                    Boolean shadow = r.nextInt(3) == 0 ? null : (Boolean) r.nextBoolean();
                    p.flags = new CharacterStore.UserFlags(mute, global, shadow, r.nextBoolean());
                    op("flags " + k + " " + (mute == null ? "-" : mute) + " " + (global == null ? "-" : global) + " "
                            + (shadow == null ? "-" : shadow) + " " + p.flags.mapHidden());
                }
                case 26 -> {
                    p.busy = r.nextBoolean();
                    p.accessingBank = r.nextBoolean();
                    p.sleeping = r.nextBoolean();
                    p.shop = r.nextBoolean() ? new Shop(false, 0, 100, 100, 1) : null;
                    op("flagsb " + k + " " + p.busy + " " + p.accessingBank + " " + p.sleeping + " " + (p.shop != null));
                }
                case 27 -> {
                    int kind = r.nextInt(3);
                    int i = r.nextInt(kind == 2 ? npcs.length : ps.length);
                    p.opponent = kind == 0 ? null : kind == 1 ? ps[i] : npcs[i];
                    op("opp " + k + " " + (kind == 0 ? "-" : kind == 1 ? "p" + i : "n" + i));
                }
                case 28 -> {
                    int i = r.nextInt(ps.length);
                    p.trade.active = r.nextBoolean();
                    p.trade.recipient = r.nextInt(3) == 0 ? null : ps[i];
                    op("trade " + k + " " + p.trade.active + " " + (p.trade.recipient == null ? "-" : i));
                }
                case 29 -> {
                    int i = r.nextInt(ps.length);
                    p.duel.active = r.nextBoolean();
                    p.duel.recipient = r.nextInt(3) == 0 ? null : ps[i];
                    op("duel " + k + " " + p.duel.active + " " + (p.duel.recipient == null ? "-" : i));
                }
                case 30 -> {
                    int n = r.nextInt(6) - 2;
                    if (n == -2) {
                        p.menuHandler = null;
                        op("menu " + k + " none");
                    } else {
                        String[] options = n == -1 ? null : new String[n];
                        StringJoiner j = new StringJoiner(",");
                        for (int i = 0; i < n; i++) {
                            options[i] = r.nextInt(5) == 0 ? null : KEYS[r.nextInt(KEYS.length)];
                            j.add(options[i] == null ? "~" : hex(options[i]));
                        }
                        p.menuHandler = new MenuHandler() {
                            @Override
                            public String[] getOptions() {
                                return options;
                            }

                            @Override
                            public String getOption(int index) {
                                return null;
                            }

                            @Override
                            public void handleReply(int option, String reply) {}
                        };
                        op("menu " + k + " " + (n == -1 ? "null" : n == 0 ? "empty" : j.toString()));
                    }
                }
                case 31 -> {
                    int kind = r.nextInt(3);
                    int i = r.nextInt(kind == 2 ? npcs.length : ps.length);
                    boolean event = r.nextInt(4) != 0;
                    p.following = kind == 0 ? null : kind == 1 ? ps[i] : npcs[i];
                    p.followEvent = event ? new Timer(p, "Following", 1) : null;
                    op("follow " + k + " " + (kind == 0 ? "-" : kind == 1 ? "p" + i : "n" + i) + " " + event);
                }
                case 32 -> {
                    int n = r.nextInt(npcs.length);
                    int kind = r.nextInt(3);
                    npcs[n].opponent = kind == 0 ? null : kind == 1 ? ps[k] : npcs[(n + 1) % npcs.length];
                    npcs[n].sprite = r.nextInt(10);
                    op("nopp " + n + " " + (kind == 0 ? "-" : kind == 1 ? "p" + k : "n" + (n + 1) % npcs.length) + " " + npcs[n].sprite);
                }
                default -> {
                    world.advanceTick();
                    op("tick");
                }
            }
            if (step % 9 == 8) {
                op("compute = " + hashes(digest.compute(world, joined, List.of(), null)));
            }
            if (step % 50 == 49) {
                op("saved " + k + " = " + hashes(digest.saved(world, p)));
                op("dumpsha = " + java.util.HexFormat.of().formatHex(java.security.MessageDigest.getInstance("SHA-256")
                        .digest(digest.dump(world, joined, List.of(), null).getBytes(StandardCharsets.UTF_8))));
            }
        }
        for (int k = 0; k < ps.length; k++) {
            op("saved " + k + " = " + hashes(digest.saved(world, ps[k])));
        }
        op("compute = " + hashes(digest.compute(world, joined, List.of(), null)));
        op("dump = " + digest.dump(world, joined, List.of(), null));
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        itemLists();
        hashOrders();
        caches();
        damagers();
        regions();
        appearances();
        shops();
        for (String conf : new String[] {"uranium.conf", "rsccabbage.conf"}) {
            digests(Path.of(args[0]), conf);
        }
        out.flush();
        System.exit(0);
    }
}
