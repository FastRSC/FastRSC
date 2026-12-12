// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
// Never made: FileChannel.open fails in the sandbox.
package org.teavm.classlib.java.nio;

public abstract class TMappedByteBuffer {
    public abstract int getInt(int index);

    public abstract int limit();

    public abstract java.nio.ByteBuffer order(java.nio.ByteOrder order);

    public abstract TMappedByteBuffer slice(int index, int length);
}
