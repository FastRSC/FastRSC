import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.InetAddress;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import openrsc.livemap.SameOrigin;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.SpringBootConfiguration;
import org.springframework.boot.autoconfigure.EnableAutoConfiguration;
import org.springframework.boot.web.server.context.WebServerApplicationContext;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.context.annotation.Import;
import org.springframework.web.socket.CloseStatus;
import org.springframework.web.socket.TextMessage;
import org.springframework.web.socket.WebSocketSession;
import org.springframework.web.socket.config.annotation.EnableWebSocket;
import org.springframework.web.socket.config.annotation.WebSocketConfigurer;
import org.springframework.web.socket.config.annotation.WebSocketHandlerRegistry;
import org.springframework.web.socket.handler.TextWebSocketHandler;

/**
 * The live map's WebSocket endpoint as Spring Boot and Tomcat answer on the wire, for rust/live-map/tests/ws_wire.rs:
 * an endpoint at {@code /api/ws} registered as {@code LiveMapWebConfig} registers the map's stream (every origin
 * pattern allowed, {@link SameOrigin} first), whose handler is a probe; each case of the script
 * (rust/live-map/tests/vectors/live_map_ws.script) sent on a connection of its own, and what came back written to the
 * pairs file (rust/live-map/tests/vectors/live_map_ws.pairs), nothing masked.
 *
 * <pre>
 * java -cp "$(cat web/build/e2e/classpath.txt)" rust/live-map/tests/java/LiveMapWireRecorder.java &lt;script&gt; &lt;pairs&gt;
 * </pre>
 *
 * <p>The probe answers a text {@code close} by closing with 1008 and a reason, {@code big} with a text of 20000
 * {@code x}, {@code uni} with 3000 euro signs, and any other with {@code echo:} and the text.
 *
 * <p>The script, a line each: {@code case <name>} opens a connection; {@code send <bytes>} sends bytes; {@code read}
 * reads until the server closes the connection or sends nothing for {@link #QUIET_MS}; {@code shut} ends the sending
 * side. Bytes are text with {@code \r}, {@code \n}, {@code \\} and {@code \xHH} escapes. What a read got is written as
 * {@code < <bytes>}, escaped alike, then {@code = closed} when the server closed the connection.
 */
final class LiveMapWireRecorder {

    static final int QUIET_MS = 400;

    @SpringBootConfiguration
    @EnableAutoConfiguration
    @EnableWebSocket
    @Import(Probe.class)
    static class App implements WebSocketConfigurer {
        @Override
        public void registerWebSocketHandlers(WebSocketHandlerRegistry registry) {
            registry.addHandler(new Probe(), "/api/ws")
                    .setAllowedOriginPatterns("*")
                    .addInterceptors(new SameOrigin());
        }
    }

    static final class Probe extends TextWebSocketHandler {
        @Override
        protected void handleTextMessage(WebSocketSession session, TextMessage message) throws Exception {
            String text = message.getPayload();
            switch (text) {
                case "close" -> session.close(CloseStatus.POLICY_VIOLATION.withReason("too many connections"));
                case "big" -> session.sendMessage(new TextMessage("x".repeat(20000)));
                case "uni" -> session.sendMessage(new TextMessage("\u20ac".repeat(3000)));
                default -> session.sendMessage(new TextMessage("echo:" + text));
            }
        }
    }

    public static void main(String[] args) throws Exception {
        String script = Files.readString(Path.of(args[0]), StandardCharsets.UTF_8);
        ConfigurableApplicationContext ctx = new SpringApplication(App.class)
                .run(
                        "--server.port=0",
                        "--server.address=127.0.0.1",
                        "--spring.main.banner-mode=off",
                        "--logging.level.root=warn");
        int status = 0;
        try {
            int port = ((WebServerApplicationContext) ctx).getWebServer().getPort();
            Files.writeString(Path.of(args[1]), run(script, port), StandardCharsets.UTF_8);
        } catch (Throwable t) {
            t.printStackTrace();
            status = 1;
        } finally {
            ctx.close();
        }
        System.exit(status);
    }

    static String run(String script, int port) throws Exception {
        StringBuilder out = new StringBuilder();
        Socket socket = null;
        for (String line : script.split("\n")) {
            if (line.isEmpty()) {
                continue;
            }
            out.append(line).append('\n');
            if (line.startsWith("case ")) {
                if (socket != null) {
                    socket.close();
                }
                socket = new Socket(InetAddress.getLoopbackAddress(), port);
                socket.setSoTimeout(QUIET_MS);
            } else if (line.startsWith("send ")) {
                socket.getOutputStream().write(unescape(line.substring(5)));
                socket.getOutputStream().flush();
            } else if (line.equals("shut")) {
                socket.shutdownOutput();
            } else if (line.equals("read")) {
                ByteArrayOutputStream got = new ByteArrayOutputStream();
                boolean closed = false;
                InputStream in = socket.getInputStream();
                byte[] buf = new byte[65536];
                while (true) {
                    int n;
                    try {
                        n = in.read(buf);
                    } catch (SocketTimeoutException e) {
                        break;
                    } catch (java.net.SocketException e) {
                        closed = true;
                        break;
                    }
                    if (n < 0) {
                        closed = true;
                        break;
                    }
                    got.write(buf, 0, n);
                }
                if (got.size() > 0) {
                    out.append("< ").append(escape(got.toByteArray())).append('\n');
                }
                if (closed) {
                    out.append("= closed\n");
                }
            } else {
                throw new IllegalArgumentException("script line " + line);
            }
        }
        if (socket != null) {
            socket.close();
        }
        return out.toString();
    }

    static byte[] unescape(String s) {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c != '\\') {
                b.write(c);
                continue;
            }
            char e = s.charAt(++i);
            switch (e) {
                case 'r' -> b.write('\r');
                case 'n' -> b.write('\n');
                case '\\' -> b.write('\\');
                case 'x' -> {
                    b.write(Integer.parseInt(s.substring(i + 1, i + 3), 16));
                    i += 2;
                }
                default -> throw new IllegalArgumentException("escape \\" + e);
            }
        }
        return b.toByteArray();
    }

    static String escape(byte[] bytes) {
        StringBuilder s = new StringBuilder();
        for (byte x : bytes) {
            int c = x & 0xff;
            if (c == '\\') {
                s.append("\\\\");
            } else if (c == '\r') {
                s.append("\\r");
            } else if (c == '\n') {
                s.append("\\n");
            } else if (c >= 0x20 && c < 0x7f) {
                s.append((char) c);
            } else {
                s.append(String.format("\\x%02X", c));
            }
        }
        return s.toString();
    }
}
