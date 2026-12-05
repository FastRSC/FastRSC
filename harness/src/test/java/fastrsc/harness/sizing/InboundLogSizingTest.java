package fastrsc.harness.sizing;

import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RrecReader;
import fastrsc.server.net.FrameDecoder;
import fastrsc.server.ops.InboundLog;
import fastrsc.server.ops.InboundLogWriter;
import fastrsc.server.ops.InboundRecords;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * What the inbound log makes of real clients' traffic: the bots' packets in the recordings under
 * {@code -Dfastrsc.sizingCorpus}, from each connection's join on, logged as a live world logs them. Prints the wire bytes,
 * the packets, the log's raw bytes and its compressed segments, the ratios that size a day of a live world's log from
 * its measured wire rate. Runs only with the property.
 */
class InboundLogSizingTest {

    @Test
    void the_log_of_recorded_traffic(@TempDir Path dir) throws Exception {
        String corpus = System.getProperty("fastrsc.sizingCorpus");
        assumeTrue(corpus != null, "no -Dfastrsc.sizingCorpus");
        List<Path> files;
        try (var s = Files.walk(Path.of(corpus))) {
            files = s.filter(p -> p.getFileName().toString().contains(".rrec")).sorted().toList();
        }
        InboundLogWriter writer = new InboundLogWriter(dir, 1L << 40, "sizing", 64, InboundRecords.segment(1, 0, "sizing", "sizing"),
                line -> {});
        InboundLog log = new InboundLog(64 << 20, writer);
        long wire = 0;
        long packets = 0;
        long ticks = 0;
        long connTicks = 0;
        int read = 0;
        long base = 0;
        for (Path f : files) {
            Map<Integer, FrameDecoder> decoders = new HashMap<>();
            Set<Integer> joined = new HashSet<>();
            Map<Integer, Integer> index = new HashMap<>();
            long[] tick = {0};
            long first = -1;
            try (RrecReader r = RrecReader.open(f)) {
                for (Rec rec : r.records()) {
                    switch (rec) {
                        case Rec.TickStart t -> {
                            tick[0] = t.tick();
                            if (first < 0) {
                                first = t.tick();
                            }
                            connTicks += joined.size();
                            log.tickEnd(0);
                        }
                        case Rec.Join j -> {
                            joined.add(j.conn());
                            index.put(j.conn(), j.serverIndex());
                            log.player(base + tick[0], 0, j.serverIndex(), base * 1000 + j.conn(), "p" + j.conn(), 0);
                        }
                        case Rec.In in -> {
                            boolean isJoined = joined.contains(in.conn());
                            FrameDecoder d = decoders.computeIfAbsent(in.conn(), c -> new FrameDecoder());
                            long t = base + tick[0];
                            long id = base * 1000 + in.conn();
                            int ix = index.getOrDefault(in.conn(), 0);
                            long[] n = {0};
                            d.feed(in.bytes(), in.bytes().length, isJoined, frame -> {
                                if (isJoined && d.client() == FrameDecoder.Client.CUSTOM) {
                                    log.packet(t, 0, ix, id, frame.opcode(), 0, frame.payload(), frame.length());
                                    n[0]++;
                                }
                            });
                            packets += n[0];
                            if (isJoined && d.client() == FrameDecoder.Client.CUSTOM) {
                                wire += in.bytes().length;
                            }
                        }
                        default -> {}
                    }
                }
                read++;
            } catch (Exception e) {
                System.out.println("skipped " + f.getFileName() + ": " + e);
            }
            if (first >= 0) {
                ticks += tick[0] - first;
            }
            base += 1_000_000;
        }
        log.close();
        long raw = log.ringBytesWritten();
        long compressed = 0;
        for (Path s : InboundLogWriter.segments(dir)) {
            compressed += Files.size(s);
        }
        System.out.printf("inbound log sizing: %d recordings, %d ticks, %d player-ticks; %d packets, %.2f a player-tick;"
                        + " %d wire bytes after the joins (%.1f a packet); %d log bytes raw (%.1f a packet, %.2f x the wire);"
                        + " %d compressed (%.2f x raw, %.2f x the wire); %d lost%n",
                read, ticks, connTicks, packets, packets / (double) Math.max(1, connTicks), wire, wire / (double) Math.max(1, packets), raw,
                raw / (double) Math.max(1, packets), raw / (double) Math.max(1, wire), compressed, compressed / (double) Math.max(1, raw),
                compressed / (double) Math.max(1, wire), writer.lostPackets());
    }
}
