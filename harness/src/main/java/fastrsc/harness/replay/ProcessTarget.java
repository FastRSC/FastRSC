package fastrsc.harness.replay;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

/**
 * A server under replay that runs as a process of its own, asked over its standard streams ({@link ControlProtocol}).
 * One process hosts one server at a time, as one loader does: {@link #start}, then {@link #stop}, then another may
 * start. The process's standard error goes to a file, line by line as it comes.
 *
 * <p>A process that exits, hangs past a call's time or answers with bytes that are no answer is killed, and that
 * call and every later one throw {@link Gone}; {@link #stop} and {@link #close} of such a target do nothing more.
 */
public final class ProcessTarget implements Target {

    /**
     * How long the process may take, in milliseconds.
     *
     * @param handshakeMs to answer the handshake, from its start
     * @param callMs to answer a request that names no timeout and boots nothing
     * @param bootMs to answer {@code init} or {@code start}
     * @param graceMs to answer a request that names a timeout, past that timeout
     */
    public record Timeouts(long handshakeMs, long callMs, long bootMs, long graceMs) {

        public static Timeouts defaults() {
            return new Timeouts(60_000, 120_000, 600_000, 30_000);
        }
    }

    /** The process is gone, or was killed for what it did: what a replay fails with. */
    public static final class Gone extends RuntimeException {
        private static final long serialVersionUID = 1L;

        Gone(String message) {
            super(message);
        }
    }

    /** A call the process answered {@link ControlProtocol#FAILED}: its line is the whole of the failure's text. */
    public static final class RemoteFailure extends RuntimeException {
        private static final long serialVersionUID = 1L;

        RemoteFailure(String line) {
            super(line);
        }

        @Override
        public String toString() {
            return getMessage();
        }
    }

    /** What {@link ControlProtocol#DESCRIBE} answers. */
    public record Description(String identity, boolean needsPostgres) {}

    private final String label;
    private final Process process;
    private final OutputStream requests;
    private final Path stderrLog;
    private final Timeouts timeouts;
    /** Each answer's bytes as the reader thread took it off the process's output, then {@link #END} or a failure. */
    private final LinkedBlockingQueue<Object> answers = new LinkedBlockingQueue<>();
    private static final Object END = new Object();
    private final Thread reader;
    private final Thread stderr;
    private volatile String lastStderr = "";
    private String gone;
    private int capabilities;
    private boolean initialised;
    private boolean started;
    private boolean closed;

    private ProcessTarget(String label, Process process, Path stderrLog, Timeouts timeouts) {
        this.label = label;
        this.process = process;
        this.requests = process.getOutputStream();
        this.stderrLog = stderrLog;
        this.timeouts = timeouts;
        this.reader = Thread.ofPlatform().daemon().name("answers of " + label).unstarted(this::readAnswers);
        this.stderr = Thread.ofPlatform().daemon().name("stderr of " + label).unstarted(this::copyStderr);
    }

    /**
     * Starts {@code command} and shakes hands with it.
     *
     * @param stderrLog the file the process's standard error is written to
     * @throws Gone when the process does not start, or does not answer the handshake as this version's
     */
    public static ProcessTarget launch(List<String> command, Path stderrLog, Timeouts timeouts) {
        String label = Path.of(command.getFirst()).getFileName().toString();
        Process p;
        try {
            Files.createDirectories(stderrLog.toAbsolutePath().getParent());
            p = new ProcessBuilder(command).start();
        } catch (IOException e) {
            throw new Gone("the target process " + command.getFirst() + " did not start: " + e);
        }
        ProcessTarget t = new ProcessTarget(label, p, stderrLog, timeouts);
        t.stderr.start();
        t.handshake();
        t.reader.start();
        return t;
    }

