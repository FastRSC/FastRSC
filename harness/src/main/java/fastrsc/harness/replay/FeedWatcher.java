package fastrsc.harness.replay;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.atomic.AtomicLong;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * A reader of a replayed server's world feed that watches every player index from 0 to 63
 * ({@code -Drrec.worldFeedWatch=true}), so that the game thread copies the details of every player a recording logs in
 * and the feed thread sends them, in format 7 with the scenery the recordings change, while the replay checks that no
 * byte the players are sent changes. It reads the feed's port from the target's log, the token from the token file the
 * replay gave the feed, and drains the stream on a thread of its own until {@link #close}, counting the frames and the
 * details frames it read.
 */
final class FeedWatcher implements AutoCloseable {

    /** Details frames read by every watcher of this JVM, and frames of any kind. */
    static final AtomicLong DETAILS_FRAMES = new AtomicLong();
    static final AtomicLong FRAMES = new AtomicLong();

    private static final Pattern LISTENING = Pattern.compile("world feed: listening on [^ ]*:(\\d+)");
    private static final int DETAILS = 4;
    private static final int WATCHED = 64;

    private final Thread thread;
    /** The stream's body, which a close from another thread ends; HttpURLConnection's waits on the read instead. */
    private final java.net.http.HttpClient http = java.net.http.HttpClient.newBuilder().version(java.net.http.HttpClient.Version.HTTP_1_1)
            .build();
    private volatile InputStream open;
    private volatile boolean closing;
    /** Counted down once the watch is set, or the stream failed before it. */
    private final java.util.concurrent.CountDownLatch watching = new java.util.concurrent.CountDownLatch(1);

    private FeedWatcher(int port, String token) {
        thread = Thread.ofVirtual().name("rrec feed watcher").start(() -> run(port, token));
    }

    /**
     * A watcher of the feed the target's log names, once its watch is set (at most 10 s), so that the replay's first ticks
     * are watched; null when the log names no feed.
     */
    static FeedWatcher of(String log, Path tokenFile) throws IOException {
        if (log == null) {
            return null;
        }
        Matcher m = LISTENING.matcher(Files.readString(Path.of(log), StandardCharsets.ISO_8859_1));
        if (!m.find()) {
            return null;
        }
        FeedWatcher w = new FeedWatcher(Integer.parseInt(m.group(1)), Files.readString(tokenFile).strip());
        try {
            w.watching.await(10, java.util.concurrent.TimeUnit.SECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        return w;
    }

    private void run(int port, String token) {
        try {
            java.net.http.HttpResponse<InputStream> r = http.send(java.net.http.HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port
                    + "/v1/feed?wire=7")).header("Authorization", "Bearer " + token).GET().build(), java.net.http.HttpResponse.BodyHandlers.ofInputStream());
            open = r.body();
            if (closing || r.statusCode() != 200) {
                r.body().close();
                return;
            }
            String reader = r.headers().firstValue("Feed-Reader").orElse("");
            StringBuilder body = new StringBuilder("{\"reader\":\"").append(reader).append("\",\"players\":[");
            for (int i = 0; i < WATCHED; i++) {
                body.append(i > 0 ? "," : "").append(i);
            }
            HttpURLConnection w = (HttpURLConnection) URI.create("http://127.0.0.1:" + port + "/v1/feed/watch").toURL().openConnection();
            w.setRequestMethod("PUT");
            w.setRequestProperty("Authorization", "Bearer " + token);
            w.setDoOutput(true);
            try (OutputStream out = w.getOutputStream()) {
                out.write(body.append("]}").toString().getBytes(StandardCharsets.UTF_8));
            }
            if (w.getResponseCode() != 204) {
                return;
            }
            watching.countDown();
            try (InputStream in = r.body()) {
                while (!closing) {
                    long len = 0;
                    int shift = 0;
                    int b;
                    do {
                        b = in.read();
                        if (b < 0) {
                            return;
                        }
                        len |= (long) (b & 0x7F) << shift;
                        shift += 7;
                    } while ((b & 0x80) != 0);
                    byte[] f = in.readNBytes((int) len);
                    FRAMES.incrementAndGet();
                    if (f.length > 0 && f[0] == DETAILS) {
                        DETAILS_FRAMES.incrementAndGet();
                    }
                }
            }
        } catch (IOException e) {
            // The server stopped, or the stream ended with the replay.
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } finally {
            watching.countDown();
        }
    }

    @Override
    public void close() {
        closing = true;
        InputStream in = open;
        if (in != null) {
            try {
                in.close();
            } catch (IOException e) {
                // Its read ends either way.
            }
        }
        http.shutdownNow();
        try {
            thread.join(5_000);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }
}
