package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ops.OpsEvent;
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
 * Every staff command's use writes a staff row and posts its Discord line from the same use,
 * a deliberate deviation (design §2, D-staff-audit): the lookups and the item and stat commands upstream writes no staff row for, those on
 * upstream's Discord ignore list ({@code ::check}, {@code ::pos}, CommandHandler.java:29-124), a command turned off; a
 * player command a staff member types is posted as upstream posts it, and writes no row. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class StaffAuditLiveTest {

    @Test
    void everyStaffCommandWritesARowAndPostsItsLine(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of("staff_command_kick", "off"),
                new ContentLiveWorld.Character("boss", 1, 120, 648), new ContentLiveWorld.Character("pleb", 10, 121, 648));
                ContentLiveWorld.Client boss = live.logIn("boss");
                ContentLiveWorld.Client pleb = live.logIn("pleb")) {
            List<GameLogRow> rows = new CopyOnWriteArrayList<>();
            List<OpsEvent> posted = new CopyOnWriteArrayList<>();
            live.call(world -> {
                world.gameLogs = new GameLogWriter(rows::addAll, Set.of(GameLogRow.Table.STAFF_COMMANDS), line -> {});
                world.opsEvents = posted::add;
                return null;
            });
            live.ticks(2);
            for (String c : new String[] {"info pleb", "item 10 5 pleb", "check pleb", "pos pleb", "kick pleb", "nosuchcommand x"}) {
                boss.command(c);
                live.ticks(2);
            }
            ContentLiveWorld.waitFor(() -> {
                live.call(world -> {
                    world.gameLogs.flush();
                    return null;
                });
                return rows.size() >= 5;
            }, "the rows: " + rows);
            live.ticks(3);
            Map<String, GameLogRow> by = new java.util.TreeMap<>();
            for (GameLogRow r : rows) {
                by.put((String) r.values().get(2), r);
            }
            assertEquals(Set.of("::info", "::item", "::check", "::pos", "::kick"), by.keySet(), "a row per staff command, none for an unknown one");
            long pleb0 = live.of("pleb", p -> p.databaseId);
            long boss0 = live.of("boss", p -> p.databaseId);
            GameLogRow info = by.get("::info");
            assertEquals(boss0, info.actor());
            assertEquals(pleb0, info.target(), "the character the first argument names");
            assertEquals(List.of("boss", 1, "::info", "pleb", "pleb", 120, 648, "ran"), info.values().subList(0, 8));
            assertTrue(((String) info.values().get(8)).contains("Player Information:"), "the answer kept: " + info.values().get(8));
            GameLogRow item = by.get("::item");
            assertEquals("10 5 pleb", item.values().get(3));
            assertEquals("ran", by.get("::check").values().get(7));
            assertEquals("off", by.get("::kick").values().get(7));
            List<String> lines = posted.stream().filter(e -> e instanceof OpsEvent.StaffCommand).map(e -> ((OpsEvent.StaffCommand) e).command())
                    .toList();
            assertTrue(lines.contains("::check pleb"), "a command on upstream's ignore list posts: " + lines);
            assertTrue(lines.contains("::pos pleb"), lines.toString());
            assertTrue(lines.contains("::item 10 5 pleb"), lines.toString());
            assertTrue(lines.contains("::kick pleb (off)"), lines.toString());
            assertTrue(lines.contains("::nosuchcommand x"), "a command no plugin has posts as upstream posts it: " + lines);
            assertEquals(6, lines.size(), "one line a command: " + lines);
        }
    }
}
