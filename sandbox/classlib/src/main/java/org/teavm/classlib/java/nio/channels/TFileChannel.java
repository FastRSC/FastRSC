// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
// A browser has no file channels: open fails as an I/O error would, so nothing else here runs.
package org.teavm.classlib.java.nio.channels;

import java.io.IOException;
import java.nio.ByteBuffer;

public abstract class TFileChannel implements TSeekableByteChannel {
    public static class MapMode {
        public static final MapMode READ_ONLY = new MapMode();
        public static final MapMode READ_WRITE = new MapMode();
        public static final MapMode PRIVATE = new MapMode();
    }

    public static TFileChannel open(java.nio.file.Path path, java.nio.file.OpenOption... options) throws IOException {
        throw new IOException("no file channels in the browser sandbox: " + path);
    }

    public abstract void force(boolean metaData) throws IOException;

    public abstract org.teavm.classlib.java.nio.TMappedByteBuffer map(MapMode mode, long position, long size) throws IOException;

    public abstract long transferTo(long position, long count, TWritableByteChannel target) throws IOException;

    public abstract long write(ByteBuffer[] srcs) throws IOException;
}
