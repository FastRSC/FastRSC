package fastrsc.harness.cli;

import fastrsc.harness.rrec.DigestFrame;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RecordType;
import fastrsc.harness.rrec.RrecReader;
import fastrsc.harness.wire.Frame;
import fastrsc.harness.wire.FrameIndex;
import fastrsc.harness.wire.Hex;
import fastrsc.harness.wire.Opcodes;
import fastrsc.harness.wire.StreamWindow;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Path;
import java.util.EnumSet;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/** {@code rrec dump}: every record, one per line, under the tick whose group it lies in. */
final class DumpCommand {

    private static final int HEX_LIMIT = 48;

    private DumpCommand() {}

    private record Stream(StreamWindow bytes, FrameIndex frames) {

        static Stream inbound(int conn) {
            return new Stream(new StreamWindow(256), FrameIndex.inbound());
        }
    }

    static int run(List<String> argv, PrintStream out) throws IOException {
        Args args = new Args(argv, Set.of("from", "to", "type", "conn"), Set.of("full", "frames"));
        if (args.positionals().size() != 1) {
            throw new Args.UsageException("dump takes one file");
        }
        long from = args.number("from", Long.MIN_VALUE);
        long to = args.number("to", Long.MAX_VALUE);
        long onlyConn = args.number("conn", -1);
        boolean full = args.flag("full");
        boolean frames = args.flag("frames");
        Set<RecordType> types = EnumSet.allOf(RecordType.class);
        if (args.option("type") != null) {
            types.clear();
            for (String t : args.option("type").split(",")) {
                try {
                    types.add(RecordType.valueOf(t.trim().toUpperCase(Locale.ROOT)));
                } catch (IllegalArgumentException e) {
                    throw new Args.UsageException("no record type " + t);
                }
            }
        }
        Map<Integer, Stream> outStreams = new HashMap<>();
        Map<Integer, Stream> inStreams = new HashMap<>();
        Map<Integer, Integer> sessionWidth = new HashMap<>();
        Map<Integer, int[]> keys = new HashMap<>();
        Map<Integer, Integer> versions = new HashMap<>();
        long current = Rec.NO_TICK;
        long lastEnded = Rec.NO_TICK;
        boolean inTick = false;
        if (frames) {
            // A SESSION_ID record comes after the bytes it was written in, and its width frames them.
            try (RrecReader r = RrecReader.open(Path.of(args.positionals().getFirst()))) {
                for (Rec rec : r.records()) {
                    if (rec instanceof Rec.SessionId s) {
                        sessionWidth.put(s.conn(), s.width());
                    }
                }
            }
        }
        try (RrecReader r = RrecReader.open(Path.of(args.positionals().getFirst()))) {
            for (Rec rec : r.records()) {
                if (rec instanceof Rec.TickStart t) {
                    current = t.tick();
                    inTick = true;
                }
                long group = inTick ? current : lastEnded == Rec.NO_TICK ? Rec.NO_TICK : lastEnded + 1;
                if (rec instanceof Rec.TickEnd t) {
                    lastEnded = t.tick();
                    inTick = false;
                }
                List<Frame> newFrames = List.of();
                if (frames && rec instanceof Rec.Login l) {
                    if (l.keys() != null) {
                        keys.put(l.conn(), l.keys());
                    }
                    versions.put(l.conn(), l.clientVersion());
                    newFrames = append(inStreams.computeIfAbsent(l.conn(), Stream::inbound), new byte[0], l.keys(), l.clientVersion());
                } else if (frames && rec instanceof Rec.Out o) {
                    Stream in = inStreams.get(o.conn());
                    Stream st = outStreams.computeIfAbsent(o.conn(), c -> new Stream(new StreamWindow(256),
                            FrameIndex.outbound(new FrameIndex.OutInfo(sessionWidth.getOrDefault(c, 4), FrameIndex.ClientKind.UNKNOWN, null,
                                    Opcodes.UNKNOWN))));
                    st.frames().learn(in == null ? FrameIndex.ClientKind.UNKNOWN : in.frames().client(), null, Opcodes.UNKNOWN);
                    newFrames = append(st, o.bytes(), keys.get(o.conn()), versions.getOrDefault(o.conn(), Opcodes.UNKNOWN));
                } else if (frames && rec instanceof Rec.In i) {
                    newFrames = append(inStreams.computeIfAbsent(i.conn(), Stream::inbound), i.bytes(), keys.get(i.conn()),
                            versions.getOrDefault(i.conn(), Opcodes.UNKNOWN));
                }
                boolean inRange = group == Rec.NO_TICK ? from == Long.MIN_VALUE : group >= from && group <= to;
                int conn = conn(rec);
                if (!inRange || !types.contains(rec.type()) || (onlyConn >= 0 && conn != onlyConn)) {
                    continue;
                }
                out.printf("%8s  %-12s %s%n", group == Rec.NO_TICK ? "-" : String.valueOf(group), rec.type(), describe(rec, full));
                for (Frame f : newFrames) {
                    out.printf("%8s  %-12s   %s%s%n", "", "", f.label(), f.kind == Frame.Kind.FRAME
                            ? "  " + f.payloadLength() + " B payload" : "  " + f.length() + " B");
                }
            }
            if (r.partialTail()) {
                out.println("(a partial chunk follows the last whole one)");
            }
        }
        return 0;
    }

