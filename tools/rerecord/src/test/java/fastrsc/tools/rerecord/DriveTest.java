package fastrsc.tools.rerecord;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.replay.TargetServer;
import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RrecWriter;
import java.net.Socket;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;
import java.util.function.LongFunction;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The driver's opens and closes fall where the source has them in the server's passes, however the threads run. */
class DriveTest {

    private static final String META = """
            {"format":2,"conf":{"base":"test.conf"},"serverName":"embedded1","bootSeed":7,"clockOrigin":0,\
            "settings":{"lockstep":"true"},\
            "lease":{"test":"DriveTest#one","world":"uranium","seed":"7"}}""";

    /** Ticks 0 to 3, each after what {@code before} gives for it, with what {@code during} gives in it. */
    private static Path source(Path dir, LongFunction<List<Rec>> before, LongFunction<List<Rec>> during) throws Exception {
        Path file = dir.resolve("source.rrec");
        try (RrecWriter w = new RrecWriter(file, 0, RrecWriter.Options.recording())) {
            w.write(new Rec.Meta(META));
            w.write(new Rec.Init(new DigestFrame(-1, 0, 0xFFFF, new long[16], DigestFrame.Rows.NONE)));
            for (long k = 0; k <= 3; k++) {
                for (Rec r : before.apply(k)) {
                    w.write(r);
                }
                w.write(new Rec.TickStart(k));
                for (Rec r : during.apply(k)) {
                    w.write(r);
                }
                w.write(new Rec.TickEnd(new DigestFrame(k, 1000 + k * 640, 1, new long[] {k}, DigestFrame.Rows.NONE)));
            }
            w.finish("lease-end", 3, "{\"outcome\":\"passed\"}");
        }
        return file;
    }

    private static StubReference drive(Path source) throws Exception {
        Translation t = Translation.of(source, Translation.CUSTOM, null, null);
        StubReference stub = new StubReference();
        try (URLClassLoader loader = new URLClassLoader(new URL[0])) {
            Map<Integer, Socket> sockets = Rerecord.drive(t, TargetServer.attached(loader, stub));
            for (Socket s : sockets.values()) {
                s.close();
            }
            stub.awaitAnswers();
        } finally {
            stub.stop();
        }
        return stub;
    }

    @Test
    void aConnectionIsAdmittedBeforeTheTickItWasOpenedBefore(@TempDir Path dir) throws Exception {
        StubReference stub = drive(source(dir, k -> k == 1 || k == 2
                ? List.of(new Rec.ConnOpen((int) k - 1, 40000 + (int) k, k, false))
                : List.of(), k -> List.of()));
        assertEquals(Map.of(0, 1L, 1, 2L), stub.admitted());
    }

    /** The config fetch: the client asks, reads the answer the pass between ticks sends, and closes before the tick. */
    @Test
    void aClientThatReadAnAnswerBeforeItClosedClosesAfterTheAnswer(@TempDir Path dir) throws Exception {
        StubReference stub = drive(source(dir, k -> k == 1
                ? List.of(new Rec.ConnOpen(0, 40001, 1, false), new Rec.Admit(0, 1), new Rec.SessionId(0, 7, 4),
                        new Rec.Out(0, new byte[4]), new Rec.In(0, 4, new byte[] {0, 1, 19}), new Rec.Out(0, new byte[StubReference.ANSWER]),
                        new Rec.PeerClose(0, 1, false), new Rec.Deliver(0, 1, 3), new Rec.ClientClose(0, 1))
                : List.of(), k -> List.of()));
        assertEquals(Map.of(0, true), stub.answered());
        assertEquals(Map.of(0, true), stub.closedFirst(), "the server's close came before the client's");
    }

    /** The source's client wrote once it had its session id, sent between the ticks before the one it wrote for. */
    @Test
    void aClientThatHadItsSessionIdWhenItWroteWritesAfterIt(@TempDir Path dir) throws Exception {
        StubReference stub = drive(source(dir, k -> k == 1
                ? List.of(new Rec.ConnOpen(0, 40001, 1, false), new Rec.Admit(0, 1), new Rec.SessionId(0, 7, 4),
                        new Rec.Out(0, new byte[4]), new Rec.In(0, 4, new byte[] {0, 1, 19}))
                : List.of(), k -> k == 1 ? List.of(new Rec.Deliver(0, 1, 3)) : List.of()));
        assertEquals(Map.of(0, true), stub.idBeforeInput());
    }

    /** Past the session id the new jar's output is not the source's: a piece waits for nothing more, and a close neither. */
    @Test
    void nothingPastTheSessionIdIsWaitedFor(@TempDir Path dir) throws Exception {
        long start = System.nanoTime();
        StubReference stub = drive(source(dir, k -> k == 1
                ? List.of(new Rec.ConnOpen(0, 40001, 1, false), new Rec.Admit(0, 1), new Rec.SessionId(0, 7, 4),
                        new Rec.Out(0, new byte[4000]), new Rec.In(0, 4000, new byte[] {0, 1, 19}),
                        new Rec.Out(0, new byte[100]), new Rec.PeerClose(0, 1, false), new Rec.ClientClose(0, 1))
                : List.of(), k -> k == 1 ? List.of(new Rec.Deliver(0, 1, 3)) : List.of()));
        long ms = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - start);
        assertEquals(Map.of(0, true), stub.idBeforeInput());
        assertEquals(Map.of(0, true), stub.answered());
        assertTrue(ms < 5_000, "drove in " + ms + " ms");
    }
}
