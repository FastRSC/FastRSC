package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.HostedGenerator;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What a watch of a hosted bot costs its world's game thread a tick, and what it sends its watcher ({@link BotWatch},
 * docs/hosted-engine.md §13): a world of 200 seats, each sent its levels each tick and a message every fifth, one of them
 * watched, its engine sending its turn each tick. The watcher's bytes a tick are held to a bound far above them; in the
 * soak tier, the world's tick ends are timed with the watcher and without, and the watch's own count of the game thread's
 * time is printed and held to a bound.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
class BotWatchCostTest {

    private static final int SEATS = 200;
    private static final int TICKS = 6_000;

    /**
     * The median ns a tick's end took, the median of the watch's own ns of the game thread a tick, and the watcher's bytes
     * a tick. Medians, so a tick the runner's scheduler or a collection stretched does not count as the watch's.
     */
    private static double[] run(boolean watched) throws InterruptedException {
        EngineLinks hub = new EngineLinks(line -> {});
        List<NetEvent> events = new ArrayList<>();
        EngineWorld world = hub.attach(3, 640, events::add, () -> 1, new EngineWorld.Hooks() {
            public int clientVersion() {
                return 10009;
            }

            public byte[] limits() {
                return new byte[0];
            }

            public boolean self(Connection c, int[] out) {
                out[0] = ((HostedSeat) c).id;
                out[1] = 130;
                out[2] = 650;
                out[3] = 0;
                return true;
            }

            public void log(String line) {}
        });
        EngineLink link = hub.open(HostedWire.Trusted.grant(), new EngineLink.Peer() {
            public void write(byte[] bytes) {}

            public void close() {}
        }, -1, -1);
        HostedWire.EngineEnd engine = new HostedWire.EngineEnd();
        feed(link, engine, EngineFrames.HELLO, new EngineFrames.Out().u16(EngineFrames.PROTOCOL));
        List<HostedSeat> seats = new ArrayList<>();
        for (int i = 1; i <= SEATS; i++) {
            byte[] open = new EngineFrames.Out().str("bot" + i).str("Token").str("").u16(0xFF).toByteArray();
            feed(link, engine, EngineFrames.COMMANDS, new EngineFrames.Out().u16(3).u32(1).u32(1).u8(EngineFrames.OPEN).u32(i).u16(open.length)
                    .bytes(open, 0, open.length));
            HostedSeat s = (HostedSeat) ((NetEvent.Accepted) events.get(events.size() - 2)).connection();
            s.write(new byte[] {(byte) 0x40});
            seats.add(s);
        }
        AtomicLong bytes = new AtomicLong();
        BotWatch.Watcher w = watched ? hub.watch().watch((e, json) -> bytes.addAndGet(json.length() + e.length() + 12), "login", "bot7") : null;
        Outbox o = new Outbox();
        o.plain(Codecs.Framing.CUSTOM, HostedGenerator.INSTANCE);
        long[] took = new long[TICKS - TICKS / 2];
        long[] gameTook = new long[took.length];
        int counted = 0;
        byte[] cpu = new EngineFrames.Out().u8(EngineFrames.TURN_RAN).u32(9000).u32(300000).toByteArray();
        for (int t = 0; t < TICKS; t++) {
            for (HostedSeat s : seats) {
                o.send(new Outbound.Stats(new int[] {3, 10}, new int[] {5, 10}, new long[] {1000 + t, 1154}, 7, false, 0));
                if ((t + s.id) % 5 == 0) {
                    o.send(new Outbound.ServerMessage(0, 0, "You catch a shrimp"));
                }
                s.write(o.take());
            }
            if (watched) {
                feed(link, engine, EngineFrames.COMMANDS, new EngineFrames.Out().u16(3).u32(1).u32(1).u8(EngineFrames.CPU).u32(7).u16(cpu.length)
                        .bytes(cpu, 0, cpu.length));
            }
            if (t == TICKS / 2) {
                bytes.set(0);
            }
            long game0 = hub.watch().gameNanos.get();
            long t0 = System.nanoTime();
            world.tickEnd(t, null);
            long ended = System.nanoTime() - t0;
            if (t >= TICKS / 2) {
                gameTook[counted] = hub.watch().gameNanos.get() - game0;
                took[counted++] = ended;
            }
        }
        // The watch's thread writes the parts after each tick: it finishes the last before the bytes are read.
        Thread.sleep(200);
        if (w != null) {
            hub.watch().unwatch(w);
        }
        hub.close();
        java.util.Arrays.sort(took);
        java.util.Arrays.sort(gameTook);
        return new double[] {took[took.length / 2], gameTook[gameTook.length / 2], bytes.get() / (double) counted};
    }

    private static void feed(EngineLink l, HostedWire.EngineEnd engine, int type, EngineFrames.Out body) {
        byte[] f = engine.write(EngineFrames.frame(type, body.toByteArray()));
        l.feed(f, 0, f.length);
    }

    @Test
    void a_watch_sends_its_watcher_a_part_a_tick() throws Exception {
        double[] with = run(true);
        assertTrue(with[2] < 1_000, "a part a tick is a few hundred bytes: " + with[2]);
    }

    /** Its cost on the machine it runs on, in the soak tier: the quick and main checks' runners share their cores. */
    @Tag("soak")
    static final class Bench {

        @Test
        void a_watch_costs_its_worlds_game_thread_microseconds_a_tick() throws Exception {
            run(true);
            run(false);
            double[] with = run(true);
            double[] without = run(false);
            System.out.printf("a watch: tick end p50 %.1f us with, %.1f us without (%d seats); the watch's own %.2f us of the game"
                    + " thread a tick; %.0f bytes a tick to its watcher%n", with[0] / 1e3, without[0] / 1e3, SEATS, with[1] / 1e3, with[2]);
            assertTrue(with[1] < 200_000, "the watch's part of a tick's end is well under 200 us: " + with[1]);
        }
    }
}
