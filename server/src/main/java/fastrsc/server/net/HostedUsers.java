package fastrsc.server.net;

import fastrsc.server.persist.HostedMemory;
import java.util.ArrayDeque;
import java.util.HashMap;
import java.util.Map;
import java.util.TreeMap;

/**
 * Each user's {@code bot.userMemory} and {@code bot.worldMemory} on each world as the hub's worlds hold them
 * (docs/hosted-engine.md §10): one across them, so a user's next bot on any world gets the memory their last one sent,
 * whether or not the save that writes it has committed. A user is held from the first of their seats whose memory was
 * read until none of their seats stands and every save of what they sent is stored; then freed, once every read asked
 * before has come back, so a read that may have run before the last of those commits finds them still held. Guarded by
 * itself, taken inside a world's lock.
 */
final class HostedUsers {

    private static final class User {
        HostedMemory.User user;
        long written;
        final Map<Integer, EngineWorld.Held> worlds = new HashMap<>();
        int seats;
        /** The last read's mark when it last came to be free; reads of that mark or before hold it. */
        long freeAfter;
        boolean queued;

        User(HostedMemory.User read) {
            user = read;
            written = read.version();
        }

        boolean free() {
            if (seats > 0 || user.version() > written) {
                return false;
            }
            for (EngineWorld.Held h : worlds.values()) {
                if (h.changes > h.written) {
                    return false;
                }
            }
            return true;
        }
    }

    private final Map<Long, User> byId = new HashMap<>();
    /** The marks of the reads asked and not come back, each with its count. */
    private final TreeMap<Long, Integer> reading = new TreeMap<>();
    private long marks;
    /** The users that came to be free, oldest first, to free once the reads before them came back; each once. */
    private final ArrayDeque<Long> freeing = new ArrayDeque<>();

    /** The users whose rows an edit is writing, each with its count (docs/hosted-engine.md §10.1). */
    private final Map<Long, Integer> guarded = new HashMap<>();
    /** Each user's mark when their last guard ended, while a read of that mark or before is yet to come back. */
    private final Map<Long, Long> guardEnded = new HashMap<>();

    /** An edit of user {@code id}'s rows starts: a read of theirs that comes back before it ends is stale. */
    synchronized void guard(long id) {
        guarded.merge(id, 1, Integer::sum);
    }

    /** An edit of user {@code id}'s rows ended, written or not: so is a read of theirs asked before now. */
    synchronized void unguard(long id) {
        guarded.compute(id, (k, n) -> n == 1 ? null : n - 1);
        if (!reading.isEmpty() && reading.firstKey() <= marks) {
            guardEnded.put(id, marks);
        }
    }

    /**
     * Whether user {@code id}'s memory, or their world {@code world}'s where {@code world} is not 0, is held here with
     * changes no save stored yet.
     */
    synchronized boolean unstored(long id, int world) {
        User u = byId.get(id);
        if (u == null) {
            return false;
        }
        if (world == 0) {
            return u.user.version() > u.written;
        }
        EngineWorld.Held h = u.worlds.get(world);
        return h != null && h.changes > h.written;
    }

    /** Whether the read of {@code mark}, of user {@code id}, may have run before an edit of their rows committed. */
    synchronized boolean stale(long id, long mark) {
        return guarded.containsKey(id) || mark != 0 && mark <= guardEnded.getOrDefault(id, 0L);
    }

    /** Whether user {@code id} is held: a seat of theirs stands, or a save of theirs is not stored. */
    synchronized boolean held(long id) {
        return byId.containsKey(id);
    }

    /**
     * User {@code id}'s rows written by an edit, over a copy held with nothing unwritten: their memory now {@code user}
     * where it is held, and their world {@code world}'s now {@code kept} where that is.
     */
    synchronized void replaced(long id, int world, HostedMemory.Kept kept, HostedMemory.User user) {
        User u = byId.get(id);
        if (u == null) {
            return;
        }
        if (user != null && user.version() > u.user.version()) {
            u.user = user;
            u.written = Math.max(u.written, user.version());
        }
        EngineWorld.Held h = kept == null ? null : u.worlds.get(world);
        if (h != null) {
            h.load(kept);
            h.changes++;
            h.written = h.changes;
        }
    }

