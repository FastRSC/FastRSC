package fastrsc.server.net;

import java.io.IOException;
import java.io.PipedInputStream;
import java.io.PipedOutputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.WebSocket;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A page's map link to a JVM's WebSocket endpoint (docs/2026-11-24-world-map.md §7.1), for a test: its frames as the page
 * reads them, and the page's own written as it writes them.
 */
public final class TestMapLink implements AutoCloseable {

    /** The map link's subprotocol. */
    public static final String SUBPROTOCOL = "fastrsc-map.1";
    /** The map link's control frames, past the bot transport's. */
    public static final int WATCH = MapLink.WATCH;

    public static final int MAP = MapLink.MAP;
    public static final int MSG = MapLink.MSG;
    public static final int INTEREST = MapLink.INTEREST;
    public static final int OWN = MapLink.OWN;
    public static final int TOKEN = MapLink.TOKEN;
    /** The gameplay frames (§7.8). */
    public static final int CONTROL = MapControl.CONTROL;

    public static final int COMMAND = MapControl.COMMAND;
    public static final int CONTROLLED = MapControl.CONTROLLED;
    /** A MAP frame's kinds. */
    public static final int MAP_FRAME = MapLink.MAP_FRAME;

    public static final int MAP_EVENT = MapLink.MAP_EVENT;

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    /** The frames the page has read and not yet taken. */
    public final BlockingQueue<BotWire.Frame> frames = new LinkedBlockingQueue<>();

    private final PipedOutputStream to = new PipedOutputStream();
    private final PipedInputStream from = new PipedInputStream(to, 4 << 20);
    /** Whether the endpoint closed the socket. */
    public volatile boolean closed;

    private final WebSocket ws;

    /**
     * A link to {@code uri} asking for {@code subprotocol}, with the request header {@code header} set to {@code value}
     * when given.
     */
    public TestMapLink(HttpClient http, URI uri, String subprotocol, @Nullable String header, @Nullable String value)
            throws Exception {
        Thread.ofVirtual().start(() -> {
            try {
                for (BotWire.Frame f; (f = BotWire.read(from, 16 << 20)) != null; ) {
                    frames.add(f);
                }
            } catch (IOException e) {
                // the link ended
            }
        });
        WebSocket.Builder b = http.newWebSocketBuilder().subprotocols(subprotocol);
        if (header != null && value != null) {
            b.header(header, value);
        }
        ws = b.buildAsync(uri, new WebSocket.Listener() {
            @Override
            public @Nullable CompletionStage<?> onBinary(WebSocket w, ByteBuffer data, boolean last) {
                byte[] bytes = new byte[data.remaining()];
                data.get(bytes);
                try {
                    to.write(bytes);
                    to.flush();
                } catch (IOException e) {
                    // the reader gone
                }
                w.request(1);
                return null;
            }

            @Override
            public @Nullable CompletionStage<?> onClose(WebSocket w, int code, String reason) {
                closed = true;
                try {
                    to.close();
                } catch (IOException e) {
                    // closing anyway
                }
                return null;
            }
        }).get(10, TimeUnit.SECONDS);
    }

    /** A map link to {@code uri}. */
    public TestMapLink(HttpClient http, URI uri) throws Exception {
        this(http, uri, SUBPROTOCOL, null, null);
    }

    public void send(byte[] bytes) throws Exception {
        ws.sendBinary(ByteBuffer.wrap(bytes), true).get(5, TimeUnit.SECONDS);
    }

    public void control(int type, BotWire.Out body) throws Exception {
        BotWire.Out f = new BotWire.Out(body.size() + 8).frame(BotWire.control(type), body);
        send(java.util.Arrays.copyOf(f.array(), f.size()));
    }

    /** The preamble and HELLO with {@code token}. */
    public void hello(String token) throws Exception {
        send(BotWire.PREAMBLE);
        control(BotWire.HELLO, new BotWire.Out(64).str("test").str(token).uv(0));
    }

    /** MSG {@code json}. */
    public void msg(String json) throws Exception {
        byte[] b = json.getBytes(StandardCharsets.UTF_8);
        control(MSG, new BotWire.Out(b.length + 4).raw(b, 0, b.length));
    }

    /** CONTROL: the page's {@code id} plays {@code name} on world {@code world}. */
    public void controlOf(int id, int world, String name) throws Exception {
        control(CONTROL, new BotWire.Out(32).uv(id).uv(world).str(name));
    }

    /** COMMAND: the custom client's {@code packets}, framed as a bot channel's DATA, for control {@code id}. */
    public void command(int id, byte[] packets) throws Exception {
        control(COMMAND, new BotWire.Out(packets.length + 8).uv(id).raw(packets, 0, packets.length));
    }

    /** A CONTROLLED frame: the control's id, its state and its code. */
    public record Controlled(long id, int state, int code) {}

    /** The next CONTROLLED, other frames passed over; an ERROR fails. */
    public Controlled controlled() throws Exception {
        while (true) {
            BotWire.Frame f = next();
            if (f.type() == CONTROLLED) {
                BotWire.In in = new BotWire.In(f.payload());
                return new Controlled(in.uv(), in.u8(), in.u8());
            }
            if (f.type() == BotWire.ERROR) {
                throw new AssertionError("an ERROR: " + error(f));
            }
        }
    }

    /** The next frame, within ten seconds. */
    public BotWire.Frame next() throws InterruptedException {
        BotWire.Frame f = frames.poll(10, TimeUnit.SECONDS);
        if (f == null) {
            throw new AssertionError("no frame came");
        }
        return f;
    }

    /** The next MAP frame's body, its kind first. */
    public byte[] map() throws InterruptedException {
        while (true) {
            BotWire.Frame f = next();
            if (f.type() == MAP) {
                return f.payload();
            }
            if (f.type() == BotWire.ERROR) {
                throw new AssertionError("an ERROR: " + error(f));
            }
        }
    }

    /** The next event named {@code name}'s data. */
    public JsonNode event(String name) throws InterruptedException {
        while (true) {
            byte[] m = map();
            if (m[0] == MAP_EVENT) {
                JsonNode e = MAPPER.readTree(new String(m, 1, m.length - 1, StandardCharsets.UTF_8));
                if (e.path("e").asString().equals(name)) {
                    return e.get("d");
                }
            }
        }
    }

    /** The next MAP frame of kind 0, a world frame, its kind first; events passed over. */
    public byte[] frame() throws InterruptedException {
        while (true) {
            byte[] m = map();
            if (m[0] == MAP_FRAME) {
                return m;
            }
        }
    }

    /** The code of the ERROR the link ends with, the frames before it passed over. */
    public long error() throws Exception {
        while (true) {
            BotWire.Frame f = next();
            if (f.type() == BotWire.ERROR) {
                return new BotWire.In(f.payload()).uv();
            }
        }
    }

    /** The code and text of the ERROR the link ends with, the frames before it passed over. */
    public String errorText() throws Exception {
        while (true) {
            BotWire.Frame f = next();
            if (f.type() == BotWire.ERROR) {
                return error(f);
            }
        }
    }

    /** An ERROR frame's code and text. */
    public static String error(BotWire.Frame f) {
        try {
            BotWire.In in = new BotWire.In(f.payload());
            return in.uv() + " " + in.str(1024);
        } catch (BotWire.ProtocolException e) {
            return e.toString();
        }
    }

    @Override
    public void close() {
        ws.abort();
    }
}
