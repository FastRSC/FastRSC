// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.nio.channels;

public final class TChannels {
    private TChannels() {
    }

    public static java.io.InputStream newInputStream(TReadableByteChannel ch) {
        throw new UnsupportedOperationException("no channels in the browser sandbox");
    }

    public static java.io.OutputStream newOutputStream(TWritableByteChannel ch) {
        throw new UnsupportedOperationException("no channels in the browser sandbox");
    }
}
