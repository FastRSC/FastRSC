package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import java.lang.management.ManagementFactory;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What the world feed costs a tick at 2,000 players and every NPC of the Uranium world: the game thread's share (the
 * sample at the cleanup, against the cleanup's own walk without it) in time and bytes allocated, and the feed thread's
 * (the diff and the frame). Three loads: everyone walking, a tenth of the NPCs moving and some hits; a tenth of the
 * players walking; nothing moving. Prints a table; tagged {@code soak}, so it runs only in {@code soakTest}. Needs
 * {@code -Dfastrsc.dataRoot}.
 */
@Tag("soak")
class WorldFeedCostBench {

    private static final int PLAYERS = 2_000;
    private static final int WARM = 2_000;
    private static final int TICKS = 3_000;

    @Test
    void costPerTick() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        List<Player> players = new ArrayList<>();
        Random r = new Random(1);
        for (int i = 0; i < PLAYERS; i++) {
            Player p = TestWorld.player(world, "p" + i, i, 60 + r.nextInt(600), 100 + r.nextInt(3000));
            p.resetWornItems();
            players.add(p);
        }
        int npcs = 0;
        for (int i = 0; i < world.npcCount; i++) {
            npcs += world.npcs[i] != null ? 1 : 0;
        }
        StringBuilder out = new StringBuilder();
        out.append(String.format("world feed cost: %d players, %d NPCs, %d ground items; %d ticks measured after %d%n", PLAYERS, npcs,
                world.ground.count(), TICKS, WARM));
        long calibration = 0;
        for (int i = 0; i < 10_000; i++) {
            long a0 = allocated();
            calibration += allocated() - a0;
        }
        calibration /= 10_000;
        out.append(String.format("bytes allocated net of the counter's own %d a read%n", calibration));
        out.append(String.format("%-34s %12s %12s %14s %12s %12s %12s%n", "load", "cleanup µs", "cleanup+feed µs", "feed alloc B",
                "feed thr µs", "thr alloc B", "frame B"));
        for (double walking : new double[] {1.0, 0.1, 0.0}) {
            WorldFeed feed = new WorldFeed(new WorldFeed.Identity(1, "authentic", "1", 1), line -> {});
            FeedRecorder recorder = feed.recorder(world);
            WorldFeed.Reader reader = feed.subscribe(4);
            long[] base = new long[1];
            long[] withFeed = new long[2];
            long[] thread = new long[3];
            for (int t = 0; t < WARM + TICKS; t++) {
                boolean measured = t >= WARM;
                change(world, players, r, walking, t);
                long b0 = System.nanoTime();
                cleanupWalk(world, players, null);
                long b1 = System.nanoTime();
                change(world, players, r, walking, t);
                long a0 = allocated();
                long f0 = System.nanoTime();
                if (recorder.begin(t)) {
                    cleanupWalk(world, players, recorder);
                    recorder.end();
                }
                long f1 = System.nanoTime();
                long a1 = allocated();
                long s0 = System.nanoTime();
                feed.step();
                long s1 = System.nanoTime();
                long a2 = allocated();
                byte[] frame = null;
                for (byte[] f; (f = reader.frames.poll()) != null; ) {
                    frame = f;
                }
                if (measured) {
                    base[0] += b1 - b0;
                    withFeed[0] += f1 - f0;
                    withFeed[1] += a1 - a0 - calibration;
                    thread[0] += s1 - s0;
                    thread[1] += a2 - a1 - calibration;
                    thread[2] += frame == null ? 0 : frame.length;
                }
            }
            String load = walking == 1.0 ? "all walking, 10% NPCs, some hits" : walking == 0.1 ? "10% walking, 10% NPCs" : "nothing moving";
            out.append(String.format("%-34s %12.1f %12.1f %14d %12.1f %12d %12d%n", load, base[0] / 1e3 / TICKS, withFeed[0] / 1e3 / TICKS,
                    withFeed[1] / TICKS, thread[0] / 1e3 / TICKS, thread[1] / TICKS, thread[2] / TICKS));
            assertTrue(recorder.dropped() == 0, "no sample dropped: the bench steps the feed each tick");
            if (walking == 0.0) {
                WorldFeed.Reader late = feed.subscribe(4);
                long s0 = System.nanoTime();
                recorder.begin(WARM + TICKS);
                cleanupWalk(world, players, recorder);
                recorder.end();
                feed.step();
                long s1 = System.nanoTime();
                out.append(String.format("a full snapshot, a new reader's first frame: %d bytes, the sample and its encoding %.1f ms%n",
                        late.frames.poll().length, (s1 - s0) / 1e6));
            }
        }
        System.out.print(out);
    }

    /**
     * The tick's changes: {@code walking} of the players step, as do a tenth of the NPCs, and with everyone walking a
     * fiftieth of the players take a hit and chat. The second call of a tick repeats the first's draws on the same mobs.
     */
    private static void change(GameWorld world, List<Player> players, Random r, double walking, int t) {
        int stride = walking == 0 ? Integer.MAX_VALUE : (int) Math.round(1 / walking);
        for (int i = 0; i < players.size(); i++) {
            Player p = players.get(i);
            if (i % stride == t % stride) {
                p.x += (t & 1) == 0 ? 1 : -1;
                p.hasMoved = true;
                p.sprite = (t & 1) == 0 ? 2 : 6;
            }
            if (walking == 1.0 && i % 50 == t % 50) {
                p.damageUpdate = 1;
                p.level[3] = 10 - (t % 3);
                p.chat = Mob.ChatLine.typed("hello", null, false);
            }
        }
        if (walking > 0) {
            for (int i = t % 10; i < world.npcCount; i += 10) {
                Npc n = world.npcs[i];
                if (n != null) {
                    n.x += (t / 10 & 1) == 0 ? 1 : -1;
                    n.hasMoved = true;
                }
            }
        }
    }

    /** The cleanup's walk of every player and NPC slot, the flags reset, with the recorder's sample when given. */
    private static void cleanupWalk(GameWorld world, List<Player> players, FeedRecorder recorder) {
        for (Player p : players) {
            if (recorder != null) {
                recorder.player(p);
            }
            p.hasMoved = false;
            p.spriteChanged = false;
            p.appearanceChanged = false;
            p.teleporting = false;
            p.chat = null;
            p.pluginChat = false;
            p.projectile = null;
            p.damageUpdate = Mob.NO_DAMAGE;
            p.actionBubble = -1;
            p.hpUpdate = -1;
        }
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (recorder != null) {
                recorder.npc(i, n);
            }
            if (n != null) {
                n.hasMoved = false;
                n.spriteChanged = false;
                n.teleporting = false;
                n.damageUpdate = Mob.NO_DAMAGE;
                n.chat = null;
                n.pluginChat = false;
                n.projectile = null;
            }
        }
    }

    private static long allocated() {
        return ((com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean()).getCurrentThreadAllocatedBytes();
    }
}
