package fastrsc.server.net;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * A launcher link a host carries in memory, the recorder's and the replay's (bot-transport §6.5): the client's bytes
 * handed in as written, preamble and HELLO first, each whole frame handled before the call returns; what the server
 * writes for it kept in the order written, each frame as it is made, with no batches and no compression, so that the
 * same frames in give the same bytes out. Its channels are a launcher link's in every other way.
 * A deliberate deviation (design §2, D-hosted-family).
 */
public final class MemoryLink implements BotTransport.Opener {

    private final BotTransport transport;
    private final String label;
    private final Map<Integer, BotChannel> channels = new ConcurrentHashMap<>();
    private final Set<Integer> closedByServer = ConcurrentHashMap.newKeySet();
    private final AtomicInteger opensInFlight = new AtomicInteger();
    /** The client's bytes not yet a whole frame. Under this. */
    private byte[] unread = new byte[0];
    private boolean preambled;
    private volatile boolean welcomed;
    private volatile String client = "";
    private volatile String sessionToken;
    private volatile byte[] sessionHash;
    private volatile long user;
    /** What the server wrote, not yet read, and all it wrote. Under {@link #written}. */
    private final ByteArrayOutputStream written = new ByteArrayOutputStream();
    private long bytesWritten;
    private volatile boolean ended;
    private volatile boolean closing;

    MemoryLink(BotTransport transport, int number) {
        this.transport = transport;
        this.label = "memory link " + number;
    }

    /** The client's {@code bytes}: each whole frame handled now, in order; a protocol error ends the link with ERROR. */
    public synchronized void feed(byte[] bytes) {
        if (ended) {
            return;
        }
        byte[] b = new byte[unread.length + bytes.length];
        System.arraycopy(unread, 0, b, 0, unread.length);
        System.arraycopy(bytes, 0, b, unread.length, bytes.length);
        int at = 0;
        try {
            if (!preambled) {
                if (b.length < 5) {
                    unread = b;
                    return;
                }
                for (int i = 0; i < 4; i++) {
                    if (b[i] != BotWire.PREAMBLE[i]) {
                        throw new BotWire.ProtocolException(BotWire.BAD_PREAMBLE, "not a bot transport link");
                    }
                }
                if (b[4] != BotWire.PROTOCOL) {
                    throw new BotWire.ProtocolException(BotWire.UNSUPPORTED, "protocol " + b[4] + " is not served");
                }
                preambled = true;
                at = 5;
            }
            for (int end; !ended && (end = frameEnd(b, at)) > 0; at = end) {
                BotWire.Frame f = BotWire.read(new java.io.ByteArrayInputStream(b, at, end - at), BotWire.MAX_FRAME);
                frame(f);
            }
            unread = java.util.Arrays.copyOfRange(b, at, b.length);
        } catch (BotWire.ProtocolException e) {
            fail(e.code, e.getMessage());
        } catch (IOException e) {
            fail(BotWire.PROTOCOL_ERROR, e.toString());
        }
    }

