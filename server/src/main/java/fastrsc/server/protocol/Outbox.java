package fastrsc.server.protocol;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/**
 * A player's outbound bytes for the tick: frames written in place, one after another, handed to the
 * connection's writer at once. Writes follow upstream's {@code PacketBuilder}. Game thread.
 *
 * <p>A frame is {@link #begin begun} with its opcode, its payload written, then {@link #end ended} in its family's
 * framing, or {@link #cancel cancelled}, which leaves nothing of it.
 *
 * <ul>
 *   <li>A custom client's frame is a u16 length that counts itself and the opcode (payload + 3,
 *       RSCProtocolEncoderMain.java:37-46), the opcode, the payload.
 *   <li>An ISAAC family's ({@link #authentic}) is the authentic framing (RSCProtocolEncoderMain.java:47-100): the length
 *       with the opcode, in one byte below 160, else two ({@code length / 256 + 160}, the low byte); below 160 the
 *       payload's last byte goes between the length and the opcode. The opcode is ISAAC-encoded as the frame is
 *       handed over ({@link #take}), as upstream's encoder runs as a packet is written: frames dropped before that
 *       ({@link #discard}) spend no value.
 *   <li>115 to 177's ({@link #plain}) is that framing with the opcode as it is (:101-140); 38 and 69's a u16 length of the
 *       opcode and the payload, the opcode, the payload (:141-151).
 * </ul>
 */
public final class Outbox {

    private byte[] buf = new byte[512];
    private int len;
    private int frameStart = -1;
    private int frameOpcode;
    /**
     * The bits written since {@link #startBits} and not yet a whole byte: the last {@link #pendingBits} of these,
     * oldest highest. Between {@code startBits} and {@link #finishBits} only bits are written, as every caller does.
     */
    private long bits;
    private int pendingBits;
    private int viewUpdates;
    private Generator generator = fastrsc.server.protocol.custom.Generator.INSTANCE;
    private Codecs.Framing framing = Codecs.Framing.CUSTOM;
    /** An ISAAC family's outbound cipher; null for any other. */
    private Isaac cipher;
    /** An ISAAC family's frames since the last take: where each opcode byte is, to encode at the take. */
    private int[] opcodeAt = new int[16];
    private int opcodes;
    private int lent;
    /** A buffer lent out and sent, to write into after the next {@link #lend}. */
    private final java.util.concurrent.atomic.AtomicReference<byte[]> spare = new java.util.concurrent.atomic.AtomicReference<>();

    private void room(int n) {
        if (len + n > buf.length) {
            buf = Arrays.copyOf(buf, Math.max(buf.length * 2, len + n));
        }
    }

    /**
     * From now on frames are an ISAAC family's (183 and up: 196 to 203, 235), their opcodes encoded with {@code out}
     * (RSCProtocolEncoderMain.java:47-100), and {@code family}'s generator writes them.
     */
    public void authentic(Isaac out, ClientProfile.Family family) {
        if (Codecs.framing(family) != Codecs.Framing.ISAAC) {
            throw new IllegalArgumentException(family + " does not frame with ISAAC");
        }
        this.cipher = out;
        this.framing = Codecs.Framing.ISAAC;
        // No ISAAC family's generator reads the world.
        this.generator = Codecs.generator(family, null);
    }

    /**
     * From now on frames are a family's without ISAAC (RSCProtocolEncoderMain.java:101-151): the authentic framing with
     * the opcode in the clear from 93 to 182, or a u16 length counting the opcode and the payload from 14 to 92; and
     * {@code generator} writes them.
     */
    public void plain(Codecs.Framing framing, Generator generator) {
        this.framing = framing;
        this.generator = generator;
    }

    /** What writes its frames now. */
    public Generator generator() {
        return generator;
    }

    /**
     * The longest frame, opcode and payload, the client's read buffer holds ({@code ClientProfile.maxPacketLength}); no
     * bound until {@link #bound}. A frame past it is never sent, a deliberate deviation (design §2, U258).
     */
    private int limit = Integer.MAX_VALUE;
    /** What a frame past {@link #limit} that nothing could fit is told to: a programming bug, a controlled stop. */
    private java.util.function.Consumer<String> oversized = why -> {
        throw new IllegalStateException(why);
    };
    /** Within {@link #fit}'s tries: a frame past the limit is dropped and noted in {@link #overflowed}. */
    private boolean fitting;
    private boolean overflowed;

