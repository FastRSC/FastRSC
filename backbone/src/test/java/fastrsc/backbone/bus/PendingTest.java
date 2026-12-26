package fastrsc.backbone.bus;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.charset.StandardCharsets;
import java.util.List;
import org.junit.jupiter.api.Test;

/** What a live Postgres endpoint has yet to write: held presences, their turn, and the backlog's bytes. */
class PendingTest {

    private static Message presence(long key, long epoch, String body) {
        return Message.of(Message.EVERY_WORLD, 2, body.getBytes(StandardCharsets.UTF_8)).keyed(key, 1, epoch, false);
    }

    private static Message text(String body) {
        return Message.of(Message.EVERY_WORLD, 7, body.getBytes(StandardCharsets.UTF_8));
    }

    private static List<String> bodies(List<Message> ms) {
        return ms.stream().map(m -> new String(m.body(), StandardCharsets.UTF_8)).toList();
    }

    @Test
    void aLaterHoldOfTheSameKeyAndEpochTakesTheEarliersTurn() {
        PgBus.Pending p = new PgBus.Pending();
        p.hold(presence(1, 5, "a1"));
        p.hold(presence(2, 5, "b1"));
        p.hold(presence(1, 5, "a2"));
        p.aheadOfHeld(text("twin"));
        p.hold(presence(1, 5, "a3"));
        assertEquals(List.of("twin"), bodies(p.take()), "what is held waits");
        p.release();
        assertEquals(List.of("a3", "b1"), bodies(p.take()));
    }

    @Test
    void aPostGoesAfterWhatIsHeldAndAnotherEpochAfterItsKeysEarlier() {
        PgBus.Pending p = new PgBus.Pending();
        p.hold(presence(1, 5, "a1"));
        p.post(text("notice"));
        p.hold(presence(1, 5, "a2"));
        p.hold(presence(1, 6, "a3"));
        p.release();
        assertEquals(List.of("a1", "notice", "a2", "a3"), bodies(p.take()));
    }

    @Test
    void theWriterTakesABoundedBatchATransaction() {
        PgBus.Pending p = new PgBus.Pending();
        for (int i = 0; i < PgBus.WRITE_MESSAGES + 500; i++) {
            p.post(text("m" + i));
        }
        assertEquals(PgBus.WRITE_MESSAGES, p.take().size());
        assertEquals(500, p.take().size());
        assertEquals(0, p.take().size());
        p.post(Message.of(Message.EVERY_WORLD, 7, new byte[(int) PgBus.WRITE_BYTES]));
        p.post(text("after"));
        assertEquals(1, p.take().size(), "a message past the bytes goes alone");
        assertEquals(List.of("after"), bodies(p.take()));
    }

    @Test
    void theBacklogCountsWhatIsHeldQueuedAndBeingWrittenUntilWritten() {
        PgBus.Pending p = new PgBus.Pending();
        p.hold(presence(1, 5, "aaaa"));
        p.hold(presence(1, 5, "aa"));
        p.post(text("x"));
        long all = PgBus.Pending.size(presence(1, 5, "aa")) + PgBus.Pending.size(text("x"));
        assertEquals(all, p.bytes);
        List<Message> batch = p.take();
        assertEquals(all, p.bytes, "a batch counts until it is written");
        p.written(batch);
        assertEquals(0, p.bytes);
    }
}