    /** Where the frame at {@code at} of {@code b} ends; 0 when it is not all there. */
    private static int frameEnd(byte[] b, int at) throws BotWire.ProtocolException {
        int i = at;
        long[] v = new long[1];
        for (int field = 0; field < 2; field++) {
            int shift = 0;
            v[0] = 0;
            while (true) {
                if (i >= b.length) {
                    return 0;
                }
                if (shift >= 64) {
                    throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "a varint past 64 bits");
                }
                byte c = b[i++];
                v[0] |= (long) (c & 0x7F) << shift;
                shift += 7;
                if (c >= 0) {
                    break;
                }
            }
        }
        if (v[0] > BotWire.MAX_FRAME) {
            throw new BotWire.ProtocolException(BotWire.TOO_LONG, "a frame of " + v[0] + " bytes, past " + BotWire.MAX_FRAME);
        }
        return b.length - i < v[0] ? 0 : i + (int) v[0];
    }

    private void frame(BotWire.Frame f) throws IOException {
        if (!welcomed) {
            if (f.data() || f.type() != BotWire.HELLO) {
                throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "HELLO first");
            }
            BotWire.In h = new BotWire.In(f.payload());
            client = h.str(256).replaceAll("[^\\x20-\\x7e]", "?");
            String session = h.str(64);
            byte[] hash = fastrsc.server.login.SessionTokens.digest(session);
            fastrsc.server.login.SessionTokens.Opens opens = fastrsc.server.login.SessionTokens.shaped(session)
                    ? transport.sessionKind(hash) : fastrsc.server.login.SessionTokens.Opens.of(fastrsc.server.login.SessionTokens.Kind.NONE);
            if (opens.kind() != fastrsc.server.login.SessionTokens.Kind.SESSION) {
                throw new BotWire.ProtocolException(BotWire.SESSION_REJECTED, "the session token is unknown, lapsed or revoked: sign in again");
            }
            sessionToken = session;
            sessionHash = hash;
            user = opens.user();
            welcomed = true;
            write(new BotWire.Out(512).frame(BotWire.control(BotWire.WELCOME), BotLink.welcomeBody(transport, 0)));
            return;
        }
        if (f.data()) {
            BotChannel c = channels.get(f.channel());
            if (c == null && closedByServer.contains(f.channel())) {
                return;
            }
            if (c == null || !c.received(this, f.channel(), f.payload())) {
                throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "DATA on channel " + f.channel() + ", not open");
            }
            return;
        }
        BotWire.In p = new BotWire.In(f.payload());
        switch (f.type()) {
            case BotWire.OPEN -> transport.open(this, p);
            case BotWire.CLOSE -> {
                int channel = p.uvInt(Integer.MAX_VALUE);
                BotChannel c = channels.remove(channel);
                if (c == null && closedByServer.contains(channel)) {
                    return;
                }
                if (c == null) {
                    throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "CLOSE of channel " + channel + ", not open");
                }
                c.detach(this, true);
                control(BotWire.CLOSED, new BotWire.Out(8).uv(channel).u8(BotWire.ANSWER));
            }
            case BotWire.PING -> control(BotWire.PONG, new BotWire.Out(10).uv(p.uv()));
            case BotWire.BATCH -> {
                long seq = p.uv();
                if (p.more() && (p.uv() & BotWire.ACK_WANTED) != 0) {
                    control(BotWire.ACK, new BotWire.Out(10).uv(seq));
                }
            }
            case BotWire.PONG -> {}
            case BotWire.ERROR -> lost();
            default -> throw new BotWire.ProtocolException(BotWire.PROTOCOL_ERROR, "control frame " + f.type() + " from a client");
        }
    }

    /** Ends the link with ERROR {@code code}, its last frame. */
    private void fail(int code, String text) {
        control(BotWire.ERROR, new BotWire.Out(64 + text.length()).uv(code).str(text));
        closing = true;
        lost();
    }

    /** The client closes the link: its channels detached in id order, as every socket lost at once. */
    public synchronized void lost() {
        if (ended) {
            return;
        }
        ended = true;
        List<Map.Entry<Integer, BotChannel>> held = new ArrayList<>(channels.entrySet());
        held.sort(Map.Entry.comparingByKey());
        channels.clear();
        for (Map.Entry<Integer, BotChannel> e : held) {
            e.getValue().detach(this, false);
        }
    }

    /** What the server wrote since the last call; null once the link has ended and all of it was read. */
    public byte[] read() {
        synchronized (written) {
            if (written.size() == 0 && (ended || closing)) {
                return null;
            }
            byte[] out = written.toByteArray();
            written.reset();
            return out;
        }
    }

    /** Every byte the server has written on it. */
    public long bytesWritten() {
        synchronized (written) {
            return bytesWritten;
        }
    }

    /** Whether the server has ended it. */
    public boolean closing() {
        return closing;
    }

    private void control(int type, BotWire.Out body) {
        write(new BotWire.Out(16 + body.size()).frame(BotWire.control(type), body));
    }

    private void write(BotWire.Out frame) {
        synchronized (written) {
            if (closing) {
                return;
            }
            written.write(frame.array(), 0, frame.size());
            bytesWritten += frame.size();
        }
    }

    @Override
    public void openSent() {
        opensInFlight.incrementAndGet();
    }

    @Override
    public void openAnswered() {
        opensInFlight.decrementAndGet();
    }

    @Override
    public void put(int id, BotChannel c) {
        channels.put(id, c);
    }

    @Override
    public void forget(int id, BotChannel c) {
        channels.remove(id, c);
    }

    @Override
    public void closeChannel(int id, BotChannel c, int reason) {
        if (channels.get(id) != c) {
            return;
        }
        closedByServer.add(id);
        if (channels.remove(id, c)) {
            control(BotWire.CLOSED, new BotWire.Out(8).uv(id).u8(reason));
        }
    }

    @Override
    public void held(BotTransport.World w, int id) {
        control(BotWire.HELD, new BotWire.Out(8).uv(id));
    }

    @Override
    public void opened(BotTransport.World w, int id, int status, int code, int retryAfterMs) {
        control(BotWire.OPENED, new BotWire.Out(16).uv(id).u8(status).u8(code).uv(retryAfterMs));
    }

    @Override
    public void data(BotChannel c, int id, byte[] b, int off, int len) {
        write(new BotWire.Out(len + 16).data(id, b, off, len));
    }

    @Override
    public String label() {
        return label;
    }

    @Override
    public String host() {
        return "127.0.0.1";
    }

    @Override
    public boolean tls() {
        return false;
    }

    @Override
    public String client() {
        return client;
    }

    @Override
    public void reopened(int channel) {
        closedByServer.remove(channel);
    }

    @Override
    public boolean has(int channel) {
        return channels.containsKey(channel);
    }

    @Override
    public int channels() {
        return channels.size();
    }

    @Override
    public int opensInFlight() {
        return opensInFlight.get();
    }

    @Override
    public boolean signingOut() {
        return false;
    }

    @Override
    public String sessionToken() {
        return sessionToken;
    }

    @Override
    public byte[] sessionHash() {
        return sessionHash;
    }

    @Override
    public long user() {
        return user;
    }
}
