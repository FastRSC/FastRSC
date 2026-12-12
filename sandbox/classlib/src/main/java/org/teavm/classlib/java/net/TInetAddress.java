// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls; a browser has no JVM to manage.
package org.teavm.classlib.java.net;

import java.util.Arrays;

/** An address and nothing more: no name lookups in a browser, so a name must be a literal. */
public class TInetAddress {
    private final byte[] address;

    TInetAddress(byte[] address) {
        this.address = address.clone();
    }

    static TInetAddress of(byte[] address) {
        return address.length == 4 ? new TInet4Address(address) : new TInet6Address(address);
    }

    public static TInetAddress getByAddress(byte[] address) throws TUnknownHostException {
        if (address.length != 4 && address.length != 16) {
            throw new TUnknownHostException("addr is of illegal length");
        }
        return of(address);
    }

    public static TInetAddress getLoopbackAddress() {
        return of(new byte[] {127, 0, 0, 1});
    }

    public static TInetAddress getByName(String host) throws TUnknownHostException {
        if (host == null || host.isEmpty() || host.equals("localhost")) {
            return getLoopbackAddress();
        }
        try {
            return ofLiteral(host);
        } catch (IllegalArgumentException e) {
            throw new TUnknownHostException(host);
        }
    }

    public static TInetAddress ofLiteral(String s) {
        String[] parts = s.split("\\.", -1);
        if (parts.length == 4 && !s.contains(":")) {
            byte[] b = new byte[4];
            for (int i = 0; i < 4; i++) {
                int v = Integer.parseInt(parts[i]);
                if (v < 0 || v > 255) {
                    throw new IllegalArgumentException(s);
                }
                b[i] = (byte) v;
            }
            return of(b);
        }
        return of(v6(s.startsWith("[") ? s.substring(1, s.length() - 1) : s));
    }

    private static byte[] v6(String s) {
        int gap = s.indexOf("::");
        String[] head = gap < 0 ? s.split(":") : (gap == 0 ? new String[0] : s.substring(0, gap).split(":"));
        String[] tail = gap < 0 ? new String[0] : (gap + 2 >= s.length() ? new String[0] : s.substring(gap + 2).split(":"));
        if (gap < 0 && head.length != 8 || head.length + tail.length > 8) {
            throw new IllegalArgumentException(s);
        }
        byte[] b = new byte[16];
        for (int i = 0; i < head.length; i++) {
            int v = Integer.parseInt(head[i], 16);
            b[2 * i] = (byte) (v >> 8);
            b[2 * i + 1] = (byte) v;
        }
        for (int i = 0; i < tail.length; i++) {
            int v = Integer.parseInt(tail[i], 16);
            int at = 8 - tail.length + i;
            b[2 * at] = (byte) (v >> 8);
            b[2 * at + 1] = (byte) v;
        }
        return b;
    }

    public byte[] getAddress() {
        return address.clone();
    }

    public String getHostAddress() {
        StringBuilder out = new StringBuilder();
        if (address.length == 4) {
            for (int i = 0; i < 4; i++) {
                if (i > 0) {
                    out.append('.');
                }
                out.append(address[i] & 0xFF);
            }
        } else {
            for (int i = 0; i < 8; i++) {
                if (i > 0) {
                    out.append(':');
                }
                out.append(Integer.toHexString(((address[2 * i] & 0xFF) << 8) | (address[2 * i + 1] & 0xFF)));
            }
        }
        return out.toString();
    }

    public String getHostName() {
        return getHostAddress();
    }

    public boolean isLoopbackAddress() {
        if (address.length == 4) {
            return address[0] == 127;
        }
        for (int i = 0; i < 15; i++) {
            if (address[i] != 0) {
                return false;
            }
        }
        return address[15] == 1;
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof TInetAddress a && Arrays.equals(address, a.address);
    }

    @Override
    public int hashCode() {
        return Arrays.hashCode(address);
    }

    @Override
    public String toString() {
        return "/" + getHostAddress();
    }
}
