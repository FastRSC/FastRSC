package openrsc.bot.api;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import org.jetbrains.annotations.Nullable;

public final class MutableMessages {

    private final List<ServerMessage> current = new ArrayList<>();

    /** The lines of {@link #current} that are not global chat. */
    private final List<ServerMessage> currentOwn = new ArrayList<>();

    private List<ServerMessage> last = List.of();
    private List<ServerMessage> thisTick = List.of();
    private int lastTick = Integer.MIN_VALUE;
    private int lastServerLineTick = Integer.MIN_VALUE;
    private @Nullable ServerMessage lastReceived;
    private Messages snap;

    /**
     * Adds {@code line} to the bundle being read. Another player's global chat goes only into {@link #thisTick()}: it
     * neither replaces {@link Messages#last} nor moves {@link Messages#lastTick}.
     */
    public void messageReceived(ServerMessage line, int tick) {
        current.add(line);
        lastReceived = line;
        if (Messages.globalChat(line)) {
            return;
        }
        currentOwn.add(line);
        if (lastTick != tick) {
            snap = null;
            this.lastTick = tick;
        }
        if (!Messages.fromAPlayer(line) && lastServerLineTick != tick) {
            snap = null;
            this.lastServerLineTick = tick;
        }
    }

    public void bundlePublished() {
        bundlePublished(false);
    }

    /**
     * Publishes the bundle read since the last publish as {@link #thisTick()}; with {@code fold}, after the lines
     * {@link #thisTick()} already holds, for a tick nobody read, and {@link Messages#last} is then the own lines of
     * them all.
     */
    public void bundlePublished(boolean fold) {
        if (current.isEmpty()) {
            if (fold || thisTick.isEmpty()) {
                return;
            }
            snap = null;
            thisTick = List.of();
            return;
        }
        snap = null;
        if (fold && !thisTick.isEmpty()) {
            List<ServerMessage> both = new ArrayList<>(thisTick.size() + current.size());
            both.addAll(thisTick);
            both.addAll(current);
            thisTick = List.copyOf(both);
        } else {
            thisTick = List.copyOf(current);
        }
        current.clear();
        if (!currentOwn.isEmpty()) {
            if (fold) {
                List<ServerMessage> own = new ArrayList<>(thisTick.size());
                for (ServerMessage line : thisTick) {
                    if (!Messages.globalChat(line)) {
                        own.add(line);
                    }
                }
                last = List.copyOf(own);
            } else {
                last = List.copyOf(currentOwn);
            }
            currentOwn.clear();
        }
    }

    /** The lines of the bundle being read, which {@link #bundlePublished} has yet to publish. */
    public List<ServerMessage> reading() {
        return Collections.unmodifiableList(current);
    }

    public List<ServerMessage> thisTick() {
        return thisTick;
    }

    public @Nullable ServerMessage lastReceived() {
        return lastReceived;
    }

    public Messages snapshot() {
        Messages cached = snap;
        if (cached == null) {
            cached = new Messages(last, thisTick, lastTick, lastServerLineTick);
            snap = cached;
        }
        return cached;
    }
}
