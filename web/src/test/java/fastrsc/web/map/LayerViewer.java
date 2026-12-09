package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertNotNull;

import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.URI;
import java.security.Principal;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import openrsc.livemap.live.WorldWire;
import openrsc.livemap.stream.StreamClient;
import org.jspecify.annotations.Nullable;
import org.springframework.http.HttpHeaders;
import org.springframework.web.socket.BinaryMessage;
import org.springframework.web.socket.CloseStatus;
import org.springframework.web.socket.TextMessage;
import org.springframework.web.socket.WebSocketExtension;
import org.springframework.web.socket.WebSocketMessage;
import org.springframework.web.socket.WebSocketSession;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A viewer on a fake socket that keeps every frame sent to it, a session's own layer's apart ({@link WorldHub#OWN}): as
 * the subtree's {@code Viewer} keeps them, a layer's tick frame as an {@code own} event and its lines as an
 * {@code ownChat} one. It holds the rows each set of frames leaves, the public's and the layer's.
 */
final class LayerViewer {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    /** Every frame sent, as text, in order. */
    final BlockingQueue<String> sent = new LinkedBlockingQueue<>();
    /** Every public tick frame sent, as sent. */
    final BlockingQueue<byte[]> binary = new LinkedBlockingQueue<>();
    /** Every frame of the layer sent, without its first byte. */
    final BlockingQueue<byte[]> own = new LinkedBlockingQueue<>();

    final StreamClient client;
    private final WorldWire.Decoder decoder = new WorldWire.Decoder();
    private final WorldWire.Decoder ownDecoder = new WorldWire.Decoder();

    LayerViewer() {
        client = new StreamClient(new Socket(), true, "peer");
    }

    /** The {@code d} of the next frame of {@code event}, skipping the others; fails when none comes within 5 s. */
    JsonNode next(String event) throws InterruptedException {
        while (true) {
            String frame = sent.poll(5, TimeUnit.SECONDS);
            assertNotNull(frame, "expected a " + event + " frame");
            JsonNode node = MAPPER.readTree(frame);
            if (event.equals(node.path("e").asString(""))) {
                return node.get("d");
            }
        }
    }

    /** The next frame, or null when none comes within 400 ms. */
    @Nullable
    String poll() throws InterruptedException {
        return sent.poll(400, TimeUnit.MILLISECONDS);
    }

    private void received(byte[] bytes) {
        boolean layer = bytes.length > 0 && (bytes[0] & 0xFF) == WorldHub.OWN;
        byte[] frame = layer ? Arrays.copyOfRange(bytes, 1, bytes.length) : bytes;
        WorldWire.Frame f = (layer ? ownDecoder : decoder).decode(frame);
        if (f instanceof WorldWire.Hello) {
            if (layer) {
                throw new IllegalStateException("a hello in a layer's frame");
            }
            return;
        }
        if (!(f instanceof WorldWire.Tick t)) {
            throw new IllegalStateException("a viewer is sent " + f);
        }
        (layer ? own : binary).add(frame);
        sent.add(MAPPER.writeValueAsString(Map.of("e", layer ? "own" : "world", "d", WorldWire.json(t))));
        if (!t.chat().isEmpty()) {
            List<Map<String, @Nullable Object>> lines = new ArrayList<>();
            for (WorldWire.Chat c : t.chat()) {
                Map<String, @Nullable Object> line = new LinkedHashMap<>();
                line.put("seq", c.seq());
                line.put("kind", c.kind());
                line.put("from", c.from());
                line.put("fromIndex", c.index());
                line.put("to", c.to());
                line.put("text", c.text());
                line.put("distant", c.distant());
                lines.add(line);
            }
            sent.add(MAPPER.writeValueAsString(Map.of("e", layer ? "ownChat" : "chat", "d", Map.of("lines", lines))));
        }
    }

    private final class Socket implements WebSocketSession {

        private int textLimit;
        private int binaryLimit;

        @Override
        public String getId() {
            return "layer-viewer";
        }

        @Override
        public @Nullable URI getUri() {
            return null;
        }

        @Override
        public HttpHeaders getHandshakeHeaders() {
            return new HttpHeaders();
        }

        @Override
        public Map<String, Object> getAttributes() {
            return Map.of();
        }

        @Override
        public @Nullable Principal getPrincipal() {
            return null;
        }

        @Override
        public @Nullable InetSocketAddress getLocalAddress() {
            return null;
        }

        @Override
        public @Nullable InetSocketAddress getRemoteAddress() {
            return null;
        }

        @Override
        public @Nullable String getAcceptedProtocol() {
            return null;
        }

        @Override
        public void setTextMessageSizeLimit(int limit) {
            textLimit = limit;
        }

        @Override
        public int getTextMessageSizeLimit() {
            return textLimit;
        }

        @Override
        public void setBinaryMessageSizeLimit(int limit) {
            binaryLimit = limit;
        }

        @Override
        public int getBinaryMessageSizeLimit() {
            return binaryLimit;
        }

        @Override
        public List<WebSocketExtension> getExtensions() {
            return List.of();
        }

        @Override
        public void sendMessage(WebSocketMessage<?> message) throws IOException {
            if (message instanceof BinaryMessage b) {
                byte[] bytes = new byte[b.getPayloadLength()];
                b.getPayload().get(bytes);
                synchronized (LayerViewer.this) {
                    received(bytes);
                }
                return;
            }
            sent.add(((TextMessage) message).getPayload());
        }

        @Override
        public boolean isOpen() {
            return true;
        }

        @Override
        public void close() {}

        @Override
        public void close(CloseStatus status) {}
    }
}
