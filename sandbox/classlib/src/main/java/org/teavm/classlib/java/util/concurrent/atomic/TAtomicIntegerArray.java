// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent.atomic;

public class TAtomicIntegerArray {
    private final int[] a;

    public TAtomicIntegerArray(int n) {
        a = new int[n];
    }

    public int get(int i) {
        return a[i];
    }

    public void set(int i, int v) {
        a[i] = v;
    }

    public int incrementAndGet(int i) {
        return ++a[i];
    }

    public int decrementAndGet(int i) {
        return --a[i];
    }

    public int length() {
        return a.length;
    }
}
