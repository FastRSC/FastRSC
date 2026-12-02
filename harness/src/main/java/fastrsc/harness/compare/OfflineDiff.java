package fastrsc.harness.compare;

import fastrsc.harness.recording.Recording;
import fastrsc.harness.recording.RecordingStream;
import fastrsc.harness.rrec.Rec;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * Compares two recordings of the same inputs tick by tick, with no server: {@code rrec diff}. Both
 * stream from their files, a tick at a time, holding {@link DivergenceReport#WINDOW} ticks each.
 */
public final class OfflineDiff {

    /**
     * @param report null when the recordings agree
     * @param savedCompared both carry SAVED records, so the end compares them
     */
    public record Result(int ticksCompared, DivergenceReport report, boolean savedCompared) {

        public boolean same() {
            return report == null;
        }
    }

    private OfflineDiff() {}

    public static Result run(Path expectedFile, Path actualFile, List<Normaliser> normalisers) throws IOException {
        try (RecordingStream es = RecordingStream.open(expectedFile, DivergenceReport.WINDOW);
                RecordingStream as = RecordingStream.open(actualFile, DivergenceReport.WINDOW)) {
            long e = es.next();
            long a = as.next();
            Recording expected = es.recording();
            Recording actual = as.recording();
            boolean serverEvents = !expected.meta().isReplayOutput() && !actual.meta().isReplayOutput();
            boolean saved = carriesSaved(expected) && carriesSaved(actual);
            TickComparator c = new TickComparator(expected, actual, normalisers, serverEvents);
            String source = expectedFile + " vs " + actualFile;
            List<String> notes = new ArrayList<>();
            if (!serverEvents) {
                notes.add("a replay's output: JOIN, LOGIN and SERVER_CLOSE records not compared");
            }
            if (!saved) {
                notes.add("SAVED not compared: a replay's output without the target's saved()");
            }
            List<Finding> init = c.compareInit();
            if (!init.isEmpty()) {
                readContext(es, as);
                return new Result(0, new DivergenceReport(source, expected, actual, Rec.NO_TICK, init, c.rngAgreedThrough(), null, notes), saved);
            }
            int n = 0;
            long last = Rec.NO_TICK;
            while (e != Rec.NO_TICK || a != Rec.NO_TICK) {
                long k = e == Rec.NO_TICK ? a : a == Rec.NO_TICK ? e : Math.min(e, a);
                List<Finding> f = new ArrayList<>();
                Finding bus = BusMessages.compare(k, expected.bus(k), actual.bus(k));
                if (bus != null) {
                    f.add(bus);
                }
                f.addAll(c.compareTick(k));
                n++;
                if (!f.isEmpty()) {
                    readContext(es, as);
                    return new Result(n, new DivergenceReport(source, expected, actual, k, f, c.rngAgreedThrough(), null, notes), saved);
                }
                last = k;
                if (e == k) {
                    e = es.next();
                }
                if (a == k) {
                    a = as.next();
                }
            }
            List<Finding> tail = new ArrayList<>(c.compareTail(last));
            if (saved) {
                tail.addAll(c.compareSaved());
            }
            if (!tail.isEmpty()) {
                return new Result(n, new DivergenceReport(source, expected, actual, last, tail, c.rngAgreedThrough(), null, notes), saved);
            }
            return new Result(n, null, saved);
        }
    }

    /** Both sides read {@link DivergenceReport#CONTEXT_TICKS} past the divergence, for the report's context. */
    private static void readContext(RecordingStream es, RecordingStream as) {
        for (RecordingStream s : List.of(es, as)) {
            int read = 0;
            while (read < DivergenceReport.CONTEXT_TICKS && s.next() != Rec.NO_TICK) {
                read++;
            }
        }
    }

    /** A recorder's file, or a replay's output that took the target's {@code saved()}. */
    private static boolean carriesSaved(Recording r) {
        return !r.meta().isReplayOutput() || r.meta().replayCarriesSaved();
    }
}