    /**
     * User {@code id}'s memory, held for a seat of theirs let go of, edited to {@code now}, for that seat's next save to
     * write: where it is still of version {@code was}, or where {@code live} (the engine changed it where it holds it) and
     * {@code now} is past it. Whether it was taken; done either way where {@code live}.
     */
    synchronized boolean edited(long id, long was, HostedMemory.User now, boolean live) {
        User u = byId.get(id);
        if (u == null) {
            return live;
        }
        if (live ? now.version() > u.user.version() : u.user.version() == was) {
            u.user = now;
            return true;
        }
        return live;
    }

    /** A read of a seat's memory is asked: its mark, for {@link #back}. */
    synchronized long asking() {
        reading.merge(++marks, 1, Integer::sum);
        return marks;
    }

    /** The read of {@code mark} came back, or will not be heard of. */
    synchronized void back(long mark) {
        reading.compute(mark, (k, n) -> n == 1 ? null : n - 1);
        long first = reading.isEmpty() ? Long.MAX_VALUE : reading.firstKey();
        guardEnded.values().removeIf(end -> end < first);
        sweep();
    }

    /** A seat's memory read as {@code m}, of world {@code world}: held where none is, the user's the later of the two. */
    synchronized void seated(HostedMemory.Loaded m, int world) {
        User u = byId.get(m.userId());
        if (u == null) {
            byId.put(m.userId(), u = new User(m.user()));
        } else if (m.user().version() > u.user.version()) {
            u.user = m.user();
            u.written = Math.max(u.written, m.user().version());
        }
        u.worlds.computeIfAbsent(world, k -> {
            EngineWorld.Held h = new EngineWorld.Held();
            h.load(m.world());
            return h;
        });
        u.seats++;
    }

    /** A seat of user {@code id}, {@link #seated} before, ended. */
    synchronized void unseated(long id) {
        User u = byId.get(id);
        u.seats--;
        maybeFree(id, u);
    }

    /** User {@code id}'s {@code bot.worldMemory} on world {@code world}; null where the user is not held. */
    synchronized EngineWorld.Held world(long id, int world) {
        User u = byId.get(id);
        return u == null ? null : u.worlds.get(world);
    }

    /** User {@code id}'s memory held; a seat of theirs stands. */
    synchronized HostedMemory.User of(long id) {
        return byId.get(id).user;
    }

    /** {@code sent}, user {@code id}'s memory from their bot, a seat of theirs standing: held over an earlier version. */
    synchronized void sent(long id, HostedMemory.User sent) {
        User u = byId.get(id);
        if (sent.version() > u.user.version()) {
            u.user = sent;
        }
    }

    /** User {@code id}'s memory held where no save stored it yet, for the next to write; null for none. */
    synchronized HostedMemory.User unwritten(long id) {
        User u = byId.get(id);
        return u == null || u.user.version() <= u.written ? null : u.user;
    }

    /** A save of user {@code id} stored: their memory of {@code version}, and {@code world} of {@code worldChanges}. */
    synchronized void written(long id, long version, EngineWorld.Held world, long worldChanges) {
        if (world != null) {
            world.written = Math.max(world.written, worldChanges);
        }
        User u = byId.get(id);
        if (u == null) {
            return;
        }
        u.written = Math.max(u.written, version);
        maybeFree(id, u);
    }

    /** The users held. */
    synchronized int size() {
        return byId.size();
    }

    private void maybeFree(long id, User u) {
        if (!u.free()) {
            return;
        }
        u.freeAfter = marks;
        if (!u.queued) {
            u.queued = true;
            freeing.add(id);
        }
        sweep();
    }

    private void sweep() {
        long before = reading.isEmpty() ? Long.MAX_VALUE : reading.firstKey();
        while (!freeing.isEmpty()) {
            long id = freeing.peek();
            User u = byId.get(id);
            if (u.free() && u.freeAfter >= before) {
                return;
            }
            freeing.poll();
            u.queued = false;
            if (u.free()) {
                byId.remove(id);
            }
        }
    }
}