    /**
     * From now on no frame passes {@code limit}, the client's read buffer: a list the client reads entry by entry is split
     * ({@link #entry}), a message sent cut ({@link Outbound#cut}), and a frame still past it, which only a programming
     * bug writes, is dropped unsent and told to {@code oversized}. A deliberate deviation (design §2, U258).
     */
    public void bound(int limit, java.util.function.Consumer<String> oversized) {
        this.limit = limit;
        this.oversized = oversized;
    }

    /** The client's read buffer, as {@link #bound} set it. */
    public int limit() {
        return limit;
    }

    /** {@code p} as the client's generator writes it; nothing where it sends nothing. */
    public void send(Outbound p) {
        if (limit == Integer.MAX_VALUE || frameStart >= 0) {
            generator.send(p, this);
            return;
        }
        fit(p);
    }

    /**
     * {@code p}'s frames, each within the client's buffer: {@code p} whole when it fits, else cut to the most of its text
     * or list that does ({@link Outbound#cut}), a deliberate deviation (design §2, U258). One that cannot be cut to fit
     * is a programming bug.
     */
    private void fit(Outbound p) {
        if (tryFit(p)) {
            return;
        }
        int lo = 0;
        int hi = p.extent() - 1;
        Outbound best = null;
        while (lo <= hi) {
            int mid = (lo + hi) >>> 1;
            Outbound cut = p.cut(mid);
            if (cut == null) {
                break;
            }
            Mark m = mark();
            if (tryFit(cut)) {
                rollBack(m);
                best = cut;
                lo = mid + 1;
            } else {
                hi = mid - 1;
            }
        }
        if (best == null) {
            oversized.accept("a " + p.getClass().getSimpleName() + " past the client's " + limit + " bytes, which no cut fits");
            return;
        }
        generator.send(best, this);
    }

    /** {@code p} written when every frame of it fits the client's buffer; whether it did, nothing of it left when not. */
    private boolean tryFit(Outbound p) {
        Mark m = mark();
        fitting = true;
        overflowed = false;
        try {
            generator.send(p, this);
        } finally {
            fitting = false;
        }
        if (overflowed) {
            rollBack(m);
            return false;
        }
        return true;
    }

    /**
     * The tutorial and black hole flags as the client was last told them (Player.sendOnTutorial, sendOnBlackHole), which
     * it holds until told again: a map link's seed carries them (fastrsc.server.player.ClientState).
     * A deliberate deviation (design §2, D-map-link).
     */
    public boolean toldOnTutorial;
    public boolean toldOnBlackHole;

    /**
     * {@link #send} of {@code p}, a message every generator sends as its one frame, whose payload a generator writes
     * from the message alone: the payload this client's generator wrote for an equal message into another outbox is
     * copied from {@code kept}, and one written here is kept there.
     */
    public void send(Outbound.ServerMessage p, Kept kept) {
        int opcode = generator.opcode(p);
        if (opcode < 0) {
            generator.send(p, this);
            return;
        }
        Generator writer = generator.messageWriter();
        byte[] payload = kept.payload(writer, p);
        begin(opcode);
        if (payload != null) {
            write(payload);
            endWithin(p);
            return;
        }
        int from = len;
        if (!generator.write(p, this)) {
            cancel();
            return;
        }
        if (len - frameStart - 2 > limit) {
            endWithin(p);
            return;
        }
        kept.keep(writer, p, Arrays.copyOfRange(buf, from, len));
        end();
    }

    /** Ends {@code p}'s frame, or sends it cut when it is past the client's buffer (design §2, U258). */
    private void endWithin(Outbound.ServerMessage p) {
        if (len - frameStart - 2 > limit) {
            cancel();
            fit(p);
            return;
        }
        end();
    }

