package org.teavm.classlib.jdk.internal.vm;

/**
 * {@code jdk.internal.vm.Continuation} on TeaVM's green threads: each continuation runs on a thread of its own, and
 * control passes between it and its caller by hand, so only one of them ever runs, as on one carrier.
 */
public class TContinuation {
    private static TContinuation current;

    private final TContinuationScope scope;
    private final Runnable target;
    private TContinuation parent;
    private Thread thread;
    /** True while the continuation's own thread holds control. */
    private boolean inside;
    private boolean done;
    private Throwable failed;

    public TContinuation(TContinuationScope scope, Runnable target) {
        this.scope = scope;
        this.target = target;
    }

    public static TContinuation getCurrentContinuation(TContinuationScope scope) {
        TContinuation c = current;
        while (c != null && c.scope != scope) {
            c = c.parent;
        }
        return c;
    }

    public boolean isDone() {
        return done;
    }

    public void run() {
        if (done) {
            throw new IllegalStateException("TContinuation terminated");
        }
        parent = current;
        current = this;
        synchronized (this) {
            inside = true;
            if (thread == null) {
                thread = new Thread(this::body, "continuation");
                thread.setDaemon(true);
                thread.start();
            } else {
                notifyAll();
            }
            while (inside) {
                try {
                    wait();
                } catch (InterruptedException e) {
                    throw new IllegalStateException(e);
                }
            }
        }
        current = parent;
        parent = null;
        if (failed != null) {
            Throwable t = failed;
            failed = null;
            if (t instanceof RuntimeException r) {
                throw r;
            }
            if (t instanceof Error e) {
                throw e;
            }
            throw new IllegalStateException(t);
        }
    }

    private void body() {
        synchronized (this) {
            while (!inside) {
                try {
                    wait();
                } catch (InterruptedException e) {
                    return;
                }
            }
        }
        try {
            target.run();
        } catch (Throwable t) {
            failed = t;
        }
        synchronized (this) {
            done = true;
            inside = false;
            notifyAll();
        }
    }

    public static boolean yield(TContinuationScope scope) {
        TContinuation c = getCurrentContinuation(scope);
        if (c == null) {
            throw new IllegalStateException("not in a continuation of " + scope.name);
        }
        c.suspend();
        return true;
    }

    private void suspend() {
        synchronized (this) {
            inside = false;
            notifyAll();
            while (!inside) {
                try {
                    wait();
                } catch (InterruptedException e) {
                    throw new IllegalStateException(e);
                }
            }
        }
    }
}
