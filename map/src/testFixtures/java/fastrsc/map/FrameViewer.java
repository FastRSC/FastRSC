package fastrsc.map;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A viewer of a {@link MapHub} that keeps everything sent it, as a map link's page reads it: each event as {@code {"e",
 * "d"}}; a tick frame as the JSON world delta it decodes to ({@link WorldWire#json}) in a {@code world} event, its chat
 * lines after it in a {@code chat} event, {@code {"world", "lines": [{seq, tick, at, kind, from, fromIndex, to, text,
 * distant}]}}; its end as {@code {"e": "err", "d": {"code", "msg"}}}.
 */
public final class FrameViewer implements MapHub.Sink {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    /** Everything sent, as text. */
    public final BlockingQueue<String> sent = new LinkedBlockingQueue<>();
    /** Every tick frame sent, as sent. */
    public final BlockingQueue<byte[]> binary = new LinkedBlockingQueue<>();
    /** The hellos sent, one before each world's seed; they are in neither {@link #sent} nor {@link #binary}. */
    public final BlockingQueue<WorldWire.Hello> hellos = new LinkedBlockingQueue<>();

    public final CountDownLatch closed = new CountDownLatch(1);

    private final WorldWire.Decoder decoder = new WorldWire.Decoder();
    private int world = -1;

    @Override
    public void event(String event, String data) {
        sent.add("{\"e\":" + MAPPER.writeValueAsString(event) + ",\"d\":" + data + "}");
    }

    @Override
    public synchronized void frame(byte[] bytes) {
        WorldWire.Frame f = decoder.decode(bytes);
        if (f instanceof WorldWire.Hello h) {
            hellos.add(h);
            world = h.world();
            return;
        }
        binary.add(bytes);
        if (!(f instanceof WorldWire.Tick t)) {
            throw new IllegalStateException("a viewer is sent " + f);
        }
        sent.add(MAPPER.writeValueAsString(Map.of("e", "world", "d", WorldWire.json(t))));
        if (!t.chat().isEmpty()) {
            List<Map<String, @Nullable Object>> lines = new ArrayList<>();
            for (WorldWire.Chat c : t.chat()) {
                Map<String, @Nullable Object> line = new LinkedHashMap<>();
                line.put("seq", c.seq());
                line.put("tick", t.tick());
                line.put("at", c.at());
                line.put("kind", c.kind());
                line.put("from", c.from());
                line.put("fromIndex", c.index());
                line.put("to", c.to());
                line.put("text", c.text());
                line.put("distant", c.distant());
                lines.add(line);
            }
            sent.add(MAPPER.writeValueAsString(Map.of("e", "chat", "d", Map.of("world", world, "lines", lines))));
        }
    }

    @Override
    public void end(int code, String msg) {
        Map<String, Object> d = new LinkedHashMap<>();
        d.put("code", code);
        d.put("msg", msg);
        sent.add(MAPPER.writeValueAsString(Map.of("e", "err", "d", d)));
        closed.countDown();
    }

    /** The next thing sent, or null when none comes within 400 ms. */
    public @Nullable String poll() throws InterruptedException {
        return sent.poll(400, TimeUnit.MILLISECONDS);
    }

    /** The {@code d} of the next event {@code event}, skipping the others; fails when none comes in 5 s. */
    public JsonNode next(String event) throws InterruptedException {
        while (true) {
            String s = sent.poll(5, TimeUnit.SECONDS);
            if (s == null) {
                throw new AssertionError("expected a " + event + " event");
            }
            JsonNode n = MAPPER.readTree(s);
            if (event.equals(n.get("e").asString())) {
                return n.get("d");
            }
        }
    }
}
