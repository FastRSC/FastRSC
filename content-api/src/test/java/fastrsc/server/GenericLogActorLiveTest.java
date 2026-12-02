package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.player.Item;
import fastrsc.server.persist.GameLogRow;
import fastrsc.server.persist.GameLogWriter;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CopyOnWriteArrayList;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A drop's {@code generic_logs} line (DropObject.java:87) names the dropper's character as its actor, beside upstream's
 * message. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class GenericLogActorLiveTest {

    private static final int BLACK_CAPE = 209;

    @Test
    void aDroppedItemsLineNamesTheDroppersCharacter(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("dropper", 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn("dropper")) {
            List<GameLogRow> rows = new CopyOnWriteArrayList<>();
            live.call(world -> world.gameLogs = new GameLogWriter(rows::addAll, Set.of(GameLogRow.Table.GENERIC_LOGS), line -> {}));
            long character = live.of("dropper", p -> {
                p.inventory.clear();
                p.inventory.add(new Item(BLACK_CAPE, 1, false, false));
                return p.databaseId;
            });
            live.ticks(3);
            client.send(246, ByteBuffer.allocate(4).putShort((short) 0).putShort((short) 0).array());
            ContentLiveWorld.waitFor(() -> {
                live.call(world -> {
                    world.gameLogs.flush();
                    return null;
                });
                return !rows.isEmpty();
            }, "the drop's line");

            GameLogRow row = rows.getFirst();
            assertEquals(GameLogRow.Table.GENERIC_LOGS, row.table());
            assertEquals(character, row.actor());
            String message = (String) row.values().getFirst();
            assertTrue(message.startsWith("dropper dropped ") && message.endsWith(" x1 at (120, 648)"), message);
        }
    }
}
