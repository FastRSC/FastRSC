package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.LoginRequest;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.io.ByteArrayInputStream;
import java.io.EOFException;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * The bot transport's framing (docs/bot-transport.md §3.2): varint heads and lengths at their edges, the frame limit,
 * truncated and malformed frames; the login packet an OPEN becomes; and the switches.
 * A deliberate deviation (design §2, D-bot-transport).
 */
class BotWireTest {

    private static byte[] bytes(BotWire.Out o) {
        return Arrays.copyOf(o.array(), o.size());
    }

    @Test
    void varints_round_trip_at_every_byte_edge() throws Exception {
        long[] values = {0, 1, 127, 128, 16_383, 16_384, 2_097_151, 2_097_152, Integer.MAX_VALUE, 1L << 35, Long.MAX_VALUE, -1};
        int[] sizes = {1, 1, 1, 2, 2, 3, 3, 4, 5, 6, 9, 10};
        for (int i = 0; i < values.length; i++) {
            byte[] b = bytes(new BotWire.Out(1).uv(values[i]));
            assertEquals(sizes[i], b.length, "the size of " + values[i]);
            assertEquals(values[i], new BotWire.In(b).uv());
        }
        assertThrows(BotWire.ProtocolException.class, () -> new BotWire.In(new byte[] {(byte) 0x80}).uv(), "a varint cut short");
        byte[] eleven = new byte[11];
        Arrays.fill(eleven, (byte) 0x80);
        assertThrows(BotWire.ProtocolException.class, () -> new BotWire.In(eleven).uv(), "a varint past 64 bits");
    }

    @Test
    void frames_split_data_from_control_and_hold_to_the_limit() throws Exception {
        BotWire.Out o = new BotWire.Out(16);
        o.data(0, new byte[] {1, 2, 3}, 0, 3);
        o.data(64, new byte[] {4}, 0, 1);
        o.frame(BotWire.control(BotWire.PING), new BotWire.Out(4).uv(300));
        ByteArrayInputStream in = new ByteArrayInputStream(bytes(o));
        BotWire.Frame a = BotWire.read(in, BotWire.MAX_FRAME);
        assertTrue(a.data());
        assertEquals(0, a.channel());
        assertArrayEquals(new byte[] {1, 2, 3}, a.payload());
        assertEquals(1, bytes(new BotWire.Out(1).uv(0)).length, "channels 0 to 63 take one byte of head");
        BotWire.Frame b = BotWire.read(in, BotWire.MAX_FRAME);
        assertEquals(64, b.channel());
        BotWire.Frame c = BotWire.read(in, BotWire.MAX_FRAME);
        assertEquals(BotWire.PING, c.type());
        assertEquals(300, new BotWire.In(c.payload()).uv());
        assertNull(BotWire.read(in, BotWire.MAX_FRAME), "a clean end");

        byte[] tooLong = bytes(new BotWire.Out(8).uv(0).uv(BotWire.MAX_FRAME + 1));
        BotWire.ProtocolException e = assertThrows(BotWire.ProtocolException.class,
                () -> BotWire.read(new ByteArrayInputStream(tooLong), BotWire.MAX_FRAME));
        assertEquals(BotWire.TOO_LONG, e.code);
        byte[] cut = bytes(new BotWire.Out(8).uv(0).uv(5).u8(1));
        assertThrows(EOFException.class, () -> BotWire.read(new ByteArrayInputStream(cut), BotWire.MAX_FRAME));
        assertThrows(EOFException.class, () -> BotWire.read(new ByteArrayInputStream(new byte[] {2}), BotWire.MAX_FRAME),
                "a head with no length");
        assertThrows(BotWire.ProtocolException.class, () -> new BotWire.In(bytes(new BotWire.Out(4).uv(10).u8(1))).bytes(100),
                "a string past its frame");
    }

