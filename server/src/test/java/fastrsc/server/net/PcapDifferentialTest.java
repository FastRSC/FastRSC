package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.protocol.Reference;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A session recorded by fastrsc and by the reference jar's own {@code PcapLogger} (PcapLogger.java) from the same
 * packets: the same records, byte for byte, but for each record's timestamp and the metadata's start time, which are
 * each side's clock. The metadata is built with the reference's {@code PacketBuilder} as its login builds it
 * (LoginPacketHandler.java:62-71). Upstream's writes under the working directory's {@code logs/pcaps}, removed after.
 */
@Tag("differential")
class PcapDifferentialTest {

    @Test
    void a_session_records_as_upstreams_pcap_logger_records_it(@TempDir Path logs) throws Exception {
        Assumptions.assumeTrue(Reference.jar() != null, "no server.referenceJar");
        String server = "pcapdiff" + ProcessHandle.current().pid();
        Path upstreamRoot = Path.of("logs", "pcaps", server);
        List<Path> made = new ArrayList<>();
        for (Path p : List.of(Path.of("logs"), Path.of("logs", "pcaps"))) {
            if (!Files.exists(p)) {
                made.addFirst(p);
            }
        }
        try (Reference ref = new Reference(Reference.jar())) {
            Object up = ref.make("com.openrsc.server.net.PcapLogger", server, "2026-11", "carol", "upstream");
            Object meta = ref.make("com.openrsc.server.net.PacketBuilder");
            Reference.call(meta, "setID", Pcap.VIRTUAL_OPCODE_SERVER_METADATA);
            Reference.call(meta, "writeInt", 64);
            Reference.call(meta, "writeInt", 235);
            Reference.call(meta, "writeInt", 1);
            Reference.call(meta, "writeLong", 0L);
            Reference.call(meta, "writeInt", 3);
            Reference.call(meta, "writeZeroQuotedString", server);
            Reference.call(meta, "writeZeroQuotedString", "carol");
            Reference.call(meta, "writeZeroQuotedString", "10.9.8.7");
            Reference.call(up, "addPacket", Reference.call(meta, "toPacket"), true);
            Pcap.Recorder ours = Pcap.start(logs, server, "carol", 64, 235, false, 3, "10.9.8.7", line -> {});

            Random rng = new Random(4);
            for (int i = 0; i < 400; i++) {
                int opcode = rng.nextInt(256);
                byte[] payload = new byte[switch (i % 4) {
                    case 0 -> 0;
                    case 1 -> rng.nextInt(158);
                    case 2 -> 158 + rng.nextInt(4);
                    default -> rng.nextInt(5000);
                }];
                rng.nextBytes(payload);
                boolean sent = rng.nextBoolean();
                Object builder = ref.make("com.openrsc.server.net.PacketBuilder");
                Reference.call(builder, "setID", opcode);
                Reference.call(builder, "writeBytes", (Object) payload);
                Reference.call(up, "addPacket", Reference.call(builder, "toPacket"), sent);
                if (sent) {
                    ours.sent(opcode, payload, 0, payload.length);
                } else {
                    ours.received(opcode, payload);
                }
            }
            ours.close();
            Pcap.drain(10_000);
            Reference.call(up, "exportPCAP");
            List<byte[]> a = records(Files.readAllBytes(upstreamRoot.resolve("carol").resolve("2026-11").resolve("upstream.pcap.gz")));
            List<byte[]> b = records(Files.readAllBytes(ours.file()));
            assertEquals(a.size(), b.size());
            for (int i = 0; i < a.size(); i++) {
                byte[] x = a.get(i);
                byte[] y = b.get(i);
                if (i == 0) {
                    // The metadata's start time: the long after its three ints, past the record's 16-byte header, the 19 of
                    // its Ethernet and rscminus headers, and the length and opcode bytes.
                    for (int k = 16 + 19 + 2 + 12; k < 16 + 19 + 2 + 20; k++) {
                        x[k] = 0;
                        y[k] = 0;
                    }
                }
                assertArrayEquals(x, y, "record " + i);
            }
        } finally {
            if (Files.exists(upstreamRoot)) {
                try (var walk = Files.walk(upstreamRoot)) {
                    for (Path p : walk.sorted(Comparator.reverseOrder()).toList()) {
                        Files.delete(p);
                    }
                }
            }
            for (Path p : made) {
                Files.deleteIfExists(p);
            }
        }
    }

    /** The file's records after its global header, each with its timestamp zeroed. */
    private static List<byte[]> records(byte[] gz) throws Exception {
        byte[] all;
        try (var in = new java.util.zip.GZIPInputStream(new java.io.ByteArrayInputStream(gz))) {
            all = in.readAllBytes();
        }
        List<byte[]> out = new ArrayList<>();
        int at = 24;
        while (at < all.length) {
            int saved = java.nio.ByteBuffer.wrap(all, at + 8, 4).getInt();
            byte[] r = java.util.Arrays.copyOfRange(all, at, at + 16 + saved);
            java.util.Arrays.fill(r, 0, 8, (byte) 0);
            out.add(r);
            at += 16 + saved;
        }
        return out;
    }
}
