package fastrsc.harness.rrec;

import java.util.Arrays;
import java.util.List;

/**
 * One record of a {@code .rrec} file (record/replay design §3). Ticks are absolute here; the codec
 * writes them as deltas within a chunk. {@code conn} is the connection's ordinal in accept order.
 */
public sealed interface Rec {

    RecordType type();

    record Meta(String json) implements Rec {
        public RecordType type() {
            return RecordType.META;
        }
    }

    record Init(DigestFrame digest) implements Rec {
        public RecordType type() {
            return RecordType.INIT;
        }
    }

    record TickStart(long tick) implements Rec {
        public RecordType type() {
            return RecordType.TICK_START;
        }
    }

    record TickEnd(DigestFrame digest) implements Rec {
        public RecordType type() {
            return RecordType.TICK_END;
        }

        public long tick() {
            return digest.tick();
        }
    }

    /**
     * A connection accepted; one from {@link #ENGINE} is no socket's but a link to the world as the hosted engine's
     * ({@code engineOpen}), its bytes the link's frames; one from {@link #LINK} a launcher link in memory
     * ({@code linkOpen}), its bytes the launcher link's frames, unbatched and plain (bot-transport §6.5).
     */
    record ConnOpen(int conn, int clientPort, long tick, boolean inTick) implements Rec {

        /** The client port of a hosted engine's link, which no socket has. */
        public static final int ENGINE = 0;
        /** The client port of a launcher link in memory, which no socket has. */
        public static final int LINK = 1;

        /** Whether it is a link the target carries in memory, no socket. */
        public boolean memory() {
            return clientPort == ENGINE || clientPort == LINK;
        }

        public RecordType type() {
            return RecordType.CONN_OPEN;
        }

        public boolean engine() {
            return clientPort == ENGINE;
        }
    }

    /** Inbound bytes as the socket delivered them; {@code outSeen} is the conn's outbound offset then. */
    record In(int conn, long outSeen, byte[] bytes) implements Rec {
        public RecordType type() {
            return RecordType.IN;
        }

        @Override
        public boolean equals(Object o) {
            return o instanceof In i && conn == i.conn && outSeen == i.outSeen && Arrays.equals(bytes, i.bytes);
        }

        @Override
        public int hashCode() {
            return conn * 31 + Arrays.hashCode(bytes);
        }

        @Override
        public String toString() {
            return "In[conn=" + conn + ", outSeen=" + outSeen + ", " + bytes.length + " B]";
        }
    }

    record Out(int conn, byte[] bytes) implements Rec {
        public RecordType type() {
            return RecordType.OUT;
        }

        @Override
        public boolean equals(Object o) {
            return o instanceof Out x && conn == x.conn && Arrays.equals(bytes, x.bytes);
        }

        @Override
        public int hashCode() {
            return conn * 31 + Arrays.hashCode(bytes);
        }

        @Override
        public String toString() {
            return "Out[conn=" + conn + ", " + bytes.length + " B]";
        }
    }

    enum FenceKind {
        PRE,
        END
    }

    /** The conn's outbound offset at the start or end of {@code tick}: the running total of its OUT bytes. */
    record OutFence(int conn, long tick, FenceKind kind, long offset) implements Rec {
        public RecordType type() {
            return RecordType.OUT_FENCE;
        }
    }

    /** Inbound bytes up to {@code offset} must be in before {@code tick}. */
    record Deliver(int conn, long tick, long offset) implements Rec {
        public RecordType type() {
            return RecordType.DELIVER;
        }
    }

    record ClientClose(int conn, long tick) implements Rec {
        public RecordType type() {
            return RecordType.CLIENT_CLOSE;
        }
    }

    record ServerClose(int conn, long offset, long tick, boolean inTick) implements Rec {
        public RecordType type() {
            return RecordType.SERVER_CLOSE;
        }
    }

    record PeerClose(int conn, long tick, boolean inTick) implements Rec {
        public RecordType type() {
            return RecordType.PEER_CLOSE;
        }
    }

    /** The server's pre-login pass between ticks took the conn in before {@code tick}; its session ID is decided here. */
    record Admit(int conn, long tick) implements Rec {
        public RecordType type() {
            return RecordType.ADMIT;
        }
    }

    /** {@code keys} is the ISAAC seed of an authentic client, null on the custom protocol. */
    record Login(int conn, String username, int clientVersion, int response, int[] keys) implements Rec {
        public RecordType type() {
            return RecordType.LOGIN;
        }

