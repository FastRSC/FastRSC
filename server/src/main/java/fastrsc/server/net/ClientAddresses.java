package fastrsc.server.net;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Optional;
import java.util.function.Function;
import java.util.regex.Pattern;

/**
 * Who a connection's client is when it comes through a proxy: the address every per-IP rule, ban, login history row,
 * staff view and log line takes for the connection's ({@link Connection#hostAddress}). Upstream takes the socket's peer
 * for every connection (RSCConnectionHandler.java:126, LoginRequest.java:48); so does this, unless the peer is one
 * of {@link #trusted}, when the peer's word is taken for the client,
 * a deliberate deviation (design §2, D-trusted-proxies):
 *
 * <ul>
 *   <li>on the WebSocket port, the handshake's {@link #headers}, the first one present, read from its right: past each
 *       address that is itself trusted, the first that is not is the client;
 *   <li>on the game port, a PROXY protocol header (v1 or v2, {@link ProxyHeader}) ahead of the stream, as
 *       {@link #proxyProtocol} says.
 * </ul>
 *
 * A peer not trusted is the client, whatever it sends. A header or PROXY line a trusted peer sends malformed, or a header
 * naming trusted addresses alone, refuses the connection rather than take the peer, which is often loopback, exempt from
 * the per-IP limits (RSCPacketFilter.java:200, :263, :399; LoginRequest.java:208, :249). An IPv6 client a proxy names
 * counts by its /64 ({@link #counted}), as one host holds the whole prefix.
 *
 * <p>The word taken is only as good as the proxies: each header listed must be set or replaced by every trusted proxy a
 * client can reach the port through (Cloudflare replaces {@code CF-Connecting-IP}), or a client names itself; and a
 * trusted peer that relays a client's bytes unread to the game port under {@code optional} lets the client send a PROXY
 * header of its own.
 *
 * <p>Under {@link #publicOnly} every player's session has a public address ({@link #isPublic}), or none is made,
 * a deliberate deviation (design §2, D-public-clients):
 *
 * <ul>
 *   <li>a trusted peer must name its client, and name a public one: a WebSocket by one of {@link #headers}, a game port
 *       connection by a PROXY header under any {@link #proxyProtocol} but off; else it is refused before the world sees
 *       it ({@link #resolve});
 *   <li>a login or a registration from an address not public is refused, unless its name is one of
 *       {@link #operatorLocal}, the operator's own clients on the box or its network: such a session is
 *       {@link Standing#OPERATOR_LOCAL}, and its address is recorded nowhere an IP is matched or sanctioned
 *       ({@link #standing}).
 * </ul>
 *
 * <p>The conf keys, each a world's override too:
 *
 * <pre>
 * trusted_proxies: 127.0.0.1 ::1 10.0.0.0/8     (default none: off) addresses and CIDR blocks, by spaces or commas
 * client_address_headers: CF-Connecting-IP          (default none: a trusted peer's WebSocket is its own client)
 * proxy_protocol: off                            (default off; optional, required: the game port's PROXY header)
 * public_clients_only: true                      (default false: upstream's, any address)
 * operator_local_accounts: Bot* Probe*           (default none) names, a trailing * a prefix, by spaces or commas
 * </pre>
 *
 * A conf file's value holding two colons is dropped by upstream's reader (YMLReader.java:50-81): an IPv6 block goes in
 * the overrides.
 *
 * @param trusted the peers whose word is taken; none, the default, for upstream's
 * @param headers lower case, in the order tried
 * @param proxyProtocol what the game port expects of a trusted peer
 * @param publicOnly whether a session must have a public address
 * @param operatorLocal lower case, {@code _} for a space, each a name or a prefix ending in {@code *}: the accounts that may
 *     play from an address not public under {@link #publicOnly}
 */
