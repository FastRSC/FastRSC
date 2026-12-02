package fastrsc.web.map;

import fastrsc.server.net.ClientAddresses;
import jakarta.servlet.http.HttpServletRequest;
import java.net.InetAddress;
import java.util.List;
import java.util.Locale;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * The address a request comes from, which login attempts are counted by and staff sessions recorded with: the worlds'
 * own rules ({@link ClientAddresses}), the connection's address unless it comes from a trusted proxy, when the headers
 * named say, each read from its right past the trusted hops. An IPv6 address is reduced to its /64, as one host holds
 * the whole prefix, written as the worlds write it.
 *
 * <p>Under {@code public_clients_only} the website keeps the worlds' rule (D-public-clients): a request that names no
 * public client makes no user and no character ({@link #refusal}), and wherever the website records the address of a
 * request (a session, a launcher's sign-in, a staff row, a character's creation) it records {@code 0.0.0.0} for such a
 * request ({@link #recorded}), never a loopback or private address: a deliberate deviation (design §2, D-public-clients).
 *
 * @param rules the worlds' rules, under which a trusted proxy naming no client is its own client
 * @param strict the same rules under {@code public_clients_only}; null when it is off
 */
public record ClientAddress(ClientAddresses rules, @Nullable ClientAddresses strict) {

    /** What the website records for a request that names no public client under {@code public_clients_only}. */
    public static final String UNRECORDED = "0.0.0.0";

    static ClientAddress parse(String headers, String proxies) {
        return parse(headers, proxies, false);
    }

    /**
     * @param headers {@code client_address_header}: header names, by spaces or commas, tried in order; blank for none
     * @param proxies {@code trusted_proxies}: addresses and CIDR blocks, by spaces or commas
     * @param publicOnly {@code public_clients_only}
     */
    static ClientAddress parse(String headers, String proxies, boolean publicOnly) {
        try {
            ClientAddresses rules = ClientAddresses.of(proxies, headers, "off");
            return new ClientAddress(rules, publicOnly
                    ? new ClientAddresses(rules.trusted(), rules.headers(), rules.proxyProtocol(), true, List.of()) : null);
        } catch (RuntimeException e) {
            // ClientAddresses' ConfigException, a setting it cannot read.
            throw new IllegalArgumentException(e.getMessage(), e);
        }
    }

    /** Whether a request must name a public client to make a user or a character ({@code public_clients_only}). */
    public boolean publicOnly() {
        return strict != null;
    }

    /**
     * The request's client address; {@code ?} when it does not read as one. A header sent on several lines is read as
     * their values joined by commas, in order, as the worlds read a WebSocket's ({@code WebSocketWire}).
     */
    public String of(HttpServletRequest request) {
        return of(request.getRemoteAddr(), headers(request));
    }

    /**
     * The address the website records for the request: its client address ({@link #of}); under {@code
     * public_clients_only}, {@code 0.0.0.0} for a request that names no public client ({@link #refusal}).
     */
    public String recorded(HttpServletRequest request) {
        return recorded(request.getRemoteAddr(), headers(request));
    }

    /**
     * Why the request may make no user and no character: under {@code public_clients_only}, it names no public client;
     * null when it names one, and always without the setting.
     */
    public @Nullable String refusal(HttpServletRequest request) {
        return refusal(request.getRemoteAddr(), headers(request));
    }

    private static Function<String, @Nullable String> headers(HttpServletRequest request) {
        return name -> {
            List<String> lines = java.util.Collections.list(request.getHeaders(name));
            return lines.isEmpty() ? null : String.join(",", lines);
        };
    }

    /**
     * Whether the request reached a trusted proxy over https: it comes from one of the trusted proxies, and the last
     * protocol its {@code X-Forwarded-Proto} names is {@code https}.
     */
    public boolean forwardedHttps(HttpServletRequest request) {
        return forwardedHttps(request.getRemoteAddr(), request.getHeader("X-Forwarded-Proto"));
    }

    boolean forwardedHttps(@Nullable String remote, @Nullable String proto) {
        InetAddress hop = literal(remote);
        if (hop == null || proto == null || !rules.trusts(hop)) {
            return false;
        }
        String[] parts = proto.split(",");
        return parts[parts.length - 1].trim().equalsIgnoreCase("https");
    }

    /** The client address of a connection from {@code remote} whose request's headers {@code headers} gives by name. */
    String of(@Nullable String remote, Function<String, @Nullable String> headers) {
        InetAddress hop = literal(remote);
        if (hop == null) {
            return "?";
        }
        return rules.client(hop, headers::apply).map(ClientAddress::key).orElse("?");
    }

    String recorded(@Nullable String remote, Function<String, @Nullable String> headers) {
        return strict != null && refusal(remote, headers) != null ? UNRECORDED : of(remote, headers);
    }

    @Nullable String refusal(@Nullable String remote, Function<String, @Nullable String> headers) {
        if (strict == null) {
            return null;
        }
        InetAddress hop = literal(remote);
        if (hop == null) {
            return "its connection's address does not read (public_clients_only)";
        }
        return switch (strict.resolve(hop, headers::apply)) {
            case ClientAddresses.Resolved.Client c -> ClientAddresses.isPublic(c.address()) ? null
                    : c.address().getHostAddress() + " is not a public address (public_clients_only)";
            case ClientAddresses.Resolved.Refused r -> strict.headers().isEmpty()
                    ? "a trusted proxy names no client: client_address_header is unset (public_clients_only)" : r.why();
        };
    }

    private static @Nullable InetAddress literal(@Nullable String s) {
        if (s == null || s.isBlank()) {
            return null;
        }
        String t = s.startsWith("[") && s.endsWith("]") ? s.substring(1, s.length() - 1) : s;
        return ClientAddresses.literal(t.toLowerCase(Locale.ROOT));
    }

    /** The worlds' text of the address ({@link ClientAddresses#host}), so the website's records match theirs. */
    static String key(InetAddress address) {
        return ClientAddresses.host(address);
    }
}
