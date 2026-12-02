package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.GZIPInputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A session's recording: upstream's path under the log directory, the pcap's global header, the metadata first, then
 * every frame sent and packet received in order in rscminus's framing; written in chunks as it grows, under a
 * {@code .part} name until the logout closes it.
 */
class PcapTest {

    /** One pcap record: whether the server sent it, the opcode in its rscminus header, and what follows that header. */
    record Rec(boolean fromServer, int opcode, byte[] rest) {}

    static List<Rec> read(Path file) throws IOException {
        byte[] all;
        try (GZIPInputStream in = new GZIPInputStream(Files.newInputStream(file))) {
            all = in.readAllBytes();
        }
        DataInputStream d = new DataInputStream(new ByteArrayInputStream(all));
        assertEquals(0xa1b2c3d4, d.readInt());
        assertEquals(2, d.readShort());
        assertEquals(4, d.readShort());
        d.readInt();
        d.readInt();
        assertEquals(65535, d.readInt());
        assertEquals(1, d.readInt());
        List<Rec> out = new ArrayList<>();
        while (d.available() > 0) {
            d.readInt();
            d.readInt();
            int saved = d.readInt();
            assertEquals(saved, d.readInt());
            byte[] r = new byte[saved];
            d.readFully(r);
            DataInputStream p = new DataInputStream(new ByteArrayInputStream(r, 14, saved - 14));
            boolean fromServer = p.readByte() == 0;
            int opcode = p.readInt();
            out.add(new Rec(fromServer, opcode, p.readAllBytes()));
        }
        return out;
    }

    @Test
    void a_session_is_its_metadata_then_every_frame_in_order(@TempDir Path logs) throws Exception {
        Pcap.Recorder r = Pcap.start(logs, "Cabbage 1", "alice", 64, 10010, true, 6, "10.1.2.3", line -> {});
        assertTrue(r.file().startsWith(logs.resolve("pcaps").resolve("Cabbage 1").resolve("alice")), r.file().toString());
        assertTrue(r.file().getFileName().toString().matches("\\d{4}-\\d\\d-\\d\\d_\\d\\d\\.\\d\\d\\.\\d\\d alice\\.pcap\\.gz"), r.file().toString());
        byte[] big = new byte[300];
        big[299] = 7;
        r.sent(131, new byte[] {1, 2, 3}, 0, 3);
        r.received(235, new byte[] {9});
        r.sent(79, big, 0, big.length);
        r.sent(4, new byte[0], 0, 0);
        r.close();
        Pcap.drain(10_000);
        assertTrue(Files.exists(r.file()));
        assertFalse(Files.exists(r.file().resolveSibling(r.file().getFileName() + ".part")));
        List<Rec> recs = read(r.file());
        assertEquals(5, recs.size());
        Rec meta = recs.getFirst();
        assertEquals(Pcap.VIRTUAL_OPCODE_SERVER_METADATA, meta.opcode());
        assertTrue(meta.fromServer());
        DataInputStream m = new DataInputStream(new ByteArrayInputStream(meta.rest()));
        m.readUnsignedByte();
        assertEquals(Pcap.VIRTUAL_OPCODE_SERVER_METADATA & 0xFF, m.readUnsignedByte());
        assertEquals(64, m.readInt());
        assertEquals(10010, m.readInt());
        assertEquals(0, m.readInt(), "a custom client");
        m.readLong();
        assertEquals(6, m.readInt());
        assertEquals("\0Cabbage 1\0\0alice\0\00010.1.2.3\0", new String(m.readAllBytes(), StandardCharsets.UTF_8));
        assertArrayEquals(new byte[] {4, (byte) 131, 1, 2, 3}, recs.get(1).rest());
        assertFalse(recs.get(2).fromServer());
        assertArrayEquals(new byte[] {2, (byte) 235, 9}, recs.get(2).rest());
        byte[] longOne = recs.get(3).rest();
        assertEquals(301 / 256 + 160, longOne[0] & 0xFF, "a length of 160 or more in two bytes");
        assertEquals(301 & 0xFF, longOne[1] & 0xFF);
        assertEquals(79, longOne[2]);
        assertEquals(7, longOne[longOne.length - 1]);
        assertArrayEquals(new byte[] {1, 4}, recs.get(4).rest());
    }

    @Test
    void a_long_session_goes_to_its_file_in_chunks_as_it_grows(@TempDir Path logs) throws Exception {
        Pcap.Recorder r = Pcap.start(logs, "Authentic 1", "bob", 64, 235, false, 1, "10.1.2.3", line -> {});
        byte[] payload = new byte[200];
        int frames = 4 * Pcap.CHUNK / 220;
        for (int i = 0; i < frames; i++) {
            payload[0] = (byte) i;
            r.sent(79, payload, 0, payload.length);
        }
        Pcap.drain(10_000);
        Path part = r.file().resolveSibling(r.file().getFileName() + ".part");
        assertTrue(Files.size(part) > 0, "written before the logout");
        r.close();
        Pcap.drain(10_000);
        List<Rec> recs = read(r.file());
        assertEquals(frames + 1, recs.size());
        for (int i = 0; i < frames; i++) {
            assertEquals((byte) i, recs.get(i + 1).rest()[3]);
        }
    }
}
