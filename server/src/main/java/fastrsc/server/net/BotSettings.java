package fastrsc.server.net;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.net.InetAddress;
import java.util.List;
import java.util.Optional;

/**
 * The bot transport's switches (docs/bot-transport.md §10.2), from the realm's conf or a world's overrides. Off unless
 * {@code fastrsc_websocket} is true: then {@code fastrsc_websocket_port}, when set, is the JVM's one WebSocket port for
 * the fastrsc link's subprotocol {@code fastrsc-bot.1}, served on the path {@code /ws/<fastrsc_websocket_name>}, and
 * {@code bot_transport_port}, when set, listens for links over TCP, TLS required but from loopback. A world's own
 * WebSocket port ({@code ws_server_port}) serves the game's own wire alone.
 * A deliberate deviation (design §2, D-bot-transport).
 *
 * @param enabled {@code fastrsc_websocket}
 * @param port {@code bot_transport_port}: the TCP port, 0 for none
 * @param maxChannels {@code bot_transport_max_channels}: channels open on one link
 * @param opensInFlight {@code bot_transport_opens_in_flight}: opens of one link not yet answered
 * @param openBurst {@code bot_transport_open_burst}: a host's bucket of opens
 * @param openRefill {@code bot_transport_open_refill}: opens a second the bucket refills by
 * @param maxPlayersPerIp {@code bot_transport_max_players_per_ip}: bot channels a host holds open or held, every link of
 *     the world's together
 * @param maxLinksPerIp {@code bot_transport_max_links_per_ip}
 * @param maxPendingPerIp {@code bot_transport_max_pending_per_ip}: a host's links not yet past WELCOME
 * @param handshakeBurst {@code bot_transport_handshakes_per_ip}: a host's bucket of TCP connects, refilled at one a second
 * @param handshakesPerSecond {@code bot_transport_handshakes_per_second}: the TCP port's connects a second, every host's
 * @param heartbeatSeconds {@code bot_transport_heartbeat_seconds}: a PING after this long with nothing sent; a link silent
 *     three times as long is closed
 * @param queueKibPerPlayer {@code bot_transport_queue_kib_per_player}: what one link may have waiting to be written, this
 *     many KiB for each channel open on it, never less than 4 MiB
 * @param exemptHosts {@code bot_transport_exempt_hosts}: hosts, by spaces or commas, held to none of the per-host caps and
 *     buckets, as 127.0.0.1 always is
 * @param compression {@code bot_transport_compression}: {@code required} (true, the default), a link from any host but
 *     loopback refused unless its HELLO offers zstd, which every link offering it is granted; {@code off} (false), zstd
 *     granted to none and every link taken uncompressed, a switch for a fault in the compressor or a box short of CPU
 * @param zstdLevel {@code bot_transport_zstd_level}: zstd's level for a link's stream, -7 to 19 (-1 unset)
 * @param maxBrowserLinksPerIp {@code bot_transport_max_browser_links_per_ip}: a host's browser links, each signed in by a
 *     browser token the website minted (one character's), counted apart from {@code maxLinksPerIp}; unset, the world's
 *     {@code max_connections_per_ip} (20), which caps a host's game WebSockets.
 *     A deliberate deviation (design §2, D-browser-link).
 * @param upstreamWebSocket {@code upstream_websocket}: each world opens its own WebSocket port ({@code ws_server_port})
 *     for the game's own wire, true unless set; false, no world opens one, and the JVM's fastrsc links are its WebSocket
 *     alone; needs {@code fastrsc_websocket}. A deliberate deviation (design §2, D-ws-bot-links-only).
 * @param maxDeflateLinks {@code bot_transport_max_deflate_links}: the bot links of the JVM's WebSocket endpoint granted
 *     {@code permessage-deflate} at once, a browser's link compressed as no other is; past it a link's upgrade grants
 *     none and the link goes uncompressed. Each costs about 300 KB off the heap; 0 grants it to none.
 *     A deliberate deviation (design §2, D-browser-link).
 * @param endpointPort {@code fastrsc_websocket_port}: the JVM's WebSocket port for fastrsc links, every world of the JVM
 *     served there, 0 for none
 * @param endpointName {@code fastrsc_websocket_name}: the JVM's public name, its links' path {@code /ws/<name>}, which the
 *     world publishes for the website's world list; null without a port
 */
