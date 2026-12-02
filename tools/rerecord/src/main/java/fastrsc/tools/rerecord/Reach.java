package fastrsc.tools.rerecord;

import fastrsc.harness.recording.ConnLog;
import fastrsc.harness.recording.Meta;
import fastrsc.harness.recording.Recording;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.wire.Frame;
import fastrsc.harness.wire.FrameIndex;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * How far a rerecording followed its source, run by run of the explorer's cases ({@link Cases}): per run of each kept
 * connection, its tick, whether it was whole, partial or lost in translation, whether its player was in the world, and
 * in the run's ticks the menus and server messages each side was sent and the resets the rerecording's server
 * acknowledged. A run whose menus and messages match its source's in number followed it. One {@code RUN} line each,
 * tab-separated: conn, tick, translation, live, source menus, menus, source messages, messages, acknowledged resets.
 *
 * <p>usage: Reach &lt;client version&gt; &lt;source.rrec&gt; &lt;rerecorded.rrec&gt;
 */
public final class Reach {

    private static final String MENU = "SEND_OPTIONS_MENU_OPEN";
    private static final String MESSAGE = "SEND_SERVER_MESSAGE";

    private Reach() {}

    public static void main(String[] a) throws Exception {
        int version = Integer.parseInt(a[0]);
        Path src = Path.of(a[1]);
        Path outPath = Path.of(a[2]);
        Meta meta = Recording.scan(src).meta();
        Path dataRoot = Path.of(meta.dataRootPath());
        Translation t = Translation.of(src, version, Client235.Rsa.load(dataRoot), fastrsc.server.protocol.JagWords.load(dataRoot).good());
        Recording source = Recording.load(src);
        Recording out = Recording.load(outPath);
        boolean commandChunk = Cases.commandChunk(t);
        for (Translation.Conn c : t.conns.values()) {
            if (!c.kept()) {
                continue;
            }
            ConnLog sLog = source.conns().get(c.source);
            ConnLog oLog = out.conns().get(c.ordinal);
            if (sLog == null || oLog == null) {
                continue;
            }
            Map<String, TreeMap<Long, Integer>> sFrames = frames(sLog);
            Map<String, TreeMap<Long, Integer>> oFrames = frames(oLog);
            TreeMap<Long, Integer> oks = new TreeMap<>();
            for (long at : okOffsets(oLog)) {
                oks.merge(tickAt(oLog, at), 1, Integer::sum);
            }
            long from = oLog.join() == null ? Long.MAX_VALUE : oLog.join().tick();
            long to = Cases.inWorldEnd(out, oLog);
            List<Cases.Case> runs = Cases.of(c, commandChunk);
            for (int i = 0; i < runs.size(); i++) {
                Cases.Case k = runs.get(i);
                long start = k.tick();
                long end = i + 1 < runs.size() ? runs.get(i + 1).tick() : Long.MAX_VALUE;
                boolean live = start > from && start <= to;
                // A run held to the tick after a join its login moved started, in its source, the tick after the source's join.
                long sourceStart = c.shift > 0 && start == c.joinTick + 1 ? start - c.shift : start;
                System.out.println("RUN\t" + c.ordinal + "\t" + start + "\t" + (k.whole() ? "whole" : k.lost() ? "lost" : "partial") + "\t" + live
                        + "\t" + count(sFrames.get(MENU), sourceStart, end) + "\t" + count(oFrames.get(MENU), start, end)
                        + "\t" + count(sFrames.get(MESSAGE), sourceStart, end) + "\t" + count(oFrames.get(MESSAGE), start, end)
                        + "\t" + count(oks, start, end));
            }
        }
    }

    private static int count(TreeMap<Long, Integer> m, long from, long to) {
        if (m == null) {
            return 0;
        }
        return m.subMap(from, true, to, false).values().stream().mapToInt(Integer::intValue).sum();
    }

    /** Each frame name's count per tick sent. */
    private static Map<String, TreeMap<Long, Integer>> frames(ConnLog log) {
        Map<String, TreeMap<Long, Integer>> m = new TreeMap<>();
        byte[] bytes = log.out().copy(0, log.outSize());
        for (Frame f : FrameIndex.decodeOut(bytes, bytes.length, log.outInfo())) {
            if (f.kind == Frame.Kind.FRAME && f.name != null) {
                m.computeIfAbsent(f.name, k -> new TreeMap<>()).merge(tickAt(log, f.start), 1, Integer::sum);
            }
        }
        return m;
    }

    /** The tick whose end first passed {@code offset} in the outbound stream. */
    private static long tickAt(ConnLog log, long offset) {
        List<ConnLog.Fence> fences = log.fences();
        int lo = 0;
        int hi = fences.size() - 1;
        long found = Rec.NO_TICK;
        while (lo <= hi) {
            int mid = (lo + hi) >>> 1;
            ConnLog.Fence f = fences.get(mid);
            if (f.offset() > offset) {
                found = f.tick();
                hi = mid - 1;
            } else {
                lo = mid + 1;
            }
        }
        return found;
    }

    private static List<Long> okOffsets(ConnLog log) {
        List<Long> at = new ArrayList<>();
        byte[] all = log.out().copy(0, log.outSize());
        byte[] ok = "testreset OK".getBytes(java.nio.charset.StandardCharsets.ISO_8859_1);
        outer:
        for (int i = 0; i + ok.length <= all.length; i++) {
            for (int j = 0; j < ok.length; j++) {
                if (all[i + j] != ok[j]) {
                    continue outer;
                }
            }
            at.add((long) i);
        }
        return at;
    }
}
