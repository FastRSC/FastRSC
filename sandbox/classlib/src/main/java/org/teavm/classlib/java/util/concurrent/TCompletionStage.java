// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent;

public interface TCompletionStage<T> {
    java.util.concurrent.CompletableFuture<T> toCompletableFuture();
}
