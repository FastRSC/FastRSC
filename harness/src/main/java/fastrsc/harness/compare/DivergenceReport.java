package fastrsc.harness.compare;

import fastrsc.harness.recording.ConnLog;
import fastrsc.harness.recording.Meta;
import fastrsc.harness.recording.Recording;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.wire.Frame;
import fastrsc.harness.wire.FrameIndex;
import java.util.ArrayList;
import java.util.List;
import tools.jackson.databind.node.ArrayNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * What a divergence report holds (record/replay design §5): where, which connection, which bytes, the
 * RNG, the digest, and the context around it, as JSON and as one screen of text.
 *
 * @param tick {@link Rec#NO_TICK} for a divergence at INIT
 * @param dump the dump differences, or null when no dump was taken
 * @param notes anything else the reader needs: why there is no dump, the target's log file
 */
public record DivergenceReport(
        String source,
        Recording expected,
        Recording actual,
        long tick,
        List<Finding> findings,
        long rngAgreedThrough,
        List<DumpDiff.Entry> dump,
        List<String> notes) {

    /** How many ticks either side of the divergence its context covers. */
    public static final int CONTEXT_TICKS = 5;
    private static final int INPUT_HISTORY = 3;

    /**
     * The ticks a recording read with a window must hold for a report on its tick k once it has read
     * {@link #CONTEXT_TICKS} past it: k itself, the context and the inputs before it, and those after.
     */
    public static final int WINDOW = Math.max(CONTEXT_TICKS, INPUT_HISTORY) + 1 + CONTEXT_TICKS;

    public record Input(long tick, int conn, String username, List<String> frames) {}

    /** The connection the first finding names, or -1. */
    public int conn() {
        for (Finding f : findings) {
            int c = switch (f) {
                case Finding.ConnEvent e -> e.conn();
                case Finding.Bytes b -> b.conn();
                case Finding.Bundle b -> b.conn();
                case Finding.Relabel r -> r.conn();
                case Finding.TickNotRun t -> -1;
                case Finding.Digest d -> -1;
                case Finding.Saved v -> -1;
                case Finding.Bus b -> -1;
            };
            if (c >= 0) {
                return c;
            }
        }
        return -1;
    }

    /** Inputs delivered at {@code tick}: every connection's at the tick, and the named one's before it. */
    public List<Input> inputs() {
        List<Input> out = new ArrayList<>();
        if (tick == Rec.NO_TICK) {
            return out;
        }
        for (ConnLog c : expected.conns().values()) {
            Input i = delivered(c, tick);
            if (i != null) {
                out.add(i);
            }
        }
        ConnLog named = expected.conns().get(conn());
        long first = expected.firstTick() == Rec.NO_TICK ? tick : expected.firstTick();
        if (named != null) {
            for (long t = tick - 1; t >= Math.max(first, tick - INPUT_HISTORY); t--) {
                Input i = delivered(named, t);
                out.add(i != null ? i : new Input(t, named.conn, named.username(), List.of()));
            }
        }
        return out;
    }

    private static Input delivered(ConnLog c, long tick) {
        long from = c.deliveredBefore(tick - 1);
        long to = c.deliveredBefore(tick);
        if (to <= from) {
            return null;
        }
        List<String> frames = new ArrayList<>();
        for (Frame f : c.inFrames().frames(c.in(), to, from, to)) {
            frames.add(f.label() + " " + f.length() + " B");
        }
        return new Input(tick, c.conn, c.username(), frames);
    }

    /** A context record, and whether only the actual side has it. */
    public record Nearby(Recording.Annotation annotation, boolean actualOnly) {

        public String text() {
            Recording.Annotation a = annotation;
            String at = a.tick() == Rec.NO_TICK ? "before tick 0" : "at tick " + a.tick();
            String s = switch (a.rec()) {
                case Rec.Async x -> "ASYNC " + x.kind() + " " + at + (x.detail().isEmpty() ? "" : " (" + x.detail() + ")");
                case Rec.Host h -> "HOST " + h;
                case Rec.Mark m -> "MARK " + at + ": " + m.text();
                default -> a.rec().toString();
            };
            return actualOnly ? s + ", actual side" : s;
        }
    }

    /** HOST calls other than pacing, MARK and ASYNC records within five ticks either side, the expected side's first. */
    public List<Nearby> nearby() {
        List<Nearby> out = new ArrayList<>();
        List<Recording.Annotation> expectedSide = near(expected);
        expectedSide.forEach(a -> out.add(new Nearby(a, false)));
        for (Recording.Annotation a : near(actual)) {
            if (!expectedSide.contains(a)) {
                out.add(new Nearby(a, true));
            }
        }
        return out;
    }

    private List<Recording.Annotation> near(Recording r) {
        List<Recording.Annotation> out = new ArrayList<>();
        for (Recording.Annotation a : r.annotations()) {
            boolean kind = (a.rec() instanceof Rec.Host h && !Recording.PACING.contains(h.call()))
                    || a.rec() instanceof Rec.Mark || a.rec() instanceof Rec.Async;
            boolean near = tick == Rec.NO_TICK
                    ? a.tick() == Rec.NO_TICK
                    : a.tick() != Rec.NO_TICK && Math.abs(a.tick() - tick) <= CONTEXT_TICKS;
            if (kind && near) {
                out.add(a);
            }
        }
        return out;
    }

    private String connLine(int conn) {
        ConnLog c = expected.conns().get(conn);
        StringBuilder s = new StringBuilder("#").append(conn);
        if (c == null) {
            return s.append("  (not in the expected recording)").toString();
        }
        if (c.username() != null) {
            s.append("  ").append(c.username());
        }
        if (c.login() != null) {
            s.append("  ").append(c.clientLabel());
        }
        if (c.join() != null) {
            s.append("  index ").append(c.join().serverIndex());
        }
        return s.toString();
    }

    /** The digest finding with RNG streams that differ, or null. */
    private Finding.Digest rngFinding() {
        for (Finding f : findings) {
            if (f instanceof Finding.Digest d && !d.rng().isEmpty()) {
                return d;
            }
        }
        return null;
    }

    private String agreed() {
        return "agreed up to " + (rngAgreedThrough == Rec.NO_TICK ? "no tick" : "tick " + rngAgreedThrough);
    }

    public String text() {
        Meta meta = expected.meta();
        StringBuilder s = new StringBuilder();
        s.append("DIVERGENCE at ").append(tick == Rec.NO_TICK ? "INIT" : "tick " + tick).append(" — ").append(meta.describe()).append('\n');
        line(s, "file", source);
        int conn = conn();
        if (conn >= 0) {
            line(s, "conn", connLine(conn));
        }
        boolean first = true;
        for (Finding f : findings) {
            switch (f) {
                case Finding.Bytes b -> {
                    line(s, first ? "bytes" : "also", b.part().name().toLowerCase().replace('_', '-')
                            + (b.frameIndex() > 0 ? ", frame " + b.frameIndex() + "/" + b.frameCount() : "")
                            + ", " + b.expectedFrame()
                            + (b.frameIndex() > 0 ? ", byte " + b.frameOffset() + " of the frame" : "")
                            + " (segment offset " + b.segmentOffset() + ", stream offset " + b.streamOffset() + ")");
                    if (!b.expectedFrame().equals(b.actualFrame())) {
                        line(s, "", "actual frame: " + b.actualFrame());
                    }
                    if (b.expectedLength() != b.actualLength()) {
                        line(s, "", "segment length " + b.expectedLength() + " / " + b.actualLength());
                    }
                    line(s, "", "expected " + b.expectedHex());
                    line(s, "", "actual   " + b.actualHex());
                }
                default -> line(s, first ? "check" : "also", f.summary());
            }
            first = false;
        }
        Finding.Digest rd = rngFinding();
        if (rd != null) {
            boolean groups = rd.rng().getFirst() instanceof Finding.RngDiff.Group;
            String unit = groups ? "purpose" : "stream";
            line(s, "rng", "first " + unit + ": " + rd.rng().getFirst().text() + (rd.rngDiffering() > 1
                    ? "; " + rd.rngDiffering() + " " + unit + "s differ" : "") + " — " + agreed());
            for (Finding.RngDiff x : rd.rng().subList(1, Math.min(rd.rng().size(), 5))) {
                line(s, "", x.text());
            }
            if (groups) {
                line(s, "", "the recording keeps a summary per purpose: for the streams, replay it into its reference and"
                        + " into the target, each with --out, and rrec diff the two");
            }
        } else {
            line(s, "rng", agreed());
        }
        for (Finding f : findings) {
            if (f instanceof Finding.Digest d && !d.categories().isEmpty()) {
                line(s, "digest", String.join(", ", d.categories()) + (d.notYetVisible() ? "  (not yet visible)" : ""));
            }
        }
        if (dump != null) {
            for (DumpDiff.Entry e : dump) {
                line(s, "", e.toString());
            }
        }
        for (Input i : inputs()) {
            line(s, "inputs", "tick " + i.tick() + ": #" + i.conn() + (i.username() == null ? "" : " " + i.username())
                    + " → " + (i.frames().isEmpty() ? "nothing" : i.frames().size() + " packets " + i.frames()));
        }
        for (Nearby n : nearby()) {
            line(s, "nearby", n.text());
        }
        for (String n : notes) {
            line(s, "note", n);
        }
        return s.toString();
    }

    private static void line(StringBuilder s, String label, String text) {
        s.append(String.format("%-8s %s%n", label, text));
    }

    public ObjectNode json() {
        ObjectNode root = Meta.JSON.createObjectNode();
        root.put("source", source);
        root.put("tick", tick == Rec.NO_TICK ? null : tick);
        root.put("init", tick == Rec.NO_TICK);
        ObjectNode where = root.putObject("where");
        Meta meta = expected.meta();
        where.put("world", meta.leaseField("world"));
        where.put("serverName", meta.serverName());
        where.put("test", meta.leaseField("test"));
        where.put("seed", meta.leaseField("seed"));
        where.set("lease", meta.lease());
        int conn = conn();
        if (conn >= 0) {
            ObjectNode c = root.putObject("conn");
            c.put("ordinal", conn);
            ConnLog log = expected.conns().get(conn);
            if (log != null && log.login() != null) {
                c.put("username", log.username());
                c.put("clientVersion", log.login().clientVersion());
                c.put("authentic", log.client() == FrameIndex.ClientKind.AUTHENTIC);
            }
            if (log != null && log.join() != null) {
                c.put("serverIndex", log.join().serverIndex());
            }
        }
        ArrayNode fs = root.putArray("findings");
        for (Finding f : findings) {
            ObjectNode n = Meta.JSON.valueToTree(f);
            n.put("kind", f.getClass().getSimpleName());
            n.put("check", f.check().name());
            n.put("summary", f.summary());
            fs.add(n);
        }
        ObjectNode rng = root.putObject("rng");
        Finding.Digest rd = rngFinding();
        rng.put("differing", rd == null ? 0 : rd.rngDiffering());
        if (rd != null) {
            rng.set("first", Meta.JSON.valueToTree(rd.rng().getFirst()));
        }
        root.put("rngAgreedThrough", rngAgreedThrough == Rec.NO_TICK ? null : rngAgreedThrough);
        if (dump != null) {
            ArrayNode d = root.putArray("dump");
            for (DumpDiff.Entry e : dump) {
                d.add(Meta.JSON.valueToTree(e));
            }
        }
        ArrayNode inputs = root.putArray("inputs");
        for (Input i : inputs()) {
            inputs.add(Meta.JSON.valueToTree(i));
        }
        ArrayNode nearby = root.putArray("nearby");
        for (Nearby x : nearby()) {
            Recording.Annotation a = x.annotation();
            ObjectNode n = nearby.addObject();
            n.put("tick", a.tick() == Rec.NO_TICK ? null : a.tick());
            n.put("record", a.rec().type().name());
            n.put("actualOnly", x.actualOnly());
            n.put("text", x.text());
        }
        ArrayNode ns = root.putArray("notes");
        notes.forEach(ns::add);
        return root;
    }
}
