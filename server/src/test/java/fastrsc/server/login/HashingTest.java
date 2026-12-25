package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;

class HashingTest {

    /**
     * Past the most waiting or running, a check fails at once as busy, and runs again once one is done.
     * A deliberate deviation (design §2, D-bcrypt-queue).
     */
    @Test
    void past_the_most_waiting_or_running_a_check_fails_at_once_as_busy() throws Exception {
        ExecutorService one = Executors.newSingleThreadExecutor();
        try {
            CountDownLatch go = new CountDownLatch(1);
            Hashing.Bound bound = new Hashing.Bound(3, one);
            List<CompletableFuture<Integer>> held = new ArrayList<>();
            for (int i = 0; i < 3; i++) {
                int n = i;
                held.add(bound.run(() -> {
                    try {
                        assertTrue(go.await(60, TimeUnit.SECONDS));
                    } catch (InterruptedException e) {
                        throw new IllegalStateException(e);
                    }
                    return n;
                }));
            }
            CompletableFuture<Integer> past = bound.run(() -> 9);
            assertTrue(past.isCompletedExceptionally(), "the fourth, one running and two waiting");
            assertInstanceOf(Hashing.Busy.class, assertThrows(ExecutionException.class, past::get).getCause());
            go.countDown();
            for (int i = 0; i < 3; i++) {
                assertEquals(i, held.get(i).join());
            }
            assertEquals(9, bound.run(() -> 9).join(), "their places given back");
        } finally {
            one.shutdownNow();
        }
    }
}
