package fastrsc.sandbox;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import fastrsc.harness.rrec.RecordCodec;
import fastrsc.testing.TestInputs;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.CleanupMode;
import org.junit.jupiter.api.io.TempDir;

/**
 * The world compiled to WebAssembly plays as the JVM plays it: recordings' inbound logs ({@link RecordedScript}) played on
 * the JVM from the recording's data root and in the module in Node.js from its data bundle agree on every tick: the world's digest, and every
 * byte it wrote to every connection. The recordings ({@code -Dsandbox.recordings}, buildSrc's TestInputs) span combat,
 * magic, skills, shops, banks, quests and many players at once; each is a class of its own, so that one recording is one
 * test JVM's work.
 */
class DeterminismTest {

    /** Plays {@code recording}, under the recordings input's {@code recordings/}, both ways and compares every tick. */
    static void agrees(String recording, Path dir) throws Exception {
        Path played = TestInputs.file("sandbox.recordings", "recordings/" + recording);
        Path roots = TestInputs.dir("sandbox.recordings", "data-roots");
        long t0 = System.nanoTime();
        RecordedScript rs = RecordedScript.of(played, roots,
                Files.createDirectories(dir.resolve("conf")));
        // The recording's own conf and keys: its clients' logins were sealed to that pair. A test bundle, never shipped.
        Path confFile = Files.writeString(dir.resolve("conf").resolve(RecordedScript.CONF), rs.conf());
        Script.Boot boot = Script.boot(rs.script());
        byte[] bundle = WorldBundle.of(rs.dataRoot(), WorldBundle.files(rs.dataRoot(), confFile.toString(), boot.overrides()),
                Map.of(RecordedScript.CONF, rs.conf().getBytes(StandardCharsets.UTF_8),
                        "client.pem", Files.readAllBytes(rs.dataRoot().resolve("client.pem")),
                        "server.pem", Files.readAllBytes(rs.dataRoot().resolve("server.pem"))));
        long t1 = System.nanoTime();
        List<Played.Tick> jvm = Played.ticks(Played.onTheJvm(rs.dataRoot(), confFile.toString(), rs.script(), Files.createDirectories(dir.resolve("jvm")), -1));
        long t2 = System.nanoTime();
        List<Played.Tick> wasm = Played.ticks(Played.inWebAssembly(bundle, rs.script(), Files.createDirectories(dir.resolve("wasm")), -1));
        long t3 = System.nanoTime();
        int asRecorded = 0;
        for (int i = 0; i < jvm.size(); i++) {
            if (!Arrays.equals(RecordCodec.parseServerDigest(jvm.get(i).digest()).hashes(), rs.digests().get(i))) {
                break;
            }
            asRecorded++;
        }
        System.out.printf("%s: %d ticks, %d connections, bundle %d B; script %d ms, JVM %d ms, WebAssembly %d ms (%s);"
                        + " the JVM's digests as recorded through tick %d of %d%n",
                recording, rs.ticks(), jvm.isEmpty() ? 0 : jvm.getLast().closed().length, bundle.length, (t1 - t0) / 1_000_000,
                (t2 - t1) / 1_000_000, (t3 - t2) / 1_000_000, Played.lastTimings, asRecorded, jvm.size());
        assertEquals(rs.ticks(), jvm.size(), "the ticks the JVM played");
        Played.Difference d = Played.firstDifference(jvm, wasm);
        if (d != null) {
            // Played again, both, to the tick that differs, for the world's dump there.
            String a = Played.dump(Played.onTheJvm(rs.dataRoot(), confFile.toString(), rs.script(),
                    Files.createDirectories(dir.resolve("jvm-dump")), d.tick()));
            String b = Played.dump(Played.inWebAssembly(bundle, rs.script(), Files.createDirectories(dir.resolve("wasm-dump")),
                    d.tick()));
            assertNull(recording + ": tick " + d.tick() + ": " + d.what() + lines(a, b), "WebAssembly against the JVM");
        }
    }

    /** The fields in which two dumps differ, up to 40, each after the last name or key before it. */
    static String lines(String jvm, String wasm) {
        if (jvm == null || wasm == null) {
            return "\n(no dump)";
        }
        List<String> a = fields(jvm);
        List<String> b = fields(wasm);
        StringBuilder out = new StringBuilder();
        int shown = 0;
        String where = "";
        for (int i = 0; i < Math.max(a.size(), b.size()) && shown < 40; i++) {
            String x = i < a.size() ? a.get(i) : "";
            String y = i < b.size() ? b.get(i) : "";
            if (x.startsWith("\"username\"") || x.startsWith("\"key\"") || x.endsWith(":[")) {
                where = x;
            }
            if (!x.equals(y)) {
                out.append("\n  at ").append(where).append(": JVM ").append(x).append(", wasm ").append(y);
                shown++;
            }
        }
        return out.toString();
    }

    /** A single-line JSON document cut after each opening bracket and comma. */
    private static List<String> fields(String json) {
        return List.of(json.replaceAll("([\\[{,])", "$1\n").split("\n"));
    }

    /** Melee among several players and NPCs (coleslaw). */
    static class Combat {
        @Test
        void agreesEveryTick(@TempDir(cleanup = CleanupMode.ON_SUCCESS) Path dir) throws Exception {
            agrees("combat.rrec", dir);
        }
    }

    /** Killing NPCs for their drops (preservation). */
    static class Kill {
        @Test
        void agreesEveryTick(@TempDir(cleanup = CleanupMode.ON_SUCCESS) Path dir) throws Exception {
            agrees("kill.rrec", dir);
        }
    }

    /** Buying at a shop and banking, twice over (coleslaw). */
    static class ShopAndBank {
        @Test
        void agreesEveryTick(@TempDir(cleanup = CleanupMode.ON_SUCCESS) Path dir) throws Exception {
            agrees("shop-and-bank.rrec", dir);
        }
    }

    /** Ten players at once through the Fight Arena (uranium). */
    static class TenPlayers {
        @Test
        void agreesEveryTick(@TempDir(cleanup = CleanupMode.ON_SUCCESS) Path dir) throws Exception {
            agrees("ten-players.rrec", dir);
        }
    }

    /** Mining gems, dropping finds and banking (coleslaw). */
    static class MiningAndBank {
        @Test
        void agreesEveryTick(@TempDir(cleanup = CleanupMode.ON_SUCCESS) Path dir) throws Exception {
            agrees("mining-and-bank.rrec", dir);
        }
    }

    /** Spells cast by several players (uranium). */
    static class Magic {
        @Test
        void agreesEveryTick(@TempDir(cleanup = CleanupMode.ON_SUCCESS) Path dir) throws Exception {
            agrees("magic.rrec", dir);
        }
    }

    /** A Legends' Quest stage: a fight and a quest NPC told of it (uranium). */
    static class LegendsQuest {
        @Test
        void agreesEveryTick(@TempDir(cleanup = CleanupMode.ON_SUCCESS) Path dir) throws Exception {
            agrees("legends-quest.rrec", dir);
        }
    }

    /** A quest walked by the explorer (cabbage). */
    static class Quest {
        @Test
        void agreesEveryTick(@TempDir(cleanup = CleanupMode.ON_SUCCESS) Path dir) throws Exception {
            agrees("quest.rrec", dir);
        }
    }
}
