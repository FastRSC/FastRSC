package fastrsc.server.net;

import fastrsc.map.MapToken;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Predicate;

/**
 * A map link's controls (docs/2026-11-24-world-map.md §7.8): the characters its page plays from the map, each one more
 * controller of the character's one session on its world ({@link MapControls}). CONTROL asks for one, COMMAND hands it
 * the custom client's packets, and CONTROLLED tells the page what became of it.
 * A deliberate deviation (design §2, D-map-control).
 *
 * <p>A control is the link's only while the link holds its id: once it ends, the link's later COMMANDs for the id reach
 * no session.
 */
final class MapControl {

    /** The control frames of a map link's gameplay, past {@link MapLink}'s. */
    static final int CONTROL = 22;

    static final int COMMAND = 23;
    static final int CONTROLLED = 24;
    /** CONTROLLED's states. */
    static final int GRANTED = 0;

    static final int REFUSED = 1;
    static final int ENDED = 2;
    /** An ended control's causes. */
    static final int LOGGED_OUT = 0;

    static final int LEFT_WORLD = 1;
    static final int SIGNED_OUT = 2;
    static final int LINK_RULES = 3;
    /** The most controls a link holds at once. */
    static final int MAX_IDS = 16;
    /** The custom client's answer to a login its credentials do not open (LoginResponse's INVALID_CREDENTIALS). */
    static final int INVALID_CREDENTIALS = 3;
    /** The custom client's answer to a login of a character already logged in (LoginResponse's ACCOUNT_LOGGEDIN). */
    static final int ACCOUNT_LOGGEDIN = 4;
    /** What the login history names a session the map started's client. */
    static final String CLIENT = "fastrsc-map";

    /** One of a link's controls: the page's id for it, and the character it plays on its world. */
    static final class Control {
        final MapLink link;
        final int id;
        final BotTransport.World world;
        /** The name as the page gave it, which a login the map starts types. */
        final String name;
        /** The account's name as the world keys it. */
        final String account;
        final long hash;
        volatile boolean granted;
        volatile boolean ended;

        Control(MapLink link, int id, BotTransport.World world, String name, String account) {
            this.link = link;
            this.id = id;
            this.world = world;
            this.name = name;
            this.account = account;
            this.hash = fastrsc.server.login.Logins.usernameToHash(account);
        }

        @Override
        public String toString() {
            return "control " + id + " of " + link.control.label() + " (" + account + ")";
        }
    }

    private final MapLink link;
    /** The link's controls, by the page's id. */
    private final Map<Integer, Control> ids = new ConcurrentHashMap<>();
    /** Whether its session's end has ended its controls: no CONTROL is taken after it. */
    private volatile boolean signedOut;

    MapControl(MapLink link) {
        this.link = link;
    }

    String label() {
        return "map link " + link.id;
    }

