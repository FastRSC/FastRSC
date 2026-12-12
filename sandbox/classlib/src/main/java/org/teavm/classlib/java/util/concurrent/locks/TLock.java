// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent.locks;

public interface TLock {
    void lock();

    void unlock();

    boolean tryLock();

    java.util.concurrent.locks.Condition newCondition();
}
