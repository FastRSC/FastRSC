package fastrsc.backbone.social;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;

/** A {@link WorldProcess} in a child JVM, stepped over its standard input. */
public final class ChildWorld implements Lockstep.World, AutoCloseable {
    private final Process process;
    private final PrintStream in;
    private final BufferedReader out;

    public ChildWorld(String url, int number, String name, String realm, Path errors) throws IOException {
        String java = ProcessHandle.current().info().command().orElseThrow();
        process = new ProcessBuilder(java, "-Xmx64m", "-XX:+UseSerialGC", "-XX:TieredStopAtLevel=1",
                "--enable-native-access=ALL-UNNAMED", "-cp", System.getProperty("java.class.path"),
                WorldProcess.class.getName(), url, Integer.toString(number), name, realm)
                .redirectError(errors.toFile()).start();
        in = new PrintStream(process.getOutputStream(), true, StandardCharsets.UTF_8);
        out = new BufferedReader(new InputStreamReader(process.getInputStream(), StandardCharsets.UTF_8));
        String ready = out.readLine();
        if (ready == null || !ready.startsWith("ready ")) {
            throw new IllegalStateException("the child world did not start: " + ready + "\n" + Files.readString(errors));
        }
    }

    /** Runs {@code command} in the child: the lines it answered with, once it is done. */
    public synchronized List<String> call(String command) {
        in.println(command);
        List<String> lines = new ArrayList<>();
        try {
            for (String line; (line = out.readLine()) != null; ) {
                if (line.equals("ok")) {
                    return lines;
                }
                if (line.startsWith("err ")) {
                    throw new IllegalStateException("child: " + line);
                }
                lines.add(line.substring(2));
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        throw new IllegalStateException("the child world went away during " + command);
    }

    @Override
    public void boundary() {
        call("boundary");
    }

    @Override
    public void tick() {
        call("tick");
    }

    @Override
    public void flush() {
        call("flush");
    }

    @Override
    public void catchUp() {
        call("catchup");
    }

    public long pid() {
        return process.pid();
    }

    public void kill() throws InterruptedException {
        process.destroyForcibly();
        process.waitFor(30, TimeUnit.SECONDS);
    }

    @Override
    public void close() {
        if (process.isAlive()) {
            call("quit");
            try {
                process.waitFor(30, TimeUnit.SECONDS);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }
    }
}