    /** The payloads {@link #send(Outbound.ServerMessage, Kept)} wrote, by {@link Generator#messageWriter} and message. Game thread. */
    public static final class Kept {
        private Generator[] generators = new Generator[4];
        private Outbound.ServerMessage[] messages = new Outbound.ServerMessage[4];
        private byte[][] payloads = new byte[4][];
        private int n;

        private byte[] payload(Generator g, Outbound.ServerMessage m) {
            for (int i = 0; i < n; i++) {
                if (generators[i] == g && (messages[i] == m || messages[i].equals(m))) {
                    return payloads[i];
                }
            }
            return null;
        }

        private void keep(Generator g, Outbound.ServerMessage m, byte[] payload) {
            if (n == generators.length) {
                generators = Arrays.copyOf(generators, n * 2);
                messages = Arrays.copyOf(messages, n * 2);
                payloads = Arrays.copyOf(payloads, n * 2);
            }
            generators[n] = g;
            messages[n] = m;
            payloads[n++] = payload;
        }

        /** Payloads kept, for the tests. */
        int size() {
            return n;
        }
    }

    /**
     * A {@link Outbound.Built} of {@code opcode} whose payload is still being made on another thread: its frame goes
     * here, after the frames written so far and before those written next, once {@link #take} or {@link #lend}, which
     * wait for it, hand the tick's bytes over. Only a custom client's frame, unrecorded and between frames, waits so;
     * any other is written now, its payload awaited here.
     */
    public void sendLater(int opcode, java.util.concurrent.CompletableFuture<byte[]> payload) {
        if (payload.isDone() || generator != fastrsc.server.protocol.custom.Generator.INSTANCE || framing != Codecs.Framing.CUSTOM
                || cipher != null || recorder != null || frameStart >= 0) {
            send(new Outbound.Built(opcode, payload.join()));
            return;
        }
        if (opcode == 79) {
            viewUpdates++;
        }
        later.add(new Later(len, opcode, payload));
    }

    /** A frame {@link #sendLater} put off: where it goes, before the byte then at {@code at}. */
    private record Later(int at, int opcode, java.util.concurrent.CompletableFuture<byte[]> payload) {}

    private final java.util.ArrayList<Later> later = new java.util.ArrayList<>();

    /** The frames put off, each where it goes, in the custom framing {@link #end} writes: a u16 of payload + 3, the opcode. */
    private void splice() {
        if (later.isEmpty()) {
            return;
        }
        byte[][] payloads = new byte[later.size()][];
        int extra = 0;
        for (int i = 0; i < payloads.length; i++) {
            payloads[i] = later.get(i).payload.join();
            if (payloads[i].length + 1 > limit) {
                oversized.accept("a frame of opcode " + later.get(i).opcode + " and " + (payloads[i].length + 1)
                        + " bytes, past the client's " + limit);
                payloads[i] = null;
                continue;
            }
            extra += payloads[i].length + 3;
        }
        byte[] out = new byte[Math.max(buf.length, len + extra)];
        int from = 0;
        int to = 0;
        for (int i = 0; i < payloads.length; i++) {
            Later l = later.get(i);
            System.arraycopy(buf, from, out, to, l.at - from);
            to += l.at - from;
            from = l.at;
            if (payloads[i] == null) {
                continue;
            }
            int size = payloads[i].length + 3;
            out[to] = (byte) (size >> 8);
            out[to + 1] = (byte) size;
            out[to + 2] = (byte) l.opcode;
            System.arraycopy(payloads[i], 0, out, to + 3, payloads[i].length);
            to += size;
        }
        System.arraycopy(buf, from, out, to, len - from);
        buf = out;
        len += extra;
        later.clear();
    }

    /** Starts a frame of {@code opcode}; its payload follows. */
    public void begin(int opcode) {
        room(3);
        frameStart = len;
        frameOpcode = opcode;
        buf[len + 2] = (byte) opcode;
        len += 3;
    }

    /** With {@code want_pcap_logging}, the session's recording, which every frame ended is put in; else null. */
    public fastrsc.server.net.Pcap.Recorder recorder;

