package fastrsc.server.net;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.net.InetAddress;
import java.util.List;
import java.util.Optional;

/**
 * The bot transport's switches (docs/bot-transport.md §10.2), from the realm's conf or a world's overrides. Off unless
 * {@code fastrsc_websocket} is true: then the world's WebSocket port takes the fastrsc link's subprotocol {@code
 * fastrsc-bot.1} beside upstream's game wire, and {@code bot_transport_port}, when set, listens for links over TCP, TLS
 * required but from loopback. A deliberate deviation (design §2, D-bot-transport).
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
 * @param zstdLevel {@code bot_transport_zstd_level}: zstd's level for a link's stream, -7 to 19
 * @param maxBrowserLinksPerIp {@code bot_transport_max_browser_links_per_ip}: a host's browser links, each signed in by a
 *     browser token the website minted (one character's), counted apart from {@code maxLinksPerIp}; unset, the world's
 *     {@code max_connections_per_ip} (20), which caps a host's game WebSockets.
 *     A deliberate deviation (design §2, D-browser-link).
 * @param upstreamWebSocket {@code upstream_websocket}: the WebSocket port takes upstream's game wire, true unless set;
 *     false, it takes the fastrsc link's subprotocol alone, every other upgrade refused, and needs {@code
 *     fastrsc_websocket}. A deliberate deviation (design §2, D-ws-bot-links-only).
 * @param maxDeflateLinks {@code bot_transport_max_deflate_links}: the bot links of the JVM's WebSocket ports granted
 *     {@code permessage-deflate} at once, a browser's link compressed as no other is; past it a link's upgrade grants
 *     none and the link goes uncompressed. Each costs about 300 KB off the heap; 0 grants it to none.
 *     A deliberate deviation (design §2, D-browser-link).
 */
public record BotSettings(boolean enabled, int port, int maxChannels, int opensInFlight, int openBurst, int openRefill,
        int maxPlayersPerIp, int maxLinksPerIp, int maxPendingPerIp, int handshakeBurst, int handshakesPerSecond,
        int heartbeatSeconds, int queueKibPerPlayer, List<String> exemptHosts, boolean compression, int zstdLevel,
        int maxBrowserLinksPerIp, boolean upstreamWebSocket, int maxDeflateLinks) {

    public static final BotSettings OFF = new BotSettings(false, 0, 256, 32, 600, 10, 1000, 4, 2, 4, 50, 15, 64, List.of(), true, 1, 20,
            true, 1000);

    public BotSettings {
        exemptHosts = List.copyOf(exemptHosts);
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
                integer(raw, "bot_transport_max_deflate_links", d.maxDeflateLinks, 0, 1 << 20));
        if (!enabled && port != 0) {
            throw new ConfigException("bot_transport_port needs fastrsc_websocket: true");
        }
        if (!enabled && !s.upstreamWebSocket) {
            throw new ConfigException("upstream_websocket: false needs fastrsc_websocket: true, or the WebSocket port takes nothing");
        }
        return s;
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
