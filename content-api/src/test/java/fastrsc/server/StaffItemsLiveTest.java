package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Item;
import fastrsc.server.ops.OpsEvent;
import fastrsc.server.persist.GameLogRow;
import fastrsc.server.persist.GameLogWriter;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CopyOnWriteArrayList;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The reset crystal, a staff item, on a live Cabbage world: on, a moderator's use runs and writes a staff row and its
 * Discord line, a deliberate deviation (design §2, D-staff-audit); with {@code staff_item_resetcrystal: off} the moderator
 * is answered as upstream answers a player, whose use no plugin takes (ResetCrystal.java:114),
 * a deliberate deviation (design §2, D-staff-items). Runs only with {@code -Dfastrsc.dataRoot}.
 */
@Tag("cabbage")
@SuppressWarnings("try")
class StaffItemsLiveTest {

    private static final int RESET_CRYSTAL = 978;

    @Test
    void aModeratorsResetCrystalRunsAndIsAudited(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of(), new ContentLiveWorld.Character("modder", 3, 120, 648));
                ContentLiveWorld.Client mod = live.logIn("modder")) {
            List<GameLogRow> rows = new CopyOnWriteArrayList<>();
            List<OpsEvent> posted = new CopyOnWriteArrayList<>();
            hold(live, rows, posted);
            mod.send(90, ByteBuffer.allocate(7).putShort((short) 0).putInt(1).put((byte) 0).array());
            ContentLiveWorld.waitFor(() -> mod.text().contains("Use the crystal on them"), "the crystal's menu");
            live.ticks(2);
            mod.send(116, (byte) 1);
            ContentLiveWorld.waitFor(() -> mod.text().contains("Sceneries around view area were reset"), "the reset");
            flush(live);
            ContentLiveWorld.waitFor(() -> !rows.isEmpty(), "its staff row");
            GameLogRow row = rows.getFirst();
            assertEquals(List.of("modder", 3, "item resetcrystal", "reset sceneries in view"), row.values().subList(0, 4));
            assertEquals("ran", row.values().get(7));
            assertTrue(posted.stream().anyMatch(e -> e instanceof OpsEvent.StaffCommand c && c.command().equals("item resetcrystal reset sceneries in view")),
                    posted.toString());
        }
    }

    @Test
    void offAModeratorIsAnsweredAsAPlayer(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "rsccabbage.conf", Map.of("staff_item_resetcrystal", "off"),
                new ContentLiveWorld.Character("modder", 3, 120, 648));
                ContentLiveWorld.Client mod = live.logIn("modder")) {
            List<GameLogRow> rows = new CopyOnWriteArrayList<>();
            hold(live, rows, new CopyOnWriteArrayList<>());
            mod.send(90, ByteBuffer.allocate(7).putShort((short) 0).putInt(1).put((byte) 0).array());
            ContentLiveWorld.waitFor(() -> mod.text().contains("Nothing interesting happens"), "a player's answer");
            live.ticks(3);
            assertFalse(mod.text().contains("You can smite"));
            flush(live);
            assertEquals(List.of(), rows, "nothing used, nothing written");
            assertTrue(live.log().contains("staff items off: resetcrystal"), "the boot's line");
        }
    }

    /** The crystal in the moderator's first slot; the staff rows and the ops events kept. */
    private static void hold(ContentLiveWorld live, List<GameLogRow> rows, List<OpsEvent> posted) throws Exception {
        live.ticks(2);
        live.call(world -> {
            world.gameLogs = new GameLogWriter(rows::addAll, Set.of(GameLogRow.Table.STAFF_COMMANDS), line -> {});
            world.opsEvents = posted::add;
            return null;
        });
        live.of("modder", p -> {
            p.inventory.add(0, new Item(RESET_CRYSTAL, 1, false, false));
            return null;
        });
        live.ticks(1);
    }

    private static void flush(ContentLiveWorld live) throws Exception {
        live.call(world -> {
            world.gameLogs.flush();
            return null;
        });
    }
}