    /**
     * Where a copy of the bytes each {@link #take} and {@link #lend} hand over goes, an ISAAC family's opcodes still in
     * the clear: a map link's owner tap (docs/2026-11-24-world-map.md §7.5); null for none. It reads the bytes and
     * changes none. A deliberate deviation (design §2, D-map-link).
     */
    public Tap tap;

    /** {@link #tap}'s side: handed the bytes, {@code length} of {@code bytes}, before they are encoded and sent. */
    public interface Tap {
        void sent(byte[] bytes, int length);
    }

    /**
     * Ends the frame begun, in the client's framing. A frame past the client's buffer is dropped, never sent: within
     * {@link #fit}'s tries it is noted, and anywhere else it is a programming bug, a deliberate deviation (design §2, U258).
     */
    public void end() {
        if (len - frameStart - 2 > limit) {
            int length = len - frameStart - 2;
            int opcode = frameOpcode;
            cancel();
            pendingBits = 0;
            if (fitting) {
                overflowed = true;
                return;
            }
            oversized.accept("a frame of opcode " + opcode + " and " + length + " bytes, past the client's " + limit);
            return;
        }
        if (frameOpcode == 79) {
            viewUpdates++;
        }
        int fs = frameStart;
        if (recorder != null) {
            recorder.sent(frameOpcode, buf, fs + 3, len - fs - 3);
        }
        frameStart = -1;
        if (framing == Codecs.Framing.CUSTOM || framing == Codecs.Framing.U16) {
            // Custom: the frame's own size; u16: the opcode and the payload. Either truncated to 16 bits.
            int size = framing == Codecs.Framing.CUSTOM ? len - fs : len - fs - 2;
            buf[fs] = (byte) (size >> 8);
            buf[fs + 1] = (byte) size;
            return;
        }
        int packetLength = len - fs - 3 + 1;
        int at;
        if (packetLength >= 160) {
            buf[fs] = (byte) (packetLength / 256 + 160);
            buf[fs + 1] = (byte) packetLength;
            at = fs + 2;
        } else if (packetLength == 1) {
            buf[fs] = 1;
            buf[fs + 1] = buf[fs + 2];
            len = fs + 2;
            at = fs + 1;
        } else {
            buf[fs] = (byte) packetLength;
            buf[fs + 1] = buf[len - 1];
            len--;
            at = fs + 2;
        }
        if (cipher == null) {
            return;
        }
        if (opcodes == opcodeAt.length) {
            opcodeAt = Arrays.copyOf(opcodeAt, opcodes * 2);
        }
        opcodeAt[opcodes++] = at;
    }

    /**
     * After an entry of a frame its client reads entry by entry, each applied on its own and nothing before the first,
     * the entry written from {@code from} on: one that takes the frame past {@code limit}, the client's buffer, goes first in another
     * frame of the same opcode, the one before it ended. A deliberate deviation (design §2, U258).
     */
    public void entry(int from, int limit) {
        if (len - frameStart - 2 <= limit || from <= frameStart + 3) {
            return;
        }
        int opcode = frameOpcode;
        byte[] e = Arrays.copyOfRange(buf, from, len);
        len = from;
        end();
        begin(opcode);
        write(e);
    }

    /** Drops the frame begun and everything written into it. */
    public void cancel() {
        len = frameStart;
        frameStart = -1;
    }

    /** Drops the frame begun, if one is: what a failed writer left. */
    public void dropFrame() {
        if (frameStart >= 0) {
            cancel();
        }
        pendingBits = 0;
    }

    /** Where the next byte goes. */
    public int position() {
        return len;
    }

    /** The frame begun so far as its client reads it: the opcode and the payload. */
    public int frameLength() {
        return len - frameStart - 2;
    }

    /** Drops what the frame begun holds from {@code position} on, a byte boundary within its payload. */
    public void truncate(int position) {
        if (position < frameStart + 3 || position > len) {
            throw new IllegalArgumentException("truncating to " + position + " in a frame from " + frameStart + " to " + len);
        }
        len = position;
    }

    /** Writes a short at {@code at}, within the frame begun, over what is there. */
    public void putShort(int at, int v) {
        buf[at] = (byte) (v >> 8);
        buf[at + 1] = (byte) v;
    }

