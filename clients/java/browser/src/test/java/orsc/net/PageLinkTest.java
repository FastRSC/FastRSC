package orsc.net;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import openrsc.botlink.Wire;
import org.junit.jupiter.api.Test;

class PageLinkTest {

    private static final String TOKEN = "page-link-test-token";
    private static final byte[] CONFIGS = {0, 6, 19, 'c', 'f', 'g'};

    private long now = 1_000;
    private final List<FakeSocket> sockets = new ArrayList<>();
    private final PageLink link = new PageLink("wss://example.org/ws/1", TOKEN, 1, url -> {
        FakeSocket s = new FakeSocket();
        sockets.add(s);
        return s;
    }, () -> now);

    /** A WebSocket whose sent bytes are read back as the server reads them. */
    private static final class FakeSocket implements PageLink.WebSocket {
        final List<Wire.Reader.Frame> frames = new ArrayList<>();
        final Wire.Reader reader = new Wire.Reader(Wire.MAX_FRAME);
        boolean preambleRead;
        boolean closed;

        @Override
        public void send(byte[] b) {
            int off = 0;
            if (!preambleRead) {
                assertArrayEquals(Wire.preamble(), java.util.Arrays.copyOf(b, 5), "the preamble first");
                preambleRead = true;
                off = 5;
            }
            try {
                reader.feed(b, off, b.length - off, frames::add);
            } catch (IOException e) {
                throw new AssertionError(e);
            }
        }

        @Override
        public void close() {
            closed = true;
        }

        Wire.Reader.Frame take(int type) {
            for (int i = 0; i < frames.size(); i++) {
                Wire.Reader.Frame f = frames.get(i);
                if (!f.data() && f.type() == type) {
                    frames.remove(i);
                    return f;
                }
            }
            throw new AssertionError("no control frame " + type + " in " + frames.size());
        }

        byte[] data(int channel) {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            frames.removeIf(f -> {
                if (f.data() && f.channel() == channel) {
                    b.writeBytes(f.payload());
                    return true;
                }
                return false;
            });
            return b.toByteArray();
        }
    }

    private FakeSocket last() {
        return sockets.get(sockets.size() - 1);
    }

    private void welcome(FakeSocket s) {
        link.up(s);
        Wire.In hello = new Wire.In(s.take(Wire.HELLO).payload());
        try {
            assertEquals(PageLink.CLIENT, hello.str());
            assertEquals(TOKEN, hello.str(), "the token, once, in HELLO");
            assertEquals(0, hello.uvInt(), "no zstd offered");
            assertEquals(0, hello.u8());
        } catch (IOException e) {
            throw new AssertionError(e);
        }
        link.received(s, new Wire.Out().uv(2).uv(0).str("realm").uv(1).uv(1).uv(256).uv(Wire.MAX_FRAME).uv(32).uv(15).uv(30)
                .bytes(CONFIGS).control(Wire.WELCOME));
    }

    private PageLink.Socket connected() {
        PageLink.Socket c = link.socket();
        if (c.connecting()) {
            welcome(last());
        }
        assertFalse(c.connecting());
        assertFalse(c.refused());
        return c;
    }

    private static byte[] read(PageLink.Socket c) {
        byte[] b = new byte[c.available()];
        assertEquals(b.length, Math.max(0, c.read(b, 0, b.length)));
        return b;
    }

    private static byte[] frame(int opcode, byte[] payload) {
        byte[] f = new byte[payload.length + 3];
        f[0] = (byte) ((payload.length + 1) >> 8);
        f[1] = (byte) (payload.length + 1);
        f[2] = (byte) opcode;
        System.arraycopy(payload, 0, f, 3, payload.length);
        return f;
    }