    @Test
    void an_open_becomes_the_custom_login_packet_of_its_plain_mode() {
        byte[] frame = BotTransport.loginFrame(10010, "Some Bot", "Abcdefghij0123456789", 42, new byte[0]);
        assertEquals(frame.length - 2, (frame[0] & 0xFF) << 8 | frame[1] & 0xFF, "a u16 length counting the opcode");
        assertEquals(0, frame[2], "LOGIN");
        LoginRequest r = LoginRequest.parse(null, Arrays.copyOfRange(frame, 3, frame.length), null, 1);
        assertEquals(10010, r.clientVersion());
        assertEquals("Some Bot", r.username());
        assertEquals("Abcdefghij0123456789", r.password(), "the token in the password's place");
        assertEquals(42L, r.uid());
        assertTrue(!r.reconnecting());
        assertEquals(null, r.limits(), "no limitations sent, none read");
        LoginRequest old = LoginRequest.parse(null, Arrays.copyOfRange(BotTransport.loginFrame(10009, "x", "Abcdefghij0123456789", 0,
                new byte[0]), 3, BotTransport.loginFrame(10009, "x", "Abcdefghij0123456789", 0, new byte[0]).length), null, 1);
        assertEquals("Abcdefghij0123456789", old.password(), "10009 has no encryption byte");
        assertEquals("some bot", BotTransport.sanitize("Some_Bot"));
        assertEquals("", BotTransport.sanitize("a\nb"));
    }

    /** A deliberate deviation (design §2, D-bot-transport): every family's channel framing, ISAAC's opcodes in the clear. */
    @Test
    void every_family_has_a_channel_in_its_own_frames_without_isaac() {
        Map<Integer, Codecs.Framing> expected = Map.of(10010, Codecs.Framing.CUSTOM, 235, Codecs.Framing.CLEAR, 233,
                Codecs.Framing.CLEAR, 203, Codecs.Framing.CLEAR, 196, Codecs.Framing.CLEAR, 177, Codecs.Framing.CLEAR, 115,
                Codecs.Framing.CLEAR, 69, Codecs.Framing.U16, 38, Codecs.Framing.U16);
        for (Map.Entry<Integer, Codecs.Framing> e : expected.entrySet()) {
            assertEquals(e.getValue(), Codecs.channelFraming(ClientProfile.Family.of(e.getKey())), "version " + e.getKey());
        }
        assertEquals(null, ClientProfile.Family.of(204), "204 is no family's, so it has no channel");
        for (ClientProfile.Family f : ClientProfile.Family.values()) {
            assertTrue(Codecs.channelFraming(f) != Codecs.Framing.ISAAC, f.name());
        }
        assertEquals(0x40, BotTransport.code(10010, 0x40) & 0x40);
    }

