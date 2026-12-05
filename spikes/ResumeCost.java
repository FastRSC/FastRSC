import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.locks.LockSupport;
import jdk.internal.vm.Continuation;
import jdk.internal.vm.ContinuationScope;

/** Cost of resuming N suspended scripts once each per "tick", three ways. */
public class ResumeCost {
    static final int SCRIPTS = 500, TICKS = 200;

    // 1. Upstream shape: platform thread per script, wait/notify, game thread spins on sleep(1).
    static final class UpstreamTask {
        final AtomicBoolean running = new AtomicBoolean(false);
        boolean started;
        synchronized void pause() throws InterruptedException { running.set(false); wait(); running.set(true); }
        synchronized void resume() { running.set(true); notifyAll(); }
    }

    static long upstream(int scripts, int ticks) throws Exception {
        ExecutorService pool = Executors.newCachedThreadPool();
        UpstreamTask[] tasks = new UpstreamTask[scripts];
        for (int i = 0; i < scripts; i++) {
            UpstreamTask t = tasks[i] = new UpstreamTask();
            t.running.set(true);
            pool.submit(() -> { try { for (;;) t.pause(); } catch (InterruptedException e) { return null; } });
        }
        for (UpstreamTask t : tasks) while (t.running.get()) Thread.sleep(1);
        long start = System.nanoTime();
        for (int tick = 0; tick < ticks; tick++)
            for (UpstreamTask t : tasks) {
                t.resume();
                while (t.running.get()) Thread.sleep(1);
            }
        long ns = System.nanoTime() - start;
        pool.shutdownNow();
        return ns;
    }

    // 2. Virtual thread per script, handoff by park/unpark (game thread blocks until script parks).
    static long virtualHandoff(int scripts, int ticks) throws Exception {
        Thread game = Thread.currentThread();
        Thread[] vts = new Thread[scripts];
        AtomicBoolean[] turn = new AtomicBoolean[scripts];
        for (int i = 0; i < scripts; i++) {
            AtomicBoolean mine = turn[i] = new AtomicBoolean(false);
            vts[i] = Thread.ofVirtual().unstarted(() -> {
                for (;;) {
                    mine.set(false);
                    LockSupport.unpark(game);
                    while (!mine.get()) { LockSupport.park(); if (Thread.interrupted()) return; }
                }
            });
        }
        for (int i = 0; i < scripts; i++) { turn[i].set(true); vts[i].start(); while (turn[i].get()) LockSupport.park(); }
        long start = System.nanoTime();
        for (int tick = 0; tick < ticks; tick++)
            for (int i = 0; i < scripts; i++) {
                turn[i].set(true);
                LockSupport.unpark(vts[i]);
                while (turn[i].get()) LockSupport.park();
            }
        long ns = System.nanoTime() - start;
        for (Thread t : vts) t.interrupt();
        return ns;
    }

    // 3. Continuation run ON the game thread: yield = delay(1), run() = resume. No handoff at all.
    static final ContinuationScope SCOPE = new ContinuationScope("script");

    static long continuation(int scripts, int ticks) {
        Continuation[] cs = new Continuation[scripts];
        for (int i = 0; i < scripts; i++) {
            cs[i] = new Continuation(SCOPE, () -> { for (;;) Continuation.yield(SCOPE); });
            cs[i].run();
        }
        long start = System.nanoTime();
        for (int tick = 0; tick < ticks; tick++) for (Continuation c : cs) c.run();
        return System.nanoTime() - start;
    }

    public static void main(String[] a) throws Exception {
        for (int round = 0; round < 3; round++) {
            long c = continuation(SCRIPTS, TICKS * 50);
            long v = virtualHandoff(SCRIPTS, TICKS);
            long u = upstream(50, 5); // upstream is ~1 ms per resume; keep it short
            System.out.printf("continuation %.3f us/resume | virtual-thread handoff %.3f us/resume | upstream %.1f us/resume%n",
                    c / 1e3 / (SCRIPTS * TICKS * 50.0), v / 1e3 / (SCRIPTS * (double) TICKS), u / 1e3 / (50 * 5.0));
        }
    }
}
