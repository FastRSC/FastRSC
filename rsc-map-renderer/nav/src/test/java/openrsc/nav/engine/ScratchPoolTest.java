package openrsc.nav.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotSame;
import static org.junit.jupiter.api.Assertions.assertSame;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicReference;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class ScratchPoolTest {

    @Test
    @DisplayName("calls nested in a lease share its value, and a closed lease lends it to the next thread")
    void nestedCallsShareAndClosedLeasesLendOn() throws InterruptedException {
        ScratchPool<Object> pool = new ScratchPool<>(Object::new);
        Object outer;
        try (ScratchPool.Lease<Object> a = pool.open()) {
            outer = pool.get();
            try (ScratchPool.Lease<Object> b = pool.open()) {
                assertSame(outer, pool.get(), "a nested call works in the outer call's value");
            }
            assertSame(outer, pool.get(), "closing the nested lease keeps the outer one's");
        }
        AtomicReference<Object> seen = new AtomicReference<>();
        Thread t = Thread.ofVirtual().start(() -> {
            try (ScratchPool.Lease<Object> l = pool.open()) {
                seen.set(pool.get());
            }
        });
        t.join();
        assertSame(outer, seen.get(), "another thread borrows the returned value");
        assertEquals(1, pool.made());
        assertEquals(0, pool.pins());
    }

    @Test
    @DisplayName("two threads inside leases at once never hold the same value")
    void concurrentLeasesHoldDistinctValues() throws InterruptedException {
        ScratchPool<Object> pool = new ScratchPool<>(Object::new);
        try (ScratchPool.Lease<Object> mine = pool.open()) {
            Object held = pool.get();
            AtomicReference<Object> theirs = new AtomicReference<>();
            Thread t = Thread.ofVirtual().start(() -> {
                try (ScratchPool.Lease<Object> l = pool.open()) {
                    theirs.set(pool.get());
                }
            });
            t.join();
            assertNotSame(held, theirs.get());
        }
        assertEquals(2, pool.made());
    }

    @Test
    @DisplayName("a thread that asks outside any lease keeps its value, as a thread-local would")
    void askingOutsideALeasePins() throws InterruptedException {
        ScratchPool<Object> pool = new ScratchPool<>(Object::new);
        List<Object> got = new ArrayList<>();
        Thread t = Thread.ofVirtual().start(() -> {
            got.add(pool.get());
            try (ScratchPool.Lease<Object> l = pool.open()) {
                got.add(pool.get());
            }
            got.add(pool.get());
        });
        t.join();
        assertSame(got.get(0), got.get(1));
        assertSame(got.get(0), got.get(2));
        assertEquals(1, pool.pins());
    }
}