    @Test
    void the_switches_are_off_unless_set_and_refuse_values_out_of_range() {
        BotSettings off = BotSettings.read(ConfSettings.empty());
        assertEquals(BotSettings.OFF, off);
        BotSettings on = BotSettings.read(ConfSettings.empty().override(Map.of("fastrsc_websocket", "true", "bot_transport_port", "43700",
                "bot_transport_exempt_hosts", "203.0.113.7, 198.51.100.1")));
        assertTrue(on.enabled());
        assertEquals(43700, on.port());
        assertTrue(on.exempt("203.0.113.7"));
        assertTrue(on.exempt("127.0.0.1"));
        assertTrue(!on.exempt("203.0.113.8"));
        assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(Map.of("bot_transport_port", "43700"))));
        assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(Map.of("fastrsc_websocket", "yes"))));
        assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(Map.of("bot_transport_max_channels",
                "0"))));
        assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(Map.of("bot_transport_exempt_hosts",
                "example.com"))));
        assertEquals(64, off.queueKibPerPlayer());
        assertEquals(256, BotSettings.read(ConfSettings.empty().override(Map.of("bot_transport_queue_kib_per_player", "256")))
                .queueKibPerPlayer());
        ConfigException gone = assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(
                Map.of("bot_transport_max_queued_mib", "256"))), "the removed key refuses the boot");
        assertTrue(gone.getMessage().contains("bot_transport_queue_kib_per_player"), gone.getMessage());
        ConfigException held = assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(
                Map.of("bot_transport_hold_seconds", "15"))), "the hold is the world's activity time-out, not a switch");
        assertTrue(held.getMessage().contains("activity time-out"), held.getMessage());
        assertTrue(off.compression(), "zstd required by default");
        assertEquals(-1, off.zstdLevel());
        assertTrue(off.compressionRequired("203.0.113.7"));
        assertTrue(off.compressionRequired("2001:db8:0:0:0:0:0:0"));
        assertTrue(!off.compressionRequired("127.0.0.1"), "loopback may go uncompressed");
        assertTrue(!off.compressionRequired("127.3.0.1"));
        assertTrue(!off.compressionRequired("0:0:0:0:0:0:0:1"));
        BotSettings uncompressed = BotSettings.read(ConfSettings.empty().override(Map.of("bot_transport_compression", "off",
                "bot_transport_zstd_level", "3")));
        assertTrue(!uncompressed.compression());
        assertTrue(!uncompressed.compressionRequired("203.0.113.7"), "off takes every host uncompressed");
        assertEquals(3, uncompressed.zstdLevel());
        assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(Map.of("bot_transport_compression",
                "zstd"))));
        assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(Map.of("bot_transport_zstd_level",
                "20"))));
    }

    /** A deliberate deviation (design §2, D-browser-link). */
    @Test
    void the_browser_link_cap_is_the_connection_cap_unless_set() throws Exception {
        assertEquals(20, BotSettings.read(ConfSettings.empty()).maxBrowserLinksPerIp(), "max_connections_per_ip's default");
        assertEquals(50, BotSettings.read(ConfSettings.empty().override(Map.of("max_connections_per_ip", "50"))).maxBrowserLinksPerIp());
        assertEquals(1, BotSettings.read(ConfSettings.empty().override(Map.of("max_connections_per_ip", "0"))).maxBrowserLinksPerIp(),
                "at least one");
        assertEquals(3, BotSettings.read(ConfSettings.empty().override(Map.of("max_connections_per_ip", "50",
                "bot_transport_max_browser_links_per_ip", "3"))).maxBrowserLinksPerIp());
        assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(Map.of(
                "bot_transport_max_browser_links_per_ip", "0"))));
    }

    /** A deliberate deviation (design §2, D-browser-link). */
    @Test
    void the_deflate_links_are_a_thousand_unless_set() throws Exception {
        assertEquals(1000, BotSettings.read(ConfSettings.empty()).maxDeflateLinks());
        assertEquals(0, BotSettings.read(ConfSettings.empty().override(Map.of("bot_transport_max_deflate_links", "0"))).maxDeflateLinks(),
                "none deflated");
        assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(Map.of(
                "bot_transport_max_deflate_links", "-1"))));
    }

    /**
     * The JVM's WebSocket endpoint: a port and a public name together, the name a path segment, and neither without the
     * fastrsc link.
     */
    @Test
    void the_jvms_endpoint_takes_a_port_and_a_name_together() throws Exception {
        BotSettings none = BotSettings.read(ConfSettings.empty().override(Map.of("fastrsc_websocket", "true")));
        assertEquals(0, none.endpointPort(), "no endpoint unless set");
        assertEquals(null, none.endpointName());
        BotSettings on = BotSettings.read(ConfSettings.empty().override(Map.of("fastrsc_websocket", "true", "fastrsc_websocket_port",
                "43490", "fastrsc_websocket_name", "radium-1")));
        assertEquals(43490, on.endpointPort());
        assertEquals("radium-1", on.endpointName());
        assertEquals("/ws/radium-1", BotSettings.endpointPath(on.endpointName()));
        Map<Map<String, String>, String> refused = new java.util.LinkedHashMap<>();
        refused.put(Map.of("fastrsc_websocket_port", "43490", "fastrsc_websocket_name", "radium-1"), "fastrsc_websocket");
        refused.put(Map.of("fastrsc_websocket", "true", "fastrsc_websocket_port", "43490"), "fastrsc_websocket_name");
        refused.put(Map.of("fastrsc_websocket", "true", "fastrsc_websocket_name", "radium-1"), "fastrsc_websocket_port");
        refused.put(Map.of("fastrsc_websocket", "true", "fastrsc_websocket_port", "70000", "fastrsc_websocket_name", "radium-1"),
                "fastrsc_websocket_port");
        for (String bad : List.of("Radium", "radium/1", "-radium", "radium-", "a".repeat(33), "1 2")) {
            refused.put(Map.of("fastrsc_websocket", "true", "fastrsc_websocket_port", "43490", "fastrsc_websocket_name", bad),
                    "fastrsc_websocket_name");
        }
        refused.forEach((conf, names) -> {
            ConfigException e = assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(conf)),
                    conf.toString());
            assertTrue(e.getMessage().contains(names), conf + ": " + e.getMessage());
        });
    }

    /**
     * Under {@code upstream_websocket: false} a world opens no WebSocket port of its own, so a conf still naming one's port
     * or path refuses the boot rather than leave it unserved; upstream's own confs carry a {@code ws_server_port}, so only
     * an override of it is refused.
     */
    @Test
    void a_worlds_own_websocket_named_under_upstream_websocket_off_refuses_the_boot() throws Exception {
        Map<String, String> ours = Map.of("fastrsc_websocket", "true", "upstream_websocket", "false");
        ConfigException path = assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(
                with(ours, "ws_server_path", "/ws/1"))));
        assertTrue(path.getMessage().startsWith("ws_server_path"), path.getMessage());
        BotSettings s = BotSettings.read(ConfSettings.empty().override(ours));
        ConfigException port = assertThrows(ConfigException.class, () -> BotSettings.checkOverrides(with(ours, "ws_server_port",
                "43491"), s));
        assertTrue(port.getMessage().startsWith("ws_server_port") && port.getMessage().contains("fastrsc_websocket_port"),
                port.getMessage());
        BotSettings.checkOverrides(ours, s);
        BotSettings upstreams = BotSettings.read(ConfSettings.empty().override(Map.of("ws_server_path", "/ws/1")));
        BotSettings.checkOverrides(Map.of("ws_server_port", "43491"), upstreams);
    }

    private static Map<String, String> with(Map<String, String> m, String key, String value) {
        Map<String, String> out = new java.util.HashMap<>(m);
        out.put(key, value);
        return out;
    }

    /** A deliberate deviation (design §2, D-ws-bot-links-only). */
    @Test
    void upstream_websocket_off_needs_the_fastrsc_websocket() throws Exception {
        assertTrue(BotSettings.read(ConfSettings.empty()).upstreamWebSocket(), "upstream's: every upgrade taken");
        assertTrue(!BotSettings.read(ConfSettings.empty().override(Map.of("fastrsc_websocket", "true", "upstream_websocket", "false")))
                .upstreamWebSocket());
        ConfigException alone = assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(Map.of(
                "upstream_websocket", "false"))));
        assertTrue(alone.getMessage().contains("fastrsc_websocket"), alone.getMessage());
        assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(Map.of("upstream_websocket", "no"))));
        for (String gone : List.of("bot_transport", "ws_bot_links_only")) {
            ConfigException e = assertThrows(ConfigException.class, () -> BotSettings.read(ConfSettings.empty().override(Map.of(gone,
                    "true"))), gone + " refuses the boot, so a conf still naming it is not taken as unset");
            assertTrue(e.getMessage().startsWith(gone + " is gone"), e.getMessage());
        }
    }
}
