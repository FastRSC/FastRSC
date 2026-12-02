package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.persist.GameLogRow;
import fastrsc.server.persist.GameLogWriter;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CopyOnWriteArrayList;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code banPlayer}'s deliberate deviations (design §2, U43, U112). An unban leaves an online player playing, as
 * {@code banPlayersByUsernames} does, where upstream logs it out as banned before it tests the time
 * (GameDatabase.java:467-469, :471; U43). A ban's staff log names the banned player first, where upstream names the staff
 * member twice (:472, :474; U112). On a live Uranium world with its content over sockets; runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class BanLiveTest {

    /** The admin group (Player.isAdmin). */
    private static final int ADMIN = 1;
    private static final int MODERATOR = 3;
    private static final int USER = 10;

    private static String hex(String bytes) {
        StringBuilder out = new StringBuilder();
        for (char c : bytes.toCharArray()) {
            out.append(String.format("%02x ", (int) c));
        }
        return out.toString().trim();
    }

    /**
     * A frame of the custom client's {@code SEND_SERVER_MESSAGE} (131): the u16 length, which counts itself, the opcode and
     * the payload (RSCProtocolEncoderMain.java:42); the opcode; six zeros; the line.
     */
    private static String serverMessage(String line) {
        String body = "\u0083" + "\u0000".repeat(6) + line + "\n";
        int length = body.length() + 2;
        return "" + (char) (length >> 8) + (char) (length & 0xFF) + body;
    }

    /**
     * A ban of a player online on the staff member's world is tested on the target's group in play
     * (Moderator.java:1240-1245), not on the stored group, which can lag it until the next save: here the target is
     * stored an admin and a player in play, as the staff corpus's {@code ::testreset} leaves it. The bytes are upstream's
     * (corpus {@code b62470c93-85b8b88-staff}, {@code Hostile#staff-ban}, tick 33): the moderator's one line, and the
     * target's logout packet before its connection closes. Only a target not online here is tested on its stored group
     * (U165).
     */
    @Test
    void aBanOfAPlayerOnlineHereIsTestedOnItsGroupInPlayAndSendsUpstreamsBytes(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("hbmod", MODERATOR, 120, 648), new ContentLiveWorld.Character("hbuser", ADMIN, 121, 648));
                ContentLiveWorld.Client mod = live.logIn("hbmod");
                ContentLiveWorld.Client player = live.logIn("hbuser")) {
            live.ticks(2);
            live.of("hbuser", p -> p.groupId = USER);
            mod.command("ban hbuser 30");
            ContentLiveWorld.waitFor(player::closed, "the banned player's connection closed");
            live.ticks(2);
            String line = "@gre@System message:@whi@ Hbuser has been banned for 30 minutes";
            String seen = mod.text();
            int at = seen.indexOf(line);
            assertTrue(at >= 9, "the moderator's line: " + hex(seen));
            assertEquals(hex(serverMessage(line)), hex(seen.substring(at - 9, at + line.length() + 1)), "upstream's bytes");
            assertFalse(mod.text().contains("You can not ban"), mod.text());
            assertTrue(player.text().endsWith("\u0000\u0003\u0004"), "the logout packet, then the close");
            assertNull(live.of("hbuser", p -> p), "out of the world");
        }
    }

    @Test
    void anUnbanLeavesAnOnlinePlayerPlaying(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("banned", USER, 121, 648));
                ContentLiveWorld.Client staff = live.logIn("staffer");
                ContentLiveWorld.Client player = live.logIn("banned")) {
            live.ticks(2);
            staff.command("unban banned");
            ContentLiveWorld.waitFor(() -> staff.text().contains("Banned has been unbanned."), "the unban");
            live.ticks(3);
            assertNotNull(live.of("banned", p -> p), "still in the world");
            player.command("online");
            ContentLiveWorld.waitFor(() -> player.text().contains("Players Online: 1"), "the player's next command answered");
        }
    }

    @Test
    void aBansStaffLogNamesTheBannedPlayer(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(),
                new ContentLiveWorld.Character("staffer", ADMIN, 120, 648), new ContentLiveWorld.Character("banned", USER, 121, 648));
                ContentLiveWorld.Client staff = live.logIn("staffer")) {
            List<GameLogRow> rows = new CopyOnWriteArrayList<>();
            live.call(world -> world.gameLogs = new GameLogWriter(rows::addAll, Set.of(GameLogRow.Table.STAFF_LOGS), line -> {}));
            live.ticks(2);
            staff.command("ban banned 5");
            ContentLiveWorld.waitFor(() -> staff.text().contains("Banned has been banned for 5 minutes"), "the ban");
            live.call(world -> {
                world.gameLogs.flush();
                return null;
            });
            ContentLiveWorld.waitFor(() -> !rows.isEmpty(), "the staff log");
            String staffer = live.of("staffer", p -> p.username);
            assertEquals("Banned was banned by " + staffer + "  for 5 minutes", rows.getFirst().values().getLast());
        }
    }
}
