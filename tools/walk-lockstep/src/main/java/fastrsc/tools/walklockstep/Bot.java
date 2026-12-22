package fastrsc.tools.walklockstep;

import fastrsc.sandbox.Character;
import fastrsc.sandbox.Sandbox;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;

/**
 * One character on a sandbox's world through the custom client's plain login (the lab's {@code loginFrame},
 * web/frontend's lab/bots/game/client.ts): it walks as the client does, and reads its own tile off each tick's player
 * coordinates.
 */
final class Bot {

    /** The custom client's version: the custom family's plain login. */
    static final int CLIENT_VERSION = 10009;
    /** A login answer's success bit (LoginResponse). */
    private static final int LOGIN_OK = 0x40;
    /** The custom client's walk to a point (custom/Parser.java's map): x, y, then each later tile's offset from it. */
    static final int WALK = 187;
    private static final int HEARTBEAT = 67;
    private static final int LOGOUT = 102;
    /** The custom client's own coordinates frame: x in 11 bits, y in 13, the sprite in 4, the players in view in 8. */
    static final int PLAYER_COORDS = 191;
    /** The stock client's heartbeat after 5 s of silence: in ticks. */
    private static final int HEARTBEAT_TICKS = 8;
    /** The first sprite of a fight's: a player standing in combat faces 8 or 9. */
    static final int COMBAT_SPRITE = 8;
    /** The most tiles a walk packet carries. */
    static final int MAX_WALK = 26;

    private final Sandbox world;
    final int conn;
    private int code = -1;
    int x = -1;
    int y = -1;
    int sprite;
    private int silent;

    Bot(Sandbox world, int conn) {
        this.world = world;
        this.conn = conn;
    }

    /**
     * {@code name} put down on {@code tile} with {@code levels} and logged in; ticks the world until its coordinates come.
     */
    static Bot login(Sandbox world, String name, int tile, Map<Integer, Integer> levels, byte[] limits) throws InterruptedException {
        world.character(new Character(name, "lab", 10, Stretches.x(tile), Stretches.y(tile), levels, List.of(), List.of(), Map.of()));
        Bot b = new Bot(world, world.connect());
        world.send(b.conn, loginFrame(name, "lab", limits));
        for (int i = 0; i < 10 && b.x < 0; i++) {
            b.tick();
        }
        if (b.code < 0 || (b.code & LOGIN_OK) == 0 || b.x < 0) {
            throw new IllegalStateException(name + ": login answered " + b.code + ", placed " + (b.x >= 0));
        }
        return b;
    }

    int tile() {
        return Stretches.tile(x, y);
    }

    boolean fighting() {
        return sprite >= COMBAT_SPRITE;
    }

    /** A walk over {@code tiles}, as the client sends it. */
    void walk(int[] tiles) {
        send(WALK, walkPayload(tiles));
    }

    /** A walk's payload: the first tile absolute, each later one an offset from it. */
    static byte[] walkPayload(int[] tiles) {
        if (tiles.length == 0 || tiles.length > MAX_WALK) {
            throw new IllegalArgumentException("a walk of " + tiles.length + " tiles");
        }
        int fx = Stretches.x(tiles[0]);
        int fy = Stretches.y(tiles[0]);
        byte[] p = new byte[4 + 2 * (tiles.length - 1)];
        p[0] = (byte) (fx >> 8);
        p[1] = (byte) fx;
        p[2] = (byte) (fy >> 8);
        p[3] = (byte) fy;
        for (int i = 1; i < tiles.length; i++) {
            int dx = Stretches.x(tiles[i]) - fx;
            int dy = Stretches.y(tiles[i]) - fy;
            if (dx < -128 || dx > 127 || dy < -128 || dy > 127) {
                throw new IllegalArgumentException("a walk's offset out of a byte: " + dx + "," + dy);
            }
            p[2 + 2 * i] = (byte) dx;
            p[3 + 2 * i] = (byte) dy;
        }
        return p;
    }

    /** One world tick, a heartbeat first when the client has been silent as long as the stock client waits. */
    void tick() throws InterruptedException {
        if (code >= 0 && silent >= HEARTBEAT_TICKS) {
            send(HEARTBEAT, new byte[0]);
        }
        world.tick();
        silent++;
        read(world.drain(conn));
    }

    /** Logs out, ticking until the world ends the connection; closes it from this end after {@code ticks}. */
    boolean logout(int ticks) throws InterruptedException {
        send(LOGOUT, new byte[0]);
        for (int i = 0; i < ticks; i++) {
            tick();
            if (world.closed(conn)) {
                return true;
            }
        }
        world.close(conn);
        world.tick();
        return false;
    }

    private void send(int opcode, byte[] payload) {
        world.send(conn, frame(opcode, payload));
        silent = 0;
    }

    /** What the world wrote this tick: the login's answer first, then frames, each a u16 length counting itself and the opcode. */
    void read(byte[] b) {
        int at = 0;
        if (code < 0) {
            if (b.length == 0) {
                return;
            }
            code = b[0] & 0xFF;
            at = 1;
        }
        while (at + 3 <= b.length) {
            int length = (b[at] & 0xFF) << 8 | (b[at + 1] & 0xFF);
            if (length < 3 || at + length > b.length) {
                throw new IllegalStateException("frame length " + length + " at " + at + " of " + b.length);
            }
            int opcode = b[at + 2] & 0xFF;
            if (opcode == PLAYER_COORDS) {
                int bits = (b[at + 3] & 0xFF) << 24 | (b[at + 4] & 0xFF) << 16 | (b[at + 5] & 0xFF) << 8 | (b[at + 6] & 0xFF);
                x = bits >>> 21;
                y = bits >>> 8 & 0x1FFF;
                sprite = bits >>> 4 & 0xF;
            }
            at += length;
        }
        if (at != b.length) {
            throw new IllegalStateException("a partial frame: " + (b.length - at) + " bytes left");
        }
    }

    /** A frame the client sends: a u16 length counting the opcode and the payload, the opcode, the payload. */
    static byte[] frame(int opcode, byte[] payload) {
        int length = payload.length + 1;
        byte[] out = new byte[2 + length];
        out[0] = (byte) (length >> 8);
        out[1] = (byte) length;
        out[2] = (byte) opcode;
        System.arraycopy(payload, 0, out, 3, payload.length);
        return out;
    }

    /** The custom client's plain login, framed: a 0, the version, name and password each a line, an empty uid, the limits. */
    static byte[] loginFrame(String name, String password, byte[] limits) {
        ByteArrayOutputStream p = new ByteArrayOutputStream();
        p.write(0);
        p.write(CLIENT_VERSION >>> 24);
        p.write(CLIENT_VERSION >>> 16 & 0xFF);
        p.write(CLIENT_VERSION >>> 8 & 0xFF);
        p.write(CLIENT_VERSION & 0xFF);
        p.writeBytes((name + "\n" + password + "\n").getBytes(StandardCharsets.ISO_8859_1));
        p.writeBytes(new byte[8]);
        p.writeBytes(limits);
        return frame(0, p.toByteArray());
    }
}
