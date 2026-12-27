package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * The hosted link on the launcher link's wire ({@link HostedWire}): every frame of {@code engine-link-vectors.txt}
 * written as {@code hosted-link-vectors.txt} holds it, the bytes {@code rust/engine-link/src/wire.rs} writes, and read back
 * at the other end in pieces of every size. A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedWireTest {

    private static final String[] TO_SERVER = {
        "hello", "open", "interests", "commands", "take", "every-command", "close", "memory", "status", "memory-answer",
    };
    private static final String[] FROM_SERVER = {"welcome", "joined", "left", "tick", "error", "bots", "memory-ask"};

    private static Map<String, byte[]> vectors(String file) throws IOException {
        Map<String, byte[]> out = new LinkedHashMap<>();
        try (InputStream in = HostedWireTest.class.getResourceAsStream(file)) {
            for (String l : new String(in.readAllBytes(), StandardCharsets.UTF_8).split("\n")) {
                if (l.isEmpty() || l.startsWith("#")) {
                    continue;
                }
                String[] f = l.split("\t");
                out.put(f[0], HexFormat.of().parseHex(f[1]));
            }
        }
        return out;
    }

    private static String hex(byte[] b) {
        return HexFormat.of().formatHex(b);
    }

    @Test
    void every_frame_goes_on_the_wire_as_the_vectors_hold_it() throws IOException {
        Map<String, byte[]> v = vectors("engine-link-vectors.txt");
        Map<String, byte[]> wire = vectors("hosted-link-vectors.txt");
        HostedWire.EngineEnd e = new HostedWire.EngineEnd();
        for (String name : TO_SERVER) {
            assertEquals(hex(wire.get("engine-" + name)), hex(e.write(v.get(name))), name);
        }
        HostedWire.ServerEnd s = new HostedWire.ServerEnd(HostedWire.Trusted.grant());
        for (String name : FROM_SERVER) {
            assertEquals(hex(wire.get("server-" + name)), hex(s.write(v.get(name))), name);
        }
    }

    @Test
    void every_frame_reads_back_from_the_wire_in_pieces_of_any_size() throws IOException {
        Map<String, byte[]> v = vectors("engine-link-vectors.txt");
        for (int step : new int[] {1, 2, 3, 7, 64, 1 << 20}) {
            ByteArrayOutputStream engine = new ByteArrayOutputStream();
            HostedWire.EngineEnd e = new HostedWire.EngineEnd();
            List<String> want = new ArrayList<>();
            for (String name : TO_SERVER) {
                engine.writeBytes(e.write(v.get(name)));
                want.add(hex(v.get(name)));
            }
            HostedWire.ServerEnd s = new HostedWire.ServerEnd(HostedWire.Trusted.grant());
            List<String> got = new ArrayList<>();
            byte[] b = engine.toByteArray();
            for (int at = 0; at < b.length; at += step) {
                s.feed(b, at, Math.min(step, b.length - at), f -> got.add(hex(EngineFrames.frame(f.type(), f.body()))));
            }
            assertEquals(want, got, "the engine's frames, " + step + " bytes at a time");

            ByteArrayOutputStream server = new ByteArrayOutputStream();
            HostedWire.ServerEnd s2 = new HostedWire.ServerEnd(HostedWire.Trusted.grant());
            List<String> want2 = new ArrayList<>();
            for (String name : FROM_SERVER) {
                server.writeBytes(s2.write(v.get(name)));
                want2.add(hex(v.get(name)));
            }
            HostedWire.EngineEnd e2 = new HostedWire.EngineEnd();
            List<String> got2 = new ArrayList<>();
            byte[] b2 = server.toByteArray();
            for (int at = 0; at < b2.length; at += step) {
                e2.feed(b2, at, Math.min(step, b2.length - at), f -> got2.add(hex(EngineFrames.frame(f.type(), f.body()))));
            }
            assertEquals(want2, got2, "the server's frames, " + step + " bytes at a time");
        }
    }

    @Test
    void a_commands_broken_off_hands_on_the_entries_before_it_then_fails() throws IOException {
        Map<String, byte[]> v = vectors("engine-link-vectors.txt");
        HostedWire.EngineEnd e = new HostedWire.EngineEnd();
        ByteArrayOutputStream w = new ByteArrayOutputStream();
        w.writeBytes(e.write(v.get("hello")));
        w.writeBytes(e.write(v.get("commands")));
        byte[] b = w.toByteArray();
        // The BATCH that ends it becomes a PING, which the internal link has none of.
        assertEquals(BotWire.control(BotWire.BATCH), b[b.length - 3]);
        b[b.length - 3] = (byte) BotWire.control(BotWire.PING);
        HostedWire.ServerEnd s = new HostedWire.ServerEnd(HostedWire.Trusted.grant());
        List<String> got = new ArrayList<>();
        assertThrows(EngineFrames.Malformed.class, () -> s.feed(b, 0, b.length, f -> got.add(hex(EngineFrames.frame(f.type(), f.body())))));
        assertEquals(List.of(hex(v.get("hello")), hex(v.get("commands"))), got);
    }

    @Test
    void the_server_end_refuses_what_the_internal_link_has_not() {
        java.util.function.Function<BotWire.Out, byte[]> hello = body -> {
            BotWire.Out o = new BotWire.Out(64).raw(BotWire.PREAMBLE, 0, BotWire.PREAMBLE.length).frame(BotWire.control(BotWire.HELLO), body);
            return java.util.Arrays.copyOf(o.array(), o.size());
        };
        for (BotWire.Out h : List.of(
                new BotWire.Out(32).str(HostedWire.CLIENT).str("a-session").uv(HostedWire.EXTENSION).uv(EngineFrames.PROTOCOL),
                new BotWire.Out(32).str(HostedWire.CLIENT).str("").uv(0).uv(EngineFrames.PROTOCOL),
                new BotWire.Out(32).str(HostedWire.CLIENT).str("").uv(HostedWire.EXTENSION | BotWire.ZSTD).uv(EngineFrames.PROTOCOL))) {
            byte[] b = hello.apply(h);
            assertThrows(EngineFrames.Malformed.class, () -> new HostedWire.ServerEnd(HostedWire.Trusted.grant()).feed(b, 0, b.length, f -> {}));
        }
        byte[] ok = hello.apply(new BotWire.Out(32).str(HostedWire.CLIENT).str("").uv(HostedWire.EXTENSION).uv(EngineFrames.PROTOCOL));
        for (int kind : new int[] {BotWire.OPENED, BotWire.CLOSED, BotWire.PING, BotWire.PONG, BotWire.ACK, BotWire.WELCOME,
                HostedWire.TICK, HostedWire.WORLD, HostedWire.BOTS, 63}) {
            BotWire.Out o = new BotWire.Out(64).raw(ok, 0, ok.length).frame(BotWire.control(kind), new BotWire.Out(8).uv(0));
            byte[] b = java.util.Arrays.copyOf(o.array(), o.size());
            assertThrows(EngineFrames.Malformed.class, () -> new HostedWire.ServerEnd(HostedWire.Trusted.grant()).feed(b, 0, b.length, f -> {}),
                "a frame of type " + kind);
        }
    }
}
