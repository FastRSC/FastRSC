// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent;

public class TScheduledThreadPoolExecutor extends TThreadPoolExecutor {
    public TScheduledThreadPoolExecutor(int cap, java.util.concurrent.ThreadFactory factory) {
        super(cap, factory);
    }
}
