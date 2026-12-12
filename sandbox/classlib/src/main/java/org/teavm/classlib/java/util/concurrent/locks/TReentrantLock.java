// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent.locks;

/** A lock on TeaVM's green threads: an owner and a hold count, waiters on the lock's monitor. */
public class TReentrantLock implements TLock {
    private Thread owner;
    private int holds;

    public TReentrantLock() {
    }

    public TReentrantLock(boolean fair) {
    }

    @Override
    public synchronized void lock() {
        Thread me = Thread.currentThread();
        while (owner != null && owner != me) {
            try {
                wait();
            } catch (InterruptedException e) {
                // a lock() is not interruptible
            }
        }
        owner = me;
        holds++;
    }

    @Override
    public synchronized boolean tryLock() {
        Thread me = Thread.currentThread();
        if (owner != null && owner != me) {
            return false;
        }
        owner = me;
        holds++;
        return true;
    }

    @Override
    public synchronized void unlock() {
        if (owner != Thread.currentThread()) {
            throw new IllegalMonitorStateException();
        }
        if (--holds == 0) {
            owner = null;
            notifyAll();
        }
    }

    public synchronized boolean isHeldByCurrentThread() {
        return owner == Thread.currentThread();
    }

    @Override
    @SuppressWarnings("unchecked")
    public java.util.concurrent.locks.Condition newCondition() {
        return (java.util.concurrent.locks.Condition) (Object) new Cond();
    }

    private final class Cond implements TCondition {
        private final Object signals = new Object();
        private long generation;

        @Override
        public void await() throws InterruptedException {
            await(0, java.util.concurrent.TimeUnit.MILLISECONDS);
        }

        @Override
        public boolean await(long time, java.util.concurrent.TimeUnit unit) throws InterruptedException {
            int saved;
            long seen;
            synchronized (signals) {
                seen = generation;
            }
            synchronized (TReentrantLock.this) {
                saved = holds;
                holds = 0;
                owner = null;
                TReentrantLock.this.notifyAll();
            }
            boolean signalled;
            synchronized (signals) {
                long millis = time <= 0 && unit != null && time == 0 ? 0 : Math.max(1, unit.toMillis(time));
                if (generation == seen) {
                    signals.wait(millis);
                }
                signalled = generation != seen;
            }
            synchronized (TReentrantLock.this) {
                Thread me = Thread.currentThread();
                while (owner != null && owner != me) {
                    TReentrantLock.this.wait();
                }
                owner = me;
                holds = saved;
            }
            return signalled;
        }

        @Override
        public void signal() {
            signalAll();
        }

        @Override
        public void signalAll() {
            synchronized (signals) {
                generation++;
                signals.notifyAll();
            }
        }
    }
}
