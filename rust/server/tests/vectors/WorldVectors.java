import fastrsc.server.digest.Digest;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Npc;
import fastrsc.server.model.Regions;
import fastrsc.server.npc.NpcStatRestore;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.ItemLoc;
import fastrsc.world.spawn.NpcLoc;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;

/**
 * Runs a world script against the Java server's own {@code GameWorld}, populated and with no player, and writes what
 * happened, which tests/world.rs holds the Rust world to line by line: NPCs killed, unregistered, respawned and
 * registered into freed indices, ground items taken, dropped and respawned, NPC stats restored, and after each the
 * region lists' orders, the removal log and the digest.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/WorldVectors.java run <data root>
 * rust/server/tests/vectors/world-uranium.script > rust/server/tests/vectors/world-uranium.txt}; {@code fuzz <data root>
 * <conf> <seed> <ops>} writes a script.
 */
public final class WorldVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static PrintStream out;
    static GameWorld world;
    static NpcStatRestore statRestore;
    static final Digest digest = new Digest();

    static GameWorld build(Path dataRoot, String conf) throws Exception {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        GameWorld w = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(SEED), CLOCK_ORIGIN,
                config.game().gameTick());
        statRestore = new NpcStatRestore(w);
        w.npcRegistered = statRestore::spawned;
        w.populate();
        w.npcRespawned = statRestore::respawned;
        w.npcStatSet = statRestore::resyncStat;
        return w;
    }

    static void tick() {
        world.events.runNonPlayer();
        statRestore.process();
        world.events.cleanup();
        world.advanceTick();
    }

    static Npc npc(String s) {
        int i = Integer.parseInt(s);
        return i < world.npcs.length ? world.npcs[i] : null;
    }

    static void exec(Path dataRoot, String[] a) throws Exception {
        switch (a[0]) {
            case "world" -> world = build(dataRoot, a[1]);
            case "tick" -> tick();
            case "ticks" -> {
                for (int i = Integer.parseInt(a[1]); i > 0; i--) {
                    tick();
                }
            }
            case "kill" -> {
                Npc n = npc(a[1]);
                if (n != null) {
                    world.removeNpc(n);
                }
            }
            case "unreg" -> {
                Npc n = npc(a[1]);
                if (n != null) {
                    world.unregisterNpc(n);
                }
            }
            case "spawn" -> {
                int x = Integer.parseInt(a[2]);
                int y = Integer.parseInt(a[3]);
                Npc n = world.registerNpc(new NpcLoc(Integer.parseInt(a[1]), x, y, x - 2, x + 2, y - 2, y + 2));
                out.println("spawn " + n.index);
            }
            case "now" -> {
                Npc n = npc(a[1]);
                out.println("now " + a[1] + " " + (n == null ? "none" : world.respawnNow(n)));
            }
            case "level" -> {
                Npc n = npc(a[1]);
                if (n != null) {
                    n.level[Integer.parseInt(a[2])] = Integer.parseInt(a[3]);
                }
            }
            case "resync" -> {
                Npc n = npc(a[1]);
                if (n != null) {
                    statRestore.resyncStat(n);
                }
            }
            case "take" -> {
                List<GroundItem> l = world.ground.at(Integer.parseInt(a[1]), Integer.parseInt(a[2]));
                int k = Integer.parseInt(a[3]);
                if (l == null || k >= l.size()) {
                    out.println("take none");
                } else {
                    GroundItem g = l.get(k);
                    world.unregisterItem(g);
                    out.println("take " + g.id + " " + g.amount + " " + g.removed);
                }
            }
            case "drop" -> world.dropItem(Integer.parseInt(a[1]), Integer.parseInt(a[2]), false, null, Integer.parseInt(a[3]),
                    Integer.parseInt(a[4]), false, Long.parseLong(a[5]));
            case "npc" -> {
                Npc n = npc(a[1]);
                if (n == null) {
                    out.println("npc " + a[1] + " none");
                } else {
                    StringBuilder sb = new StringBuilder("npc " + a[1] + " index=" + n.index + " id=" + n.id + " at=" + n.x + "," + n.y
                            + " removed=" + n.removed + " respawn=" + world.respawnTicks(n) + " idle=" + statRestore.idle(n)
                            + " level=");
                    for (int i = 0; i < 5; i++) {
                        sb.append(n.level[i]).append('/').append(n.maxLevel[i]).append(i < 4 ? "," : "");
                    }
                    out.println(sb);
                }
            }
            case "region" -> {
                int r = Regions.regionOf(Integer.parseInt(a[1]), Integer.parseInt(a[2]));
                StringBuilder sb = new StringBuilder("region " + r + " npcs");
                for (Npc n = world.regions.firstNpc(r); n != null; n = world.regions.next(n)) {
                    sb.append(' ').append(n.index);
                }
                sb.append(" items");
                List<GroundItem> items = world.regions.items(r);
                long[] cells = world.regions.itemCells(r);
                long[] times = world.regions.itemTimes(r);
                for (int i = 0; i < items.size(); i++) {
                    GroundItem g = items.get(i);
                    sb.append(' ').append(g.id).append('@').append(g.x).append(',').append(g.y).append('*').append(g.amount)
                            .append('#').append(g.placed).append('/').append(Long.toHexString(cells[i])).append('/').append(times[i]);
                }
                sb.append(" placed ").append(world.regions.itemsPlaced(r));
                out.println(sb);
            }
            case "removals" -> {
                long n = world.regions.itemRemovals();
                StringBuilder sb = new StringBuilder("removals " + n);
                for (long k = Math.max(0, n - 4); k < n; k++) {
                    GroundItem g = world.regions.removedItem(k);
                    sb.append(' ').append(g.id).append('@').append(g.x).append(',').append(g.y).append('/')
                            .append(Long.toHexString(world.regions.removedItemCell(k)));
                }
                out.println(sb);
            }
            case "digest" -> {
                long[] h = digest.compute(world, List.of(), List.of(), null);
                StringBuilder sb = new StringBuilder("digest " + world.tick());
                for (long v : h) {
                    sb.append(' ').append(Long.toHexString(v));
                }
                out.println(sb);
            }
            case "dump" -> out.println("dump " + java.util.HexFormat.of().formatHex(java.security.MessageDigest.getInstance("SHA-256")
                    .digest(digest.dump(world, List.of(), List.of(), null).getBytes(StandardCharsets.UTF_8))));
            default -> throw new IllegalArgumentException(String.join(" ", a));
        }
    }

    static void fuzz(Path dataRoot, String conf, long seed, int ops) throws Exception {
        world = build(dataRoot, conf);
        Random r = new Random(seed);
        out.println("world " + conf);
        List<Integer> pool = new ArrayList<>();
        for (int i = 0; i < 40; i++) {
            pool.add(r.nextInt(world.npcCount));
        }
        // Neighbours in the list, which share regions.
        for (int i = 0; i < 12; i++) {
            pool.add(Math.min(world.npcCount - 1, pool.get(i) + 1 + r.nextInt(3)));
        }
        List<ItemLoc> spawns = world.image.spawns().groundItems();
        List<int[]> tiles = new ArrayList<>();
        for (int i = 0; i < 30; i++) {
            ItemLoc l = spawns.get(r.nextInt(spawns.size()));
            tiles.add(new int[] {l.x(), l.y()});
        }
        for (int i = 0; i < 6; i++) {
            int[] t = tiles.get(i);
            tiles.add(new int[] {t[0] + r.nextInt(3) - 1, t[1] + r.nextInt(3) - 1});
        }
        out.println("digest");
        out.println("dump");
        for (int i = 0; i < ops; i++) {
            int idx = r.nextInt(20) == 0 ? r.nextInt(world.npcCount + 3) : pool.get(r.nextInt(pool.size()));
            int[] t = tiles.get(r.nextInt(tiles.size()));
            int k = r.nextInt(100);
            if (k < 22) {
                out.println("tick");
            } else if (k < 34) {
                out.println("ticks " + (1 + r.nextInt(r.nextInt(4) == 0 ? 120 : 12)));
            } else if (k < 46) {
                out.println("kill " + idx);
            } else if (k < 48) {
                out.println("unreg " + idx);
            } else if (k < 52) {
                Npc n = world.npcs[pool.get(r.nextInt(pool.size()))];
                out.println("spawn " + n.id + " " + n.loc.startX() + " " + n.loc.startY());
            } else if (k < 54) {
                out.println("now " + idx);
            } else if (k < 61) {
                out.println("level " + idx + " " + r.nextInt(5) + " " + r.nextInt(12));
            } else if (k < 64) {
                out.println("resync " + idx);
            } else if (k < 74) {
                out.println("take " + t[0] + " " + t[1] + " " + r.nextInt(2));
            } else if (k < 80) {
                out.println("drop " + (10 + r.nextInt(5)) + " " + (1 + r.nextInt(3)) + " " + t[0] + " " + t[1] + " " + r.nextInt(40));
            } else if (k < 87) {
                out.println("npc " + idx);
            } else if (k < 93) {
                Npc n = world.npcs[pool.get(r.nextInt(pool.size()))];
                out.println(r.nextBoolean() ? "region " + n.loc.startX() + " " + n.loc.startY() : "region " + t[0] + " " + t[1]);
            } else if (k < 96) {
                out.println("removals");
            } else {
                out.println("digest");
            }
            if (i % 20 == 19) {
                out.println("digest");
            }
        }
        for (int idx : pool) {
            out.println("npc " + idx);
        }
        for (int[] t : tiles) {
            out.println("region " + t[0] + " " + t[1]);
        }
        out.println("removals");
        out.println("digest");
        out.println("dump");
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        // The world's log, each line without its "[name] tick n: ".
        System.setErr(new PrintStream(new java.io.OutputStream() {
            private final java.io.ByteArrayOutputStream line = new java.io.ByteArrayOutputStream();

            @Override
            public void write(int b) {
                if (b != '\n') {
                    line.write(b);
                    return;
                }
                String text = line.toString(StandardCharsets.UTF_8);
                line.reset();
                int at = text.indexOf("] tick ");
                out.println("log " + text.substring(text.indexOf(": ", at) + 2));
            }
        }, true, StandardCharsets.UTF_8));
        Path dataRoot = Path.of(args[1]);
        if (args[0].equals("fuzz")) {
            fuzz(dataRoot, args[2], Long.parseLong(args[3]), Integer.parseInt(args[4]));
        } else {
            for (String line : Files.readAllLines(Path.of(args[2]))) {
                out.println("> " + line);
                exec(dataRoot, line.split(" "));
            }
        }
        out.flush();
        System.exit(0);
    }
}
