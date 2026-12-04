package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Handoff;
import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.net.Connection;
import fastrsc.server.net.Frame;
import fastrsc.server.net.FrameDecoder;
import fastrsc.server.net.PacketFilter;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.protocol.ClientProfile;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * A login whose version has no protocol family is refused as a client to update,
 * a deliberate deviation (design §2, U63):
 * one byte 5 ({@code LoginResponse.CLIENT_UPDATED}) and the connection closed, on the custom framing and, after what
 * the handler wrote before its answer, on the authentic one. Upstream logs such a version in with a parser and a
 * generator no client of it speaks (Player.java:2485-2513, ActionSender.java:56-85). Each login goes as its wire bytes
 * through the connection's decoder to the login handler, as the pre-login pass hands it over, on a world with no server
 * around it and a store that records every call. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class NoFamilyLoginTest {

    private static final int[] KEYS = {0x11223344, -2, 0x7fffffff, 9};
    private static final int SESSION = 0x1357_9bdf;

    private static GameWorld world;
    private static RsaKeys rsa;

    private final List<String> storeCalls = new ArrayList<>();
    private final List<String> log = new ArrayList<>();
    private Logins logins;

    @BeforeAll
    static void world() throws Exception {
        world = TestWorld.of("uranium.conf");
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        KeyPair pair = g.generateKeyPair();
        rsa = new RsaKeys((RSAPublicKey) pair.getPublic(), (RSAPrivateKey) pair.getPrivate());
    }

    @BeforeEach
    void logins() {
        CharacterStore store = (CharacterStore) Proxy.newProxyInstance(CharacterStore.class.getClassLoader(),
                new Class<?>[] {CharacterStore.class}, (proxy, method, args) -> {
                    storeCalls.add(method.getName());
                    return CompletableFuture.failedFuture(new IllegalStateException("no store in this test"));
                });
        logins = new Logins(world, store, Handoff.waiting(world.notBuilt), SkillTable.of(world.config), false, 0, 0, 0,
                new Logins.OnlineCheck() {
                    @Override
                    public boolean online(long usernameHash) {
                        return false;
                    }

                    @Override
                    public int count() {
                        return 0;
                    }

                    @Override
                    public boolean atIndex(int index) {
                        return false;
                    }
                });
        logins.filter = new PacketFilter(world.config, world::gameTime, world::wallTime, line -> {});
        logins.log = log::add;
    }

    /** The custom framing: a version of no family, and a family's version that is no custom client's. */
    @Test
    void a_custom_framing_login_of_no_custom_version_is_answered_5_and_closed() throws Exception {
        for (int version : new int[] {61, 74, 180, 195, 235, 10000, 20000}) {
            ClientProfile profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
            assertTrue(profile == null || !profile.customClient(), version + " is no custom client's version");
            Wire wire = submit(customLogin(version));
            assertEquals(FrameDecoder.Client.CUSTOM, wire.client(), "the decoder marks the connection custom");
            wire.assertRefused("05", "custom framing, version " + version);
            assertNothingLoaded("custom framing, version " + version);
            assertTrue(log.getLast().contains("a custom client's login of version " + version + " has no protocol"),
                    log.toString());
        }
    }

    /** The authentic framing from 178 to 204, where the handler writes nothing before its answer. */
    @Test
    void an_authentic_login_of_178_to_204_without_a_family_is_answered_5_and_closed() throws Exception {
        for (int version : new int[] {178, 180, 195, 204}) {
            assertNull(ClientProfile.Family.of(version), version + " has no family");
            Wire wire = submit(oneByteLength(0, legacyLogin(version)));
            assertEquals(FrameDecoder.Client.UNKNOWN, wire.client(), "not known before its join");
            wire.assertRefused("05", "authentic framing, version " + version);
            assertNothingLoaded("authentic framing, version " + version);
            assertTrue(log.getLast().contains("an authentic client's login of version " + version + " has no protocol"),
                    log.toString());
        }
    }

    /** From 93 to 177 the handler's {@code 00} goes first (LoginPacketHandler.java:361). */
    @Test
    void an_authentic_login_of_93_to_177_without_a_family_is_answered_00_then_5_and_closed() throws Exception {
        for (int version : new int[] {93, 114, 136, 176}) {
            assertNull(ClientProfile.Family.of(version), version + " has no family");
            Wire wire = submit(twoByteLength(0, blocksLogin(version, SESSION)));
            assertEquals(FrameDecoder.Client.UNKNOWN, wire.client());
            wire.assertRefused("0005", "authentic framing, version " + version);
            assertNothingLoaded("authentic framing, version " + version);
        }
    }

    /**
     * A block that cannot be read, its session id not the first block's, is answered as upstream answers it whatever
     * the version: the {@code 00}, then {@code RegisterLoginResponse.UNSUCCESSFUL} (100) and the close
     * (LoginPacketHandler.java:398-401). The same bytes as upstream's, so nothing here departs from it.
     */
    @Test
    void a_failed_block_of_93_to_177_without_a_family_is_answered_00_100_and_closed() throws Exception {
        for (int version : new int[] {93, 114, 136, 176}) {
            assertNull(ClientProfile.Family.of(version), version + " has no family");
            Wire wire = submit(twoByteLength(0, blocksLogin(version, SESSION + 1)));
            assertEquals(FrameDecoder.Client.UNKNOWN, wire.client());
            wire.assertRefused("0064", "a failed block, version " + version);
            assertNothingLoaded("a failed block, version " + version);
        }
    }

    /** Below 93 the handler's {@code 00 00} goes first (LoginPacketHandler.java:429). */
    @Test
    void an_authentic_login_below_93_without_a_family_is_answered_00_00_then_5_and_closed() throws Exception {
        // The packet's length picks the layout and its protocol short the version: 61 on 34 bytes, 74 on 30.
        for (int[] c : new int[][] {{61, 4}, {74, 0}}) {
            assertNull(ClientProfile.Family.of(c[0]), c[0] + " has no family");
            Wire wire = submit(u16Length(0, retroLogin(c[0], c[1])));
            assertEquals(FrameDecoder.Client.UNKNOWN, wire.client());
            wire.assertRefused("000005", "authentic framing, version " + c[0]);
            assertNothingLoaded("authentic framing, version " + c[0]);
        }
    }

    /** The same fixture lets a version with a family through to the store, so the refusals above are told apart. */
    @Test
    void a_login_of_a_version_with_a_family_reaches_the_store() throws Exception {
        Wire custom = submit(customLogin(10010));
        assertEquals(FrameDecoder.Client.CUSTOM, custom.client());
        logins.runBetweenTicks();
        assertEquals(List.of("loadForLogin"), storeCalls, "the custom client's login is read");
        storeCalls.clear();
        submit(oneByteLength(0, legacyLogin(203)));
        logins.runBetweenTicks();
        assertEquals(List.of("loadForLogin"), storeCalls, "203's login is read");
    }

    /** The world's passes after a refusal: no store call, no join held, and nothing more written. */
    private void assertNothingLoaded(String what) {
        logins.runBetweenTicks();
        logins.tickDone();
        logins.runBetweenTicks();
        assertEquals(List.of(), storeCalls, what + ": the store is not asked");
        assertEquals(List.of(), logins.takeJoins(), what + ": no join is held");
    }

    /** Feeds the bytes to a fresh connection's decoder and hands its one frame to the login handler. */
    private Wire submit(byte[] bytes) {
        Wire wire = new Wire();
        List<Frame> frames = new ArrayList<>();
        wire.decoder.feed(bytes, bytes.length, false, frames::add);
        assertEquals(1, frames.size(), "one frame");
        Session s = new Session(wire);
        s.loginFrame = frames.getFirst();
        logins.submit(s, rsa);
        assertNull(s.player);
        wire.session = s;
        return wire;
    }

    /** The custom client's login with its password in the clear (LoginPacketHandler.java:476-535), then the uid. */
    private static byte[] customLogin(int version) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(0);
        d.writeInt(version);
        d.write("nofamily\n".getBytes(StandardCharsets.ISO_8859_1));
        if (version >= 10010) {
            d.writeByte(0);
        }
        d.write(String.format("%-20s\n", "password1").getBytes(StandardCharsets.ISO_8859_1));
        d.writeLong(7);
        return u16Length(0, b.toByteArray());
    }

    /** The login of 178 to 204 (LoginPacketHandler.java:234-273): the flag, a 0, the version, a short, an RSA block. */
    private static byte[] legacyLogin(int version) {
        byte[] text = "nofamily\npassword1\n".getBytes(StandardCharsets.ISO_8859_1);
        ByteBuffer plain = ByteBuffer.allocate(1 + 16 + 4 + text.length);
        plain.put((byte) 10);
        for (int k : KEYS) {
            plain.putInt(k);
        }
        plain.putInt(0x5eed);
        plain.put(text);
        ByteArrayOutputStream p = new ByteArrayOutputStream();
        p.write(0);
        p.write(0);
        p.write(version);
        p.write(0x12);
        p.write(0x34);
        p.writeBytes(encrypt(plain.array()));
        return p.toByteArray();
    }

    /** The login of 93 to 177 (LoginPacketHandler.java:316-361): the version, a refer id, the hash, 3 blocks. */
    private static byte[] blocksLogin(int version, int secondSession) {
        ByteArrayOutputStream p = new ByteArrayOutputStream();
        p.write(version >> 8);
        p.write(version);
        if (version > 135) {
            p.write(0);
            p.write(7);
        }
        p.writeBytes(ByteBuffer.allocate(8).putLong(Logins.usernameToHash("nofamily")).array());
        byte[] text = String.format("%-21s", "password1").getBytes(StandardCharsets.UTF_8);
        for (int i = 0; i < 3; i++) {
            ByteBuffer plain = ByteBuffer.allocate(15);
            plain.put((byte) 1).put((byte) 2).put((byte) 3).put((byte) 4);
            plain.putInt(i == 1 ? secondSession : SESSION).put(text, i * 7, 7);
            byte[] block = encrypt(plain.array());
            p.write(block.length);
            p.writeBytes(block);
        }
        p.writeBytes(new byte[] {9, 8, 7, 6});
        return p.toByteArray();
    }

    /** The login below 93 (LoginPacketHandler.java:403-429): the hash, the password on 20 bytes, the protocol short. */
    private static byte[] retroLogin(int protocol, int extra) {
        ByteBuffer b = ByteBuffer.allocate(30 + extra);
        b.putLong(Logins.usernameToHash("nofamily"));
        b.put(String.format("%-20s", "password1").getBytes(StandardCharsets.ISO_8859_1));
        b.putShort((short) protocol);
        return b.array();
    }

    private static byte[] encrypt(byte[] plain) {
        return new BigInteger(plain).modPow(rsa.exponent(), rsa.modulus()).toByteArray();
    }

    /** A u16 length counting the opcode, the opcode, the payload: the custom client's frame and the one below 93. */
    private static byte[] u16Length(int opcode, byte[] payload) {
        ByteBuffer b = ByteBuffer.allocate(3 + payload.length);
        b.putShort((short) (payload.length + 1)).put((byte) opcode).put(payload);
        return b.array();
    }

    /** An authentic frame under 160 bytes: the length, the payload's last byte, the opcode, the rest of the payload. */
    private static byte[] oneByteLength(int opcode, byte[] payload) {
        assertTrue(payload.length + 1 < 160, "a one-byte length");
        ByteBuffer b = ByteBuffer.allocate(2 + payload.length);
        b.put((byte) (payload.length + 1)).put(payload[payload.length - 1]).put((byte) opcode);
        b.put(payload, 0, payload.length - 1);
        return b.array();
    }

    /** An authentic frame of 160 bytes or more: the two-byte length, the opcode, the payload. */
    private static byte[] twoByteLength(int opcode, byte[] payload) {
        int length = payload.length + 1;
        assertTrue(length >= 160, "a two-byte length");
        ByteBuffer b = ByteBuffer.allocate(3 + payload.length);
        b.put((byte) (160 + (length >> 8))).put((byte) length).put((byte) opcode).put(payload);
        return b.array();
    }

    /** A connection that keeps what the world writes to it, and how much of it was written when the world closed it. */
    private static final class Wire implements Connection {
        final FrameDecoder decoder = new FrameDecoder();
        final ByteArrayOutputStream written = new ByteArrayOutputStream();
        int writtenAtClose = -1;
        Session session;

        /** Exactly {@code hex} written, then the close, and nothing after it; no player on the session. */
        void assertRefused(String hex, String what) {
            assertEquals(hex, HexFormat.of().formatHex(written.toByteArray()), what + ": what is written");
            assertEquals(written.size(), writtenAtClose, what + ": closed after its answer");
            assertNotNull(session);
            assertNull(session.player, what + ": no player");
        }

        @Override
        public FrameDecoder.Client client() {
            return decoder.client();
        }

        @Override
        public int ordinal() {
            return 0;
        }

        @Override
        public int clientPort() {
            return 40000;
        }

        @Override
        public String hostAddress() {
            return "127.0.0.1";
        }

        @Override
        public long acceptedNanos() {
            return 0;
        }

        @Override
        public long bytesHandled() {
            return 0;
        }

        @Override
        public boolean closed() {
            return false;
        }

        @Override
        public void write(byte[] bytes) {
            assertEquals(-1, writtenAtClose, "nothing is written after the close");
            written.writeBytes(bytes);
        }

        @Override
        public long bytesWritten() {
            return written.size();
        }

        @Override
        public boolean closing() {
            return writtenAtClose >= 0;
        }

        @Override
        public void close() {
            writtenAtClose = written.size();
        }

        @Override
        public void closeAfterWrites() {
            throw new AssertionError("only a logout closes after its writes");
        }

        @Override
        public void joined(boolean joined) {
            throw new AssertionError("no player joins");
        }

        @Override
        public void authentic(fastrsc.server.protocol.Isaac in, fastrsc.server.net.FrameReader.OpcodeCheck check) {
            throw new AssertionError("no player joins");
        }

        @Override
        public void plain(fastrsc.server.net.FrameReader.Framing framing) {
            throw new AssertionError("no player joins");
        }
    }
}
