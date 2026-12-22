package fastrsc.web;

import fastrsc.web.map.ClientAddress;
import jakarta.servlet.FilterChain;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.function.LongSupplier;
import org.springframework.http.HttpHeaders;
import org.springframework.http.MediaType;
import org.springframework.web.filter.OncePerRequestFilter;

/**
 * The sign-up routes' rate limit, by client address ({@link ClientAddress}, the proxy's header where trusted): at most
 * {@link #READS} requests a minute of an address, of which {@link #WRITES} may change something (a write, or a
 * provider sign-in's start), each counted as it arrives. Past it, 429 {@code rate_limited} with {@code Retry-After}. Past
 * {@link #MAX_ADDRESSES} addresses in one minute, every other address shares one count. The windows are fixed minutes.
 * Thread-safe.
 */
final class RateLimit extends OncePerRequestFilter {

    static final String[] PATTERNS = {"/api/me", "/api/me/*", "/api/hiscores/*", "/api/activity", "/api/names/*", "/api/accounts", "/api/accounts/*", "/api/auth/oauth/*",
        "/api/play/token",
        // a device code's poll is held to its interval by the code itself (Launchers.poll), so launchers behind one
        // address sign in side by side
        "/api/launcher/device", "/api/launcher/link", "/api/launcher/deny",
        "/api/staff/users", "/api/staff/users/*"};
    static final int READS = 120;
    static final int WRITES = 20;
    static final int MAX_ADDRESSES = 65_536;
    private static final long WINDOW_MS = 60_000;
    private static final String OVERFLOW = "(every other address)";
    private static final Set<String> READ_METHODS = Set.of("GET", "HEAD", "OPTIONS");

    private final ClientAddress addresses;
    private final LongSupplier clock;
    private final int reads;
    private final int writes;
    private long window = -1;
    private final Map<String, int[]> counts = new HashMap<>();

    RateLimit(ClientAddress addresses, LongSupplier clock, int reads, int writes) {
        this.addresses = addresses;
        this.clock = clock;
        this.reads = reads;
        this.writes = writes;
    }

    @Override
    protected void doFilterInternal(HttpServletRequest request, HttpServletResponse response, FilterChain chain)
            throws ServletException, IOException {
        // A user's script files' writes are held to their own count (HostedEndpoints), the lab's sync many a minute.
        boolean write = !request.getRequestURI().startsWith("/api/me/scripts/")
                && (!READ_METHODS.contains(request.getMethod().toUpperCase(Locale.ROOT)) || request.getRequestURI().endsWith("/start"));
        long wait = admit(addresses.of(request), write);
        if (wait > 0) {
            response.setStatus(429);
            response.setHeader(HttpHeaders.RETRY_AFTER, String.valueOf((wait + 999) / 1000));
            response.setHeader(HttpHeaders.CACHE_CONTROL, "no-store");
            response.setContentType(MediaType.APPLICATION_JSON_VALUE);
            response.setCharacterEncoding(StandardCharsets.UTF_8.name());
            response.getWriter().write("{\"error\":\"rate_limited\",\"message\":\"too many requests: try again shortly\"}");
            return;
        }
        chain.doFilter(request, response);
    }

    /** Counts a request of {@code address}; 0 when it is let through, else the ms until the window turns. */
    synchronized long admit(String address, boolean write) {
        long now = clock.getAsLong();
        long w = now / WINDOW_MS;
        if (w != window) {
            window = w;
            counts.clear();
        }
        String key = counts.containsKey(address) || counts.size() < MAX_ADDRESSES ? address : OVERFLOW;
        int[] c = counts.computeIfAbsent(key, k -> new int[2]);
        if (c[0] >= reads || write && c[1] >= writes) {
            return (w + 1) * WINDOW_MS - now;
        }
        c[0]++;
        if (write) {
            c[1]++;
        }
        return 0;
    }
}
