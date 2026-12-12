package fastrsc.sandbox;

import fastrsc.harness.recording.ConnLog;
import fastrsc.harness.recording.Meta;
import fastrsc.harness.recording.Recording;
import fastrsc.harness.replay.Boot;
import fastrsc.harness.replay.DataRoots;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.wire.Frame;
import fastrsc.harness.wire.FrameIndex;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * A recording's inbound log as a sandbox script ({@link Script}), on the schedule ReplayDriver keeps: before each tick the
 * host's seeds, the connections it opens by accept ordinal, each connection's bytes up to its last delivery, and the
 * clients' closes by connection; a close that waits for its login answer comes after the tick. What a replay holds back
 * within a tick, waiting for the client to have read what the world wrote, a sandbox has no need to: the world takes each
 * connection's bytes in order either way, and both sides of a comparison play the same script. Inputs past the last tick
 * are left out: a script compares at ticks.
 */
record RecordedScript(byte[] script, String conf, Path dataRoot, List<long[]> digests, int ticks, String zone) {

    /** The conf a recording boots, under this name in its bundle. */
    static final String CONF = "replay.conf";

    static RecordedScript of(Path rrec, Path dataRoots, Path scratch) throws IOException {
        Recording r = Recording.load(rrec);
        Meta meta = r.meta();
        Path root = dataRoots.resolve(Path.of(meta.dataRootPath()).getFileName().toString());
        if (!Files.isDirectory(root)) {
            throw new IOException(rrec.getFileName() + ": no data root " + root);
        }
        if (!DataRoots.digest(root).equals(meta.dataRootDigest())) {
            throw new IOException(rrec.getFileName() + ": " + root + " is not the data root its META names");
        }
        Boot boot = Boot.plan(meta, root, scratch, true, new Boot.Place(meta.zone(), meta.locale()));
        if (boot.refusal() != null || !boot.covered()) {
            throw new IOException(rrec.getFileName() + ": " + (boot.refusal() != null ? boot.refusal() : "META carries no confs"));
        }
        String conf = Files.readString(Path.of(boot.conf()));
        Map<String, String> overrides = new TreeMap<>(boot.started());
        Script.Writer w = new Script.Writer(CONF, overrides);

        TreeMap<Long, List<Integer>> opens = new TreeMap<>();
        for (ConnLog c : r.conns().values()) {
            if (c.open() != null) {
                long t = c.admit() != null ? c.admit().tick() : Recording.due(c.open().tick(), c.open().inTick());
                t = c.clientClose() != null ? Math.min(t, c.clientClose().tick()) : t;
                opens.computeIfAbsent(t, x -> new ArrayList<>()).add(c.open().conn());
            }
        }
        Map<Integer, Long> written = new HashMap<>();
        int opened = 0;
        List<long[]> digests = new ArrayList<>();
        long last = Rec.NO_TICK;
        for (long k : r.ticks()) {
            List<Rec> due = r.dueBetween(last, k);
            for (Rec x : due) {
                if (x instanceof Rec.Host h && h.call().equals("seed") && !h.args().isEmpty() && h.args().getFirst() instanceof Long seed) {
                    w.seed(seed);
                }
            }
            var through = opens.headMap(k, true);
            List<Integer> now = new ArrayList<>();
            through.values().forEach(now::addAll);
            through.clear();
            now.sort(null);
            for (int conn : now) {
                if (conn != opened++) {
                    throw new IOException(rrec.getFileName() + ": connection " + conn + " opens as ordinal " + (opened - 1));
                }
                w.open();
            }
            Map<Integer, Long> deliverTo = new TreeMap<>();
            for (Rec x : due) {
                if (x instanceof Rec.Deliver d) {
                    deliverTo.merge(d.conn(), d.offset(), Math::max);
                }
            }
            for (Map.Entry<Integer, Long> e : deliverTo.entrySet()) {
                long from = written.getOrDefault(e.getKey(), 0L);
                if (e.getValue() > from) {
                    byte[] b = r.conns().get(e.getKey()).in(from, e.getValue());
                    w.send(e.getKey(), b, 0, b.length);
                    written.put(e.getKey(), e.getValue());
                }
            }
            List<Integer> afterTick = new ArrayList<>();
            List<Rec.ClientClose> closes = new ArrayList<>();
            for (Rec x : due) {
                if (x instanceof Rec.ClientClose c) {
                    closes.add(c);
                }
            }
            closes.sort((a, b) -> Integer.compare(a.conn(), b.conn()));
            for (Rec.ClientClose c : closes) {
                if (closesAfterLoginAnswer(r.conns().get(c.conn()), k)) {
                    afterTick.add(c.conn());
                } else {
                    w.close(c.conn());
                }
            }
            w.tick();
            for (int conn : afterTick) {
                w.close(conn);
            }
            digests.add(r.digestAfter(k).hashes());
            last = k;
        }
        return new RecordedScript(w.bytes(), conf, root, digests, digests.size(), meta.zone());
    }

    /** ReplayDriver.closesAfterLoginAnswer: the client closed after reading its login answer, written right before tick k. */
    private static boolean closesAfterLoginAnswer(ConnLog e, long k) {
        long close = e.outAtPeerClose();
        if (e.login() == null || e.loginTick() != k || e.sessionId() == null || close <= 0 || e.out().base() > 0) {
            return false;
        }
        int width = e.sessionId().width();
        if (e.client() == FrameIndex.ClientKind.AUTHENTIC) {
            return close >= width + FrameIndex.responseWidth(e.login().keys(), e.login().clientVersion());
        }
        List<Frame> frames = FrameIndex.decodeOut(e.out().copy(0, close), (int) close,
                new FrameIndex.OutInfo(width, FrameIndex.ClientKind.CUSTOM, null, fastrsc.harness.wire.Opcodes.UNKNOWN));
        return frames.stream().anyMatch(f -> f.kind == Frame.Kind.LOGIN_RESPONSE);
    }
}
