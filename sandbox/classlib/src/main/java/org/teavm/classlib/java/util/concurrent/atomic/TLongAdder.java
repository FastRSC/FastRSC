// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.util.concurrent.atomic;

public class TLongAdder {
    private long sum;

    public void add(long x) {
        sum += x;
    }

    public void increment() {
        sum++;
    }

    public long sum() {
        return sum;
    }

    public void reset() {
        sum = 0;
    }
}
