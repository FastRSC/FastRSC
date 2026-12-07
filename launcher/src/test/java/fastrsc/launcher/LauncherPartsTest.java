package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.math.BigInteger;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The machine token, the characters' files, the login key and the ports. */
class LauncherPartsTest {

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
    void the_launchers_key_is_its_published_one() {
        assertEquals(512, LoginKey.LAUNCHER.modulus().bitLength(), "rsc-c's limit");
        assertEquals(BigInteger.valueOf(65537), LoginKey.LAUNCHER.exponent());
    }

    @Test
    void aposs_compiled_in_key_is_the_launchers() throws Exception {
        Path constants = Path.of(System.getProperty("user.dir")).resolve("../clients/apos/client/src/main/java/com/aposbot/Constants.java");
        String src = Files.readString(constants);
        var k = LoginKey.LAUNCHER;
        assertTrue(src.contains("RSA_MODULUS = \"" + k.modulus() + "\""), "APOS's RSA_MODULUS");
        assertTrue(src.contains("RSA_EXPONENT = \"" + k.exponent() + "\""), "APOS's RSA_EXPONENT");
    }

    @Test
    void the_authentic_realms_take_the_stock_port_first() {
        List<SiteApi.Realm> realms = List.of(new SiteApi.Realm("kimchi", "Kimchi", false), new SiteApi.Realm("radium", "Radium", true));
        assertEquals(Map.of("radium", 43594, "kimchi", 43595), Window.defaultPorts(realms));
    }
}
