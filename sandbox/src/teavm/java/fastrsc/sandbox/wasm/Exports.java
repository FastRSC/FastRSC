package fastrsc.sandbox.wasm;

import fastrsc.sandbox.Bundle;
import fastrsc.sandbox.Sandbox;
import fastrsc.sandbox.Script;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import org.teavm.jso.JSExport;
import org.teavm.jso.core.JSPromise;
import org.teavm.jso.core.JSString;
import org.teavm.jso.core.JSUndefined;
import org.teavm.jso.typedarrays.Int8Array;

/**
 * The world's WebAssembly module, as its host calls it: {@code boot} a data bundle, then {@code connect}, {@code send},
 * {@code close}, {@code tick} and {@code drain} as the clients of one world, the protocol the game's own. A call that
 * waits on the world ({@code boot}, {@code seed}, {@code tick}, {@code replay}) answers a promise; the others answer at
 * once. One world a module.
 */
public final class Exports {

    private static final Path DATA = Path.of("/data");
    private static final Path LOGS = Path.of("/logs");

    private static Sandbox sandbox;

    private Exports() {}

    public static void main(String[] args) {}

    /** What failed, on the console: a promise's rejection carries no Java message out of the module. */
    private static void told(Throwable t) {
        System.out.println("failed: " + t);
        for (Throwable c = t.getCause(); c != null; c = c.getCause()) {
            System.out.println("caused by: " + c);
        }
        t.printStackTrace(System.out);
    }

    private static Sandbox world() {
        if (sandbox == null) {
            throw new IllegalStateException("no world: boot one first");
        }
        return sandbox;
    }

    /** Overrides one a line, {@code key=value}. */
    private static Map<String, String> overrides(String lines) {
        Map<String, String> out = new HashMap<>();
        for (String line : lines.split("\n")) {
            int eq = line.indexOf('=');
            if (eq > 0) {
                out.put(line.substring(0, eq).trim(), line.substring(eq + 1).trim());
            }
        }
        return out;
    }

    private static void unpack(Int8Array bundle) throws java.io.IOException {
        if (sandbox != null) {
            throw new IllegalStateException("a world is booted already");
        }
        Bundle.unpack(bundle.copyToJavaArray(), DATA);
        Files.createDirectories(LOGS);
    }

    /** Unpacks {@code bundle} and boots its {@code conf} with {@code overrides}, one {@code key=value} a line. */
    @JSExport
    public static JSPromise<JSUndefined> boot(Int8Array bundle, String conf, String overrides) {
        return JSPromise.runAsync(() -> {
            try {
                unpack(bundle);
                sandbox = Sandbox.boot(DATA, conf, overrides(overrides), LOGS);
            } catch (java.io.IOException e) {
                throw new java.io.UncheckedIOException(e);
            }
        });
    }

    /** Holds a character for its next login ({@link fastrsc.sandbox.Character#parse}'s text). */
    @JSExport
    public static void character(String text) {
        world().character(fastrsc.sandbox.Character.parse(text));
    }

    /** What a custom client logs in with after its credentials: the world's limits. */
    @JSExport
    public static Int8Array loginLimits() {
        return Int8Array.copyFromJavaArray(world().loginLimits());
    }

    /** The flags the world's custom client draws and sends by, as JSON. */
    @JSExport
    public static String clientFlags() {
        return world().clientFlags();
    }

    /** What a bot reads of the world's rules, as JSON ({@link fastrsc.sandbox.Sandbox#serverTraits}). */
    @JSExport
    public static String serverTraits() {
        return world().serverTraits();
    }

    /** A new client's connection: its number. */
    @JSExport
    public static int connect() {
        return world().connect();
    }

    /** A client's bytes on its connection. */
    @JSExport
    public static void send(int conn, Int8Array bytes) {
        world().send(conn, bytes.copyToJavaArray());
    }

    /** The client closes its end. */
    @JSExport
    public static void close(int conn) {
        world().close(conn);
    }

    /** Whether the connection has ended. */
    @JSExport
    public static boolean closed(int conn) {
        return world().closed(conn);
    }

