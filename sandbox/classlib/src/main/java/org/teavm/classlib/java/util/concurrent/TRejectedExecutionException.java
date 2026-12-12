// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.util.concurrent;

public class TRejectedExecutionException extends RuntimeException {
    public TRejectedExecutionException() {
    }

    public TRejectedExecutionException(String message) {
        super(message);
    }
}
