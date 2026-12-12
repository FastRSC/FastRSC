// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent.locks;

public interface TCondition {
    void await() throws InterruptedException;

    boolean await(long time, java.util.concurrent.TimeUnit unit) throws InterruptedException;

    void signal();

    void signalAll();
}
