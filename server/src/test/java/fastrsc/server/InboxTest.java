package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTimeoutPreemptively;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;
import org.junit.jupiter.api.Test;

/** The game thread's inbox: the order handed, the quiet adds that wait for the next one, and no wake lost. */
class InboxTest {

    @Test
    void items_come_in_the_order_handed_quiet_or_not() throws Exception {
        Inbox in = new Inbox();
        in.addQuietly("a");
        in.add("b");
        in.addQuietly("c");
        assertEquals("a", in.take());
        assertEquals("b", in.poll());
        assertEquals("c", in.take());
        assertNull(in.poll());
    }

    /** A waiting game thread takes a quiet add with or before the next add, which wakes it, in order. */
    @Test
    void a_quiet_add_comes_with_the_next_add() throws Exception {
        Inbox in = new Inbox();
        List<Object> taken = new java.util.concurrent.CopyOnWriteArrayList<>();
        CountDownLatch two = new CountDownLatch(2);
        Thread game = Thread.ofPlatform().start(() -> {
            try {
                for (;;) {
                    taken.add(in.take());
                    two.countDown();
                }
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        });
        try {
            awaitWaiting(game);
            in.addQuietly("read");
            Thread.sleep(50);
            in.add("tick");
            assertTrue(two.await(5, TimeUnit.SECONDS));
            assertEquals(List.of("read", "tick"), taken);
        } finally {
            game.interrupt();
            game.join(5000);
        }
    }

    /**
     * A quiet add then a waking one, 100,000 times, the game thread taking both each time and the producer waiting for
     * that: the waking add each time finds the game thread waiting or about to, the race a lost wake would lose.
     */
    @Test
    void each_waking_add_wakes_a_waiting_game_thread() throws Exception {
        Inbox in = new Inbox();
        int rounds = 100_000;
        java.util.concurrent.Semaphore took = new java.util.concurrent.Semaphore(0);
        AtomicReference<Throwable> failed = new AtomicReference<>();
        Thread game = Thread.ofPlatform().start(() -> {
            try {
                for (int i = 0; i < rounds; i++) {
                    Object a = in.take();
                    Object b = in.take();
                    if (!a.equals(2L * i) || !b.equals(2L * i + 1)) {
                        throw new AssertionError("round " + i + ": " + a + ", " + b);
                    }
                    took.release();
                }
            } catch (Throwable t) {
                failed.set(t);
                took.release(rounds);
            }
        });
        assertTimeoutPreemptively(java.time.Duration.ofSeconds(60), () -> {
            for (int i = 0; i < rounds; i++) {
                in.addQuietly(2L * i);
                in.add(2L * i + 1);
                assertTrue(took.tryAcquire(10, TimeUnit.SECONDS), "round " + i + " never taken: a wake lost");
            }
        });
        game.join(5000);
        assertNull(failed.get());
    }

    @Test
    void an_interrupt_ends_the_wait() throws Exception {
        Inbox in = new Inbox();
        AtomicReference<Throwable> thrown = new AtomicReference<>();
        Thread game = Thread.ofPlatform().start(() -> {
            try {
                in.take();
            } catch (Throwable t) {
                thrown.set(t);
            }
        });
        awaitWaiting(game);
        game.interrupt();
        game.join(5000);
        assertTrue(thrown.get() instanceof InterruptedException, String.valueOf(thrown.get()));
        assertThrows(InterruptedException.class, () -> {
            Thread.currentThread().interrupt();
            try {
                in.take();
            } finally {
                Thread.interrupted();
            }
        }, "an interrupt already set ends the first wait");
    }

    /**
     * Four threads each hand 50,000 items, most quiet and each run of them ended by one that wakes, while the game thread
     * takes them: every item comes, each thread's in its order.
     */
    @Test
    void no_wake_is_lost_and_each_threads_order_holds() throws Exception {
        Inbox in = new Inbox();
        int threads = 4;
        int each = 50_000;
        List<Thread> producers = new ArrayList<>();
        for (int t = 0; t < threads; t++) {
            int id = t;
            producers.add(Thread.ofPlatform().unstarted(() -> {
                for (int i = 0; i < each; i++) {
                    long item = (long) id << 32 | i;
                    if (i % 7 == 6 || i == each - 1) {
                        in.add(item);
                    } else {
                        in.addQuietly(item);
                    }
                }
            }));
        }
        producers.forEach(Thread::start);
        int[] next = new int[threads];
        assertTimeoutPreemptively(java.time.Duration.ofSeconds(60), () -> {
            for (int n = 0; n < threads * each; n++) {
                long item = (Long) in.take();
                int id = (int) (item >>> 32);
                assertEquals(next[id], (int) item, "thread " + id);
                next[id]++;
            }
        });
        for (Thread p : producers) {
            p.join(5000);
        }
        assertNull(in.poll());
    }

    private static void awaitWaiting(Thread t) throws InterruptedException {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while (t.getState() != Thread.State.WAITING) {
            assertTrue(System.nanoTime() < deadline, "never waited: " + t.getState());
            Thread.sleep(5);
        }
    }
}