public record ClientAddresses(List<Cidr> trusted, List<String> headers, ProxyProtocol proxyProtocol, boolean publicOnly,
        List<String> operatorLocal) {

    /** Upstream's: every connection's client is its peer. */
    public static final ClientAddresses NONE = new ClientAddresses(List.of(), List.of(), ProxyProtocol.OFF, false, List.of());

    private static final Pattern TOKEN = Pattern.compile("[!#$%&'*+.^_`|~0-9A-Za-z-]+");
    private static final Pattern DOTTED = Pattern.compile("(25[0-5]|2[0-4]\\d|1\\d\\d|[1-9]?\\d)(\\.(25[0-5]|2[0-4]\\d|1\\d\\d|[1-9]?\\d)){3}");

    /** What the game port expects of a trusted peer ahead of the stream. */
    public enum ProxyProtocol {
        /** Nothing: the peer is the client. */
        OFF,
        /** A PROXY header when it opens with one; else the peer is the client. */
        OPTIONAL,
        /** A PROXY header, or the connection is refused. */
        REQUIRED
    }

    public ClientAddresses {
        trusted = List.copyOf(trusted);
        headers = headers.stream().map(h -> h.toLowerCase(Locale.ROOT)).toList();
        operatorLocal = operatorLocal.stream().map(ClientAddresses::name).toList();
        if (trusted.isEmpty() && (!headers.isEmpty() || proxyProtocol != ProxyProtocol.OFF)) {
            throw new ConfigException("client_address_headers and proxy_protocol need trusted_proxies: only a trusted peer's word"
                    + " is taken");
        }
        if (!publicOnly && !operatorLocal.isEmpty()) {
            throw new ConfigException("operator_local_accounts needs public_clients_only: without it every address may play");
        }
    }

    /** What a session's address is under {@link #standing}. */
    public enum Standing {
        /** Recorded as upstream records it: a public address, or any under upstream's rules. */
        RECORDED,
        /** Not public, of an account in {@link #operatorLocal}: it plays, and its address is recorded nowhere. */
        OPERATOR_LOCAL,
        /** Not public, of any other account: refused. */
        REFUSED
    }

    /**
     * The conf's {@code trusted_proxies}, {@code client_address_headers}, {@code proxy_protocol},
     * {@code public_clients_only} and {@code operator_local_accounts}.
     */
    public static ClientAddresses read(ConfSettings raw) {
        String publicOnly = raw.get("public_clients_only").orElse("false").trim().toLowerCase(Locale.ROOT);
        if (!publicOnly.equals("true") && !publicOnly.equals("false")) {
            throw new ConfigException("public_clients_only is true or false, not " + publicOnly);
        }
        return of(raw.get("trusted_proxies").orElse(""), raw.get("client_address_headers").orElse(""),
                raw.get("proxy_protocol").orElse("off"), publicOnly.equals("true"),
                raw.get("operator_local_accounts").orElse(""));
    }

    /** {@link #of(String, String, String, boolean, String)} with any address playing, upstream's. */
    public static ClientAddresses of(String trusted, String headers, String proxyProtocol) {
        return of(trusted, headers, proxyProtocol, false, "");
    }

    /**
     * @param trusted addresses and CIDR blocks, by spaces or commas
     * @param headers header names, by spaces or commas
     * @param proxyProtocol {@code off}, {@code optional} or {@code required}
     * @param publicOnly whether a session must have a public address
     * @param operatorLocal account names, each perhaps ending in {@code *}, by spaces or commas
     * @throws ConfigException naming the key of a value it cannot read
     */
    public static ClientAddresses of(String trusted, String headers, String proxyProtocol, boolean publicOnly,
            String operatorLocal) {
        List<Cidr> blocks = new ArrayList<>();
        for (String s : items(trusted)) {
            blocks.add(Cidr.parse(s));
        }
        List<String> names = new ArrayList<>();
        for (String h : items(headers)) {
            if (!TOKEN.matcher(h).matches()) {
                throw new ConfigException("client_address_headers names headers, not " + h);
            }
            names.add(h);
        }
        ProxyProtocol mode = switch (proxyProtocol.trim().toLowerCase(Locale.ROOT)) {
            case "", "off" -> ProxyProtocol.OFF;
            case "optional" -> ProxyProtocol.OPTIONAL;
            case "required" -> ProxyProtocol.REQUIRED;
            default -> throw new ConfigException("proxy_protocol is off, optional or required, not " + proxyProtocol.trim());
        };
        List<String> accounts = new ArrayList<>();
        for (String a : items(operatorLocal)) {
            int star = a.indexOf('*');
            if (star >= 0 && star != a.length() - 1 || a.length() > (star >= 0 ? 13 : 12) || a.equals("*")) {
                throw new ConfigException("operator_local_accounts lists names and prefixes ending in *, not " + a);
            }
            accounts.add(a);
        }
        return new ClientAddresses(blocks, names, mode, publicOnly, accounts);
    }

    /** An account name as {@link #operatorLocal} holds it and a login's is matched: lower case, {@code _} a space. */
    private static String name(String s) {
        return s.toLowerCase(Locale.ROOT).replace('_', ' ');
    }

    /** Whether {@code username} is one of {@link #operatorLocal}. */
    public boolean operatorLocal(String username) {
        String n = name(username.trim());
        for (String a : operatorLocal) {
            if (a.endsWith("*") ? n.startsWith(a.substring(0, a.length() - 1)) : n.equals(a)) {
                return true;
            }
        }
        return false;
    }

    /**
     * What a session of {@code username} from {@code host}, a connection's address, is: recorded, as upstream's every one
     * is, unless {@link #publicOnly} and the address is not public; then operator-local for an account of
     * {@link #operatorLocal}, else refused.
     */
    public Standing standing(String host, String username) {
        if (!publicOnly || isPublic(host)) {
            return Standing.RECORDED;
        }
        return operatorLocal(username) ? Standing.OPERATOR_LOCAL : Standing.REFUSED;
    }

    private static List<String> items(String spec) {
        List<String> out = new ArrayList<>();
        for (String s : spec.split("[\\s,]+")) {
            if (!s.isEmpty()) {
                out.add(s);
            }
        }
        return out;
    }

    /** Whether any peer's word is taken. */
    public boolean on() {
        return !trusted.isEmpty();
    }

    /** Whether {@code peer}'s word is taken. */
    public boolean trusts(InetAddress peer) {
        for (Cidr c : trusted) {
            if (c.contains(peer)) {
                return true;
            }
        }
        return false;
    }

    /** Who a connection's client is, or why it is refused ({@link #resolve}). */
    public sealed interface Resolved {
        /** The client's address, an IPv6 one a proxy names by its /64. */
        record Client(InetAddress address) implements Resolved {}

        /** Refused before the world sees it, {@code why} for the log. */
        record Refused(String why) implements Resolved {}
    }

    /**
     * The client of a request from {@code peer} whose headers {@code header} gives by lower-case name (null for one
     * absent), as {@link #resolve} has it; empty when it is refused.
     */
    public Optional<InetAddress> client(InetAddress peer, Function<String, String> header) {
        return resolve(peer, header) instanceof Resolved.Client c ? Optional.of(c.address()) : Optional.empty();
    }

    /**
     * The client of a request from {@code peer} whose headers {@code header} gives by lower-case name (null for one
     * absent): the peer when it is not trusted; when it is, the first of {@link #headers} it sends, read from the right past
     * the trusted hops, or the peer when it sends none. Refused when the first it sends is malformed or names trusted
     * addresses alone, and under {@link #publicOnly} when it sends none or names a client not public.
     */
    public Resolved resolve(InetAddress peer, Function<String, String> header) {
        if (!trusts(peer)) {
            return new Resolved.Client(peer);
        }
        for (String name : headers) {
            String value = header.apply(name);
            if (value == null || value.isBlank()) {
                continue;
            }
            String[] hops = value.split(",", -1);
            for (int i = hops.length - 1; i >= 0; i--) {
                InetAddress hop = hop(hops[i].trim());
                if (hop == null) {
                    return new Resolved.Refused("its " + name + " header is malformed");
                }
                if (!trusts(hop)) {
                    if (publicOnly && !isPublic(hop)) {
                        return new Resolved.Refused("its " + name + " header names " + hop.getHostAddress()
                                + ", not a public address (public_clients_only)");
                    }
                    return new Resolved.Client(counted(hop));
                }
            }
            return new Resolved.Refused("its " + name + " header names trusted addresses alone");
        }
        if (publicOnly) {
            return new Resolved.Refused(headers.isEmpty() ? "a trusted proxy's WebSocket names no client: client_address_headers"
                    + " is unset (public_clients_only)" : "it names no client by " + String.join(" or ", headers)
                    + " (public_clients_only)");
        }
        return new Resolved.Client(peer);
    }

    /**
     * One hop of a header: an address, an IPv6 one perhaps in brackets, either perhaps with a port, as some proxies
     * append; null for anything else.
     */
    static InetAddress hop(String s) {
        InetAddress a = literal(s);
        if (a != null) {
            return a;
        }
        if (s.startsWith("[")) {
            int close = s.indexOf(']');
            if (close > 0 && (close == s.length() - 1 || port(s.substring(close + 1)))) {
                return literal(s.substring(1, close));
            }
            return null;
        }
        int colon = s.lastIndexOf(':');
        if (colon > 0 && s.indexOf(':') == colon && port(s.substring(colon))) {
            InetAddress v4 = literal(s.substring(0, colon));
            return v4 instanceof Inet4Address ? v4 : null;
        }
        return null;
    }

    private static boolean port(String s) {
        return s.length() >= 2 && s.length() <= 6 && s.charAt(0) == ':' && s.substring(1).chars().allMatch(Character::isDigit)
                && Integer.parseInt(s.substring(1)) <= 65535;
    }

    /**
     * An address as the world counts it: an IPv6 one by its /64's first address, as one host holds the whole prefix; an
     * IPv4 one as it is.
     */
    public static InetAddress counted(InetAddress a) {
        return prefix(a, 8);
    }

    /** {@code a} with every byte from {@code keep} on zeroed; an IPv4 address, and {@code ::1}, as it is. */
    private static InetAddress prefix(InetAddress a, int keep) {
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
     * The one text an address is recorded, counted and matched by, on the worlds and on the website alike: IPv4 dotted, an
     * IPv6 address by its /64, the prefix's first address as {@link InetAddress#getHostAddress} writes it
     * ({@code 2a01:4f8:1:2:0:0:0:0}).
     */
    public static String host(InetAddress a) {
        return counted(a).getHostAddress();
    }

    /**
     * {@link #host} of an address in any form a row or a staff member may hold it in: a literal, after a slash
     * ({@code /203.0.113.9}), an IPv4 one with a port, an IPv6 one in brackets, with a port, or with a prefix length
     * ({@code 2a01:04f8:0001:0002::/64}); null for anything else.
     */
    public static String canonical(String text) {
        if (text == null) {
            return null;
        }
        String s = text.strip();
        if (s.startsWith("/")) {
            s = s.substring(1);
        }
        int slash = s.lastIndexOf('/');
        if (slash > 0 && s.indexOf(':') >= 0 && slash < s.length() - 1 && s.length() - slash <= 4
                && s.substring(slash + 1).chars().allMatch(Character::isDigit)) {
            s = s.substring(0, slash);
        }
        InetAddress a = hop(s.toLowerCase(Locale.ROOT));
        return a == null ? null : host(a);
    }

    /**
     * Whether an address relates characters and may be IP banned or muted: one that reads ({@link #canonical}), names a
     * host (not 0.0.0.0 or {@code ::}) and is not 127.0.0.1, which upstream never IP bans (RSCPacketFilter.java:200,
     * :263) and calls webclient-only (SuperModerator.java:287-309); under {@code public_clients_only}, a public one alone,
     * a deliberate deviation (design §2, D-public-clients).
     */
    public static boolean relatable(String text, boolean publicOnly) {
        String c = canonical(text);
        if (c == null || c.equals("0.0.0.0") || c.equals("0:0:0:0:0:0:0:0") || c.equals("127.0.0.1")) {
            return false;
        }
        return !publicOnly || isPublic(c);
    }

    /**
     * The hosts, as the worlds write them ({@link #host}), that a ban or mute of {@code text} holds: the IPv4 address, or
     * each /64 of an IPv6 address's /56; text that does not read, as it is.
     * A deliberate deviation (design §2, D-ipv6-sanction-prefix).
     */
    public static List<String> held(String text) {
        String key = sanctionKey(text);
        if (key == null) {
            return List.of(text);
        }
        if (key.indexOf(':') < 0) {
            return List.of(key);
        }
        byte[] b = literal(key).getAddress();
        List<String> out = new ArrayList<>(256);
        for (int i = 0; i < 256; i++) {
            b[7] = (byte) i;
            try {
                out.add(InetAddress.getByAddress(b).getHostAddress());
            } catch (java.net.UnknownHostException e) {
                throw new IllegalStateException(e);
            }
        }
        return out;
    }

    /** Whether a ban or mute of {@code a} holds {@code b}, or one of {@code b} holds {@code a}: the same key. */
    public static boolean sameHold(String a, String b) {
        if (a == null || b == null) {
            return false;
        }
        String ka = sanctionKey(a);
        String kb = sanctionKey(b);
        return ka != null && kb != null ? ka.equals(kb) : a.equals(b);
    }

    /**
     * The key an IP ban or mute holds a host by: {@link #canonical}, an IPv6 address by its /56, a site's usual prefix, so
     * a holder's other /64s are held with it; null for text that does not read.
     * A deliberate deviation (design §2, D-ipv6-sanction-prefix).
     */
    public static String sanctionKey(String text) {
        String c = canonical(text);
        if (c == null || c.indexOf(':') < 0) {
            return c;
        }
        return prefix(literal(c), 7).getHostAddress();
    }

    /**
     * The IPv4 blocks no public client has (RFC 6890 and its updates, the IANA special-purpose registry): this network,
     * private (RFC 1918), shared (CGNAT, RFC 6598), loopback, link-local, IETF protocol assignments, documentation,
     * benchmarking, multicast, and the reserved 240.0.0.0/4 with the broadcast address.
     */
    private static final List<Cidr> NOT_PUBLIC_V4 = cidrs("0.0.0.0/8 10.0.0.0/8 100.64.0.0/10 127.0.0.0/8 169.254.0.0/16"
            + " 172.16.0.0/12 192.0.0.0/24 192.0.2.0/24 192.168.0.0/16 198.18.0.0/15 198.51.100.0/24 203.0.113.0/24 224.0.0.0/4"
            + " 240.0.0.0/4");
    /** IPv6's global unicast block, outside which no public client is (unspecified, loopback, ULA, link-local, multicast...). */
    private static final Cidr GLOBAL_V6 = Cidr.parse("2000::/3");
    /** Its blocks no public client has: documentation (RFC 3849, RFC 9637) and benchmarking (RFC 5180). */
    private static final List<Cidr> NOT_PUBLIC_V6 = cidrs("2001:db8::/32 3fff::/20 2001:2::/48");

    private static List<Cidr> cidrs(String spec) {
        return items(spec).stream().map(Cidr::parse).toList();
    }

    /**
     * Whether {@code a} is a public address, one a client on the internet has: not loopback, private, ULA, link-local,
     * unspecified, multicast, reserved or documentation. An IPv4-mapped IPv6 address is its IPv4 one.
     */
    public static boolean isPublic(InetAddress a) {
        if (a instanceof Inet4Address) {
            for (Cidr c : NOT_PUBLIC_V4) {
                if (c.contains(a)) {
                    return false;
                }
            }
            return true;
        }
        if (!GLOBAL_V6.contains(a)) {
            return false;
        }
        for (Cidr c : NOT_PUBLIC_V6) {
            if (c.contains(a)) {
                return false;
            }
        }
        return true;
    }

    /** {@link #isPublic} of a connection's address as text; false for anything not an address literal, a scoped one too. */
    public static boolean isPublic(String host) {
        InetAddress a = literal(host);
        return a != null && isPublic(a);
    }

    /**
     * An address literal, never a name looked up: IPv4 as a dotted quad alone (not {@code 127.1} or {@code 2130706433},
     * which {@code InetAddress.ofLiteral} reads too), IPv6 without a zone; null for anything else.
     */
    public static InetAddress literal(String s) {
        if (s == null || s.isEmpty() || s.length() > 45 || s.indexOf('%') >= 0) {
            return null;
        }
        if (s.indexOf(':') < 0 && !DOTTED.matcher(s).matches()) {
            return null;
        }
        try {
            InetAddress a = InetAddress.ofLiteral(s);
            return InetAddress.getByAddress(a.getAddress());
        } catch (IllegalArgumentException | java.net.UnknownHostException e) {
            return null;
        }
    }

    /** An address block: {@code bits} leading bits of {@code base}; an address alone is all of its bits. */
    public record Cidr(InetAddress base, int bits) {

        static Cidr parse(String s) {
            int slash = s.indexOf('/');
            InetAddress base = literal(slash < 0 ? s : s.substring(0, slash));
            if (base == null) {
                throw new ConfigException("trusted_proxies lists addresses and CIDR blocks, not " + s);
            }
            int max = base.getAddress().length * 8;
            int bits = max;
            if (slash >= 0) {
                try {
                    bits = Integer.parseInt(s.substring(slash + 1));
                } catch (NumberFormatException e) {
                    throw new ConfigException("trusted_proxies lists addresses and CIDR blocks, not " + s);
                }
                if (bits < 0 || bits > max) {
                    throw new ConfigException("trusted_proxies: " + s + " has more bits than its address");
                }
            }
            return new Cidr(base, bits);
        }

        /** Whether {@code a}, of the same family, shares the block's leading bits. */
        public boolean contains(InetAddress a) {
            byte[] x = base.getAddress();
            byte[] y = a.getAddress();
            if (x.length != y.length) {
                return false;
            }
            int full = bits / 8;
            for (int i = 0; i < full; i++) {
                if (x[i] != y[i]) {
                    return false;
                }
            }
            int rest = bits % 8;
            if (rest == 0) {
                return true;
            }
            int mask = 0xFF << (8 - rest) & 0xFF;
            return (x[full] & mask) == (y[full] & mask);
        }
    }
}
