import fastrsc.server.embed.Embedded;
import fastrsc.server.net.BotWire;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.net.InetAddress;
import java.net.Socket;
import java.net.SocketTimeoutException;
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
 *
 * <p>{@code link <data root> <log dir> <conf> [key=value]...}: the same for a launcher link in memory (bot-transport
 * §6.5): an account made by a socket's login and logged out, a launcher session kept for its user, then a hosted-family
 * channel of the account on a link in memory, every byte the link's server wrote a line. A deliberate deviation
 * (design §2, D-hosted-family).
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
            case "link" -> link(args);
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

    static Map<String, String> overrides(String[] args) {
        Map<String, String> overrides = new HashMap<>();
        for (int i = 4; i < args.length; i++) {
            int eq = args[i].indexOf('=');
            overrides.put(args[i].substring(0, eq), args[i].substring(eq + 1));
        }
        return overrides;
    }

    static void session(String[] args) throws Exception {
        Embedded.init(args[1], args[2]);
        Map<String, String> overrides = overrides(args);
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

    /** Long enough that the login's first frame is placed as a custom client's: 38 bytes or more after its opcode. */
    static final String PASSWORD = "passwordpassword1234";
    /** The launcher session the link signs in with: 20 letters, as every session token is. */
    static final String SESSION = "Launcheralicealicexx";
    static final int HOSTED_FAMILY = 20001;
    static final int LOGOUT_TICKS = 30;
    static final int COMMAND = 1;
    static final int HEARTBEAT = 1;
    static final int LOGOUT = 3;

    /** What the server sent on {@code s} since the last read, once nothing more comes for a while, as hex, and " end" once it has closed. */
    static String sent(Socket s) throws Exception {
        s.setSoTimeout(300);
        InputStream in = s.getInputStream();
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[4096];
        try {
            for (int n; (n = in.read(buf)) != 0;) {
                if (n < 0) {
                    return HexFormat.of().formatHex(out.toByteArray()) + " end";
                }
                out.write(buf, 0, n);
            }
        } catch (SocketTimeoutException quiet) {
            // Nothing more for now.
        }
        return HexFormat.of().formatHex(out.toByteArray());
    }

    /** One control frame of {@code type}. */
    static byte[] control(int type, BotWire.Out body) {
        BotWire.Out o = new BotWire.Out(64).frame(BotWire.control(type), body);
        return Arrays.copyOf(o.array(), o.size());
    }

    /** A hosted-family COMMAND of {@code kind} on {@code channel}. */
    static byte[] command(int channel, int kind) {
        byte[] m = {0, 0, 0, 2, COMMAND, (byte) kind};
        BotWire.Out o = new BotWire.Out(32).data(channel, m, 0, m.length);
        return Arrays.copyOf(o.array(), o.size());
    }

    /** What the link's server wrote since the last read, as hex; null once it has ended. */
    static String read(Embedded e, int link) {
        byte[] b = e.linkRead(link);
        return b == null ? "null" : HexFormat.of().formatHex(b);
    }

    static void link(String[] args) throws Exception {
        Embedded.init(args[1], args[2]);
        StringBuilder out = new StringBuilder();
        try (Embedded e = Embedded.start(args[3], overrides(args))) {
            try (Socket s = new Socket(InetAddress.getLoopbackAddress(), e.port())) {
                int port = s.getLocalPort();
                out.append("accepted ").append(e.awaitAccepted(port, 10_000)).append('\n');
                out.append("tick ").append(e.tickOnce(60_000)).append('\n');
                // The custom client's login in its plain mode, the account made by it.
                ByteArrayOutputStream login = new ByteArrayOutputStream();
                login.write(new byte[] {0, 0, 0, 0, 0, 0, 0x27, 0x1A});
                login.writeBytes("alice\n".getBytes(java.nio.charset.StandardCharsets.ISO_8859_1));
                login.write(0);
                login.writeBytes((PASSWORD + "\n").getBytes(java.nio.charset.StandardCharsets.ISO_8859_1));
                login.writeBytes(new byte[8]);
                byte[] frame = login.toByteArray();
                frame[0] = (byte) ((frame.length - 2) >> 8);
                frame[1] = (byte) (frame.length - 2);
                s.getOutputStream().write(frame);
                long written = frame.length;
                e.wroteOn(port, written);
                for (int i = 0; i < 3; i++) {
                    e.tickOnce(60_000);
                }
                out.append("login ").append(sent(s)).append('\n');
                s.getOutputStream().write(new byte[] {0, 1, 102});
                written += 3;
                e.wroteOn(port, written);
                // As many ticks whenever the close is seen, for the same ticks on both servers.
                for (int i = 0; i < LOGOUT_TICKS; i++) {
                    e.tickOnce(60_000);
                }
                out.append("socket_closed ").append(sent(s).endsWith(" end")).append('\n');
                e.closedOn(port);
            }
            // The logout's save lets the session go once the store has written it.
            Thread.sleep(2_000);
            out.append("tick ").append(e.tickOnce(60_000)).append('\n');
            out.append("link_token ").append(e.linkToken("alice", SESSION)).append('\n');
            out.append("link_token ").append(e.linkToken("nobody", "Launchernobodynobody")).append('\n');
            int link = e.linkOpen();
            out.append("link_open ").append(link).append('\n');
            BotWire.Out hello = new BotWire.Out(64).raw(BotWire.PREAMBLE, 0, 5);
            hello.frame(BotWire.control(BotWire.HELLO), new BotWire.Out(48).str("vectors/1").str(SESSION).uv(0));
            e.linkWrite(link, Arrays.copyOf(hello.array(), hello.size()));
            out.append("welcome ").append(read(e, link)).append('\n');
            e.linkWrite(link, control(BotWire.OPEN, new BotWire.Out(64).uv(0).uv(1).uv(HOSTED_FAMILY).str("alice").i64(0)
                    .bytes(new byte[] {(byte) 0xFF, (byte) 0xFF})));
            out.append("open ").append(read(e, link)).append('\n');
            for (int i = 0; i < 6; i++) {
                out.append("tick ").append(e.tickOnce(60_000)).append(' ').append(read(e, link)).append('\n');
            }
            e.linkWrite(link, command(0, HEARTBEAT));
            out.append("heartbeat ").append(read(e, link)).append('\n');
            e.linkWrite(link, control(BotWire.PING, new BotWire.Out(8).uv(77)));
            out.append("ping ").append(read(e, link)).append('\n');
            for (int i = 0; i < 2; i++) {
                out.append("tick ").append(e.tickOnce(60_000)).append(' ').append(read(e, link)).append('\n');
            }
            e.linkWrite(link, command(0, LOGOUT));
            out.append("logout ").append(read(e, link)).append('\n');
            for (int i = 0; i < 6; i++) {
                out.append("tick ").append(e.tickOnce(60_000)).append(' ').append(read(e, link)).append('\n');
            }
            e.linkClose(link);
            out.append("closed ").append(read(e, link)).append('\n');
            out.append("tick ").append(e.tickOnce(60_000)).append('\n');
            out.append("digest ").append(HexFormat.of().formatHex(e.digest())).append('\n');
        }
        System.out.write(out.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
        System.out.flush();
        System.exit(0);
    }
}
