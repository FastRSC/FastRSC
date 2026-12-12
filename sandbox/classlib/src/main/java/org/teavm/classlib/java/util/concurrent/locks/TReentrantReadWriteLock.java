// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent.locks;

public class TReentrantReadWriteLock {
    private final TReentrantLock lock = new TReentrantLock();

    public TReentrantReadWriteLock() {
    }

    public TReentrantReadWriteLock(boolean fair) {
    }

    public TReentrantLock readLock() {
        return lock;
    }

    public TReentrantLock writeLock() {
        return lock;
    }
}
