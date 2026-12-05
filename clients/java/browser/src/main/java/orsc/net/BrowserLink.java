package orsc.net;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import openrsc.botlink.Wire;
import org.teavm.jso.JSBody;
import org.teavm.jso.JSFunctor;
import org.teavm.jso.JSObject;
import org.teavm.jso.dom.events.MessageEvent;
import org.teavm.jso.typedarrays.Int8Array;
import org.teavm.jso.websocket.WebSocket;

/**
 * The page's {@link PageLink} in the browser: its WebSocket, its timer, and blocking streams for each socket of the
 * client's, which read by {@code Thread.sleep(5)} as {@link WebSocketConn} does, so the stock {@code Network_Socket}
 * drives it unchanged. Set up by {@code BrowserMain} when the page gives a token; without one the client's sockets are
 * plain game WebSockets.
 */
public final class BrowserLink {

    private static final int TICK_MS = 250;
    private static PageLink link;

    private BrowserLink() {}

    public static boolean active() {
        return link != null;
    }

    /** The link to the world {@code world} at {@code url}, signed in by {@code token}; opened once a socket needs it. */
    public static void start(String url, String token, int world) {
        link = new PageLink(url, token, world, BrowserLink::connect, () -> (long) now());
        every(() -> link.tick(), TICK_MS);
        onPageHide(() -> link.leave());
    }

    /** The page's new token, after a logout. */
    public static void token(String token) {
        if (link != null) {
            link.token(token);
        }
    }

    /** A socket of the link, once the link is up; its failure as a connect's. Blocks (green thread). */
    public static Streams socket() throws IOException {
        PageLink.Socket s = link.socket();
        while (s.connecting()) {
            sleep();
        }
        if (s.refused()) {
            throw new IOException(s.failure());
        }
        return new Streams(s);
    }

    /** One socket's streams. */
    public static final class Streams {
        private final PageLink.Socket s;
        private final byte[] one = new byte[1];

        private Streams(PageLink.Socket s) {
            this.s = s;
        }

        public InputStream in() {
            return new InputStream() {
                @Override
                public int read() {
                    int n = read(one, 0, 1);
                    return n < 0 ? -1 : one[0] & 0xFF;
                }

                @Override
                public int read(byte[] b, int off, int len) {
                    if (len <= 0) {
                        return 0;
                    }
                    while (true) {
                        int n = s.read(b, off, len);
                        if (n != 0) {
                            return n;
                        }
                        sleep();
                    }
                }

                @Override
                public int available() {
                    return s.available();
                }

                @Override
                public void close() {
                    s.close();
                }
            };
        }

        public OutputStream out() {
            return new OutputStream() {
                @Override
                public void write(int b) {
                    s.write(new byte[] {(byte) b}, 0, 1);
                }

                @Override
                public void write(byte[] b, int off, int len) {
                    s.write(b, off, len);
                }

                @Override
                public void close() {
                    s.close();
                }
            };
        }

        public void close() {
            s.close();
        }
    }

    private static PageLink.WebSocket connect(String url) {
        WebSocket ws = WebSocket.create(url, Wire.SUBPROTOCOL);
        ws.setBinaryType("arraybuffer");
        PageLink.WebSocket handle = new PageLink.WebSocket() {
            @Override
            public void send(byte[] b) {
                if (ws.getReadyState() != 1) {
                    return;
                }
                wsSend(ws, Int8Array.copyFromJavaArray(b));
            }

            @Override
            public void close() {
                ws.close();
            }
        };
        ws.onOpen(e -> {
            // A server that does not speak the transport answers the upgrade with no subprotocol, which the browser takes.
            if (!Wire.SUBPROTOCOL.equals(ws.getProtocol())) {
                ws.close();
                link.down(handle);
                return;
            }
            link.up(handle);
        });
        ws.onMessage((MessageEvent e) -> {
            link.received(handle, Int8Array.create(e.getDataAsArray()).copyToJavaArray());
        });
        ws.onClose(e -> link.down(handle));
        ws.onError(e -> link.down(handle));
        return handle;
    }

    @JSFunctor
    private interface Callback extends JSObject {
        void run();
    }

    @JSBody(params = {"f", "ms"}, script = "setInterval(function () { f(); }, ms);")
    private static native void every(Callback f, int ms);

    @JSBody(params = {"f"}, script = "window.addEventListener('pagehide', function () { f(); });")
    private static native void onPageHide(Callback f);

    @JSBody(params = {"ws", "data"}, script = "ws.send(data);")
    private static native void wsSend(WebSocket ws, Int8Array data);

    @JSBody(script = "return Date.now();")
    private static native double now();

    private static void sleep() {
        try {
            Thread.sleep(5);
        } catch (InterruptedException ignored) {
            // a green thread's yield: the WebSocket's events run meanwhile
        }
    }
}
