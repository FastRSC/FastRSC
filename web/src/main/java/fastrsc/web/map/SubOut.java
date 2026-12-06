package fastrsc.web.map;

import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicBoolean;
import openrsc.livemap.stream.StreamClient;
import org.springframework.web.socket.BinaryMessage;
import org.springframework.web.socket.CloseStatus;
import org.springframework.web.socket.TextMessage;
import tools.jackson.databind.ObjectMapper;

/**
 * One subscription's way out to its page's socket ({@link PageSocket}): its text frames tagged with its id, {@code
 * {"s": id, "e": event, "d": data}}, binary frames as they are, and its end, an {@code err} frame after which it sends
 * nothing more. Thread-safe; frames go out in the order they are offered.
 */
public final class SubOut {

    private final StreamClient client;
    private final int id;
    private final ObjectMapper mapper;
    private final Runnable ended;
    private final AtomicBoolean over = new AtomicBoolean();

    /** {@code ended} runs once, at {@link #end}: the socket lets the subscription go. */
    SubOut(StreamClient client, int id, ObjectMapper mapper, Runnable ended) {
        this.client = client;
        this.id = id;
        this.mapper = mapper;
        this.ended = ended;
    }

    public int id() {
        return id;
    }

    /** Whether {@link #end} has been called. */
    public boolean ended() {
        return over.get();
    }

    public void event(String event, Object data) {
        eventJson(event, mapper.writeValueAsString(data));
    }

    /** {@link #event} with {@code data} written as JSON already, for a frame many subscriptions are sent. */
    public void eventJson(String event, String data) {
        if (over.get()) {
            return;
        }
        client.offer(new TextMessage("{\"s\":" + id + ",\"e\":" + mapper.writeValueAsString(event) + ",\"d\":" + data + "}"));
    }

    public void binary(BinaryMessage frame) {
        if (!over.get()) {
            client.offer(frame);
        }
    }

    /** A record topic's records, all of them: {@code {"f": [[key, value], …]}}. */
    public void records(Map<String, ?> all) {
        Map<String, Object> d = new LinkedHashMap<>();
        d.put("f", pairs(all));
        event("rec", d);
    }

    /** A record topic's records that changed, and the keys gone: {@code {"u": [[key, value], …], "r": [key, …]}}. */
    public void changes(Map<String, ?> changed, Collection<String> gone) {
        Map<String, Object> d = new LinkedHashMap<>();
        if (!changed.isEmpty()) {
            d.put("u", pairs(changed));
        }
        if (!gone.isEmpty()) {
            d.put("r", List.copyOf(gone));
        }
        if (!d.isEmpty()) {
            event("rec", d);
        }
    }

    /**
     * Ends the subscription: {@code {"s": id, "e": "err", "d": {"code", "msg"}}}, a code of HTTP's: {@code 503} and
     * {@code 429} for one the page subscribes again, any other for one it does not.
     */
    public void end(int code, String msg) {
        if (!over.compareAndSet(false, true)) {
            return;
        }
        Map<String, Object> d = new LinkedHashMap<>();
        d.put("code", code);
        d.put("msg", msg);
        client.offer(new TextMessage(
                "{\"s\":" + id + ",\"e\":\"err\",\"d\":" + mapper.writeValueAsString(d) + "}"));
        ended.run();
    }

    /** Closes the whole socket, for a page that must open another (its session ended). */
    void closeSocket(CloseStatus status) {
        client.close(status);
    }

    private static List<List<Object>> pairs(Map<String, ?> records) {
        List<List<Object>> out = new ArrayList<>(records.size());
        for (Map.Entry<String, ?> e : records.entrySet()) {
            List<Object> pair = new ArrayList<>(2);
            pair.add(e.getKey());
            pair.add(e.getValue());
            out.add(pair);
        }
        return out;
    }
}
