package fastrsc.sandbox;

import fastrsc.harness.rrec.RecordCodec;
import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.TimeUnit;

/** A script played on the JVM and in the WebAssembly module, and its tick records ({@link Script#play}) compared. */
final class Played {

    /** One tick's record: the world's digest, and per connection what it wrote in the tick and whether it has ended. */
    record Tick(int tick, byte[] digest, long[] wrote, boolean[] closed) {}

    private Played() {}

    /** Where two plays first part: the tick's index and what differs. */
    record Difference(int tick, String what) {}

    static List<Tick> ticks(byte[] records) throws IOException {
        DataInputStream in = new DataInputStream(new ByteArrayInputStream(records));
        List<Tick> out = new ArrayList<>();
        while (in.available() > 0) {
            int tick = in.readInt();
            if (tick == Script.DUMP) {
                in.skipNBytes(in.readInt());
                continue;
            }
            byte[] digest = new byte[in.readInt()];
            in.readFully(digest);
            int conns = in.readInt();
            long[] wrote = new long[conns * 2];
            boolean[] closed = new boolean[conns];
            for (int c = 0; c < conns; c++) {
                wrote[2 * c] = in.readInt();
                wrote[2 * c + 1] = in.readLong();
                closed[c] = in.readBoolean();
            }
            out.add(new Tick(tick, digest, wrote, closed));
        }
        return out;
    }

    /** The dump record's JSON, or null. */
    static String dump(byte[] records) throws IOException {
        DataInputStream in = new DataInputStream(new ByteArrayInputStream(records));
        while (in.available() > 0) {
            int tick = in.readInt();
            if (tick == Script.DUMP) {
                return new String(in.readNBytes(in.readInt()), StandardCharsets.UTF_8);
            }
            in.skipNBytes(in.readInt());
            int conns = in.readInt();
            in.skipNBytes(conns * 13L);
        }
        return null;
    }

    /** The first difference between two plays, tick by tick, or null when they agree on every tick. */
    static Difference firstDifference(List<Tick> jvm, List<Tick> wasm) {
        for (int i = 0; i < Math.min(jvm.size(), wasm.size()); i++) {
            Tick a = jvm.get(i);
            Tick b = wasm.get(i);
            if (!Arrays.equals(a.digest(), b.digest())) {
                long[] ha = RecordCodec.parseServerDigest(a.digest()).hashes();
                long[] hb = RecordCodec.parseServerDigest(b.digest()).hashes();
                List<Integer> categories = new ArrayList<>();
                for (int c = 0; c < Math.min(ha.length, hb.length); c++) {
                    if (ha[c] != hb[c]) {
                        categories.add(c);
                    }
                }
                List<String> names = new ArrayList<>();
                for (int c : categories) {
                    names.add(fastrsc.server.digest.Digest.NAMES[c]);
                }
                return new Difference(i, "the digests differ, " + names);
            }
            if (!Arrays.equals(a.wrote(), b.wrote()) || !Arrays.equals(a.closed(), b.closed())) {
                for (int c = 0; c < Math.max(a.closed().length, b.closed().length); c++) {
                    if (c >= a.closed().length || c >= b.closed().length || a.wrote()[2 * c] != b.wrote()[2 * c]
                            || a.wrote()[2 * c + 1] != b.wrote()[2 * c + 1] || a.closed()[c] != b.closed()[c]) {
                        return new Difference(i, "connection " + c + " differs: "
                                + describe(a, c) + " on the JVM, " + describe(b, c) + " in WebAssembly");
                    }
                }
            }
        }
        int both = Math.min(jvm.size(), wasm.size());
        return jvm.size() == wasm.size() ? null : new Difference(both, "the JVM played " + jvm.size() + " ticks, WebAssembly " + wasm.size());
    }

    private static String describe(Tick t, int c) {
        if (c >= t.closed().length) {
            return "no such connection";
        }
        return t.wrote()[2 * c] + " B (fnv " + Long.toHexString(t.wrote()[2 * c + 1]) + ")" + (t.closed()[c] ? ", ended" : "");
    }

    /**
     * {@code script} played on the JVM, on {@code dataRoot} with {@code conf} in place of the script's, and the world's
     * dump after tick {@code dumpAt} (-1: none).
     */
    static byte[] onTheJvm(Path dataRoot, String conf, byte[] script, Path dir, int dumpAt) throws Exception {
        Script.Boot boot = Script.boot(script);
        try (Sandbox s = Sandbox.boot(dataRoot, conf, boot.overrides(), Files.createDirectories(dir.resolve("logs")))) {
            return Script.play(s, script, dumpAt);
        }
    }

    /** What the last WebAssembly play printed of its timings. */
    static String lastTimings = "";

    /** {@code script} played in the WebAssembly module, in Node.js, and the world's dump after tick {@code dumpAt} (-1: none). */
    static byte[] inWebAssembly(byte[] bundle, byte[] script, Path dir, int dumpAt) throws Exception {
        Path b = Files.write(dir.resolve("world.bundle"), bundle);
        Path s = Files.write(dir.resolve("script"), script);
        Path out = dir.resolve("records");
        Path log = dir.resolve("node.log");
        ProcessBuilder pb = new ProcessBuilder(property("sandbox.node"), property("sandbox.replayJs"), property("sandbox.runtime"),
                property("sandbox.wasm"), b.toString(), s.toString(), out.toString(), Integer.toString(dumpAt))
                .redirectErrorStream(true).redirectOutput(log.toFile());
        pb.environment().put("TZ", "UTC");
        Process p = pb.start();
        try {
            if (!p.waitFor(30, TimeUnit.MINUTES)) {
                throw new IllegalStateException("the WebAssembly play did not end in 30 minutes");
            }
        } finally {
            p.destroyForcibly();
        }
        String printed = Files.readString(log, StandardCharsets.UTF_8);
        if (p.exitValue() != 0) {
            throw new IllegalStateException("node exited " + p.exitValue() + ":\n" + tail(printed));
        }
        String[] lines = printed.strip().split("\n");
        lastTimings = lines[lines.length - 1];
        return Files.readAllBytes(out);
    }

    private static String tail(String s) {
        return s.length() > 8000 ? s.substring(s.length() - 8000) : s;
    }

    static String property(String key) {
        String v = System.getProperty(key);
        if (v == null || v.isBlank()) {
            throw new IllegalStateException("-D" + key + " is not set: run the sandbox's tests through Gradle");
        }
        return v;
    }
}
