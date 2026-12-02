package fastrsc.tools.authentic;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.zip.GZIPOutputStream;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class ReplayTest {

    private static final int[] KEYS = {0x12345678, -0x6789abc, 0x0badf00d, 42};

    /** One packet framed as the 235 server and client frame it, the opcode shuffled by {@code isaac}. */
    private static void frame(ByteArrayOutputStream out, Isaac isaac, int opcode, byte[] payload) {
        int length = payload.length + 1;
        int wire = isaac == null ? opcode : (opcode + isaac.next()) & 0xFF;
        if (length >= 160) {
            out.write(length / 256 + 160);
            out.write(length & 0xFF);
            out.write(wire);
            out.writeBytes(payload);
        } else {
            out.write(length);
            if (payload.length > 0) {
                out.write(payload[payload.length - 1]);
                out.write(wire);
                out.write(payload, 0, payload.length - 1);
            } else {
                out.write(wire);
            }
        }
    }

    private static byte[] quoted(String s) {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        b.write(0);
        b.writeBytes(s.getBytes(StandardCharsets.ISO_8859_1));
        b.write(0);
        return b.toByteArray();
    }

    /** A stream file: one record per chunk at its frame, then the end marker. */
    private static void stream(Path file, int[] frames, byte[][] chunks) throws IOException {
        try (DataOutputStream out = new DataOutputStream(new GZIPOutputStream(Files.newOutputStream(file)))) {
            for (int i = 0; i < chunks.length; i++) {
                out.writeInt(frames[i]);
                out.writeInt(chunks[i].length);
                out.write(chunks[i]);
            }
            out.writeInt(-1);
        }
    }

    @Test
    void framesAndUnshufflesBothStreams(@TempDir Path dir) throws IOException {
        try (DataOutputStream v = new DataOutputStream(Files.newOutputStream(dir.resolve("version.bin")))) {
            v.writeInt(1);
            v.writeInt(235);
        }
        try (DataOutputStream k = new DataOutputStream(Files.newOutputStream(dir.resolve("keys.bin")))) {
            for (int key : KEYS) {
                k.writeInt(key);
            }
        }

        Isaac server = new Isaac(KEYS);
        ByteArrayOutputStream login = new ByteArrayOutputStream();
        login.write(64);
        frame(login, server, 51, new byte[] {0, 0, 1, 0});
        byte[] welcome = new byte[2 + quoted("Welcome to RuneScape!").length];
        welcome[0] = 3;
        System.arraycopy(quoted("Welcome to RuneScape!"), 0, welcome, 2, welcome.length - 2);
        frame(login, server, 131, welcome);
        ByteArrayOutputStream later = new ByteArrayOutputStream();
        byte[] big = new byte[200];
        for (int i = 0; i < big.length; i++) {
            big[i] = (byte) i;
        }
        frame(later, server, 48, big);
        frame(later, server, 83, new byte[0]);
        byte[] laterBytes = later.toByteArray();
        byte[] first = java.util.Arrays.copyOfRange(laterBytes, 0, 100);
        byte[] second = java.util.Arrays.copyOfRange(laterBytes, 100, laterBytes.length);
        stream(dir.resolve("in.bin.gz"), new int[] {10, 40, 41}, new byte[][] {login.toByteArray(), first, second});

        ByteArrayOutputStream loginPacket = new ByteArrayOutputStream();
        byte[] block = new byte[170];
        block[0] = 0;
        block[4] = (byte) 235;
        frame(loginPacket, null, 0, block);
        Isaac client = new Isaac(KEYS);
        ByteArrayOutputStream actions = new ByteArrayOutputStream();
        frame(actions, client, 67, new byte[0]);
        frame(actions, client, 187, new byte[] {0, 100, 2, 0, 1, -1});
        stream(dir.resolve("out.bin.gz"), new int[] {5, 60}, new byte[][] {loginPacket.toByteArray(), actions.toByteArray()});

        Replay r = Replay.read(dir);
        assertEquals(1, r.format);
        assertEquals(235, r.revision);
        assertNull(r.in.stop());
        assertNull(r.out.stop());
        List<Packet> s = r.server;
        assertEquals(List.of(Packet.CONNECT, 51, 131, 48, 83), s.stream().map(Packet::opcode).toList());
        assertEquals("type 3 info 0 \"Welcome to RuneScape!\"", Layouts.describe(s.get(2)));
        assertEquals(200, s.get(3).payload().length);
        assertEquals((byte) 199, s.get(3).payload()[199]);
        assertEquals(41, s.get(3).frame(), "a packet carries the frame of the read that completed it");
        List<Packet> c = r.client;
        assertEquals(List.of(Packet.CONNECT, 67, 187), c.stream().map(Packet::opcode).toList());
        assertEquals("from 100,512 1 steps", Layouts.describe(c.get(2)));
        assertEquals(60, c.get(2).frame());
    }

    @Test
    void readsOneRecordingFromEachArchive() throws IOException {
        Path root = Path.of(System.getProperty("replays.root", System.getProperty("user.home") + "/projects/openrsc/authentic-replays"));
        Assumptions.assumeTrue(Files.isDirectory(root.resolve("rscplus-replays")), "the rscplus archives are not cloned under " + root);
        // A Dragon Slayer walkthrough.
        Path original = Recordings.resolve(root, "R-373c62c6");
        List<Archive.Entry> supplemental = Archive.entries(root).stream()
            .filter(e -> e.archive().equals("rscplus-supplemental-replays")).limit(1).toList();
        Assumptions.assumeFalse(supplemental.isEmpty());
        for (Path dir : List.of(original, supplemental.getFirst().dir())) {
            Replay r = Replay.read(dir);
            assertEquals(235, r.revision);
            String id = Recordings.id(dir);
            assertNull(r.in.stop(), id);
            // A recording's last read can be a single byte, which frames as a packet of unknown opcode.
            assertTrue(r.server.subList(0, r.server.size() - 1).stream().allMatch(p -> p.connect() || Opcodes.knownServer(p.opcode())), id);
            assertTrue(r.client.stream().allMatch(p -> p.connect() || p.scrubbed() || Opcodes.knownClient(p.opcode())), id);
            assertEquals(51, r.server.get(1).opcode());
        }
    }
}
