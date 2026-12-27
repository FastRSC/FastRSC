package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.protocol.HostedGenerator;
import fastrsc.server.protocol.HostedView;
import fastrsc.server.protocol.Outbox;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The hosted family's messages and VIEW records against {@code rust/server/tests/vectors/hosted-family.txt}, which the
 * Rust server and the engine are held to as well (engine-link's {@code hosted_family}, the server's {@code hosted_view}).
 * A deliberate deviation (design §2, D-hosted-family).
 */
class HostedFamilyVectorsTest {

    private static final java.nio.file.Path VECTORS = java.nio.file.Path.of("../rust/server/tests/vectors/hosted-family.txt");

    @Test
    void the_servers_messages_are_the_vectors() {
        assertArrayEquals(vector("seat"), HostedFamily.seat(7, EngineFrames.IN_WORLD, 1, 120, 648, new byte[] {(byte) 0xAB}, 1));
        byte[] records = vector("view-records");
        assertArrayEquals(vector("seat-view"), HostedFamily.seat(42, EngineFrames.IN_WORLD | EngineFrames.WALKING, 9, 120, 648, records,
                records.length));
        assertArrayEquals(vector("control-closed"), HostedFamily.control(EngineFrames.CLOSED, 1));
        assertArrayEquals(vector("rules"), HostedFamily.rules(300_000));
    }

    @Test
    void the_engines_messages_read_from_the_vectors_whole_or_byte_by_byte() throws BotWire.ProtocolException {
        byte[] stream = concat(vector("command-walk"), vector("interest"));
        for (int step : new int[] {stream.length, 1}) {
            HostedFamily.Reader r = new HostedFamily.Reader();
            List<String> got = new ArrayList<>();
            for (int at = 0; at < stream.length; at += step) {
                r.feed(java.util.Arrays.copyOfRange(stream, at, Math.min(stream.length, at + step)),
                        (type, body) -> got.add(type + " " + HexFormat.of().formatHex(body)));
            }
            assertEquals(List.of(HostedFamily.COMMAND + " 02007b028800", HostedFamily.INTEREST + " 00ff"), got);
        }
    }

    @Test
    void a_custom_clients_view_update_is_written_as_the_vectors_view_records() {
        Outbox out = new Outbox();
        out.plain(fastrsc.server.protocol.Codecs.Framing.CUSTOM, HostedGenerator.of(HostedGenerator.ALL));
        HostedView.write(vector("view-frames"), out, HostedGenerator.ALL, 1, true);
        assertArrayEquals(vector("view-records"), out.take());
        HostedView.write(vector("view-frames"), out, HostedGenerator.ALL & ~HostedGenerator.PLAYERS, 9, true);
        assertArrayEquals(vector("view-records-no-players"), out.take(), "no players list and the bot's own updates alone");
    }

    private static byte[] concat(byte[] a, byte[] b) {
        byte[] c = java.util.Arrays.copyOf(a, a.length + b.length);
        System.arraycopy(b, 0, c, a.length, b.length);
        return c;
    }

    static byte[] vector(String name) {
        try {
            for (String line : java.nio.file.Files.readString(VECTORS, StandardCharsets.UTF_8).split("\n")) {
                if (line.startsWith(name + "\t")) {
                    return HexFormat.of().parseHex(line.substring(name.length() + 1));
                }
            }
        } catch (IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
        throw new AssertionError("no vector " + name);
    }
}
