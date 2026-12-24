package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.Random;
import java.util.zip.GZIPInputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The parity vectors the Rust server's session recording ({@code rust/server}'s {@code net::pcap}) is held to: what a
 * recording's file unpacks to, for sessions of scripted packets. Made here from a fixed seed, a session a line: its
 * metadata's fields, its packets ({@code s} sent, {@code r} received, {@code c} closed, each with its opcode and its
 * payload in hex; the last session {@code chunks}, that many frames 79 of 200 bytes each its frame's number), then the
 * file's bytes in hex with every clock reading in them zeroed (each record's two stamps and the metadata's start), the
 * last session's as their SHA-256, and held to {@code rust/server/tests/vectors/pcap.txt}; what this makes is always written to
 * {@code build/vectors-made}, to copy over the file when it is meant to change.
 */
class PcapVectorsTest {

    private static final Path FROZEN = Path.of("../rust/server/tests/vectors");
    private static final Path MADE = Path.of("build/vectors-made");
    private static final HexFormat HEX = HexFormat.of();

    private static String hex(byte[] b) {
        return b.length == 0 ? "-" : HEX.formatHex(b);
    }

    /** The file's bytes, each record's stamps and the first record's start time zeroed. */
    private static byte[] unpacked(Path file) throws IOException {
        byte[] all;
        try (GZIPInputStream in = new GZIPInputStream(Files.newInputStream(file))) {
            all = in.readAllBytes();
        }
        ByteBuffer b = ByteBuffer.wrap(all);
        int at = 24;
        boolean first = true;
        while (at < all.length) {
            b.putLong(at, 0);
            int saved = b.getInt(at + 8);
            assertEquals(saved, b.getInt(at + 12));
            if (first) {
                // Two length bytes (a metadata of 160 bytes or more), or one, then the opcode's byte and three ints.
                int head = at + 16 + 19 + ((all[at + 16 + 19] & 0xFF) >= 160 ? 2 : 1) + 1 + 12;
                b.putLong(head, 0);
                first = false;
            }
            at += 16 + saved;
        }
        assertEquals(all.length, at);
        return all;
    }

    @Test
    void sessions(@TempDir Path logs) throws Exception {
        StringBuilder out = new StringBuilder();
        Random r = new Random(11);
        int[] sizes = {0, 1, 2, 157, 158, 159, 160, 161, 254, 255, 256, 300, 4999, 5000};
        String[][] who = {{"Cabbage 1", "alice", "10.1.2.3"}, {"Authentic 1", "bob", "2001:db8::1"}, {"\u00c9t\u00e9", "c d", ""},
                {"W".repeat(150), "long name", "198.51.100.200"}, {"Chunks", "eve", "127.0.0.1"}};
        for (int s = 0; s < who.length; s++) {
            int response = s == 0 ? 64 : r.nextInt(256);
            int version = s % 2 == 0 ? 10010 : 235;
            boolean custom = s % 2 == 0;
            Pcap.Recorder rec = Pcap.start(logs, who[s][0], who[s][1], response, version, custom, s + 1, who[s][2], line -> {});
            out.append(HEX.formatHex(who[s][0].getBytes(StandardCharsets.UTF_8))).append('\t')
                    .append(HEX.formatHex(who[s][1].getBytes(StandardCharsets.UTF_8))).append('\t').append(hex(who[s][2].getBytes(StandardCharsets.UTF_8)))
                    .append('\t').append(response).append('\t').append(version).append('\t').append(custom).append('\t').append(s + 1).append('\t');
            int packets = s == 4 ? 4 * Pcap.CHUNK / 220 : 40;
            StringBuilder script = new StringBuilder();
            for (int i = 0; i < packets && s == 4; i++) {
                byte[] payload = new byte[200];
                Arrays.fill(payload, (byte) i);
                rec.sent(79, payload, 0, payload.length);
            }
            if (s == 4) {
                script.append("chunks ").append(packets);
            }
            for (int i = 0; i < packets && s != 4; i++) {
                int opcode = switch (r.nextInt(12)) {
                    case 0 -> 10000;
                    case 1 -> 10001;
                    case 2 -> 0;
                    case 3 -> 255;
                    default -> r.nextInt(256);
                };
                byte[] payload = new byte[i < sizes.length ? sizes[i] : r.nextInt(200)];
                r.nextBytes(payload);
                boolean sent = r.nextBoolean();
                // A connect the server sends reads its payload's first byte.
                if (opcode == 10000 && sent && payload.length == 0) {
                    payload = new byte[] {(byte) r.nextInt(256)};
                }
                if (sent) {
                    rec.sent(opcode, payload, 0, payload.length);
                } else {
                    rec.received(opcode, payload);
                }
                script.append(sent ? 's' : 'r').append(opcode).append(':').append(hex(payload)).append(' ');
                if (s == 2 && i == 30) {
                    rec.close();
                    script.append("c ");
                }
            }
            rec.close();
            Pcap.drain(10_000);
            assertTrue(Files.exists(rec.file()), rec.file().toString());
            byte[] file = unpacked(rec.file());
            out.append(script.toString().trim()).append('\t')
                    .append(s == 4 ? "sha256:" + HEX.formatHex(MessageDigest.getInstance("SHA-256").digest(file)) : HEX.formatHex(file)).append('\n');
        }
        byte[] made = out.toString().getBytes(StandardCharsets.UTF_8);
        Path now = Files.createDirectories(MADE).resolve("pcap.txt");
        Files.write(now, made);
        Path frozen = FROZEN.resolve("pcap.txt");
        assertTrue(Files.isRegularFile(frozen), frozen + " is missing: " + now + " is what this code makes");
        assertTrue(Arrays.equals(made, Files.readAllBytes(frozen)), frozen + " is not what this code makes now, " + now);
    }
}
