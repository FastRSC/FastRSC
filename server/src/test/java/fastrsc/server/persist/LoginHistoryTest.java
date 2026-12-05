package fastrsc.server.persist;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;

/** The login history's writer: its figures worked out on its own thread, a refused batch tried again, a full queue's drops. */
class LoginHistoryTest {

    private static final LoginHistory.Client CLIENT = new LoginHistory.Client("10.1.2.3", 50_000, false, null, null, null, null,
            "custom", 10010, false, 7L, "test");

    private static CharacterRow row(int x, int y) {
        return new CharacterRow(1, "alice", "", 10, x, y, 0, 0, "", 0, 0, 0, new int[] {1, 1}, new int[] {3, 4}, new long[] {0, 0},
                List.of(new CharacterRow.Slot(0, 10, 25, false, false)), List.of(), List.of(new CharacterRow.Slot(0, 10, 75, false, false)),
                java.util.Map.of("total_played", 90_000L), java.util.Map.of(), java.util.Map.of(), null, null, null, null, List.of(),
                List.of(), List.of());
    }

    /** A snapshot of the coins and the played time, as the server's works them out; the levels' total from the row. */
    private static LoginHistory.Snapshot snapshot(CharacterRow r) {
        long coins = 0;
        for (List<CharacterRow.Slot> slots : List.of(r.inventory(), r.equipment(), r.bank())) {
            for (CharacterRow.Slot s : slots) {
                coins += s.amount();
            }
        }
        return new LoginHistory.Snapshot(r.x(), r.y(), null, LoginHistory.total(r.maxLevel()), coins, null,
                (Long) r.cache().get("total_played"));
    }

    @Test
    void events_become_rows_in_order_with_their_figures_and_a_refused_batch_is_tried_again() throws Exception {
        List<LoginHistory.Row> written = Collections.synchronizedList(new ArrayList<>());
        AtomicInteger refusals = new AtomicInteger(1);
        List<String> log = Collections.synchronizedList(new ArrayList<>());
        LoginHistory h = new LoginHistory(rows -> {
            if (refusals.getAndDecrement() > 0) {
                throw new java.sql.SQLException("the database is away");
            }
            written.addAll(rows);
        }, LoginHistoryTest::snapshot, log::add);
        assertTrue(h.keeps());
        LoginHistory.Session s = h.next(1_000);
        assertEquals(new LoginHistory.Session(1, 1_000), s);
        h.add(new LoginHistory.Opened(s, 1, "alice", CLIENT, false, 64, row(120, 648)));
        h.add(new LoginHistory.Refused(1_500, "bob", 0, CLIENT, false, 3));
        h.add(new LoginHistory.Closed(s, 61_000, LoginHistory.End.LOGOUT, null, row(121, 649), 0, 0, null));
        LoginHistory.Session lost = h.next(2_000);
        h.add(new LoginHistory.Closed(lost, 3_000, LoginHistory.End.SESSION_LOST, null, null, 5, 6, new int[] {10, 20}));
        h.flush();
        h.close();

        assertEquals(4, written.size(), written.toString());
        assertEquals(new LoginHistory.OpenRow(s, 1, "alice", CLIENT, false, 64,
                new LoginHistory.Snapshot(120, 648, null, 7, 100L, null, 90_000L)), written.get(0));
        assertEquals(new LoginHistory.RefusedRow(1_500, "bob", 0, CLIENT, false, 3), written.get(1));
        assertEquals(new LoginHistory.CloseRow(s, 61_000, LoginHistory.End.LOGOUT, null,
                new LoginHistory.Snapshot(121, 649, null, 7, 100L, null, 90_000L)), written.get(2));
        assertEquals(new LoginHistory.CloseRow(lost, 3_000, LoginHistory.End.SESSION_LOST, null,
                new LoginHistory.Snapshot(5, 6, null, 30, null, null, null)), written.get(3), "no row: the tile and the total alone");
        assertEquals(1, log.size(), log.toString());
        assertTrue(log.getFirst().startsWith("login history: the store refused 4 events, trying again"), log.toString());
    }

    @Test
    void a_full_queue_drops_and_counts_and_nothing_is_kept_without_a_store() throws Exception {
        CountDownLatch open = new CountDownLatch(1);
        AtomicInteger rows = new AtomicInteger();
        List<String> log = Collections.synchronizedList(new ArrayList<>());
        LoginHistory h = new LoginHistory(batch -> {
            open.await();
            rows.addAndGet(batch.size());
        }, r -> null, log::add);
        int sent = LoginHistory.CAPACITY + 5_000;
        for (int i = 0; i < sent; i++) {
            h.add(new LoginHistory.Refused(i, "name", 0, CLIENT, false, 3));
        }
        open.countDown();
        h.flush();
        h.close();
        assertTrue(rows.get() >= LoginHistory.CAPACITY && rows.get() < sent, "the queue's bound held: " + rows.get());
        assertTrue(log.getFirst().startsWith("login history: the queue is full, 1 events dropped"), log.toString());

        LoginHistory none = LoginHistory.none();
        assertFalse(none.keeps());
        none.add(new LoginHistory.Refused(0, "name", 0, CLIENT, false, 3));
        none.flush();
        none.close();
        assertEquals(LoginHistory.MAX_TEXT, LoginHistory.cut("x".repeat(1_000)).length());
    }
}