    /** One tick. */
    @JSExport
    public static JSPromise<JSUndefined> tick() {
        return JSPromise.runAsync(() -> {
            try {
                world().tick();
            } catch (InterruptedException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** Keys the world's random streams from a seed, given as its decimal text. */
    @JSExport
    public static JSPromise<JSUndefined> seed(String seed) {
        return JSPromise.runAsync(() -> {
            try {
                world().seed(Long.parseLong(seed));
            } catch (java.util.concurrent.TimeoutException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** What the world wrote to the connection since the last drain. */
    @JSExport
    public static Int8Array drain(int conn) {
        return Int8Array.copyFromJavaArray(world().drain(conn));
    }

    /** The character {@code username} plays, as the lab's panel reads it: JSON, or the empty text for none in the world. */
    @JSExport
    public static JSPromise<JSString> labCharacter(String username) {
        return JSPromise.callAsync(() -> {
            try {
                String s = world().labCharacter(username);
                return JSString.valueOf(s == null ? "" : s);
            } catch (java.util.concurrent.TimeoutException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** {@code edit}, a staff edit's JSON object, made to the character {@code username} plays: {@code {"line"}} or {@code {"refused"}}. */
    @JSExport
    public static JSPromise<JSString> labEdit(String username, String edit) {
        return JSPromise.callAsync(() -> {
            try {
                return JSString.valueOf(world().labEdit(username, edit));
            } catch (java.util.concurrent.TimeoutException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** What the lab's calls made at this tick boundary written to every player's client now, no tick run. */
    @JSExport
    public static JSPromise<JSUndefined> labShow() {
        return JSPromise.runAsync(() -> {
            try {
                world().labShow();
            } catch (java.util.concurrent.TimeoutException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** The character {@code username} plays killed with no opponent: {@code {}} or {@code {"refused"}}. */
    @JSExport
    public static JSPromise<JSString> labKill(String username) {
        return JSPromise.callAsync(() -> {
            try {
                return JSString.valueOf(world().labKill(username));
            } catch (java.util.concurrent.TimeoutException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** NPC {@code id} spawned at a tile, within {@code radius} of it, for {@code minutes}: {@code {}} or {@code {"refused"}}. */
    @JSExport
    public static JSPromise<JSString> labSpawnNpc(int id, int x, int y, int radius, int minutes) {
        return JSPromise.callAsync(() -> {
            try {
                return JSString.valueOf(world().labSpawnNpc(id, x, y, radius, minutes));
            } catch (java.util.concurrent.TimeoutException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** The NPC at {@code index} killed by no player's hand: {@code {}} or {@code {"refused"}}. */
    @JSExport
    public static JSPromise<JSString> labKillNpc(int index) {
        return JSPromise.callAsync(() -> {
            try {
                return JSString.valueOf(world().labKillNpc(index));
            } catch (java.util.concurrent.TimeoutException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** The NPC at {@code index}, waiting to respawn, respawned now: {@code {}} or {@code {"refused"}}. */
    @JSExport
    public static JSPromise<JSString> labRespawnNpc(int index) {
        return JSPromise.callAsync(() -> {
            try {
                return JSString.valueOf(world().labRespawnNpc(index));
            } catch (java.util.concurrent.TimeoutException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** The NPCs waiting to respawn, as JSON ({@link fastrsc.server.GameServer#labRespawns}). */
    @JSExport
    public static JSPromise<JSString> labRespawns() {
        return JSPromise.callAsync(() -> {
            try {
                return JSString.valueOf(world().labRespawns());
            } catch (java.util.concurrent.TimeoutException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** What opens a shop or the bank, as the content says to a player, as JSON ({@link Sandbox#labOpeners}). */
    @JSExport
    public static JSPromise<JSString> labOpeners(String username) {
        return JSPromise.callAsync(() -> {
            try {
                return JSString.valueOf(world().labOpeners(username));
            } catch (java.util.concurrent.TimeoutException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** Each player's look as the world feed shows it, as JSON ({@link fastrsc.server.GameServer#labLooks}). */
    @JSExport
    public static JSPromise<JSString> labLooks() {
        return JSPromise.callAsync(() -> {
            try {
                return JSString.valueOf(world().labLooks());
            } catch (java.util.concurrent.TimeoutException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    /** The quests a character's stages are of, as JSON ({@link fastrsc.server.player.LabCharacter#quests}). */
    @JSExport
    public static String labQuests() {
        return fastrsc.server.player.LabCharacter.quests();
    }

    /** A link to the world as the hosted engine's, in memory: its number. */
    @JSExport
    public static int engineOpen() {
        return world().engineOpen();
    }

    /** The engine's bytes on link {@code link}. */
    @JSExport
    public static void engineWrite(int link, Int8Array bytes) {
        world().engineWrite(link, bytes.copyToJavaArray());
    }

    /** What the world wrote on link {@code link} since the last read; null once it closed the link and all was read. */
    @JSExport
    public static Int8Array engineRead(int link) {
        byte[] b = world().engineRead(link);
        return b == null ? null : Int8Array.copyFromJavaArray(b);
    }

    /** The engine closes link {@code link}. */
    @JSExport
    public static void engineClose(int link) {
        world().engineClose(link);
    }

    /** Keeps {@code token} as the hosted bot's token of {@code username}'s character: false for no such character. */
    @JSExport
    public static boolean hostedToken(String username, String token) {
        try {
            return world().hostedToken(username, token);
        } catch (java.util.concurrent.TimeoutException e) {
            throw new IllegalStateException(e);
        }
    }

    /** The world's digest of its last tick. */
    @JSExport
    public static Int8Array digest() {
        return Int8Array.copyFromJavaArray(world().digest());
    }

    /**
     * Boots {@code bundle} as {@code script} says and plays it ({@link Script}): each tick's record, and the world's dump
     * after tick {@code dumpAt} (-1: none).
     */
    @JSExport
    public static JSPromise<Int8Array> replay(Int8Array bundle, Int8Array script, int dumpAt) {
        return JSPromise.callAsync(() -> {
            try {
                byte[] s = script.copyToJavaArray();
                Script.Boot boot = Script.boot(s);
                unpack(bundle);
                sandbox = Sandbox.boot(DATA, boot.conf(), boot.overrides(), LOGS);
                return Int8Array.copyFromJavaArray(Script.play(sandbox, s, dumpAt));
            } catch (Throwable t) {
                told(t);
                throw t;
            }
        });
    }
}
