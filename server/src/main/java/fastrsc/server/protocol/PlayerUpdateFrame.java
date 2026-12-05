package fastrsc.server.protocol;

import fastrsc.server.model.player.Player;
import java.util.Arrays;
import java.util.Set;

/**
 * A SEND_UPDATE_PLAYERS, or a retro client's appearances, kept within the client's read buffer
 * ({@code ClientProfile.maxPacketLength}), a deliberate deviation (design §2, U101): upstream writes every update of the
 * tick into one packet with no bound (GameStateUpdater.java:831-833), and a longer one crashes the client. Its count, the
 * short after the opcode, is the entries put in it, a muted line written as nothing included (:799). A generator writes
 * each entry between {@link #mark} and {@link #entry}, its appearances with {@link #appearances}. One per generator, for
 * the game thread.
 *
 * <p>An authentic client is sent every appearance before the tick's other updates,
 * a deliberate deviation (design §2, U103). Those others are written first into {@link #events}, so the appearances
 * leave them room, and then put after the appearances by {@link #appendEvents}.
 */
public final class PlayerUpdateFrame {

    /** One family's appearance entry of {@code a} for {@code viewer}. */
    @FunctionalInterface
    public interface AppearanceWriter {
        void write(Outbox o, Player viewer, Player a, int epoch);
    }

    private Outbox o;
    private int opcode;
    private int limit;
    private int countAt;
    private int count;
    private int from;
    /** The tick's other updates, written ahead of the appearances, and where each ends. */
    private final Outbox events = new Outbox();
    private int[] eventEnds = new int[16];
    private int eventCount;

    /** Begins the packet, its count to come. */
    public void begin(Outbox o, int opcode, int limit) {
        this.o = o;
        this.opcode = opcode;
        this.limit = limit;
        o.begin(opcode);
        countAt = o.position();
        o.writeShort(0);
        count = 0;
    }

    /** Before an entry. */
    public void mark() {
        from = o.position();
    }

    /**
     * After an entry the tick must send: one that takes the packet past the buffer goes in another packet, begun after
     * this one. A chat, a hit, a bubble or a projectile belongs to its tick, as does a pinned appearance
     * ({@code PlayerUpdates.pinned}); the client reads each packet on its own.
     */
    public void entry() {
        if (o.frameLength() > limit && count > 0) {
            int n = o.position() - from;
            byte[] e = new byte[n];
            o.copy(from, n, e);
            o.truncate(from);
            end();
            begin(o, opcode, limit);
            o.write(e);
        }
        count++;
    }

    /**
     * {@code u}'s appearances, in their order, while the packet stays within the buffer with {@code reserve} bytes still
     * to come after them. Once one does not fit, it and every later one wait in {@code u.deferred}, in their order, but
     * the {@code u.pinned}, which go in the tick as {@link #entry entries} do.
     */
    public void appearances(Player viewer, ViewGenerator.PlayerUpdates u, int epoch, int reserve, AppearanceWriter w) {
        Set<Player> pinned = null;
        for (int i = 0, n = u.appearances.size(); i < n; i++) {
            Player a = u.appearances.get(i);
            if (pinned != null && !pinned.contains(a)) {
                u.deferred.add(a);
                continue;
            }
            mark();
            w.write(o, viewer, a, epoch);
            if (pinned != null) {
                entry();
            } else if (o.frameLength() + reserve > limit) {
                o.truncate(from);
                pinned = u.pinned(viewer);
                if (pinned.contains(a)) {
                    mark();
                    w.write(o, viewer, a, epoch);
                    entry();
                } else {
                    u.deferred.add(a);
                }
            } else {
                count++;
            }
        }
    }

    /** Where the tick's other updates are written ahead of the appearances, empty; {@link #eventEnd} after each. */
    public Outbox events() {
        events.reset();
        eventCount = 0;
        return events;
    }

    /** After an update written into {@link #events}. */
    public void eventEnd() {
        if (eventCount == eventEnds.length) {
            eventEnds = Arrays.copyOf(eventEnds, eventCount * 2);
        }
        eventEnds[eventCount++] = events.position();
    }

    /** The bytes the updates in {@link #events} take. */
    public int eventsLength() {
        return events.position();
    }

    /** The updates written into {@link #events}, each an {@link #entry}, in their order. */
    public void appendEvents() {
        int start = 0;
        for (int i = 0; i < eventCount; i++) {
            mark();
            o.writeFrom(events, start, eventEnds[i] - start);
            entry();
            start = eventEnds[i];
        }
    }

    /** Ends the packet with its count. */
    public void end() {
        o.putShort(countAt, count);
        o.end();
    }
}
