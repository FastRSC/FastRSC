package fastrsc.web;

import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.WebSocket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicInteger;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A headless Chromium driven over the DevTools protocol, one tab of it: as rsc-map-renderer's {@code
 * live-map-web/e2e/cdp.mjs} drives the map's page. {@code CHROMIUM} names the browser ({@code chromium} by default),
 * {@code CHROMIUM_FLAGS} adds flags to it ({@code --no-sandbox} in a container). Another tab of the same browser is
 * driven by a tab of its own ({@link #tab}, {@link #attach}), which shares the browser's cookies and leaves it running
 * when closed.
 */
final class Chromium implements AutoCloseable {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final Duration WAIT = Duration.ofSeconds(30);

    private final Process process;
    private final HttpClient http;
    private final int port;
    private final String target;
    private final boolean owner;
    private @org.jspecify.annotations.Nullable WebSocket socket;
    private final AtomicInteger ids = new AtomicInteger();
    private final Map<Integer, CompletableFuture<JsonNode>> pending = new ConcurrentHashMap<>();

    private Chromium(Process process, HttpClient http, int port, String target, boolean owner) {
        this.process = process;
        this.http = http;
        this.port = port;
        this.target = target;
        this.owner = owner;
    }

    /** A browser with its profile in {@code profile}, and a tab of it at {@code about:blank}. */
    static Chromium launch(Path profile) throws Exception {
        List<String> command = new ArrayList<>(List.of(
                System.getenv().getOrDefault("CHROMIUM", "chromium"),
                "--headless=new",
                "--remote-debugging-port=0",
                "--user-data-dir=" + profile,
                "--no-first-run",
                "--window-size=1200,800"));
        String flags = System.getenv().getOrDefault("CHROMIUM_FLAGS", "");
        Arrays.stream(flags.split("\\s+")).filter(f -> !f.isBlank()).forEach(command::add);
        command.add("about:blank");
        HttpClient http = HttpClient.newHttpClient();
        Process p = new ProcessBuilder(command)
                .redirectOutput(ProcessBuilder.Redirect.DISCARD)
                .redirectError(ProcessBuilder.Redirect.DISCARD)
                .start();
        try {
            Path portFile = profile.resolve("DevToolsActivePort");
            long end = System.nanoTime() + WAIT.toNanos();
            while (!Files.isRegularFile(portFile) || Files.readAllLines(portFile).isEmpty()) {
                if (!p.isAlive() || System.nanoTime() > end) {
                    throw new IOException("the browser never opened its DevTools port (" + command.getFirst() + ")");
                }
                Thread.sleep(100);
            }
            int port = Integer.parseInt(Files.readAllLines(portFile).getFirst().trim());
            JsonNode tab = newTab(http, port, "about:blank");
            return connect(new Chromium(p, http, port, tab.path("id").asString(), true), tab.path("webSocketDebuggerUrl").asString());
        } catch (Exception e) {
            p.destroyForcibly();
            http.close();
            throw e;
        }
    }

    private static JsonNode newTab(HttpClient http, int port, String url) throws Exception {
        HttpResponse<String> tab = http.send(
                HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port + "/json/new?" + url))
                        .PUT(HttpRequest.BodyPublishers.noBody())
                        .build(),
                HttpResponse.BodyHandlers.ofString());
        return MAPPER.readTree(tab.body());
    }

    private static Chromium connect(Chromium c, String url) throws Exception {
        c.socket = c.http.newWebSocketBuilder()
                .buildAsync(URI.create(url), new WebSocket.Listener() {
                    private final StringBuilder text = new StringBuilder();

                    @Override
                    public CompletionStage<?> onText(WebSocket w, CharSequence data, boolean last) {
                        text.append(data);
                        if (last) {
                            c.answer(MAPPER.readTree(text.toString()));
                            text.setLength(0);
                        }
                        w.request(1);
                        return null;
                    }

                    @Override
                    public CompletionStage<?> onClose(WebSocket w, int code, String reason) {
                        c.fail(new IllegalStateException("the tab closed: " + code + " " + reason));
                        return null;
                    }

                    @Override
                    public void onError(WebSocket w, Throwable error) {
                        c.fail(error);
                    }
                })
                .get(WAIT.toSeconds(), TimeUnit.SECONDS);
        return c;
    }

    /** A new tab of this browser at {@code url}, driven on its own. */
    Chromium tab(String url) throws Exception {
        JsonNode t = newTab(http, port, url);
        return connect(new Chromium(process, http, port, t.path("id").asString(), false), t.path("webSocketDebuggerUrl").asString());
    }

    /** The ids of the browser's page tabs, in no order. */
    List<String> tabs() throws Exception {
        HttpResponse<String> r = http.send(HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port + "/json/list")).build(),
                HttpResponse.BodyHandlers.ofString());
        List<String> out = new ArrayList<>();
        for (JsonNode t : MAPPER.readTree(r.body())) {
            if (t.path("type").asString().equals("page")) {
                out.add(t.path("id").asString());
            }
        }
        return out;
    }

    /** The tab whose id is {@code id}, a page opened, driven on its own. */
    Chromium attach(String id) throws Exception {
        HttpResponse<String> r = http.send(HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port + "/json/list")).build(),
                HttpResponse.BodyHandlers.ofString());
        for (JsonNode t : MAPPER.readTree(r.body())) {
            if (t.path("id").asString().equals(id)) {
                return connect(new Chromium(process, http, port, id, false), t.path("webSocketDebuggerUrl").asString());
            }
        }
        throw new IllegalStateException("no tab " + id);
    }

    /** This tab's id, as {@link #tabs} lists it. */
    String id() {
        return target;
    }

    private void answer(JsonNode message) {
        if (message.has("id")) {
            CompletableFuture<JsonNode> f = pending.remove(message.path("id").asInt());
            if (f != null) {
                f.complete(message);
            }
        }
    }

    private void fail(Throwable error) {
        for (Integer id : List.copyOf(pending.keySet())) {
            CompletableFuture<JsonNode> f = pending.remove(id);
            if (f != null) {
                f.completeExceptionally(error);
            }
        }
    }

    /** The result of the protocol's {@code method}; throws its error. */
    JsonNode send(String method, Map<String, ?> params) throws Exception {
        int id = ids.incrementAndGet();
        CompletableFuture<JsonNode> f = new CompletableFuture<>();
        pending.put(id, f);
        java.util.Objects.requireNonNull(socket).sendText(MAPPER.writeValueAsString(Map.of("id", id, "method", method, "params", params)), true)
                .get(WAIT.toSeconds(), TimeUnit.SECONDS);
        JsonNode m = f.get(WAIT.toSeconds(), TimeUnit.SECONDS);
        if (m.has("error")) {
            throw new IllegalStateException(method + ": " + m.path("error"));
        }
        return m.path("result");
    }

    /** The value of {@code expression} in the page, awaited when it is a promise. */
    JsonNode eval(String expression) throws Exception {
        JsonNode r = send("Runtime.evaluate", Map.of("expression", expression, "awaitPromise", true, "returnByValue", true));
        if (r.has("exceptionDetails")) {
            throw new IllegalStateException(expression + ": " + r.path("exceptionDetails"));
        }
        return r.path("result").path("value");
    }

    /** {@link #eval} as a person's click runs it: the page may open a tab. */
    JsonNode click(String expression) throws Exception {
        JsonNode r = send("Runtime.evaluate", Map.of("expression", expression, "awaitPromise", true, "returnByValue", true,
                "userGesture", true));
        if (r.has("exceptionDetails")) {
            throw new IllegalStateException(expression + ": " + r.path("exceptionDetails"));
        }
        return r.path("result").path("value");
    }

    /** Waits until {@code expression} is true in the page; throws after a while with what it last was. */
    void waitFor(String expression) throws Exception {
        long end = System.nanoTime() + WAIT.toNanos();
        String last = "";
        while (System.nanoTime() < end) {
            try {
                if (eval(expression).asBoolean(false)) {
                    return;
                }
            } catch (IllegalStateException e) {
                last = e.getMessage();
            }
            Thread.sleep(100);
        }
        throw new AssertionError("never true: " + expression + " " + last + "\n" + eval("document.body?.innerText"));
    }

    /** Opens {@code url}, and waits until the page left is gone: a check after it reads the new document. */
    void navigate(String url) throws Exception {
        eval("window.__left = true");
        send("Page.navigate", Map.of("url", url));
        waitFor("window.__left !== true && document.readyState !== 'loading'");
    }

    void viewport(int width, int height, boolean mobile) throws Exception {
        send("Emulation.setDeviceMetricsOverride",
                Map.of("width", width, "height", height, "deviceScaleFactor", 1, "mobile", mobile));
    }

    /** Types {@code text} into the element {@code selector} names, as a keyboard does. */
    void type(String selector, String text) throws Exception {
        eval("document.querySelector(" + MAPPER.writeValueAsString(selector) + ").focus()");
        send("Input.insertText", Map.of("text", text));
    }

    void screenshot(Path file) throws Exception {
        String png = send("Page.captureScreenshot", Map.of("format", "png")).path("data").asString();
        Files.createDirectories(file.getParent());
        Files.write(file, Base64.getDecoder().decode(png));
    }

    /**
     * Ends the browser and every process it started. Its helpers (GPU, network, crashpad) outlive the main process for a
     * moment and write into the profile meanwhile, so the caller's temporary directory can be deleted only after all of
     * them have exited.
     */
    @Override
    public void close() {
        if (socket != null) {
            socket.abort();
        }
        if (!owner) {
            return;
        }
        http.close();
        List<ProcessHandle> all = new ArrayList<>(process.descendants().toList());
        all.add(process.toHandle());
        all.forEach(ProcessHandle::destroy);
        try {
            for (ProcessHandle h : all) {
                try {
                    h.onExit().get(5, TimeUnit.SECONDS);
                } catch (TimeoutException e) {
                    h.destroyForcibly();
                    h.onExit().get(5, TimeUnit.SECONDS);
                }
            }
        } catch (InterruptedException e) {
            all.forEach(ProcessHandle::destroyForcibly);
            Thread.currentThread().interrupt();
        } catch (ExecutionException | TimeoutException e) {
            throw new IllegalStateException("the browser's processes did not exit", e);
        }
    }
}