    /**
     * CONTROL: the page's id {@code id} plays {@code name} on world {@code number}. A world the JVM has not, an id the link
     * holds, or more than {@link #MAX_IDS} are protocol errors; a name the token gives no right to is refused as the login
     * refuses a wrong password, CONTROLLED 1, 3. Otherwise the world attaches it, or starts a session. Link reader.
     */
    void control(int id, int number, String name, MapToken t) throws BotWire.ProtocolException {
        BotTransport.World w = link.transport().world(number);
        if (w == null) {
            throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "no world " + number + " here");
        }
        if (ids.containsKey(id)) {
            throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "a second CONTROL of id " + id);
        }
        if (ids.size() >= MAX_IDS) {
            throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "at most " + MAX_IDS + " controls a link");
        }
        String account = BotTransport.sanitize(name);
        if (signedOut || account.isEmpty() || account.length() > 20 || !t.mayControl(name)) {
            link.controlled(id, REFUSED, INVALID_CREDENTIALS);
            return;
        }
        Control c = new Control(link, id, w, name, account);
        ids.put(id, c);
        w.hooks.onGameThread(() -> w.controls.control(c));
    }

    /**
     * COMMAND: {@code bytes}, whole custom client packets, for the control the link holds as {@code id}; dropped for an id
     * it does not hold, or not yet granted. Bytes that are not whole packets end the control, CONTROLLED 2, 3. Link reader.
     */
    void command(int id, byte[] bytes) {
        Control c = ids.get(id);
        if (c == null || !c.granted) {
            return;
        }
        List<Frame> frames = frames(bytes);
        if (frames == null) {
            if (ids.remove(id, c)) {
                c.ended = true;
                link.controlled(id, ENDED, LINK_RULES);
                c.world.hooks.onGameThread(() -> c.world.controls.release(c, false));
            }
            return;
        }
        c.world.hooks.onGameThread(() -> c.world.controls.command(c, frames));
    }

    /**
     * The custom client's packets as a bot channel's DATA carries them: a u16 length counting the opcode, the opcode, the
     * payload, one or more; null for bytes that are not whole packets.
     */
    static List<Frame> frames(byte[] b) {
        List<Frame> out = new ArrayList<>(1);
        int at = 0;
        while (at < b.length) {
            if (b.length - at < 3) {
                return null;
            }
            int length = (b[at] & 0xFF) << 8 | b[at + 1] & 0xFF;
            if (length < 1 || length > FrameDecoder.MAX_FRAME || b.length - at - 2 < length) {
                return null;
            }
            byte[] payload = java.util.Arrays.copyOfRange(b, at + 3, at + 2 + length);
            out.add(new Frame(b[at + 2] & 0xFF, payload, 2 + length, true, payload.length, null, true));
            at += 2 + length;
        }
        return out.isEmpty() ? null : out;
    }

    /** Whether {@code c} is still one of the link's controls. */
    boolean holds(Control c) {
        return ids.get(c.id) == c;
    }

    /** How many controls the link holds. */
    int size() {
        return ids.size();
    }

    /**
     * The controls whose character {@code keep} no longer names ended, CONTROLLED 2, 2: a session ended, or a token renewed
     * without the right. A session the map started that no other link then controls is logged out. Any thread.
     */
    void signOut(Predicate<String> keep) {
        for (Control c : List.copyOf(ids.values())) {
            if (!keep.test(c.name) && ids.remove(c.id, c)) {
                c.ended = true;
                link.controlled(c.id, ENDED, SIGNED_OUT);
                c.world.hooks.onGameThread(() -> c.world.controls.release(c, true));
            }
        }
    }

    /** Every control ended by its session's end, and none taken after. */
    void signOutAll() {
        signedOut = true;
        signOut(n -> false);
    }

    /** The link ended, closed by its page or lost: each control let go as a lost link's channels are, in id order. */
    void lost() {
        List<Map.Entry<Integer, Control>> held = new ArrayList<>(ids.entrySet());
        held.sort(Map.Entry.comparingByKey());
        for (Map.Entry<Integer, Control> e : held) {
            Control c = e.getValue();
            if (ids.remove(c.id, c)) {
                c.ended = true;
                c.world.hooks.onGameThread(() -> c.world.controls.release(c, false));
            }
        }
    }

    /** The world granted {@code c}: CONTROLLED 0 with {@code code}, should the link still hold it. */
    void granted(Control c, int code) {
        if (holds(c) && !c.ended) {
            c.granted = true;
            link.controlled(c.id, GRANTED, code);
        }
    }

    /** The world refused {@code c}: CONTROLLED 1 with the login's answer {@code code}. */
    void refused(Control c, int code) {
        if (ids.remove(c.id, c)) {
            c.ended = true;
            link.controlled(c.id, REFUSED, code);
        }
    }

    /** The world ended {@code c}: CONTROLLED 2 with {@code code}. */
    void ended(Control c, int code) {
        if (ids.remove(c.id, c)) {
            c.ended = true;
            link.controlled(c.id, ENDED, code);
        }
    }
}
