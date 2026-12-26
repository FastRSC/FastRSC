package fastrsc.server.ops;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The inbound log: its ring, its records, its segments on disk, and the tool that reads them. */
class InboundLogTest {

    private static List<InboundRecords.Rec> records(byte[] bytes) throws Exception {
        List<InboundRecords.Rec> out = new ArrayList<>();
        InboundRecords.read(new ByteArrayInputStream(bytes), out::add);
        return out;
    }

    private static List<InboundRecords.Packet> packets(List<InboundRecords.Rec> recs) {
        List<InboundRecords.Packet> out = new ArrayList<>();
        for (InboundRecords.Rec r : recs) {
            if (r instanceof InboundRecords.Packet p) {
                out.add(p);
            }
        }
        return out;
    }

    @Test
    void the_ring_keeps_its_last_whole_records_as_it_wraps() throws Exception {
        InboundLog log = new InboundLog(4096, null);
        log.player(1, 1_000, 3, 77, "alice", 0);
        for (int i = 0; i < 1000; i++) {
            log.packet(i / 10, 1_000 + i, 3, 77, i % 256, 0, new byte[] {(byte) i, 2, 3}, 3);
        }
        assertTrue(log.used() <= 4096 && log.used() > 3000, "full, within its size: " + log.used());
        List<InboundRecords.Packet> kept = packets(records(log.ringBytes()));
        assertFalse(kept.isEmpty());
        InboundRecords.Packet last = kept.getLast();
        assertEquals(999 % 256, last.opcode());
        assertEquals(99, last.tick(), "with its tick");
        assertEquals(77, last.databaseId());
        assertEquals(3, last.index());
        assertEquals((byte) 999, last.payload()[0]);
        for (int k = 1; k < kept.size(); k++) {
            assertEquals((kept.get(k - 1).opcode() + 1) % 256, kept.get(k).opcode(), "in order, none torn");
        }
    }

    @Test
    void a_withheld_packet_keeps_its_length_and_not_its_bytes() throws Exception {
        InboundLog log = new InboundLog(4096, null);
        log.packet(5, 1_000, 1, 9, 25, InboundLog.WITHHELD, "hunter2hunter2".getBytes(StandardCharsets.US_ASCII), 14);
        byte[] ring = log.ringBytes();
        assertFalse(new String(ring, StandardCharsets.ISO_8859_1).contains("hunter2"), "the secret is not in the ring");
        InboundRecords.Packet p = packets(records(ring)).getFirst();
        assertEquals(14, p.length());
        assertEquals(0, p.payload().length);
        assertTrue(InboundRecords.show(p, 0, 0).contains("withheld"));
    }

    @Test
    void the_segments_stay_within_their_cap_and_the_tool_reads_them(@TempDir Path dir) throws Exception {
        List<String> lines = new ArrayList<>();
        long cap = 4L << 20;
        InboundLogWriter writer = new InboundLogWriter(dir, cap, "kimchi-1001", 8, InboundRecords.segment(1001, 0, "kimchi-1001", "kimchi"),
                lines::add);
        InboundLog log = new InboundLog(1 << 16, writer);
        java.util.Random random = new java.util.Random(1);
        byte[] noise = new byte[400];
        long sent = 0;
        log.player(0, 0, 1, 42, "bob", 0);
        for (int i = 0; i < 40_000; i++) {
            if (writer.rosterWanted()) {
                log.player(i / 100, i, 1, 42, "bob", 0);
            }
            random.nextBytes(noise);
            log.packet(i / 100, 1_700_000_000_000L + i, 1, 42, 77, 0, noise, noise.length);
            sent++;
            if (i % 100 == 99) {
                log.tickEnd(0);
                // In step with the writer, however slow the machine: what is lost to a writer behind is the next test's.
                log.flush();
            }
        }
        log.close();
        List<Path> segments = InboundLogWriter.segments(dir);
        assertTrue(segments.size() > 1, "more than one segment: " + segments);
        long total = 0;
        for (Path s : segments) {
            total += Files.size(s);
        }
        assertTrue(total <= cap, "within the cap: " + total);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        assertEquals(0, InboundTool.run(new String[] {dir.toString(), "--player", "bob", "--opcode", "77", "--limit", "5"},
                new PrintStream(bytes, true, StandardCharsets.UTF_8)));
        String shown = bytes.toString(StandardCharsets.UTF_8);
        assertTrue(shown.contains("w1001") && shown.contains(" bob (#42, index 1) ") && shown.contains("5 packets"), shown);
        assertEquals(0, writer.lostPackets(), "every packet of " + sent + " written");
    }