    /**
     * The frames {@code bytes} completes, an authentic stream's ISAAC opcodes decoded once {@code keys} are
     * known and named by its {@code version}'s family; what they framed is let go, the pending tail kept.
     */
    private static List<Frame> append(Stream s, byte[] bytes, int[] keys, int version) {
        int before = s.frames().count();
        s.frames().learn(FrameIndex.ClientKind.UNKNOWN, keys, version);
        s.bytes().append(bytes);
        s.frames().extend(s.bytes(), false);
        List<Frame> out = new java.util.ArrayList<>();
        for (int i = before; i < s.frames().count(); i++) {
            out.add(s.frames().frame(s.bytes(), i));
        }
        s.bytes().release(s.frames().framedTo());
        s.frames().release(s.bytes().base());
        return out;
    }

    private static int conn(Rec r) {
        return switch (r) {
            case Rec.ConnOpen x -> x.conn();
            case Rec.In x -> x.conn();
            case Rec.Out x -> x.conn();
            case Rec.OutFence x -> x.conn();
            case Rec.Deliver x -> x.conn();
            case Rec.ClientClose x -> x.conn();
            case Rec.ServerClose x -> x.conn();
            case Rec.PeerClose x -> x.conn();
            case Rec.Login x -> x.conn();
            case Rec.Join x -> x.conn();
            case Rec.SessionId x -> x.conn();
            case Rec.Admit x -> x.conn();
            default -> -1;
        };
    }

    static String describe(Rec r, boolean full) {
        return switch (r) {
            case Rec.Meta m -> full || m.json().length() <= 200 ? m.json() : m.json().substring(0, 200) + "…";
            case Rec.Init i -> digest(i.digest(), full);
            case Rec.TickEnd t -> digest(t.digest(), full);
            case Rec.In i -> "#" + i.conn() + " outSeen " + i.outSeen() + " " + i.bytes().length + " B  " + hex(i.bytes(), full);
            case Rec.Out o -> "#" + o.conn() + " " + o.bytes().length + " B  " + hex(o.bytes(), full);
            case Rec.OutFence f -> "#" + f.conn() + " tick " + f.tick() + " " + f.kind().name().toLowerCase(Locale.ROOT) + " at " + f.offset();
            case Rec.Deliver d -> "#" + d.conn() + " up to " + d.offset() + " before tick " + d.tick();
            case Rec.Mark m -> m.text();
            case Rec.Bus b -> "tick " + b.tick() + " " + b.messages().length + " B";
            case Rec.Unknown u -> "type 0x" + Integer.toHexString(u.typeByte()) + " " + u.payload().length + " B";
            default -> r.toString();
        };
    }

    /**
     * Without {@code full}, the RNG streams are counted per purpose; with it, each row's counter is shown, or each
     * purpose's sum where the record keeps only summaries.
     */
    private static String digest(DigestFrame d, boolean full) {
        StringBuilder s = new StringBuilder("tick ").append(d.tick()).append(" now ").append(d.nowMs()).append(" mask ")
                .append(String.format("%04x", d.mask()));
        if (d.rng().isEmpty()) {
            return s.toString();
        }
        switch (d.rng()) {
            case DigestFrame.Rows r -> {
                s.append(" rng ").append(r.rows().size()).append(r.rows().size() == 1 ? " row:" : " rows:");
                if (full) {
                    for (DigestFrame.RngRow x : r.rows()) {
                        s.append(' ').append(x.stream()).append('=').append(x.counter());
                    }
                    return s.toString();
                }
            }
            case DigestFrame.Groups g -> {
                int streams = g.groups().stream().mapToInt(DigestFrame.RngGroup::streams).sum();
                s.append(" rng ").append(streams).append(streams == 1 ? " stream" : " streams").append(", summarised:");
                if (full) {
                    for (DigestFrame.RngGroup x : g.groups()) {
                        s.append(' ').append(x.purpose()).append(" ×").append(x.streams()).append(" sum ")
                                .append(String.format("%016x", x.sum()));
                    }
                    return s.toString();
                }
            }
        }
        for (DigestFrame.RngGroup x : d.rng().groups()) {
            s.append(' ').append(x.purpose()).append(x.streams() == 1 ? "" : " ×" + x.streams());
        }
        return s.toString();
    }

    private static String hex(byte[] b, boolean full) {
        return full || b.length <= HEX_LIMIT ? Hex.of(b) : Hex.of(b, 0, HEX_LIMIT) + " …";
    }
}
