package fastrsc.server.net;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.TimeUnit;

/**
 * A world's map controls (docs/2026-11-24-world-map.md §7.8), by character: the map links' controls of each character's
 * one session on the world, and the sessions the map started. A control binds to the character on the world, not to a
 * connection: a reattach keeps the player, and a direct login's takeover of a session the map started hands every control
 * to the session that follows. Game thread alone, which every change reaches through the world's inbox, in order with the
 * session's own reads. A deliberate deviation (design §2, D-map-control).
 */
public final class MapControls {

    /** How long the controls of a session the map started wait for the direct login that takes it over to join. */
    static final long TAKEOVER_MS = fastrsc.server.login.Logins.YIELD_MS + 5_000;

    private final BotTransport.World world;
    private final Map<Long, Entry> byHash = new HashMap<>();

    /** A character's controls on the world, and the session the map started for it, if one. */
    private static final class Entry {
        final Set<MapControl.Control> controls = new LinkedHashSet<>();
        MapStarted started;
        /** Until when its controls wait for a direct login's takeover to join, epoch ns; 0 for none under way. */
        long takenOverUntil;
        /** Whether its session is leaving for another world's login. */
        boolean elsewhere;
    }

    MapControls(BotTransport.World world) {
        this.world = world;
    }

    /**
     * CONTROL of a character: attached at once to its session in the world, else to the session the map is starting for
     * it, else a session the map starts. Refused 4 while its session is being taken over or is leaving.
     */
    void control(MapControl.Control c) {
        if (c.ended) {
            return;
        }
        Entry e = byHash.computeIfAbsent(c.hash, h -> new Entry());
        if (e.takenOverUntil == 0 && world.hooks.online(c.hash) != null) {
            e.controls.add(c);
            if (e.started != null) {
                e.started.resume();
            }
            c.link.control.granted(c, 0);
            return;
        }
        if (e.takenOverUntil != 0 || e.started != null && e.started.leaving()) {
            c.link.control.refused(c, MapControl.ACCOUNT_LOGGEDIN);
            drop(c.hash, e);
            return;
        }
        e.controls.add(c);
        if (e.started == null) {
            MapStarted s = new MapStarted(this, c);
            if (s.channel() == null) {
                e.controls.remove(c);
                c.link.control.refused(c, 5);
                drop(c.hash, e);
                return;
            }
            e.started = s;
        } else if (e.started.answered()) {
            c.link.control.granted(c, e.started.code());
        }
    }

    /** {@code s}'s login answered: every control waiting on it granted, or each refused with the answer. */
    void opened(MapStarted s, boolean ok, int code) {
        Entry e = byHash.get(s.hash);
        if (e == null || e.started != s) {
            return;
        }
        if (ok) {
            for (MapControl.Control c : e.controls) {
                c.link.control.granted(c, code);
            }
            return;
        }
        e.started = null;
        for (MapControl.Control c : List.copyOf(e.controls)) {
            if (!c.granted) {
                e.controls.remove(c);
                c.link.control.refused(c, code);
            }
        }
        drop(s.hash, e);
    }

    /** {@code s}'s channel closed by the world: its player leaving or gone. */
    void closed(MapStarted s) {
        Entry e = byHash.get(s.hash);
        if (e != null && e.started == s) {
            e.started = null;
            drop(s.hash, e);
        }
    }

    /**
     * COMMAND: {@code frames} into the inbound path of the session {@code c} controls, as its own client's packets go,
     * after every read before them; dropped once the control is no longer the character's, or while its session is being
     * taken over.
     */
    void command(MapControl.Control c, List<Frame> frames) {
        Entry e = byHash.get(c.hash);
        if (e == null || e.takenOverUntil != 0 || !e.controls.contains(c)) {
            return;
        }
        Connection session = world.hooks.online(c.hash);
        if (session == null) {
            return;
        }
        for (Frame f : frames) {
            world.hooks.queue(session, f);
        }
    }

    /**
     * {@code c} let go by its link: lost or closed, or with {@code revoked} its right gone. A session the map started that
     * no control is left on is held as a lost bot link's is, or with {@code revoked} logged out as its own logout and a
     * lost connection would (D-self-service-logout).
     */
    void release(MapControl.Control c, boolean revoked) {
        Entry e = byHash.get(c.hash);
        if (e == null || !e.controls.remove(c)) {
            return;
        }
        if (e.started != null && e.controls.isEmpty()) {
            if (revoked) {
                e.started.logOut();
            } else {
                e.started.detach();
            }
        }
        drop(c.hash, e);
    }

    /**
     * The player of {@code hash} left the world: its controls ended, logged out (CONTROLLED 2, 0), or for a session leaving
     * for another world's login 1; but for a takeover here, whose controls wait for the session that follows.
     */
    public void left(long hash) {
        Entry e = byHash.get(hash);
        if (e == null) {
            return;
        }
        e.started = null;
        if (e.takenOverUntil != 0 && !e.elsewhere) {
            return;
        }
        end(hash, e, e.elsewhere ? MapControl.LEFT_WORLD : MapControl.LOGGED_OUT);
    }

    /** A player of {@code hash} joined the world: a takeover's controls now control it. */
    public void joined(long hash) {
        Entry e = byHash.get(hash);
        if (e != null) {
            e.takenOverUntil = 0;
            e.elsewhere = false;
        }
    }

    /**
     * The session the map started for {@code hash} is being logged out for a direct login of the character: here, whose
     * session its controls then control, or with {@code elsewhere} on another world.
     */
    public void takenOver(long hash, boolean elsewhere) {
        Entry e = byHash.get(hash);
        if (e == null) {
            return;
        }
        if (elsewhere) {
            e.elsewhere = true;
            return;
        }
        long until = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(TAKEOVER_MS);
        e.takenOverUntil = until;
        world.transport().timers.schedule(() -> world.hooks.onGameThread(() -> lapsed(hash, until)), TAKEOVER_MS,
                TimeUnit.MILLISECONDS);
    }

    /** A takeover whose login never joined: its controls ended as a logout's. */
    private void lapsed(long hash, long until) {
        Entry e = byHash.get(hash);
        if (e != null && e.takenOverUntil == until && world.hooks.online(hash) == null) {
            end(hash, e, MapControl.LOGGED_OUT);
        } else if (e != null && e.takenOverUntil == until) {
            e.takenOverUntil = 0;
        }
    }

    /** Whether a map link controls the character of {@code hash} here: for a test. */
    public int controllers(long hash) {
        Entry e = byHash.get(hash);
        return e == null ? 0 : e.controls.size();
    }

    private void end(long hash, Entry e, int code) {
        List<MapControl.Control> ending = new ArrayList<>(e.controls);
        e.controls.clear();
        e.takenOverUntil = 0;
        e.elsewhere = false;
        for (MapControl.Control c : ending) {
            c.link.control.ended(c, code);
        }
        drop(hash, e);
    }

    private void drop(long hash, Entry e) {
        if (e.controls.isEmpty() && e.started == null && e.takenOverUntil == 0) {
            byHash.remove(hash, e);
        }
    }
}