    private static byte[] login(int version, String name) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(0);
        d.writeInt(version);
        d.write((name + "\n").getBytes(StandardCharsets.ISO_8859_1));
        d.writeByte(1);
        d.writeShort(32);
        d.write(new byte[32]);
        d.writeShort(16);
        d.write(new byte[16]);
        d.writeLong(77);
        d.write(new byte[] {9, 8, 7});
        return frame(0, b.toByteArray());
    }

    private static void send(PageLink.Socket c, byte[] b) {
        c.write(b, 0, b.length);
    }

    /** The custom frame the world sends: a u16 length counting itself and the opcode. */
    private static byte[] worldFrame(int opcode, int... body) {
        byte[] f = new byte[body.length + 3];
        f[0] = 0;
        f[1] = (byte) f.length;
        f[2] = (byte) opcode;
        for (int i = 0; i < body.length; i++) {
            f[3 + i] = (byte) body[i];
        }
        return f;
    }

    /** A logged-in socket on channel 1. */
    private PageLink.Socket loggedIn() throws IOException {
        PageLink.Socket c = connected();
        send(c, login(10010, "Some_Name"));
        Wire.In open = new Wire.In(last().take(Wire.OPEN).payload());
        int channel = open.uvInt();
        link.received(last(), new Wire.Out().uv(channel).u8(0).u8(0x40).uv(0).control(Wire.OPENED));
        assertArrayEquals(new byte[] {0x40}, read(c));
        return c;
    }

    @Test
    void the_configs_request_is_answered_with_welcomes_configs_then_the_socket_ends() {
        PageLink.Socket c = link.socket();
        assertTrue(c.connecting(), "waits for the link");
        welcome(last());
        assertFalse(c.connecting());
        send(c, new byte[] {0, 1, 19});
        assertArrayEquals(CONFIGS, read(c));
        assertEquals(-1, c.read(new byte[1], 0, 1));
        assertTrue(last().frames.isEmpty(), "no channel for the configs");
        PageLink.Socket again = link.socket();
        assertFalse(again.connecting(), "the link is kept for the next socket");
        assertEquals(1, sockets.size());
    }

    @Test
    void a_login_opens_a_channel_whose_opened_code_is_the_answer_and_frames_go_whole_both_ways() throws IOException {
        PageLink.Socket c = connected();
        byte[] early = frame(5, new byte[] {1, 2});
        ByteArrayOutputStream both = new ByteArrayOutputStream();
        both.writeBytes(login(10010, "Some_Name"));
        both.writeBytes(early);
        send(c, both.toByteArray());
        Wire.In open = new Wire.In(last().take(Wire.OPEN).payload());
        int channel = open.uvInt();
        assertEquals(1, open.uvInt(), "the page's world");
        assertEquals(10010, open.uvInt());
        assertEquals("Some Name", open.str(), "the name as the world sanitizes it");
        assertEquals(77, open.i64());
        assertArrayEquals(new byte[] {9, 8, 7}, open.bytes());
        assertEquals(0, open.uvInt(), "a fresh login");
        assertEquals(0, last().data(channel).length, "frames after the login wait for OPENED");

        link.received(last(), new Wire.Out().uv(channel).u8(0).u8(0x40).uv(0).control(Wire.OPENED));
        assertArrayEquals(new byte[] {0x40}, read(c));
        assertArrayEquals(early, last().data(channel));

        byte[] f = worldFrame(50, 1, 2, 3);
        link.received(last(), Wire.frame(Wire.dataHead(channel), java.util.Arrays.copyOf(f, 2)));
        assertEquals(0, c.available(), "a frame goes to the client whole");
        link.received(last(), Wire.frame(Wire.dataHead(channel), java.util.Arrays.copyOfRange(f, 2, f.length)));
        assertArrayEquals(f, read(c));

        byte[] walk = frame(16, new byte[] {4, 5, 6});
        send(c, walk);
        assertArrayEquals(walk, last().data(channel));

        c.close();
        assertEquals(channel, new Wire.In(last().take(Wire.CLOSE).payload()).uvInt(), "the client's leaving");
    }

    @Test
    void a_refused_open_is_answered_with_its_code_and_the_socket_ends() throws IOException {
        PageLink.Socket c = connected();
        send(c, login(10010, "someone"));
        int channel = new Wire.In(last().take(Wire.OPEN).payload()).uvInt();
        link.received(last(), new Wire.Out().uv(channel).u8(1).u8(3).uv(0).control(Wire.OPENED));
        assertArrayEquals(new byte[] {3}, read(c));
        assertEquals(-1, c.read(new byte[1], 0, 1));
    }

    @Test
    void a_client_of_another_family_is_told_the_client_was_updated() throws IOException {
        PageLink.Socket c = connected();
        send(c, login(20001, "someone"));
        assertArrayEquals(new byte[] {5}, read(c));
        assertEquals(-1, c.read(new byte[1], 0, 1));
        assertTrue(last().frames.isEmpty());
    }

    @Test
    void the_worlds_close_delivers_what_it_sent_then_ends_the_socket() throws IOException {
        PageLink.Socket c = loggedIn();
        byte[] logout = worldFrame(4);
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        b.writeBytes(Wire.frame(Wire.dataHead(1), logout));
        b.writeBytes(new Wire.Out().uv(1).u8(0).control(Wire.CLOSED));
        link.received(last(), b.toByteArray());
        assertArrayEquals(logout, read(c));
        assertEquals(-1, c.read(new byte[1], 0, 1));
        c.close();
        assertTrue(last().frames.isEmpty(), "no CLOSE after the world's CLOSED");
    }

    @Test
    void a_lost_link_is_opened_again_and_the_channel_reattached_unseen() throws IOException {
        PageLink.Socket c = loggedIn();
        FakeSocket first = last();
        link.received(first, Wire.frame(Wire.dataHead(1), new byte[] {0, 9}));
        link.down(first);
        byte[] meanwhile = frame(16, new byte[] {1});
        send(c, meanwhile);
        assertEquals(0, c.available());
        assertEquals(1, sockets.size(), "the reopen waits its backoff");
        now += 250;
        link.tick();
        assertEquals(2, sockets.size());
        welcome(last());
        Wire.In open = new Wire.In(last().take(Wire.OPEN).payload());
        int channel = open.uvInt();
        open.uvInt();
        open.uvInt();
        open.str();
        open.i64();
        open.bytes();
        assertEquals(Wire.REATTACH_ONLY, open.uvInt(), "reattach only");
        link.received(last(), new Wire.Out().uv(channel).u8(0).u8(0x40).uv(0).control(Wire.OPENED));
        assertEquals(0, c.available(), "the reattach's answer is not the client's");
        assertArrayEquals(meanwhile, last().data(channel), "what the client sent meanwhile goes late");
        byte[] f = worldFrame(50, 7);
        link.received(last(), Wire.frame(Wire.dataHead(channel), f));
        assertArrayEquals(f, read(c), "the lost link's part of a frame dropped");
    }

    @Test
    void a_reattach_the_world_refuses_ends_the_socket_as_a_lost_connection() throws IOException {
        PageLink.Socket c = loggedIn();
        link.down(last());
        now += 250;
        link.tick();
        welcome(last());
        int channel = new Wire.In(last().take(Wire.OPEN).payload()).uvInt();
        link.received(last(), new Wire.Out().uv(channel).u8(1).u8(3).uv(0).control(Wire.OPENED));
        assertEquals(-1, c.read(new byte[1], 0, 1));
    }

    @Test
    void a_reattach_gives_up_after_four_hold_times() throws IOException {
        PageLink.Socket c = loggedIn();
        for (int i = 0; i < 100 && c.read(new byte[1], 0, 1) == 0; i++) {
            link.down(last());
            now += 5_000;
            link.tick();
        }
        assertEquals(-1, c.read(new byte[1], 0, 1));
        assertTrue(now - 1_000 >= 4 * 30_000, "not before four hold times");
    }

    @Test
    void no_pong_loses_the_link() throws IOException {
        PageLink.Socket c = loggedIn();
        now += PageLink.PROBE_MS;
        link.tick();
        last().take(Wire.PING);
        now += PageLink.ROUND_TRIP_MS + 1;
        link.tick();
        assertTrue(last().closed);
        assertEquals(0, c.read(new byte[1], 0, 1), "between links, not ended");
    }

    @Test
    void a_rejected_token_refuses_the_socket_and_a_new_token_signs_the_next_link_in() throws IOException {
        PageLink.Socket c = link.socket();
        link.up(last());
        link.received(last(), new Wire.Out().uv(Wire.ERROR_SESSION_REJECTED).str("sign in again").control(Wire.ERROR));
        assertTrue(c.refused(), "a connect that fails");
        assertTrue(link.socket().refused(), "not tried again on the same token");
        assertEquals(1, sockets.size());
        link.token("ZyXwVuTsRqPoNmLkJiHg");
        link.socket();
        assertEquals(2, sockets.size());
        link.up(last());
        Wire.In hello = new Wire.In(last().take(Wire.HELLO).payload());
        hello.str();
        assertEquals("ZyXwVuTsRqPoNmLkJiHg", hello.str());
    }

    @Test
    void a_token_rejected_after_welcome_answers_the_next_login_as_bad_credentials() throws IOException {
        PageLink.Socket c = loggedIn();
        link.received(last(), new Wire.Out().uv(Wire.ERROR_SESSION_REJECTED).str("revoked").control(Wire.ERROR));
        assertEquals(-1, c.read(new byte[1], 0, 1), "the website's sign-out ends the game");
        PageLink.Socket next = link.socket();
        assertFalse(next.refused());
        send(next, new byte[] {0, 1, 19});
        assertArrayEquals(CONFIGS, read(next));
        PageLink.Socket login = link.socket();
        send(login, login(10010, "Some_Name"));
        assertArrayEquals(new byte[] {3}, read(login));
    }

    @Test
    void a_new_token_while_logged_in_waits_for_the_logout() throws IOException {
        PageLink.Socket c = loggedIn();
        link.token("ZyXwVuTsRqPoNmLkJiHg");
        assertFalse(last().closed, "the link in use stays");
        c.close();
        assertTrue(last().closed, "let go once no channel is in use");
        link.socket();
        link.up(last());
        Wire.In hello = new Wire.In(last().take(Wire.HELLO).payload());
        hello.str();
        assertEquals("ZyXwVuTsRqPoNmLkJiHg", hello.str());
    }

    @Test
    void the_link_answers_pings_and_leaving_the_page_closes_each_channel() throws IOException {
        PageLink.Socket c = loggedIn();
        link.received(last(), new Wire.Out().uv(42).control(Wire.PING));
        assertEquals(42, new Wire.In(last().take(Wire.PONG).payload()).uv());
        link.leave();
        assertEquals(1, new Wire.In(last().take(Wire.CLOSE).payload()).uvInt());
        assertTrue(last().closed);
        assertEquals(-1, c.read(new byte[1], 0, 1));
    }
}