    /** Copies the {@code n} bytes written from {@code from} on into {@code dst}. */
    public void copy(int from, int n, byte[] dst) {
        System.arraycopy(buf, from, dst, 0, n);
    }

    /** Raw bytes outside any frame: the login answer, a prebuilt frame. */
    public void raw(byte[] b) {
        write(b);
    }

    public boolean isEmpty() {
        return len == 0 && later.isEmpty();
    }

    /**
     * Whether a frame of wire opcode 79 was written since the last take, which ends a lockstep bundle: the reference
     * counts the packets of id 79, whatever the family sends as 79 (reference Player.java:2591-2612), the NPC update
     * for custom, 203 and 235, the world info for 196, the equipment stats for 198, a wrong sleep word for 199, and no
     * packet at all for 201 and 202.
     */
    public boolean sentViewUpdate() {
        return viewUpdates > 0;
    }

    /** Empty again, whatever was written and not taken; the buffer is kept. */
    public Outbox reset() {
        later.clear();
        len = 0;
        frameStart = -1;
        pendingBits = 0;
        viewUpdates = 0;
        opcodes = 0;
        return this;
    }

    /** Everything written since the last take, an ISAAC family's opcodes encoded in order, and empty again. */
    public byte[] take() {
        splice();
        if (tap != null) {
            tap.sent(buf, len);
        }
        for (int i = 0; i < opcodes; i++) {
            int at = opcodeAt[i];
            buf[at] = (byte) cipher.encode(buf[at] & 0xFF);
        }
        opcodes = 0;
        byte[] out = Arrays.copyOf(buf, len);
        len = 0;
        viewUpdates = 0;
        return out;
    }

    /**
     * {@link #take} without the copy: the buffer itself, its first {@link #lent} bytes the tick's, and the outbox
     * writes into another from now on, the one {@link #giveBack} last had back, or a new one.
     */
    public byte[] lend() {
        splice();
        if (tap != null) {
            tap.sent(buf, len);
        }
        for (int i = 0; i < opcodes; i++) {
            int at = opcodeAt[i];
            buf[at] = (byte) cipher.encode(buf[at] & 0xFF);
        }
        opcodes = 0;
        byte[] out = buf;
        lent = len;
        recent = Math.max(len, recent - (recent >> 6));
        int fits = Math.max(512, recent * 2);
        byte[] next = spare.getAndSet(null);
        if (next == null || next.length > fits * 4) {
            next = new byte[out.length > fits * 4 ? fits : out.length];
        }
        buf = next;
        len = 0;
        viewUpdates = 0;
        return out;
    }

    /**
     * The largest length {@link #lend} handed out lately, decaying by a 64th at each: a buffer more than eight times it
     * is let go, so what a crowd seen for a few ticks grew goes back.
     */
    private int recent;

    /** How many bytes of the buffer {@link #lend} handed out are the tick's. */
    public int lent() {
        return lent;
    }

    /** A buffer {@link #lend} handed out, once it is sent and no longer read; any thread. */
    public final java.util.function.Consumer<byte[]> giveBack = b -> spare.compareAndSet(null, b);

    /** Where an outbox stood, between frames: {@link #rollBack} drops what was written after. */
    public record Mark(int len, int later, int opcodes, int viewUpdates) {}

    /** Where it stands now, between frames. */
    public Mark mark() {
        if (frameStart >= 0) {
            throw new IllegalStateException("a mark within a frame");
        }
        return new Mark(len, later.size(), opcodes, viewUpdates);
    }

    /** Back to {@code m}: what was written since is dropped, unsent. */
    public void rollBack(Mark m) {
        if (frameStart >= 0 || len < m.len() || later.size() < m.later()) {
            throw new IllegalStateException("a roll back within a frame or past a take");
        }
        len = m.len();
        later.subList(m.later(), later.size()).clear();
        opcodes = m.opcodes();
        viewUpdates = m.viewUpdates();
    }

    /** Drops everything written since the last take, as upstream drops packets a closing channel never writes. */
    public void discard() {
        later.clear();
        opcodes = 0;
        len = 0;
        viewUpdates = 0;
    }

    public Outbox writeByte(int v) {
        room(1);
        buf[len++] = (byte) v;
        return this;
    }

