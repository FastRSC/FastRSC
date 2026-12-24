import fastrsc.server.embed.Embedded;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.Map;

/**
 * What tests/embedded.rs holds the Rust contract (src/embedded.rs) to, from the Java server's own {@code Embedded}.
 *
 * <p>{@code saved}: each JSON below as {@code Embedded.encodeSaved} encodes it, a line {@code <json> TAB ok <hex>} or
 * {@code <json> TAB err <message>}: {@code java -cp fastrsc-server.jar rust/daemon/tests/vectors/EmbeddedVectors.java
 * saved > rust/daemon/tests/vectors/embedded-saved.txt}.
 *
 * <p>{@code session <data root> <log dir> <conf> [key=value]...}: a world started as {@code Embedded.start} starts it,
 * on the Postgres server {@code -Dfastrsc.store.host} names, and the contract's answers to a script, a line each. The
 * test runs it at its own time.
 */
public final class EmbeddedVectors {
    static final String[] SAVED = {
        "{}",
        "{\"alice\":{\"mask\":0,\"hashes\":[]}}",
        "{\"alice\":{\"mask\":5,\"hashes\":[\"0000000000000001\",\"ffffffffffffffff\"]},\"bob\":{\"mask\":1,\"hashes\":[\"8000000000000000\"]}}",
        "{\"carol\":{\"mask\":127,\"hashes\":[\"0123456789abcdef\",\"fedcba9876543210\",\"0000000000000080\",\"0000000000004000\",\"7fffffffffffffff\",\"1\",\"00\"]}}",
        "{\"" + "n".repeat(200) + "\":{\"mask\":1,\"hashes\":[\"00000000000000ff\"]}}",
        "{\"zo\u00eb\":{\"mask\":2,\"hashes\":[\"FFFFFFFFFFFFFFFF\"]}}",
        "{\"a\ud83d\ude00b\":{\"mask\":0,\"hashes\":[]}}",
        "{\"a\":{\"mask\":0,\"hashes\":[]},\"a\":{\"mask\":0,\"hashes\":[]}}",
        "{\"a\":{\"mask\":\u0663,\"hashes\":[\"1\",\"2\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"+1\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"\uff11\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"0000000000000000000001\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"+ffffffffffffffff\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"-1\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"+\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"g\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"1ffffffffffffffff\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"fffffffffffffffffg\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"fffffffffffffffg\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"+-1\"]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"1 \"]}}",
        "{\"a\":{\"mask\":2147483647,\"hashes\":[]}}",
        "{\"a\":{\"mask\":2147483648,\"hashes\":[]}}",
        "{\"a\":{\"mask\":3,\"hashes\":[\"1\"]}}",
        "{\"a\":{\"mask\":0,\"hashes\":[\"1\"]}}",
        "{\"a\":{\"mask\":,\"hashes\":[]}}",
        "{\"a\":{\"mask\":-1,\"hashes\":[]}}",
        "{\"a\":{\"mask2\":1,\"hashes\":[]}}",
        "{\"a\":{\"mask\":1,\"hash\":[]}}",
        "{\"a\":{\"mask\":0,\"hashes\":[]},}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"1\",]}}",
        "{\"a\":{\"mask\":0,\"hashes\":[]}",
        "{\"a\":{\"mask\":0,\"hashes\":[]}}x",
        "{}{}",
        "{ }",
        "",
        "[]",
        "{\"alice",
        "{\"a\\\"b\":{\"mask\":0,\"hashes\":[]}}",
        "{\"a\":{\"mask\":1,\"hashes\":[\"a\\b\"]}}",
        "{\"\ud83d\ude00\":x}",
        "{\"\ud83d\ude00\":{\"mask\":1,\"hashes\":[]}}",
        "{\"\":{\"mask\":0,\"hashes\":[]}}",
        "{\"a\":{\"mask\":0,\"hashes\":[]}}\u00e9",
    };

    public static void main(String[] args) throws Exception {
        switch (args[0]) {
            case "saved" -> saved();
            case "session" -> session(args);
            default -> throw new IllegalArgumentException(args[0]);
        }
    }

    static void saved() throws Exception {
        Method encode = Embedded.class.getDeclaredMethod("encodeSaved", String.class);
        encode.setAccessible(true);
        StringBuilder out = new StringBuilder();
        for (String json : SAVED) {
            String answer;
            try {
                answer = "ok " + HexFormat.of().formatHex((byte[]) encode.invoke(null, json));
            } catch (InvocationTargetException e) {
                answer = "err " + e.getCause().getMessage();
            }
            out.append(json).append('\t').append(answer).append('\n');
        }
        System.out.write(out.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
        System.out.flush();
    }

    static void session(String[] args) throws Exception {
        Embedded.init(args[1], args[2]);
        Map<String, String> overrides = new HashMap<>();
        for (int i = 4; i < args.length; i++) {
            int eq = args[i].indexOf('=');
            overrides.put(args[i].substring(0, eq), args[i].substring(eq + 1));
        }
        HexFormat hex = HexFormat.of();
        StringBuilder out = new StringBuilder();
        try (Embedded e = Embedded.start(args[3], overrides)) {
            out.append("server_name ").append(e.server().config().game().serverName()).append('\n');
            out.append("port ").append(e.port() > 0).append('\n');
            out.append("websocket_port ").append(e.server().webSocketPort()).append('\n');
            out.append("log_file ").append(Path.of(e.logFile()).getFileName()).append('\n');
            out.append("digest ").append(hex.formatHex(e.digest())).append('\n');
            e.seed(7);
            for (int i = 0; i < 3; i++) {
                out.append("tick ").append(e.tickOnce(60_000)).append('\n');
            }
            out.append("digest ").append(hex.formatHex(e.digest())).append('\n');
            out.append("dump ").append(e.dump()).append('\n');
            out.append("saved ").append(hex.formatHex(e.saved())).append('\n');
            out.append("lab_character ").append(e.server().labCharacter("nobody")).append('\n');
            out.append("lab_edit ").append(e.server().labEdit("nobody", "{}")).append('\n');
            out.append("lab_kill ").append(e.server().labKill("nobody")).append('\n');
            out.append("hosted_token ").append(e.hostedToken("nobody", "a token")).append('\n');
            out.append("relabel_misses ").append(Arrays.toString(e.engineRelabelMisses())).append('\n');
            out.append("engine_facts ").append(Arrays.toString(e.engineFacts(new byte[0], true))).append('\n');
            out.append("lab_respawns ").append(e.server().labRespawns()).append('\n');
            out.append("lab_kill_npc ").append(e.server().labKillNpc(0)).append('\n');
            out.append("lab_respawns ").append(e.server().labRespawns()).append('\n');
            out.append("lab_respawn_npc ").append(e.server().labRespawnNpc(0)).append('\n');
            out.append("lab_spawn_npc ").append(e.server().labSpawnNpc(3, 120, 648, 2, 5)).append('\n');
            out.append("lab_looks ").append(e.server().labLooks()).append('\n');
            e.server().labShow();
            out.append("lab_show\n");
            out.append("tick ").append(e.tickOnce(60_000)).append('\n');
            out.append("digest ").append(hex.formatHex(e.digest())).append('\n');
            out.append("dump ").append(e.dump()).append('\n');
        }
        System.out.write(out.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
        System.out.flush();
        // Ends the JVM whatever threads the world's close leaves.
        System.exit(0);
    }
}