public record BotSettings(boolean enabled, int port, int maxChannels, int opensInFlight, int openBurst, int openRefill,
        int maxPlayersPerIp, int maxLinksPerIp, int maxPendingPerIp, int handshakeBurst, int handshakesPerSecond,
        int heartbeatSeconds, int queueKibPerPlayer, List<String> exemptHosts, boolean compression, int zstdLevel,
        int maxBrowserLinksPerIp, boolean upstreamWebSocket, int maxDeflateLinks, int endpointPort, String endpointName) {

    public static final BotSettings OFF = new BotSettings(false, 0, 256, 32, 600, 10, 1000, 4, 2, 4, 50, 15, 64, List.of(), true, -1, 20,
            true, 1000);

    /** A JVM endpoint's name: lower-case letters, digits and inner {@code -}, at most 32. */
    static final java.util.regex.Pattern ENDPOINT_NAME = java.util.regex.Pattern.compile("[a-z0-9](?:[a-z0-9-]{0,30}[a-z0-9])?");

    public BotSettings {
        exemptHosts = List.copyOf(exemptHosts);
    }

    /** No WebSocket endpoint of the JVM's. */
    public BotSettings(boolean enabled, int port, int maxChannels, int opensInFlight, int openBurst, int openRefill,
            int maxPlayersPerIp, int maxLinksPerIp, int maxPendingPerIp, int handshakeBurst, int handshakesPerSecond,
            int heartbeatSeconds, int queueKibPerPlayer, List<String> exemptHosts, boolean compression, int zstdLevel,
            int maxBrowserLinksPerIp, boolean upstreamWebSocket, int maxDeflateLinks) {
        this(enabled, port, maxChannels, opensInFlight, openBurst, openRefill, maxPlayersPerIp, maxLinksPerIp, maxPendingPerIp,
                handshakeBurst, handshakesPerSecond, heartbeatSeconds, queueKibPerPlayer, exemptHosts, compression, zstdLevel,
                maxBrowserLinksPerIp, upstreamWebSocket, maxDeflateLinks, 0, null);
    }

    /** The path the JVM's WebSocket endpoint serves its links on: {@code /ws/<name>}. */
    public static String endpointPath(String name) {
        return "/ws/" + name;
    }

    /**
     * Whether a link from {@code host}, the client's address as the transport resolved it ({@link ClientAddresses}), must
     * offer zstd: under {@code required}, any host but loopback's, where bandwidth is free and the CPU is not (§7.3).
     */
    public boolean compressionRequired(String host) {
        if (!compression) {
            return false;
        }
        try {
            return !InetAddress.ofLiteral(host).isLoopbackAddress();
        } catch (IllegalArgumentException e) {
            return true;
        }
    }

    /** Whether {@code host} is held to the per-host caps. */
    public boolean exempt(String host) {
        return host.equals("127.0.0.1") || host.equals("0:0:0:0:0:0:0:1") || exemptHosts.contains(host);
    }

    public static BotSettings read(ConfSettings raw) {
        if (raw.get("bot_transport_max_queued_mib").isPresent()) {
            throw new ConfigException("bot_transport_max_queued_mib is gone: bot_transport_queue_kib_per_player (64) bounds a link's"
                    + " queue at that many KiB a channel, never less than 4 MiB");
        }
        if (raw.get("bot_transport_hold_seconds").isPresent()) {
            throw new ConfigException("bot_transport_hold_seconds is gone: a lost link's player stays as a silent connection's"
                    + " does, until the 30 s activity time-out or a logout, and a reattach takes it up until then");
        }
        if (raw.get("bot_transport").isPresent()) {
            throw new ConfigException("bot_transport is gone: fastrsc_websocket: true serves the fastrsc link");
        }
        if (raw.get("ws_bot_links_only").isPresent()) {
            throw new ConfigException("ws_bot_links_only is gone: upstream_websocket: false refuses upstream's game WebSocket");
        }
        boolean enabled = bool(raw, "fastrsc_websocket");
        int port = integer(raw, "bot_transport_port", 0, 0, 65535);
        int endpointPort = integer(raw, "fastrsc_websocket_port", 0, 0, 65535);
        String endpointName = raw.get("fastrsc_websocket_name").map(String::trim).filter(x -> !x.isEmpty()).orElse(null);
        BotSettings d = OFF;
        BotSettings s = new BotSettings(enabled, port,
                integer(raw, "bot_transport_max_channels", d.maxChannels, 1, 1 << 16),
                integer(raw, "bot_transport_opens_in_flight", d.opensInFlight, 1, 1 << 16),
                integer(raw, "bot_transport_open_burst", d.openBurst, 1, 1 << 20),
                integer(raw, "bot_transport_open_refill", d.openRefill, 1, 1 << 20),
                integer(raw, "bot_transport_max_players_per_ip", d.maxPlayersPerIp, 1, 1 << 20),
                integer(raw, "bot_transport_max_links_per_ip", d.maxLinksPerIp, 1, 1 << 16),
                integer(raw, "bot_transport_max_pending_per_ip", d.maxPendingPerIp, 1, 1 << 16),
                integer(raw, "bot_transport_handshakes_per_ip", d.handshakeBurst, 1, 1 << 16),
                integer(raw, "bot_transport_handshakes_per_second", d.handshakesPerSecond, 1, 1 << 20),
                integer(raw, "bot_transport_heartbeat_seconds", d.heartbeatSeconds, 1, 600),
                integer(raw, "bot_transport_queue_kib_per_player", d.queueKibPerPlayer, 1, 1 << 20),
                hosts(raw.get("bot_transport_exempt_hosts")),
                compression(raw),
                integer(raw, "bot_transport_zstd_level", d.zstdLevel, -7, 19),
                integer(raw, "bot_transport_max_browser_links_per_ip", Math.clamp(integer(raw, "max_connections_per_ip",
                        d.maxBrowserLinksPerIp, Integer.MIN_VALUE, Integer.MAX_VALUE), 1, 1 << 16), 1, 1 << 16),
                bool(raw, "upstream_websocket", true),
                integer(raw, "bot_transport_max_deflate_links", d.maxDeflateLinks, 0, 1 << 20),
                endpointPort, endpointName);
        if (!enabled && port != 0) {
            throw new ConfigException("bot_transport_port needs fastrsc_websocket: true");
        }
        if (!enabled && !s.upstreamWebSocket) {
            throw new ConfigException("upstream_websocket: false needs fastrsc_websocket: true, or no WebSocket takes anything");
        }
        if (!enabled && (endpointPort != 0 || endpointName != null)) {
            throw new ConfigException((endpointPort != 0 ? "fastrsc_websocket_port" : "fastrsc_websocket_name")
                    + " needs fastrsc_websocket: true");
        }
        if (endpointPort != 0 && endpointName == null) {
            throw new ConfigException("fastrsc_websocket_port needs fastrsc_websocket_name, the JVM's public name: its links are"
                    + " served on /ws/<name>");
        }
        if (endpointPort == 0 && endpointName != null) {
            throw new ConfigException("fastrsc_websocket_name needs fastrsc_websocket_port, the JVM's WebSocket port for its links");
        }
        if (endpointName != null && !ENDPOINT_NAME.matcher(endpointName).matches()) {
            throw new ConfigException("fastrsc_websocket_name is lower-case letters, digits and inner -, at most 32, not "
                    + endpointName);
        }
        if (!s.upstreamWebSocket && raw.get("ws_server_path").isPresent()) {
            throw new ConfigException("ws_server_path is the path of a world's own WebSocket port, which upstream_websocket: false"
                    + " does not open: drop it; the JVM's fastrsc links are served on /ws/<fastrsc_websocket_name>");
        }
        return s;
    }

    /**
     * Refuses a world's overrides that name its own WebSocket port ({@code ws_server_port}) under {@code
     * upstream_websocket: false}, where the world opens none: the JVM's links are on {@code fastrsc_websocket_port}. A
     * conf's own {@code ws_server_port}, as upstream's confs carry one, is not the operator's line and is not refused.
     */
    public static void checkOverrides(java.util.Map<String, String> overrides, BotSettings s) {
        if (!s.upstreamWebSocket && overrides.containsKey("ws_server_port")) {
            throw new ConfigException("ws_server_port opens a world's own WebSocket port for upstream's game wire, which"
                    + " upstream_websocket: false refuses: drop it; the JVM's fastrsc links are on fastrsc_websocket_port, one a JVM");
        }
    }

    private static List<String> hosts(Optional<String> value) {
        List<String> out = new java.util.ArrayList<>();
        for (String h : value.orElse("").split("[\\s,]+")) {
            if (h.isEmpty()) {
                continue;
            }
            if (!h.matches("[0-9.]+|[0-9A-Fa-f:]+")) {
                throw new ConfigException("bot_transport_exempt_hosts lists IP addresses, not " + h);
            }
            try {
                out.add(java.net.InetAddress.getByName(h).getHostAddress());
            } catch (java.net.UnknownHostException e) {
                throw new ConfigException("bot_transport_exempt_hosts lists IP addresses, not " + h);
            }
        }
        return out;
    }

    private static boolean compression(ConfSettings raw) {
        String v = raw.get("bot_transport_compression").map(String::trim).filter(x -> !x.isEmpty()).orElse("required")
                .toLowerCase(java.util.Locale.ROOT);
        return switch (v) {
            case "required" -> true;
            case "off" -> false;
            default -> throw new ConfigException("bot_transport_compression is required or off, not " + v);
        };
    }

    private static boolean bool(ConfSettings raw, String key) {
        return bool(raw, key, false);
    }

    private static boolean bool(ConfSettings raw, String key, boolean otherwise) {
        String v = raw.get(key).map(String::trim).filter(x -> !x.isEmpty()).orElse(String.valueOf(otherwise))
                .toLowerCase(java.util.Locale.ROOT);
        if (!v.equals("true") && !v.equals("false")) {
            throw new ConfigException(key + " is true or false, not " + v);
        }
        return v.equals("true");
    }

    private static int integer(ConfSettings raw, String key, int otherwise, int min, int max) {
        int v;
        try {
            v = raw.get(key).map(String::trim).filter(x -> !x.isEmpty()).map(Integer::parseInt).orElse(otherwise);
        } catch (NumberFormatException e) {
            throw new ConfigException(key + " is a whole number, not " + raw.get(key).orElse(""));
        }
        if (v < min || v > max) {
            throw new ConfigException(key + " is " + min + " to " + max + ", not " + v);
        }
        return v;
    }
}
