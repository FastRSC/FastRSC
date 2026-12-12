// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.net;

public class TInetSocketAddress extends java.net.SocketAddress {
    private final String host;
    private final TInetAddress address;
    private final int port;

    public TInetSocketAddress(String host, int port) {
        this.host = host;
        TInetAddress a;
        try {
            a = TInetAddress.getByName(host);
        } catch (TUnknownHostException e) {
            a = null;
        }
        this.address = a;
        this.port = port;
    }

    public TInetSocketAddress(TInetAddress address, int port) {
        this.address = address;
        this.host = address == null ? "0.0.0.0" : address.getHostAddress();
        this.port = port;
    }

    public int getPort() {
        return port;
    }

    public TInetAddress getAddress() {
        return address;
    }

    public String getHostString() {
        return host;
    }
}
