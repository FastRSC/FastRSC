// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
// No sockets in a browser: connecting fails as an I/O error would.
package org.teavm.classlib.java.net;

import java.io.IOException;

public class TSocket implements java.io.Closeable {
    public TSocket(TInetAddress address, int port) throws IOException {
        throw new IOException("no sockets in the browser sandbox");
    }

    public java.io.InputStream getInputStream() throws IOException {
        throw new IOException("no sockets in the browser sandbox");
    }

    public java.io.OutputStream getOutputStream() throws IOException {
        throw new IOException("no sockets in the browser sandbox");
    }

    public TInetAddress getInetAddress() {
        return null;
    }

    public int getPort() {
        return -1;
    }

    public int getLocalPort() {
        return -1;
    }

    public void setSoTimeout(int timeout) {
    }

    public void setTcpNoDelay(boolean on) {
    }

    public java.nio.channels.SocketChannel getChannel() {
        return null;
    }

    @Override
    public void close() {
    }
}
