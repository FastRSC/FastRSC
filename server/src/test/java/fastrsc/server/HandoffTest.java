package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import org.junit.jupiter.api.Test;

/**
 * The waiting handoff hands a finished work's value or failure to its completion as the queued one does, at once and in
 * place; a not-built refusal is contained first, which in stop mode throws where it was asked.
 */
class HandoffTest {

    /** What a completion was handed: the value and the failure. */
    private static final class Seen {
        Object value;
        Throwable failure;
        int calls;
    }

    private static <T> Seen waited(Handoff h, CompletableFuture<T> work) {
        Seen seen = new Seen();
        h.then(work, (v, e) -> {
            seen.value = v;
            seen.failure = e;
            seen.calls++;
        });
        return seen;
    }

    private static <T> Seen queued(CompletableFuture<T> work) {
        List<Runnable> inbox = new ArrayList<>();
        Seen seen = new Seen();
        Handoff.queued(inbox::add, Runnable::run).then(work, (v, e) -> {
            seen.value = v;
            seen.failure = e;
            seen.calls++;
        });
        inbox.forEach(Runnable::run);
        return seen;
    }

    @Test
    void a_failure_reaches_the_completion_as_it_does_live() {
        IllegalStateException failure = new IllegalStateException("the store is out of reach");
        Seen waited = waited(Handoff.waiting(NotBuilt.STOPPING), CompletableFuture.failedFuture(failure));
        Seen live = queued(CompletableFuture.failedFuture(failure));
        assertEquals(1, waited.calls);
        assertNull(waited.value);
        assertSame(failure, waited.failure);
        assertSame(live.failure, waited.failure);

        CompletableFuture<Integer> later = CompletableFuture.<Integer>failedFuture(failure).thenApply(v -> v + 1);
        Seen waitedLater = waited(Handoff.waiting(NotBuilt.STOPPING), later);
        assertTrue(waitedLater.failure instanceof CompletionException, String.valueOf(waitedLater.failure));
        assertSame(failure, waitedLater.failure.getCause());
        assertEquals(queued(later).failure.getClass(), waitedLater.failure.getClass());
    }

    @Test
    void a_computation_that_throws_is_a_failed_work_not_a_throw_where_it_was_asked() {
        Handoff h = Handoff.waiting(NotBuilt.STOPPING);
        CompletableFuture<Integer> work = h.compute(() -> {
            throw new IllegalArgumentException("a login past its block's end");
        });
        Seen seen = waited(h, work);
        assertEquals(1, seen.calls);
        assertTrue(seen.failure.getCause() instanceof IllegalArgumentException, String.valueOf(seen.failure));
        assertEquals(7, waited(h, h.compute(() -> 7)).value);
    }

    @Test
    void a_not_built_refusal_stops_where_it_was_asked_or_is_contained_and_handed_over() {
        UnsupportedOperationException gap = new UnsupportedOperationException("not built: the SQL pool's work");
        Seen stopped = new Seen();
        assertSame(gap, assertThrows(UnsupportedOperationException.class,
                () -> Handoff.waiting(NotBuilt.STOPPING).then(CompletableFuture.failedFuture(gap), (v, e) -> stopped.calls++)));
        assertEquals(0, stopped.calls);

        List<String> lines = new ArrayList<>();
        NotBuilt containing = new NotBuilt(NotBuilt.Mode.CONTAIN, lines::add, t -> {});
        Seen contained = waited(Handoff.waiting(containing), CompletableFuture.failedFuture(gap));
        assertEquals(1, contained.calls);
        assertSame(gap, contained.failure);
        assertEquals(List.of("NOT BUILT, contained: work off the game thread of the world failed: " + gap.getMessage()), lines);
    }
}
