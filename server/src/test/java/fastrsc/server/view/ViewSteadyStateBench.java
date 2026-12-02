package fastrsc.server.view;

import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Walking;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Random;
import java.util.zip.CRC32;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * The view update phase of a world held at 2,000 players, in µs a tick: 40 crowds of 50 about spots 16 tiles square,
 * each player stepping a tile on 3 ticks in 10 (its appearance changed with it, as an unskulled player's step makes
 * it), one in 2,000 a tick moving to another spot; 1 in 100 dropping an item a tick, each drop gone after 280 ticks or
 * taken sooner, over 3,000 items nobody owns. The players are made and moved in a fixed order from a fixed seed, so the
 * bytes the phase sends are the same in every build: the bench prints their CRC beside the game thread's CPU times, the best of a few
 * batches of ticks once compiled; then profiles as many ticks again into {@code build/reports/view-steady.jfr}. Tagged {@code soak}, so it runs only in {@code soakTest}. Needs
 * {@code -Dfastrsc.dataRoot}.
 */
@Tag("soak")
class ViewSteadyStateBench {

    private static final int SPOTS = 40;
    private static final int CROWD = 50;
    private static final int WARM = 400;
    private static final int TICKS = 300;
    private static final int ROUNDS = 5;
    private static final int DROP_TICKS = 280;
    private static final java.lang.management.ThreadMXBean CPU = java.lang.management.ManagementFactory.getThreadMXBean();

    @Test
    void costPerTickOfTheViewUpdates() throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, config.game().gameTick());
        world.populate();
        SkillTable skills = SkillTable.of(config);
        var profile = fastrsc.server.protocol.ClientProfile.of(10010,
                new fastrsc.server.protocol.ClientProfile.LoginLimits(1289, 793, 1188, 213, 228, 40, false), false);
        Random r = new Random(7);
        int[][] spots = new int[SPOTS][];
        for (int s = 0; s < SPOTS; s++) {
            spots[s] = new int[] {64 + r.nextInt(600), 432 + r.nextInt(320)};
        }
        for (int i = 0; i < 3_000; i++) {
            int[] at = spots[r.nextInt(SPOTS)];
            world.placeItem(10 + r.nextInt(30), 1, false, null, at[0] - 8 + r.nextInt(32), at[1] - 8 + r.nextInt(32));
        }
        Walking walking = new Walking(world);
        List<Player> players = new ArrayList<>();
        int[] home = new int[SPOTS * CROWD];
        for (int i = 0; i < SPOTS * CROWD; i++) {
            Player p = new Player("steady" + i, 10_000 + i, skills.count(), 0);
            p.index = i;
            home[i] = i / CROWD;
            p.x = spots[home[i]][0] + r.nextInt(16);
            p.y = spots[home[i]][1] + r.nextInt(16);
            p.loggedIn = true;
            p.profile = profile;
            System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
            world.regions.moved(p);
            players.add(p);
        }
        ViewUpdater view = new ViewUpdater(world);
        ArrayDeque<GroundItem> drops = new ArrayDeque<>();
        ArrayDeque<Long> dropped = new ArrayDeque<>();
        for (int t = 0; t < WARM; t++) {
            tick(world, view, walking, players, home, spots, r, drops, dropped, null);
        }
        double best = Double.MAX_VALUE;
        double bestMedian = Double.MAX_VALUE;
        CRC32 crc = new CRC32();
        for (int round = 0; round < ROUNDS; round++) {
            long[] times = new long[TICKS];
            for (int t = 0; t < TICKS; t++) {
                times[t] = tick(world, view, walking, players, home, spots, r, drops, dropped, crc);
            }
            double mean = Arrays.stream(times).average().orElse(0) / 1e3;
            Arrays.sort(times);
            best = Math.min(best, mean);
            bestMedian = Math.min(bestMedian, times[TICKS / 2] / 1e3);
        }
        // Then a profile of as many ticks again, sampled each millisecond, beside the test results.
        Path jfr = Path.of("build", "reports", "view-steady.jfr");
        Files.createDirectories(jfr.getParent());
        try (jdk.jfr.Recording rec = new jdk.jfr.Recording(jdk.jfr.Configuration.getConfiguration("profile"))) {
            rec.enable("jdk.ExecutionSample").withPeriod(java.time.Duration.ofMillis(1));
            rec.start();
            for (int t = 0; t < ROUNDS * TICKS; t++) {
                tick(world, view, walking, players, home, spots, r, drops, dropped, null);
            }
            rec.stop();
            rec.dump(jfr);
        }
        System.out.printf("view updates, %d players, %d items on the ground: best mean %.1f µs of CPU a tick, best median %.1f µs; bytes crc %08x%n",
                players.size(), world.ground.count(), best, bestMedian, crc.getValue());
    }

    /** One tick: the moves and drops, then the update phase timed, its bytes into {@code crc}, then the cleanup. */
    private static long tick(GameWorld world, ViewUpdater view, Walking walking, List<Player> players, int[] home, int[][] spots,
            Random r, ArrayDeque<GroundItem> drops, ArrayDeque<Long> dropped, CRC32 crc) {
        long now = world.tick();
        while (!dropped.isEmpty() && dropped.peekFirst() + DROP_TICKS <= now) {
            dropped.pollFirst();
            world.unregisterItem(drops.pollFirst());
        }
        for (int i = 0; i < players.size(); i++) {
            Player p = players.get(i);
            int roll = r.nextInt(2_000);
            if (roll == 0) {
                home[i] = r.nextInt(SPOTS);
                walking.teleport(p, spots[home[i]][0] + r.nextInt(16), spots[home[i]][1] + r.nextInt(16), false);
            } else if (roll < 600) {
                int[] spot = spots[home[i]];
                int x = Math.clamp(p.x + r.nextInt(3) - 1, spot[0], spot[0] + 15);
                int y = Math.clamp(p.y + r.nextInt(3) - 1, spot[1], spot[1] + 15);
                if (x != p.x || y != p.y) {
                    p.sprite = r.nextInt(8);
                    p.spriteChanged = true;
                    walking.setLocation(p, x, y);
                }
            }
            if (r.nextInt(100) == 0) {
                drops.addLast(world.placeItem(10 + r.nextInt(30), 1, false, p, p.x, p.y));
                dropped.addLast(now);
            }
            if (p.appearanceChanged) {
                p.appearanceId++;
            }
        }
        if (!drops.isEmpty() && r.nextInt(2) == 0) {
            GroundItem taken = drops.peekLast();
            if (!taken.removed) {
                world.unregisterItem(taken);
            }
        }
        long t0 = CPU.getCurrentThreadCpuTime();
        view.startUpdates();
        for (Player p : players) {
            view.sendUpdatePackets(p);
        }
        long t1 = CPU.getCurrentThreadCpuTime();
        for (Player p : players) {
            byte[] b = p.out.take();
            if (crc != null) {
                crc.update(b);
            }
            p.hasMoved = false;
            p.spriteChanged = false;
            p.appearanceChanged = false;
            p.teleporting = false;
        }
        world.advanceTick();
        return t1 - t0;
    }
}
