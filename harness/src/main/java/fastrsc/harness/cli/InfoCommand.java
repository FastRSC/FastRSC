package fastrsc.harness.cli;

import fastrsc.harness.recording.ConnLog;
import fastrsc.harness.recording.Meta;
import fastrsc.harness.recording.Recording;
import fastrsc.harness.rrec.ChunkInfo;
import fastrsc.harness.rrec.Layout;
import fastrsc.harness.rrec.RecordType;
import fastrsc.harness.rrec.RrecReader;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

final class InfoCommand {

    private InfoCommand() {}

    static int run(List<String> argv, PrintStream out) throws IOException {
        Args args = new Args(argv, Set.of(), Set.of());
        for (Path file : Rrec.recordings(args.positionals())) {
            info(file, out);
        }
        return 0;
    }

    private static void info(Path file, PrintStream out) throws IOException {
        out.println(file);
        Map<Integer, Integer> codecs = new TreeMap<>();
        long raw = 0;
        long stored = 0;
        int chunks;
        try (RrecReader r = RrecReader.open(file)) {
            for (ChunkInfo c : r.chunks()) {
                codecs.merge(c.codec(), 1, Integer::sum);
                raw += c.rawBytes();
                stored += c.storedBytes();
            }
            chunks = r.chunks().size();
            line(out, "file", String.format("%,d B, format %d, flags %s", r.fileSize(), r.header().formatVersion(),
                    Layout.flagNames(r.header().flags())));
            StringBuilder cs = new StringBuilder().append(chunks).append(" (");
            codecs.forEach((k, v) -> cs.append(Layout.codecName(k)).append(" ×").append(v).append(' '));
            line(out, "chunks", cs.toString().trim() + String.format("), %,d B raw, %,d B stored; footer %s%s", raw, stored,
                    r.hasFooter() ? "yes" : "no", r.partialTail() ? "; a partial chunk follows" : ""));
        }
        Recording rec = Recording.scan(file);
        Meta m = rec.meta();
        line(out, "meta", "format " + text(m.formatVersion()) + ", reference " + m.referenceSha() + ", jar "
                + abbrev(m.jarSha256()) + ", conf " + m.baseConf() + ", server " + m.serverName()
                + (m.rngStreams().isEmpty() ? "" : ", rng " + m.rngStreams()));
        line(out, "", "boot seed " + text(m.bootSeed()) + ", clock origin " + text(m.clockOrigin()) + ", game tick "
                + text(m.gameTick()) + ", data root " + abbrev(m.dataRootDigest()) + ", " + m.settings().size() + " settings");
        if (!m.lease().isEmpty()) {
            line(out, "lease", m.lease().toString());
        }
        if (m.isReplayOutput()) {
            line(out, "replay", m.json().get("replay").toString());
        }
        line(out, "ticks", rec.tickCount() == 0 ? "none"
                : rec.firstTick() + ".." + rec.lastTick() + " (" + rec.tickCount() + " ended)");
        line(out, "conns", rec.conns().size() + String.format(", %,d B in, %,d B out", rec.bytesIn(), rec.bytesOut()));
        for (ConnLog c : rec.conns().values()) {
            line(out, "", conn(c));
        }
        StringBuilder counts = new StringBuilder();
        for (Map.Entry<RecordType, Integer> e : new TreeMap<>(rec.counts()).entrySet()) {
            counts.append(e.getKey()).append(' ').append(e.getValue()).append(", ");
        }
        line(out, "records", counts.isEmpty() ? "none" : counts.substring(0, counts.length() - 2));
        line(out, "async", String.valueOf(rec.asyncCount()));
        if (!rec.saved().isEmpty()) {
            line(out, "saved", String.join(", ", rec.saved().keySet()));
        }
        if (rec.fenceMismatches() > 0) {
            line(out, "warning", rec.fenceMismatches() + " OUT_FENCE offsets disagree with the OUT bytes before them");
        }
        if (rec.end() != null) {
            line(out, "end", rec.end().reason() + ", last tick " + rec.end().lastTick() + ", flags "
                    + Layout.flagNames(rec.end().flags()) + ", outcome " + rec.end().outcomeJson());
        } else {
            line(out, "end", "none: the recording did not finish");
        }
    }

    private static String conn(ConnLog c) {
        StringBuilder s = new StringBuilder("#").append(c.conn);
        if (c.username() != null) {
            s.append("  ").append(c.username()).append("  ").append(c.clientLabel())
                    .append("  response ").append(c.login().response());
        }
        if (c.join() != null) {
            s.append("  joined tick ").append(c.join().tick()).append(" index ").append(c.join().serverIndex());
        }
        if (c.open() != null) {
            s.append("  opened tick ").append(c.open().tick());
        }
        if (c.admit() != null) {
            s.append("  admitted before tick ").append(c.admit().tick());
        }
        s.append(String.format("  in %,d B, out %,d B", c.inSize(), c.outSize()));
        if (c.clientClose() != null) {
            s.append("  client closed before tick ").append(c.clientClose().tick());
        }
        if (c.serverClose() != null) {
            s.append("  server closed at ").append(c.serverClose().offset()).append(", tick ").append(c.serverClose().tick());
        }
        return s.toString();
    }

    private static String abbrev(String sha) {
        return sha == null ? "?" : sha.length() > 12 ? sha.substring(0, 12) : sha;
    }

    private static String text(java.util.OptionalLong v) {
        return v.isPresent() ? String.valueOf(v.getAsLong()) : "?";
    }

    static void line(PrintStream out, String label, String text) {
        out.printf("  %-8s %s%n", label, text);
    }
}