        @Override
        public boolean equals(Object o) {
            return o instanceof Login l
                    && conn == l.conn
                    && username.equals(l.username)
                    && clientVersion == l.clientVersion
                    && response == l.response
                    && Arrays.equals(keys, l.keys);
        }

        @Override
        public int hashCode() {
            return conn * 31 + username.hashCode();
        }

        @Override
        public String toString() {
            return "Login[conn=" + conn + ", username=" + username + ", clientVersion=" + clientVersion
                    + ", response=" + response + ", keys=" + Arrays.toString(keys) + "]";
        }
    }

    record Join(int conn, long tick, int serverIndex) implements Rec {
        public RecordType type() {
            return RecordType.JOIN;
        }
    }

    /** {@code unregisterTick} is {@link #NO_TICK} when the player was never unregistered. */
    record Logout(String username, long unregisterTick, long removalTick, String thread, boolean inTick)
            implements Rec {
        public RecordType type() {
            return RecordType.LOGOUT;
        }
    }

    /** {@code width} is 0 when no session ID was sent, else 4 or 8 bytes. */
    record SessionId(int conn, long value, int width) implements Rec {
        public RecordType type() {
            return RecordType.SESSION_ID;
        }
    }

    /** A host call; each arg is null, a Boolean, a Long or a String. */
    record Host(String call, List<Object> args, long tick, boolean inTick, String thread) implements Rec {
        public Host {
            args = java.util.Collections.unmodifiableList(new java.util.ArrayList<>(args));
        }

        public RecordType type() {
            return RecordType.HOST;
        }

        @Override
        public String toString() {
            StringBuilder s = new StringBuilder(call).append('(');
            for (int i = 0; i < args.size(); i++) {
                s.append(i == 0 ? "" : ", ").append(args.get(i));
            }
            return s.append(") tick ").append(tick).append(inTick ? " in-tick" : "").append(" on ").append(thread)
                    .toString();
        }
    }

    record Hook(long tick) implements Rec {
        public RecordType type() {
            return RecordType.HOOK;
        }
    }

    record Mark(String text) implements Rec {
        public RecordType type() {
            return RecordType.MARK;
        }
    }

    record Async(String kind, long tick, String detail) implements Rec {
        public RecordType type() {
            return RecordType.ASYNC;
        }
    }

    /** A saved character's schema-neutral digest, by category, written as the file closes. */
    record Saved(String username, int mask, long[] hashes) implements Rec {
        public RecordType type() {
            return RecordType.SAVED;
        }

        @Override
        public boolean equals(Object o) {
            return o instanceof Saved x && username.equals(x.username) && mask == x.mask && Arrays.equals(hashes, x.hashes);
        }

        @Override
        public int hashCode() {
            return username.hashCode() * 31 + Arrays.hashCode(hashes);
        }

        @Override
        public String toString() {
            return "Saved[" + username + ", mask " + Integer.toHexString(mask) + "]";
        }
    }

    /**
     * What one world of a deployment posted on the bus in tick {@code tick} (§10.11): the deployment contract's
     * encoding of its messages in order, compared byte for byte.
     */
    record Bus(long tick, byte[] messages) implements Rec {
        public RecordType type() {
            return RecordType.BUS;
        }

        @Override
        public boolean equals(Object o) {
            return o instanceof Bus b && tick == b.tick && Arrays.equals(messages, b.messages);
        }

        @Override
        public int hashCode() {
            return Long.hashCode(tick) * 31 + Arrays.hashCode(messages);
        }

        @Override
        public String toString() {
            return "Bus[tick " + tick + ", " + messages.length + " B]";
        }
    }

    record ChunkRef(long firstTick, long offset) {}

    /** No tick: a chunk with no TICK_START, a logout never unregistered. */
    long NO_TICK = Long.MIN_VALUE;

    /** {@code flags} are the header's, as of the close. */
    record End(String reason, long lastTick, String outcomeJson, int flags, List<ChunkRef> index) implements Rec {
        public End {
            index = List.copyOf(index);
        }

        public RecordType type() {
            return RecordType.END;
        }
    }

    /** A record type this reader does not know, kept so a newer file still reads. */
    record Unknown(int typeByte, byte[] payload) implements Rec {
        public RecordType type() {
            return RecordType.UNKNOWN;
        }

        @Override
        public boolean equals(Object o) {
            return o instanceof Unknown u && typeByte == u.typeByte && Arrays.equals(payload, u.payload);
        }

        @Override
        public int hashCode() {
            return typeByte * 31 + Arrays.hashCode(payload);
        }
    }
}
