package fastrsc.server.persist;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Set;
import java.util.concurrent.CountDownLatch;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;

/** The game log's queue: bounded in bytes as well as rows, and every row dropped counted in one row written after. */
class GameLogWriterTest {

    @Test
    void a_flood_of_long_lines_stops_at_the_byte_bound_and_the_drops_are_written_as_one_counted_row() throws Exception {
        List<GameLogRow> written = Collections.synchronizedList(new ArrayList<>());
        CountDownLatch open = new CountDownLatch(1);
        GameLogWriter w = new GameLogWriter(rows -> {
            open.await();
            written.addAll(rows);
        }, Set.of(GameLogRow.Table.CHAT_LOGS, GameLogRow.Table.GENERIC_LOGS), line -> {});
        String line = "x".repeat(32_767);
        int sent = 4_000;
        for (int i = 0; i < sent; i++) {
            w.add(GameLogRow.of(GameLogRow.Table.CHAT_LOGS, i, 1, 0, "sender", line));
        }
        open.countDown();
        w.flush();
        // A row past the first batch the blocked writer had taken waits for the next, which brings the marker.
        w.add(GameLogRow.of(GameLogRow.Table.CHAT_LOGS, 0, 1, 0, "sender", "after"));
        w.flush();
        w.close();

        long chats = written.stream().filter(r -> r.table() == GameLogRow.Table.CHAT_LOGS).count();
        List<GameLogRow> markers = written.stream().filter(r -> r.table() == GameLogRow.Table.GENERIC_LOGS).toList();
        assertEquals(1, markers.size(), "one marker for the drops");
        Matcher m = Pattern.compile("(\\d+) rows of (\\d+) bytes dropped").matcher((String) markers.get(0).values().get(0));
        assertTrue(m.find(), String.valueOf(markers.get(0)));
        long dropped = Long.parseLong(m.group(1));
        assertEquals(sent + 1, chats + dropped, "every row written or counted dropped");
        long rowBytes = GameLogWriter.bytes(GameLogRow.of(GameLogRow.Table.CHAT_LOGS, 0, 1, 0, "sender", line));
        assertEquals(dropped * rowBytes, Long.parseLong(m.group(2)));
        assertTrue((chats - 1) * rowBytes <= GameLogWriter.MAX_BYTES + 1_000 * rowBytes,
                "queued at most the bound, besides the batch the writer held: " + chats + " rows of " + rowBytes);
        assertTrue(dropped > sent / 3, "the flood past the bound dropped: " + dropped);
    }
}
