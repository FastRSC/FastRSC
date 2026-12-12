// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
// No listening sockets in a browser: making one fails as an I/O error would.
package org.teavm.classlib.java.net;

import java.io.IOException;

public class TServerSocket implements java.io.Closeable {
    public TServerSocket() throws IOException {
        throw new IOException("no server sockets in the browser sandbox");
    }

    public TServerSocket(int port, int backlog, TInetAddress bind) throws IOException {
        this();
    }

    public void bind(java.net.SocketAddress address) throws IOException {
        throw new IOException("no server sockets in the browser sandbox");
    }

    public TSocket accept() throws IOException {
        throw new IOException("no server sockets in the browser sandbox");
    }

    public int getLocalPort() {
        return -1;
    }

    public boolean isClosed() {
        return true;
    }

    public void setReuseAddress(boolean on) {
    }

    @Override
    public void close() {
    }
}
