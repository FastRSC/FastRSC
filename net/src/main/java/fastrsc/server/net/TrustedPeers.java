package fastrsc.server.net;

import java.net.Inet4Address;
import java.net.InetAddress;
import java.util.function.Function;

/**
 * Whose word on a connection's client a {@link SocketTransport} takes, and what it asks of them: a deployment's rules
 * are the server's {@code ClientAddresses}; {@link #NONE} takes no peer's word, every connection's client its peer.
 */
public interface TrustedPeers {

    /** No peer is trusted, so every connection's client is its peer, and any address plays. */
    TrustedPeers NONE = new TrustedPeers() {
        @Override
        public boolean trusts(InetAddress peer) {
            return false;
        }

        @Override
        public ProxyProtocol proxyProtocol() {
            return ProxyProtocol.OFF;
        }

        @Override
        public boolean publicOnly() {
            return false;
        }

        @Override
        public boolean admits(InetAddress client) {
            return true;
        }

        @Override
        public Resolved resolve(InetAddress peer, Function<String, String> header) {
            return new Resolved.Client(peer);
        }
    };

    /** What the game port expects of a trusted peer ahead of the stream. */
    enum ProxyProtocol {
        /** Nothing: the peer is the client. */
        OFF,
        /** A PROXY header when it opens with one; else the peer is the client. */
        OPTIONAL,
        /** A PROXY header, or the connection is refused. */
        REQUIRED
    }

    /** Who a connection's client is, or why it is refused ({@link #resolve}). */
    sealed interface Resolved {
        /** The client's address, an IPv6 one a proxy names by its /64. */
        record Client(InetAddress address) implements Resolved {}

        /** Refused before the world sees it, {@code why} for the log. */
        record Refused(String why) implements Resolved {}
    }

    /** Whether {@code peer}'s word is taken. */
    boolean trusts(InetAddress peer);

    ProxyProtocol proxyProtocol();

    /** Whether a session must have a public address. */
    boolean publicOnly();

    /** Whether {@code client} may be a session's: a public address under {@link #publicOnly}, else any. */
    boolean admits(InetAddress client);

    /**
     * The client of a request from {@code peer} whose headers {@code header} gives by lower-case name (null for one
     * absent), or why it is refused.
     */
    Resolved resolve(InetAddress peer, Function<String, String> header);

    /**
     * An address as the world counts it: an IPv6 one by its /64's first address, as one host holds the whole prefix; an
     * IPv4 one as it is.
     */
    static InetAddress counted(InetAddress a) {
        return prefix(a, 8);
    }

    /** {@code a} with every byte from {@code keep} on zeroed; an IPv4 address, and {@code ::1}, as it is. */
    static InetAddress prefix(InetAddress a, int keep) {
        if (a instanceof Inet4Address || a.isLoopbackAddress()) {
            return a;
        }
        byte[] b = a.getAddress();
        java.util.Arrays.fill(b, keep, 16, (byte) 0);
        try {
            return InetAddress.getByAddress(b);
        } catch (java.net.UnknownHostException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * An address literal, never a name looked up: IPv4 as a dotted quad alone (not {@code 127.1} or {@code 2130706433},
     * which {@code InetAddress.ofLiteral} reads too), IPv6 without a zone; null for anything else.
     */
    static InetAddress literal(String s) {
        if (s == null || s.isEmpty() || s.length() > 45 || s.indexOf('%') >= 0) {
            return null;
        }
        if (s.indexOf(':') < 0 && !Dotted.QUAD.matcher(s).matches()) {
            return null;
        }
        try {
            InetAddress a = InetAddress.ofLiteral(s);
            return InetAddress.getByAddress(a.getAddress());
        } catch (IllegalArgumentException | java.net.UnknownHostException e) {
            return null;
        }
    }

    /** A dotted quad of IPv4, each part 0 to 255 without a leading zero. */
    final class Dotted {
        private Dotted() {}

        static final java.util.regex.Pattern QUAD = java.util.regex.Pattern.compile(
                "(25[0-5]|2[0-4]\\d|1\\d\\d|[1-9]?\\d)(\\.(25[0-5]|2[0-4]\\d|1\\d\\d|[1-9]?\\d)){3}");
    }

    /**
     * The one text an address is recorded, counted and matched by, on the worlds and on the website alike: IPv4 dotted, an
     * IPv6 address by its /64, the prefix's first address as {@link InetAddress#getHostAddress} writes it
     * ({@code 2a01:4f8:1:2:0:0:0:0}).
     */
    static String host(InetAddress a) {
        return counted(a).getHostAddress();
    }
}
