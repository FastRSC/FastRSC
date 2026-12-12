// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.util.concurrent.atomic;

public class TAtomicLongArray {
    private final long[] a;

    public TAtomicLongArray(int n) {
        a = new long[n];
    }

    public long get(int i) {
        return a[i];
    }

    public void set(int i, long v) {
        a[i] = v;
    }

    public void lazySet(int i, long v) {
        a[i] = v;
    }

    public long incrementAndGet(int i) {
        return ++a[i];
    }

    public long addAndGet(int i, long d) {
        return a[i] += d;
    }

    public int length() {
        return a.length;
    }
}