    public Outbox writeShort(int v) {
        room(2);
        buf[len++] = (byte) (v >> 8);
        buf[len++] = (byte) v;
        return this;
    }

    public Outbox writeInt(int v) {
        room(4);
        buf[len++] = (byte) (v >> 24);
        buf[len++] = (byte) (v >> 16);
        buf[len++] = (byte) (v >> 8);
        buf[len++] = (byte) v;
        return this;
    }

    public Outbox writeLong(long v) {
        writeInt((int) (v >> 32));
        return writeInt((int) v);
    }

    public Outbox write(byte[] b) {
        return write(b, 0, b.length);
    }

    /** The {@code n} bytes {@code src} holds from {@code from} on. */
    public Outbox writeFrom(Outbox src, int from, int n) {
        return write(src.buf, from, n);
    }

    public Outbox write(byte[] b, int off, int n) {
        room(n);
        System.arraycopy(b, off, buf, len, n);
        len += n;
        return this;
    }

    /** {@code PacketBuilder.writeString}: the bytes, then a newline (PacketBuilder.java:166-170). */
    public Outbox writeString(String s) {
        writeUtf8(s);
        return writeByte(10);
    }

    /** {@code PacketBuilder.writeZeroQuotedString}: a zero, the bytes, a zero (PacketBuilder.java:309-313). */
    public Outbox writeZeroQuoted(String s) {
        writeByte(0);
        writeUtf8(s);
        return writeByte(0);
    }

    /** {@code s.getBytes(UTF_8)}: an ASCII string's chars as they are, written in place; any other string encoded. */
    private void writeUtf8(String s) {
        int n = s.length();
        room(n);
        byte[] b = buf;
        int at = len;
        for (int i = 0; i < n; i++) {
            char c = s.charAt(i);
            if (c >= 0x80) {
                write(s.getBytes(StandardCharsets.UTF_8));
                return;
            }
            b[at + i] = (byte) c;
        }
        len = at + n;
    }

    /**
     * {@code PacketBuilder.writeUnsignedShortInt}: a short when it fits, else an int with the top bit set
     * (PacketBuilder.java:96-103).
     */
    public Outbox writeUnsignedShortInt(int value) {
        value &= Integer.MAX_VALUE;
        if (value <= Short.MAX_VALUE) {
            return writeShort(value);
        }
        return writeInt(Integer.MIN_VALUE + value);
    }

    /**
     * {@code PacketBuilder.writeUnsignedByteInt}: a byte below 128, else an int with the top bit set
     * (PacketBuilder.java:111-118).
     */
    public Outbox writeUnsignedByteInt(int value) {
        value &= Integer.MAX_VALUE;
        if (value < 128) {
            return writeByte(value);
        }
        return writeInt(Integer.MIN_VALUE + value);
    }

    /** {@code PacketBuilder.startBitAccess} (PacketBuilder.java:186-189): bits from the next byte on. */
    public Outbox startBits() {
        pendingBits = 0;
        return this;
    }

    /**
     * {@code PacketBuilder.writeBits} (PacketBuilder.java:208-241): the value's low {@code numBits} bits, most
     * significant first, each byte written once it is whole. Upstream ORs them into bytes past the writer index,
     * which are zero, so the bytes are the bits in order.
     */
    public Outbox writeBits(int value, int numBits) {
        if (numBits < 1 || numBits > 32) {
            throw new IllegalArgumentException("invalid number of bits " + numBits);
        }
        bits = bits << numBits | value & (-1L >>> (64 - numBits));
        int n = pendingBits + numBits;
        if (n >= 8) {
            room(n >> 3);
            do {
                n -= 8;
                buf[len++] = (byte) (bits >>> n);
            } while (n >= 8);
        }
        pendingBits = n;
        return this;
    }

    /** {@code PacketBuilder.finishBitAccess} (PacketBuilder.java:196-199): the last byte's bits, zeros after them. */
    public Outbox finishBits() {
        if (pendingBits > 0) {
            room(1);
            buf[len++] = (byte) (bits << (8 - pendingBits));
            pendingBits = 0;
        }
        return this;
    }
}
