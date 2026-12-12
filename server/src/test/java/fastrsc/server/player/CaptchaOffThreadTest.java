package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Outbound;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;

/**
 * A generated sleep word is drawn and encoded off the game thread: the draws are made where the screen is sent, in
 * upstream's order, and the frame goes out in its place among the tick's others, so every byte is what drawing it there
 * sends. Needs {@code -Dfastrsc.dataRoot}.
 */
class CaptchaOffThreadTest {

    /** Runs nothing until told: what the game thread left for the renderers. */
    private static final class Held implements Executor {
        final ArrayDeque<Runnable> waiting = new ArrayDeque<>();

        @Override
        public synchronized void execute(Runnable r) {
            waiting.add(r);
        }

        synchronized void runAll() {
            for (Runnable r; (r = waiting.poll()) != null; ) {
                r.run();
            }
        }
    }

    private static Sleep sleep(GameWorld world, Executor renderers) {
        // Every call draws, as upstream's: no interval between a sleeping player's words (D-sleepword-rate).
        SleepwordSettings u = SleepwordSettings.UPSTREAM;
        Sleep s = new Sleep(world, TestWorld.dataRoot(), List.of(), new SleepwordSettings(u.customStrategy(), u.authenticStrategy(),
                u.words(), u.checkGenerated(), u.cache(), u.cacheVariants(), u.cacheFiles(), 0));
        ((Captcha) s.captcha()).renderOn(renderers);
        return s;
    }

    private static List<Player> players(GameWorld world, int n) {
        List<Player> ps = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            Player p = TestWorld.player(world, "sleeper" + i, i + 1, 120, 648);
            p.profile = ClientProfile.of(10009, ClientProfile.LoginLimits.NONE, false);
            ps.add(p);
        }
        return ps;
    }

    /** {@code ticks} ticks of each player's sleep screens among other frames, each tick's bytes as taken. */
    private static List<byte[]> run(Executor renderers, int players, int ticks) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Sleep sleep = sleep(world, renderers);
        List<Player> ps = players(world, players);
        List<byte[]> out = new ArrayList<>();
        for (int t = 0; t < ticks; t++) {
            for (int k = 0; k < ps.size(); k++) {
                Player p = ps.get(k);
                p.send(new Outbound.ServerMessage(0, 3, "before " + t));
                for (int j = 0; j <= (t + k) % 3; j++) {
                    sleep.enterSleep(p);
                }
                p.send(new Outbound.ServerMessage(0, 3, "after " + t));
            }
            for (Player p : ps) {
                out.add(p.out.take());
            }
        }
        return out;
    }

    @Test
    void pooled_sleep_screens_send_the_bytes_drawing_them_in_place_sends() throws Exception {
        List<byte[]> serial = run(Runnable::run, 40, 6);
        java.util.concurrent.ExecutorService pool = java.util.concurrent.Executors.newFixedThreadPool(4);
        try {
            List<byte[]> pooled = run(pool, 40, 6);
            assertEquals(serial.size(), pooled.size());
            int pngs = 0;
            for (int i = 0; i < serial.size(); i++) {
                assertArrayEquals(serial.get(i), pooled.get(i), "take " + i);
                pngs += count(serial.get(i), new byte[] {(byte) 0x89, 'P', 'N', 'G'});
            }
            assertTrue(pngs >= 40 * 6, pngs + " rendered images");
        } finally {
            pool.shutdown();
        }
    }

    @Test
    void a_screen_lands_in_the_tick_it_was_sent_in_however_late_its_render() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = players(world, 1).getFirst();
        Held held = new Held();
        Sleep sleep = sleep(world, held);
        p.send(new Outbound.ServerMessage(0, 3, "first"));
        sleep.enterSleep(p);
        p.send(new Outbound.ServerMessage(0, 3, "second"));
        assertFalse(p.out.isEmpty());
        Thread late = Thread.ofPlatform().start(() -> {
            try {
                Thread.sleep(200);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
            held.runAll();
        });
        byte[] tick = p.out.take();
        late.join(TimeUnit.SECONDS.toMillis(10));
        p.send(new Outbound.ServerMessage(0, 3, "next tick"));
        byte[] next = p.out.take();

        GameWorld again = TestWorld.of("uranium.conf");
        Player q = players(again, 1).getFirst();
        Sleep inPlace = sleep(again, Runnable::run);
        q.send(new Outbound.ServerMessage(0, 3, "first"));
        inPlace.enterSleep(q);
        q.send(new Outbound.ServerMessage(0, 3, "second"));
        assertArrayEquals(q.out.take(), tick);
        q.send(new Outbound.ServerMessage(0, 3, "next tick"));
        assertArrayEquals(q.out.take(), next);
        assertEquals(0, count(next, new byte[] {(byte) 0x89, 'P', 'N', 'G'}));
    }

    @Test
    void the_game_thread_only_draws_lots_and_renders_nothing() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        List<Player> ps = players(world, 50);
        Held held = new Held();
        Sleep sleep = sleep(world, held);
        for (int i = 0; i < 500; i++) {
            sleep.enterSleep(ps.get(i % ps.size()));
        }
        // Every one of the 500 images is left to the renderers: none was drawn or encoded where it was sent.
        assertEquals(500, held.waiting.size());
        held.runAll();
        for (Player p : ps) {
            assertEquals(10, count(p.out.take(), new byte[] {(byte) 0x89, 'P', 'N', 'G'}));
        }
    }

    private static int count(byte[] in, byte[] what) {
        int n = 0;
        for (int i = 0; i + what.length <= in.length; i++) {
            if (Arrays.equals(in, i, i + what.length, what, 0, what.length)) {
                n++;
            }
        }
        return n;
    }
}