    /**
     * Writers of two worlds sharing a directory each prune only their own segments: another world's, and one of a world
     * whose name starts with this one's, are kept, however old.
     */
    @Test
    void writers_sharing_a_directory_prune_only_their_own_segments(@TempDir Path dir) throws Exception {
        Path theirs = Files.write(dir.resolve("kimchi-1001-20200101-000000-000" + InboundLogWriter.SUFFIX), new byte[3 << 20]);
        Path longer = Files.write(dir.resolve("radium-1-2-20200101-000000-000" + InboundLogWriter.SUFFIX), new byte[3 << 20]);
        Path mine = Files.write(dir.resolve("radium-1-20200101-000000-000" + InboundLogWriter.SUFFIX), new byte[3 << 20]);
        InboundLogWriter writer = new InboundLogWriter(dir, 4L << 20, "radium-1", 8, InboundRecords.segment(1, 0, "radium-1", "radium"),
                line -> {});
        InboundLog log = new InboundLog(1 << 16, writer);
        log.player(0, 0, 1, 42, "bob", 0);
        log.packet(0, 1_700_000_000_000L, 1, 42, 77, 0, new byte[40], 40);
        log.tickEnd(0);
        log.close();
        assertFalse(Files.exists(mine), "its own oldest segment pruned to the cap");
        assertTrue(Files.exists(theirs), "another world's segment kept");
        assertTrue(Files.exists(longer), "the segment of a world whose name starts with this one's kept");
    }

    @Test
    void the_game_thread_never_waits_and_every_packet_is_written_or_counted_lost(@TempDir Path dir) throws Exception {
        InboundLogWriter writer = new InboundLogWriter(dir, 1L << 30, "w", 2, InboundRecords.segment(1, 0, "w", "r"), line -> {});
        InboundLog log = new InboundLog(1 << 16, writer);
        java.util.Random random = new java.util.Random(2);
        byte[] noise = new byte[1000];
        int n = 200_000;
        long start = System.nanoTime();
        for (int i = 0; i < n; i++) {
            random.nextBytes(noise);
            log.packet(i / 1000, i, 1, 1, 1, 0, noise, noise.length);
        }
        double ms = (System.nanoTime() - start) / 1e6;
        log.close();
        long onDisk = 0;
        for (Path s : InboundLogWriter.segments(dir)) {
            try (var in = new com.github.luben.zstd.ZstdInputStream(Files.newInputStream(s))) {
                onDisk += packets(records(in.readAllBytes())).size();
            }
        }
        System.out.printf("inbound log: %d packets of 1 kB in %.0f ms, %d on disk, %d lost%n", n, ms, onDisk, writer.lostPackets());
        assertEquals(n, onDisk + writer.lostPackets(), "each packet written or counted lost");
    }

    /** Its cost on the machine it runs on, in the soak tier: the quick and main checks' runners share their cores. */
    @Tag("soak")
    static final class Bench {

        /**
         * What capture costs the game thread at Kimchi's packets (about 12 bytes on the wire each): the ring alone, and with
         * the disk's writer behind it. Printed for the record; the bounds only catch a gross regression.
         */
        @Test
        void capture_costs_little_a_packet(@TempDir Path dir) throws Exception {
            byte[] payload = {1, 2, 3, 4, 5, 6, 7, 8, 9};
            InboundLog ring = new InboundLog(32 << 20, null);
            InboundLogWriter writer = new InboundLogWriter(dir, 1L << 30, "w", 64, InboundRecords.segment(1, 0, "w", "r"), line -> {});
            InboundLog both = new InboundLog(32 << 20, writer);
            for (InboundLog log : List.of(ring, both)) {
                for (int i = 0; i < 2_000_000; i++) {
                    log.packet(i / 2000, i, i % 2000, 100_000 + i % 2000, 99, 0, payload, payload.length);
                }
            }
            int n = 10_000_000;
            double[] ns = new double[2];
            int k = 0;
            for (InboundLog log : List.of(ring, both)) {
                long start = System.nanoTime();
                for (int i = 0; i < n; i++) {
                    log.packet(i / 2000, i, i % 2000, 100_000 + i % 2000, 99, 0, payload, payload.length);
                    if (i % 2000 == 1999) {
                        log.tickEnd(0);
                    }
                }
                ns[k++] = (System.nanoTime() - start) / (double) n;
            }
            both.close();
            long raw = ring.ringBytesWritten();
            System.out.printf("inbound log capture: %.1f ns a packet to the ring, %.1f with the writer; %.1f B a record; %d written, %d lost%n",
                    ns[0], ns[1], raw / (double) ring.packets(), writer.written(), writer.lostPackets());
            assertTrue(ns[0] < 2_000 && ns[1] < 2_000, ns[0] + " and " + ns[1] + " ns");
        }
    }
}