    private void handshake() {
        byte[] theirs = new byte[4];
        Thread read = Thread.ofPlatform().daemon().name("handshake of " + label).start(() -> {
            try {
                InputStream in = process.getInputStream();
                int n = 0;
                while (n < 4) {
                    int r = in.read(theirs, n, 4 - n);
                    if (r < 0) {
                        break;
                    }
                    n += r;
                }
                answers.add(n);
            } catch (IOException e) {
                answers.add(-1);
            }
        });
        try {
            requests.write(ControlProtocol.greeting(ControlProtocol.VERSION));
            requests.flush();
        } catch (IOException e) {
            // the read below says what became of the process
        }
        Object got;
        try {
            got = answers.poll(timeouts.handshakeMs(), TimeUnit.MILLISECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw kill("the harness was interrupted during the handshake");
        }
        if (got == null) {
            throw kill("did not answer the handshake in " + timeouts.handshakeMs() + " ms");
        }
        int n = (Integer) got;
        byte[] ours = ControlProtocol.greeting(ControlProtocol.VERSION);
        if (n < 4) {
            awaitExit(10);
            throw kill("ended its output " + (n <= 0 ? "before" : "inside") + " the handshake");
        }
        if (!Arrays.equals(theirs, 0, 3, ours, 0, 3)) {
            throw kill("answered the handshake with " + HexFormat.of().formatHex(theirs) + ", not " + HexFormat.of().formatHex(ours)
                    + ": it does not speak the control protocol on its standard output");
        }
        if (theirs[3] != ours[3]) {
            throw kill("speaks version " + (theirs[3] & 0xFF) + " of the control protocol, the harness version "
                    + ControlProtocol.VERSION);
        }
        try {
            read.join();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    private void readAnswers() {
        try {
            InputStream in = process.getInputStream();
            while (true) {
                byte[] frame = ControlProtocol.readFrame(in);
                if (frame == null) {
                    answers.add(END);
                    return;
                }
                answers.add(frame);
            }
        } catch (IOException | ControlProtocol.Malformed e) {
            answers.add(e);
        }
    }

    private void copyStderr() {
        try (BufferedReader in = new BufferedReader(new InputStreamReader(process.getErrorStream(), StandardCharsets.UTF_8));
                Writer out = Files.newBufferedWriter(stderrLog, StandardCharsets.UTF_8)) {
            for (String line = in.readLine(); line != null; line = in.readLine()) {
                out.write(line);
                out.write('\n');
                out.flush();
                if (!line.isBlank()) {
                    lastStderr = line.strip();
                }
            }
        } catch (IOException e) {
            lastStderr = "(its standard error was not read: " + e + ")";
        }
    }

    /** Gives a process whose output ended the time to exit, so that its status is there to report. */
    private void awaitExit(int seconds) {
        try {
            process.waitFor(seconds, TimeUnit.SECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    /**
     * Kills the process and marks the target gone: "the target process {@code label} {@code what}", with its exit
     * status, the last line of its standard error and where the rest is.
     */
    private Gone kill(String what) {
        boolean exited = !process.isAlive();
        process.destroyForcibly();
        try {
            process.waitFor(10, TimeUnit.SECONDS);
            stderr.join(2_000);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        StringBuilder s = new StringBuilder("the target process ").append(label).append(' ').append(what);
        if (exited) {
            s.append(" (exit status ").append(process.exitValue()).append(')');
        } else {
            s.append(": killed");
        }
        String last = lastStderr;
        if (!last.isEmpty()) {
            s.append("; its standard error ends: ").append(last.length() <= 300 ? last : last.substring(0, 300) + " …");
        }
        s.append("; standard error in ").append(stderrLog);
        if (gone == null) {
            gone = s.toString();
        }
        return new Gone(s.toString());
    }

    /** Sends one request and returns its {@link ControlProtocol#OK} answer's result. */
    private synchronized ControlProtocol.In call(int opcode, ControlProtocol.Out request, long timeoutMs) {
        String name = ControlProtocol.name(opcode);
        if (gone != null) {
            throw new Gone(name + ": " + gone);
        }
        try {
            request.frame(requests);
        } catch (IOException e) {
            // the answer queue says what became of the process
        }
        Object got;
        try {
            got = answers.poll(timeoutMs, TimeUnit.MILLISECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw kill("was left by an interrupted harness during " + name);
        }
        if (got == null) {
            throw kill("did not answer " + name + " in " + timeoutMs + " ms");
        }
        if (got == END) {
            awaitExit(10);
            throw kill("ended its output during " + name);
        }
        if (got instanceof Exception e) {
            awaitExit(2);
            throw kill("gave no answer to " + name + " (" + e.getMessage() + ")");
        }
        ControlProtocol.In in = new ControlProtocol.In((byte[]) got);
        try {
            int status = in.u8();
            switch (status) {
                case ControlProtocol.OK -> {
                    return in;
                }
                case ControlProtocol.FAILED -> {
                    String line = in.string();
                    in.end();
                    throw new RemoteFailure(line);
                }
                case ControlProtocol.REFUSED -> {
                    String reason = in.string();
                    in.end();
                    if (opcode != ControlProtocol.INIT && opcode != ControlProtocol.START) {
                        throw kill("refused " + name + ", which only init and start may be (" + reason + ")");
                    }
                    throw new Refusal(reason);
                }
                default -> throw kill("answered " + name + " with status " + status);
            }
        } catch (ControlProtocol.Malformed e) {
            throw kill("answered " + name + " with bytes that do not parse (" + e.getMessage() + ")");
        }
    }

    private ControlProtocol.Out request(int opcode) {
        return new ControlProtocol.Out().u8(opcode);
    }

    /** The answer's result read by {@code read}, with nothing left over. */
    private <T> T result(int opcode, ControlProtocol.In in, java.util.function.Function<ControlProtocol.In, T> read) {
        try {
            T out = read.apply(in);
            in.end();
            return out;
        } catch (ControlProtocol.Malformed e) {
            throw kill("answered " + ControlProtocol.name(opcode) + " with bytes that do not parse (" + e.getMessage() + ")");
        }
    }

    private void plain(int opcode, ControlProtocol.Out request, long timeoutMs) {
        result(opcode, call(opcode, request, timeoutMs), in -> null);
    }

    private void needRunning(int opcode) {
        if (!started) {
            throw new IllegalStateException(ControlProtocol.name(opcode) + ": no server runs in the target process");
        }
    }

    /** What the process is: asked before {@link #init}, or after. */
    public Description describe() {
        return result(ControlProtocol.DESCRIBE, call(ControlProtocol.DESCRIBE, request(ControlProtocol.DESCRIBE), timeouts.callMs()),
                in -> new Description(HexFormat.of().formatHex(in.bytes()), (in.i32() & ControlProtocol.NEEDS_POSTGRES) != 0));
    }

    /**
     * Gives the process what holds for every server it starts ({@link ControlProtocol#INIT}), once.
     *
     * @throws Refusal when the process cannot take it on
     */
    public void init(Map<String, String> environment) {
        if (initialised) {
            throw new IllegalStateException("the target process is initialised already");
        }
        capabilities = result(ControlProtocol.INIT,
                call(ControlProtocol.INIT, request(ControlProtocol.INIT).map(environment), timeouts.bootMs()), ControlProtocol.In::i32);
        initialised = true;
    }

    /** The file the process's standard error goes to. */
    public Path stderrLog() {
        return stderrLog;
    }

    @Override
    public boolean attached() {
        return false;
    }

    @Override
    public void start(String baseConf, Map<String, String> overrides) {
        if (started) {
            throw new IllegalStateException("a server is running in the target process; stop() it first");
        }
        plain(ControlProtocol.START, request(ControlProtocol.START).string(baseConf).map(overrides), timeouts.bootMs());
        started = true;
    }

    @Override
    public int port() {
        needRunning(ControlProtocol.PORT);
        return result(ControlProtocol.PORT, call(ControlProtocol.PORT, request(ControlProtocol.PORT), timeouts.callMs()),
                ControlProtocol.In::i32);
    }

    @Override
    public void hostExclusive(boolean on) {
        needRunning(ControlProtocol.HOST_EXCLUSIVE);
        plain(ControlProtocol.HOST_EXCLUSIVE, request(ControlProtocol.HOST_EXCLUSIVE).bool(on), timeouts.callMs());
    }

    @Override
    public boolean tickOnce(long timeoutMs) {
        needRunning(ControlProtocol.TICK_ONCE);
        return result(ControlProtocol.TICK_ONCE,
                call(ControlProtocol.TICK_ONCE, request(ControlProtocol.TICK_ONCE).i64(timeoutMs), past(timeoutMs)),
                ControlProtocol.In::bool);
    }

    private long past(long timeoutMs) {
        return Math.max(0, timeoutMs) + timeouts.graceMs();
    }

    @Override
    public int awaitAccepted(int clientPort, long timeoutMs) {
        needRunning(ControlProtocol.AWAIT_ACCEPTED);
        return result(ControlProtocol.AWAIT_ACCEPTED, call(ControlProtocol.AWAIT_ACCEPTED,
                request(ControlProtocol.AWAIT_ACCEPTED).i32(clientPort).i64(timeoutMs), past(timeoutMs)), ControlProtocol.In::i32);
    }

    @Override
    public void awaitAcceptsQueued(long timeoutMs) {
        needRunning(ControlProtocol.AWAIT_ACCEPTS_QUEUED);
        plain(ControlProtocol.AWAIT_ACCEPTS_QUEUED, request(ControlProtocol.AWAIT_ACCEPTS_QUEUED).i64(timeoutMs), past(timeoutMs));
    }

    @Override
    public void wroteOn(int clientPort, long totalBytes) {
        needRunning(ControlProtocol.WROTE_ON);
        plain(ControlProtocol.WROTE_ON, request(ControlProtocol.WROTE_ON).i32(clientPort).i64(totalBytes), timeouts.callMs());
    }

    @Override
    public void closedOn(int clientPort) {
        needRunning(ControlProtocol.CLOSED_ON);
        plain(ControlProtocol.CLOSED_ON, request(ControlProtocol.CLOSED_ON).i32(clientPort), timeouts.callMs());
    }

    @Override
    public void initDigest() {
        needRunning(ControlProtocol.INIT_DIGEST);
        plain(ControlProtocol.INIT_DIGEST, request(ControlProtocol.INIT_DIGEST), timeouts.callMs());
    }

    @Override
    public byte[] digest() {
        needRunning(ControlProtocol.DIGEST);
        return result(ControlProtocol.DIGEST, call(ControlProtocol.DIGEST, request(ControlProtocol.DIGEST), timeouts.callMs()),
                ControlProtocol.In::bytes);
    }

    @Override
    public String dump() {
        needRunning(ControlProtocol.DUMP);
        return result(ControlProtocol.DUMP, call(ControlProtocol.DUMP, request(ControlProtocol.DUMP), timeouts.callMs()),
                ControlProtocol.In::string);
    }

    @Override
    public void seed(long seed) {
        needRunning(ControlProtocol.SEED);
        plain(ControlProtocol.SEED, request(ControlProtocol.SEED).i64(seed), timeouts.callMs());
    }

    @Override
    public boolean hasSaved() {
        return (capabilities & ControlProtocol.HAS_SAVED) != 0;
    }

    @Override
    public byte[] saved() {
        needRunning(ControlProtocol.SAVED);
        return result(ControlProtocol.SAVED, call(ControlProtocol.SAVED, request(ControlProtocol.SAVED), timeouts.callMs()),
                ControlProtocol.In::bytes);
    }

    /** Null before a start and after the process is gone, as a target in this JVM has no log file without a server. */
    @Override
    public String logFile() {
        if (!started || gone != null || (capabilities & ControlProtocol.HAS_LOG_FILE) == 0) {
            return null;
        }
        return result(ControlProtocol.LOG_FILE, call(ControlProtocol.LOG_FILE, request(ControlProtocol.LOG_FILE), timeouts.callMs()),
                ControlProtocol.In::string);
    }

    @Override
    public long[] fences(int clientPort) {
        needRunning(ControlProtocol.FENCES);
        if ((capabilities & ControlProtocol.HAS_FENCES) == 0) {
            throw new IllegalStateException("the target has no fences/1");
        }
        return result(ControlProtocol.FENCES, call(ControlProtocol.FENCES, request(ControlProtocol.FENCES).i32(clientPort), timeouts.callMs()),
                in -> new long[] {in.i64(), in.i64(), in.i64()});
    }

    @Override
    public int linkOpen() {
        needRunning(ControlProtocol.LINK_OPEN);
        return result(ControlProtocol.LINK_OPEN, call(ControlProtocol.LINK_OPEN, request(ControlProtocol.LINK_OPEN), timeouts.callMs()),
                ControlProtocol.In::i32);
    }

    @Override
    public void linkWrite(int ordinal, byte[] bytes) {
        needRunning(ControlProtocol.LINK_WRITE);
        plain(ControlProtocol.LINK_WRITE, request(ControlProtocol.LINK_WRITE).i32(ordinal).bytes(bytes), timeouts.callMs());
    }

    @Override
    public byte[] linkRead(int ordinal) {
        needRunning(ControlProtocol.LINK_READ);
        return result(ControlProtocol.LINK_READ,
                call(ControlProtocol.LINK_READ, request(ControlProtocol.LINK_READ).i32(ordinal), timeouts.callMs()), in -> {
                    boolean ended = in.bool();
                    byte[] read = in.bytes();
                    return ended ? null : read;
                });
    }

    @Override
    public void linkClose(int ordinal) {
        needRunning(ControlProtocol.LINK_CLOSE);
        plain(ControlProtocol.LINK_CLOSE, request(ControlProtocol.LINK_CLOSE).i32(ordinal), timeouts.callMs());
    }

    @Override
    public long[] linkFences(int ordinal) {
        needRunning(ControlProtocol.LINK_FENCES);
        if ((capabilities & ControlProtocol.HAS_FENCES) == 0) {
            throw new IllegalStateException("the target has no linkFences/1");
        }
        return result(ControlProtocol.LINK_FENCES,
                call(ControlProtocol.LINK_FENCES, request(ControlProtocol.LINK_FENCES).i32(ordinal), timeouts.callMs()),
                in -> new long[] {in.i64(), in.i64(), in.i64()});
    }

    @Override
    public boolean linkToken(String username, String token) {
        needRunning(ControlProtocol.LINK_TOKEN);
        return result(ControlProtocol.LINK_TOKEN,
                call(ControlProtocol.LINK_TOKEN, request(ControlProtocol.LINK_TOKEN).string(username).string(token), timeouts.callMs()),
                ControlProtocol.In::bool);
    }

    @Override
    public void stop() {
        if (!started || gone != null) {
            started = false;
            return;
        }
        started = false;
        plain(ControlProtocol.STOP, request(ControlProtocol.STOP), timeouts.callMs());
    }

    /** Asks the process to stop its server and exit, and kills it when it has not within {@link Timeouts#callMs}. */
    @Override
    public void close() {
        if (closed) {
            return;
        }
        closed = true;
        started = false;
        try {
            if (gone == null) {
                plain(ControlProtocol.CLOSE, request(ControlProtocol.CLOSE), timeouts.callMs());
                requests.close();
                if (!process.waitFor(timeouts.callMs(), TimeUnit.MILLISECONDS)) {
                    throw kill("did not exit after close in " + timeouts.callMs() + " ms");
                }
            }
        } catch (IOException e) {
            // its input is closed either way
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } finally {
            process.destroyForcibly();
        }
    }

    @Override
    public List<TargetServer.Leftover> leftovers() {
        return List.of();
    }
}
