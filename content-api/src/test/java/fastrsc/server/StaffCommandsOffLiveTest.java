package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.world.config.ConfigException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The staff command switches on a live Uranium world, a deliberate deviation (design §2, D-staff-commands): a command a
 * deployment turns off, and its aliases, are answered as a command no plugin has a branch for, which upstream answers
 * with nothing (CommandHandler.java:126-130), and run nothing; the world logs it; the other commands run. A conf key
 * that names no command or an alias refuses the boot. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class StaffCommandsOffLiveTest {

    private static final int ADMIN = 1;
    private static final int USER = 10;

    @Test
    void anOffCommandAndItsAliasesAreAnsweredAsAnUnknownCommandAndRunNothing(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of("staff_command_info", "off", "staff_command_kick", "off"),
                new ContentLiveWorld.Character("boss", ADMIN, 120, 648), new ContentLiveWorld.Character("pleb", USER, 121, 648));
                ContentLiveWorld.Client boss = live.logIn("boss");
                ContentLiveWorld.Client pleb = live.logIn("pleb")) {
            live.ticks(3);
            // The opcodes an idle world sends each tick: the views' updates. The steps are short: a client that sends
            // nothing is logged out after its idle time.
            Set<Integer> idle = new TreeSet<>();
            for (int i = 0; i < 2; i++) {
                idle.addAll(after(live, boss, null));
            }
            assertFalse(beyond(idle, after(live, boss, "ipcount pleb")).isEmpty(), "a command left on answers");
            assertTrue(boss.text().contains("pleb IP address: 127.0.0.1 has 2 connections"), "::ipcount answered");
            Set<Integer> unknown = beyond(idle, after(live, boss, "nosuchstaffcommand pleb"));
            assertEquals(Set.of(), unknown, "an unknown command is answered with nothing");
            for (String off : new String[] {"kick pleb", "info pleb", "about pleb"}) {
                assertEquals(unknown, beyond(idle, after(live, boss, off)), "::" + off + " answered as an unknown command");
            }
            assertNotNull(live.of("pleb", p -> p), "the kick ran nothing");
            assertFalse(pleb.closed());
            String log = live.log();
            assertTrue(log.contains("staff commands off: ::info, ::kick"), log);
            assertTrue(log.contains("staff command ::about of boss: off"), log);
            assertTrue(log.contains("staff command ::kick of boss: off"), log);
            assertFalse(log.contains("staff command ::nosuchstaffcommand"), log);
        }
    }

    @Test
    void aKeyThatNamesNoCommandOrAnAliasRefusesTheBoot(@TempDir Path dir) {
        ContentLiveWorld.dataRoot();
        ConfigException none = assertThrows(ConfigException.class, () -> ContentLiveWorld.boot(dir.resolve("a"), "uranium.conf",
                Map.of("staff_command_bann", "off")));
        assertTrue(none.getMessage().contains("staff_command_bann names no staff command"), none.getMessage());
        ConfigException alias = assertThrows(ConfigException.class, () -> ContentLiveWorld.boot(dir.resolve("b"), "uranium.conf",
                Map.of("staff_command_about", "off")));
        assertTrue(alias.getMessage().contains("an alias of ::info"), alias.getMessage());
    }

    private static Set<Integer> beyond(Set<Integer> idle, Set<Integer> opcodes) {
        Set<Integer> out = new TreeSet<>(opcodes);
        out.removeAll(idle);
        return out;
    }

    /**
     * The opcodes of the frames the client is sent from {@code command}, none for none, until three ticks after: the views'
     * per-tick updates and whatever answers the command.
     */
    private static Set<Integer> after(ContentLiveWorld live, ContentLiveWorld.Client c, String command) throws Exception {
        live.ticks(1);
        String before = c.text();
        int from = before.length() - tail(before.getBytes(StandardCharsets.ISO_8859_1));
        if (command != null) {
            c.command(command);
        }
        live.ticks(3);
        byte[] b = c.text().substring(from).getBytes(StandardCharsets.ISO_8859_1);
        Set<Integer> frames = new TreeSet<>();
        // A custom client's frame: a u16 length counting itself, then the opcode and the payload (Outbox.java:14).
        for (int i = 0; i + 2 <= b.length; ) {
            int len = (b[i] & 0xff) << 8 | b[i + 1] & 0xff;
            if (len < 3 || i + len > b.length) {
                break;
            }
            frames.add(b[i + 2] & 0xff);
            i += len;
        }
        return frames;
    }

    /** The bytes at the end of {@code b} that are no whole frame yet. */
    private static int tail(byte[] b) {
        int i = 0;
        while (i + 2 <= b.length) {
            int len = (b[i] & 0xff) << 8 | b[i + 1] & 0xff;
            if (len < 3 || i + len > b.length) {
                break;
            }
            i += len;
        }
        return b.length - i;
    }
}
