package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.net.ChannelFrames;
import fastrsc.server.net.FrameReader;
import fastrsc.server.protocol.Isaac;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The machine token, the characters' files, the frames cut whole, the configs' key and the ports. */
class TunnelPartsTest {

    @TempDir
    Path dir;

    @Test
    void the_token_is_made_once_of_twenty_lowercase_letters_and_digits_its_owners_alone() throws Exception {
        Path file = MachineToken.file(Map.of(), dir);
        assertEquals(dir.resolve(".token"), file);
        assertEquals(Path.of("/t/x"), MachineToken.file(Map.of(MachineToken.ENV, "/t/x"), dir));
        MachineToken t = MachineToken.load(file);
        assertEquals(true, t.token().matches("[a-z0-9]{20}"), t.token());
        assertEquals("rw-------", PosixFilePermissions.toString(Files.getPosixFilePermissions(file)));
        assertEquals(t.token(), MachineToken.load(file).token(), "generated once");
        assertEquals(true, t.matches(t.token()));
        assertEquals(false, t.matches(t.token().toUpperCase()));
        assertEquals(false, t.matches(null));
        String old = t.token();
        String now = t.regenerate();
        assertNotEquals(old, now);
        assertEquals(now + "\n", Files.readString(file));
        Files.writeString(file, "not a token\n");
        assertNotEquals("not a token", MachineToken.load(file).token(), "a file not of the form is made anew");
    }

    @Test
    void another_launchers_regenerate_counts_at_once() throws Exception {
        Path file = dir.resolve(".token");
        MachineToken a = MachineToken.load(file);
        MachineToken b = MachineToken.load(file);
        String now = b.regenerate();
        Files.setLastModifiedTime(file, java.nio.file.attribute.FileTime.fromMillis(System.currentTimeMillis() + 5000));
        assertEquals(true, a.matches(now));
    }

    @Test
    void a_characters_file_in_its_realms_folder_holds_its_world_written_default_and_changed_line_by_line() throws Exception {
        Characters c = new Characters(dir);
        c.ensure("kimchi", List.of("Wren", "Mr Robin"));
        assertEquals("default", c.world("Wren", "kimchi"));
        assertEquals("default", c.read("wren", "kimchi"));
        Path f = dir.resolve("Kimchi/characters/Wren.properties");
        assertEquals("world=default\n", Files.readString(f), "a new file is that line alone");
        Files.writeString(f, "# mine\nworld=3\nother=x\n");
        c.ensure("kimchi", List.of("Wren"));
        assertEquals("3", c.world("WREN", "Kimchi"), "a file there is kept; its name's and the realm's case ignored");
        c.write("wren", "kimchi", "7");
        assertEquals("# mine\nworld=7\nother=x\n", Files.readString(f), "only that line rewritten");
        Files.writeString(f, "world=nonsense\n");
        assertEquals("default", c.world("Wren", "kimchi"), "what is not a number is default");
        assertEquals("nonsense", c.read("Wren", "kimchi"), "read as written");
        Files.writeString(f, "kimchi.world=3\n");
        assertEquals("default", c.world("Wren", "kimchi"), "a key other than world= is not read");
        assertEquals(null, c.read("Wren", "kimchi"));
        assertEquals(List.of("Mr Robin", "Wren"), c.names("kimchi"));
        assertEquals(List.of(), c.names("radium"), "nothing in another realm's folder");
        assertEquals(Characters.DEFAULT, c.world("Wren", "radium"));
        assertThrows(IllegalArgumentException.class, () -> c.write("../x", "kimchi", "1"));
    }

    @Test
    void the_worlds_frames_are_handed_on_whole_and_an_isaac_familys_opcode_ciphered() {
        List<byte[]> got = new ArrayList<>();
        ChannelFrames.Outbound custom = new ChannelFrames.Outbound(FrameReader.Framing.CUSTOM, null);
        byte[] two = {0, 4, 1, 2, 0, 3, 5};
        for (byte b : two) {
            custom.feed(new byte[] {b}, 0, 1, got::add);
        }
        assertEquals(2, got.size());
        assertArrayEquals(new byte[] {0, 4, 1, 2}, got.get(0));
        assertArrayEquals(new byte[] {0, 3, 5}, got.get(1));
        got.clear();
        ChannelFrames.Outbound u16 = new ChannelFrames.Outbound(FrameReader.Framing.U16, null);
        u16.feed(new byte[] {0, 2, 9, 1, 0}, 0, 5, got::add);
        assertArrayEquals(new byte[] {0, 2, 9, 1}, got.get(0));
        got.clear();
        int[] keys = {1, 2, 3, 4};
        ChannelFrames.Outbound isaac = new ChannelFrames.Outbound(FrameReader.Framing.ISAAC, new Isaac(keys));
        byte[] big = new byte[2 + 200];
        big[0] = (byte) 160;
        big[1] = (byte) 200;
        big[2] = 77;
        isaac.feed(new byte[] {1, 33, 3, 9, 44, 8}, 0, 6, got::add);
        isaac.feed(big, 0, big.length, got::add);
        Isaac client = new Isaac(keys);
        assertEquals(3, got.size());
        assertEquals(33, client.decode(got.get(0)[1] & 0xFF), "a frame of the opcode alone");
        assertEquals(44, client.decode(got.get(1)[2] & 0xFF), "under 160 the opcode is the third byte");
        assertEquals(9, got.get(1)[1]);
        assertEquals(77, client.decode(got.get(2)[2] & 0xFF), "a two-byte length");
        isaac.feed(new byte[] {5, 1}, 0, 2, got::add);
        isaac.discardPartial();
        isaac.feed(new byte[] {1, 2}, 0, 2, got::add);
        assertEquals(4, got.size(), "a frame cut by a lost link is dropped, the next read whole");
    }

