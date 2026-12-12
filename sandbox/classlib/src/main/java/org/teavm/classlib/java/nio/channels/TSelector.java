// Added for fastrsc's WebAssembly world: no selectors in a browser; opening one fails as an I/O error would.
package org.teavm.classlib.java.nio.channels;

import java.io.IOException;

public abstract class TSelector implements java.io.Closeable {
    public static TSelector open() throws IOException {
        throw new IOException("no selectors in the browser sandbox");
    }

    public abstract TSelector wakeup();

    public abstract int select() throws IOException;

    public abstract int select(long timeout) throws IOException;

    public abstract int selectNow() throws IOException;

    public abstract java.util.Set<Object> keys();

    public abstract java.util.Set<Object> selectedKeys();
}