    @Test
    void the_clients_frames_are_encoded_as_they_came() {
        assertArrayEquals(new byte[] {1, 7}, ChannelFrames.encode(7, new byte[0], FrameReader.Head.ONE));
        assertArrayEquals(new byte[] {3, 2, 7, 1}, ChannelFrames.encode(7, new byte[] {1, 2}, FrameReader.Head.ONE));
        byte[] f = ChannelFrames.encode(7, new byte[300], FrameReader.Head.TWO);
        assertEquals(160 + 301 / 256, f[0] & 0xFF);
        assertEquals(301 % 256, f[1] & 0xFF);
        assertArrayEquals(new byte[] {0, 2, 7, 9}, ChannelFrames.encode(7, new byte[] {9}, FrameReader.Head.U16));
    }

    @Test
    void the_configs_carry_the_launchers_key_their_length_made_again() {
        byte[] f = FakeLauncher.FakeLink.CONFIGS;
        byte[] mine = ChannelFrames.withKey(f, BigInteger.valueOf(3), new BigInteger("123456789012345678901234567890"));
        assertEquals(mine.length, (mine[0] & 0xFF) << 8 | mine[1] & 0xFF);
        String s = new String(mine, StandardCharsets.ISO_8859_1);
        assertEquals(true, s.contains("\u00013\n123456789012345678901234567890\n\u0007\u0008"), s);
        assertEquals("\u0013Kimchi\n\u00013\n", s.substring(2, s.indexOf("123")), "the settings before the key kept");
        assertThrows(IllegalArgumentException.class, () -> ChannelFrames.withKey(new byte[] {0, 5, 19, 1, 2}, BigInteger.ONE, BigInteger.TWO));
    }

    @Test
    void the_configs_a_world_sends_at_a_join_carry_the_launchers_key_so_the_next_login_is_read() {
        var k = Tunnel.launcherKeys();
        List<byte[]> got = new ArrayList<>();
        new ChannelFrames.Outbound(FrameReader.Framing.CUSTOM, null, k.exponent(), k.modulus()).feed(FakeLauncher.FakeLink.CONFIGS, 0,
                FakeLauncher.FakeLink.CONFIGS.length, got::add);
        assertArrayEquals(ChannelFrames.withKey(FakeLauncher.FakeLink.CONFIGS, k.exponent(), k.modulus()), got.get(0));
        got.clear();
        new ChannelFrames.Outbound(FrameReader.Framing.CUSTOM, null, k.exponent(), k.modulus()).feed(new byte[] {0, 4, 20, 1}, 0, 4, got::add);
        assertArrayEquals(new byte[] {0, 4, 20, 1}, got.get(0), "any other frame as it came");
    }

    @Test
    void the_launchers_key_is_its_published_pair() {
        var k = Tunnel.launcherKeys();
        assertEquals(512, k.modulus().bitLength(), "rsc-c's limit");
        BigInteger m = new BigInteger("424242");
        assertEquals(m, new BigInteger(k.decrypt(m.modPow(k.exponent(), k.modulus()).toByteArray())));
    }

    @Test
    void aposs_compiled_in_key_is_the_launchers() throws Exception {
        Path constants = Path.of(System.getProperty("user.dir")).resolve("../clients/apos/client/src/main/java/com/aposbot/Constants.java");
        String src = Files.readString(constants);
        var k = Tunnel.launcherKeys();
        assertTrue(src.contains("RSA_MODULUS = \"" + k.modulus() + "\""), "APOS's RSA_MODULUS");
        assertTrue(src.contains("RSA_EXPONENT = \"" + k.exponent() + "\""), "APOS's RSA_EXPONENT");
    }

    @Test
    void the_authentic_realms_take_the_stock_port_first() {
        List<SiteApi.Realm> realms = List.of(new SiteApi.Realm("kimchi", "Kimchi", false), new SiteApi.Realm("radium", "Radium", true));
        assertEquals(Map.of("radium", 43594, "kimchi", 43595), Tunnel.defaultPorts(realms));
    }
}
