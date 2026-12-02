package fastrsc.tools.rerecord;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.rrec.Rec;
import fastrsc.harness.wire.Frame;
import fastrsc.harness.wire.FrameIndex;
import fastrsc.harness.wire.Isaac;
import fastrsc.harness.wire.Opcodes;
import fastrsc.server.login.Logins;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.protocol.ChatCompression;
import java.io.ByteArrayOutputStream;
import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.util.Arrays;
import java.util.List;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Test;

class TranslationTest {

    private static Client235.Rsa rsa() throws Exception {
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        KeyPair p = g.genKeyPair();
        return new Client235.Rsa((RSAPublicKey) p.getPublic(), (RSAPrivateKey) p.getPrivate());
    }

    @Test
    void xteaUndoesAsTheServerDecrypts() {
        int[] keys = {1, -2, 0x7fffffff, 0x12345678};
        SplittableRandom r = new SplittableRandom(7);
        for (int len = 0; len <= 41; len++) {
            byte[] plain = new byte[len];
            r.nextBytes(plain);
            byte[] coded = Client235.xtea(plain, keys);
            assertArrayEquals(plain, Client235.xteaDecrypt(coded, keys), "length " + len);
            int whole = len / 8 * 8;
            assertArrayEquals(Arrays.copyOfRange(plain, whole, len), Arrays.copyOfRange(coded, whole, len), "the tail stays plain");
        }
    }

    /** The login payload as LoginPacketHandler.java:115-189 at 273e630b6 reads it. */
    @Test
    void theLoginReadsAsTheServerReadsIt() throws Exception {
        Client235.Rsa rsa = rsa();
        Client235.Secrets s = Client235.Secrets.draw(new SplittableRandom(42));
        byte[] p = Client235.loginPayload(false, "testbot1", "hunter2", s, rsa);
        ByteBuffer b = ByteBuffer.wrap(p);
        int info = b.get() & 0xFF;
        int info2 = b.get() & 0xFF;
        assertTrue((info == 0 || info == 1) && info2 == 0);
        int info3 = b.get() & 0xFF;
        assertEquals(0, info3, "read as a version above 204: the next short");
        assertEquals(235, info3 << 16 | b.getShort());
        byte[] rsaBlock = new byte[b.getShort() & 0xFFFF];
        b.get(rsaBlock);
        byte[] block = new BigInteger(rsaBlock).modPow(rsa.priv().getPrivateExponent(), rsa.priv().getModulus()).toByteArray();
        assertEquals(10, block[0]);
        int[] keys = new int[4];
        for (int i = 0; i < 4; i++) {
            keys[i] = ByteBuffer.wrap(block, 1 + i * 4, 4).getInt();
        }
        assertArrayEquals(s.keys(), keys);
        assertEquals("hunter2", new String(block, 17, 20, StandardCharsets.UTF_8).trim());
        assertEquals(61, block.length, "nonces through byte 60");
        byte[] xteaBlock = new byte[b.getShort() & 0xFFFF];
        b.get(xteaBlock);
        assertEquals(0, b.remaining());
        byte[] x = Client235.xteaDecrypt(xteaBlock, keys);
        assertArrayEquals(s.xteaNonces(), Arrays.copyOfRange(x, 1, 25));
        assertEquals("testbot1", new String(x, 25, x.length - 25, StandardCharsets.UTF_8));
    }

    @Test
    void theCustomLoginGivesItsUsernameAndPassword() throws Exception {
        Client235.Rsa rsa = rsa();
        byte[] pw = new byte[20];
        Arrays.fill(pw, (byte) ' ');
        System.arraycopy("secret".getBytes(StandardCharsets.UTF_8), 0, pw, 0, 6);
        byte[] block = rsa.encrypt(pw);
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        o.write(0);
        o.writeBytes(ByteBuffer.allocate(4).putInt(10010).array());
        o.writeBytes("testbot1\n".getBytes(StandardCharsets.UTF_8));
        o.write(1);
        o.writeBytes(ByteBuffer.allocate(2).putShort((short) block.length).array());
        o.writeBytes(block);
        Translation.CustomLogin l = Translation.CustomLogin.parse(o.toByteArray(), rsa);
        assertEquals("testbot1", l.username());
        assertEquals("secret", l.password());
        assertEquals(10010, l.version());
    }

    @Test
    void framesDecodeWithTheLoginKeys() {
        Client235.Secrets s = Client235.Secrets.draw(new SplittableRandom(1));
        Isaac isaac = new Isaac(s.keys());
        byte[] big = new byte[300];
        Arrays.fill(big, (byte) 'a');
        byte[] stream = concat(
                Client235.frame(Client235.LOGIN, new byte[] {0, 0, 0, 0, (byte) 235, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10}),
                Client235.frame(isaac, 67, new byte[0]),
                Client235.frame(isaac, 187, new byte[] {0, 120, 2, (byte) 200, 1, 1}),
                Client235.frame(isaac, 38, big));
        List<Frame> f = FrameIndex.decodeIn(stream, stream.length, s.keys(), Opcodes.UNKNOWN);
        assertEquals(List.of(0, 67, 187, 38), f.stream().map(x -> x.opcode).toList());
        assertEquals(List.of("LOGIN", "HEARTBEAT", "WALK_TO_POINT", "COMMAND"), f.stream().map(x -> x.name).toList());
        byte[] walk = f.get(2).bytes();
        assertEquals(7, walk[0], "one length byte");
        assertEquals(1, walk[1], "the payload's last byte first");
        assertEquals(302 + 1, f.get(3).length(), "two length bytes");
    }

    private static byte[] concat(byte[]... parts) {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        for (byte[] p : parts) {
            o.writeBytes(p);
        }
        return o.toByteArray();
    }

    private static byte[] bytes(int... b) {
        byte[] out = new byte[b.length];
        for (int i = 0; i < b.length; i++) {
            out[i] = (byte) b[i];
        }
        return out;
    }

    @Test
    void layoutsMoveToTheirTwoThirtyFiveForms() {
        assertArrayEquals(bytes(0, 0x20, 0, 0x10), Translation.translate(50, bytes(0, 0x10, 0, 0x20)).payload(), "target, then spell");
        assertArrayEquals(bytes(0, 1, 0, 2, 0, 3, 0, 9), Translation.translate(249, bytes(0, 9, 0, 1, 0, 2, 0, 3)).payload());
        assertArrayEquals(bytes(0, 1, 0, 2, 0, 7, 0, 5), Translation.translate(53, bytes(0, 1, 0, 2, 0, 5, 0, 7)).payload(),
                "the ground item, then the slot");
        assertArrayEquals(bytes(0, 10, 0, 0, 0, 5, 0x12, 0x34, 0x56, 0x78), Translation.translate(22, bytes(0, 10, 0, 0, 0, 5)).payload());
        assertArrayEquals(bytes(0, 10, 0, 0, 0, 5, 0x87, 0x65, 0x43, 0x21), Translation.translate(23, bytes(0, 10, 0, 0, 0, 5)).payload());
        assertArrayEquals(bytes(0, 0, 'a', 'b', 0), Translation.translate(45, bytes('a', 'b', 10)).payload(), "a delay byte, then the word");
        assertArrayEquals(bytes(0, 'g', 'o', 0), Translation.translate(38, bytes('g', 'o', 10)).payload());
        assertArrayEquals(bytes(0, 'b', 'o', 'b', 0, 3, 4), Translation.translate(218, bytes('b', 'o', 'b', 10, 3, 4)).payload());
        assertArrayEquals(bytes(1, 2, 3, 4, 5, 6, 7, 8), Translation.translate(235, bytes(1, 2, 3, 4, 5, 6, 7, 8, 0, 0)).payload());
        assertArrayEquals(bytes(0, 4), Translation.translate(90, bytes(0, 4, 0, 0, 0, 1, 0)).payload(), "the slot only");
        assertArrayEquals(bytes(1, 0, 10, 0, 0, 0, 2), Translation.translate(46, bytes(1, 0, 10, 0, 0, 0, 2, 0, 0)).payload(),
                "no noted flag per item");
        assertArrayEquals(bytes(0, 5, 0, 6, 1, 0, 3), Translation.translate(161, bytes(0, 5, 0, 6, 1, 0, 3)).payload());
    }

    @Test
    void customOnlyFormsAreDropped() {
        for (int op : new int[] {24, 26, 27, 28, 168, 172, 173, 199, 203, 194, 86, 89, 25}) {
            assertNull(Translation.translate(op, new byte[4]).payload(), "opcode " + op);
        }
        assertNull(Translation.translate(90, bytes(0, 4, 0, 0, 0, 1, 1)).payload(), "a second item command");
        assertNull(Translation.translate(90, bytes(0xff, 0xff, 0, 0, 0, 1, 0, 9, 0)).payload(), "an equipped item");
        assertNull(Translation.translate(111, bytes(9, 1)).payload(), "a custom game setting");
        assertNull(Translation.translate(161, bytes(0, 5, 0, 6, 1, 0xff, 0xff, 0, 7)).payload(), "used from equipment");
        assertArrayEquals(bytes(4), Translation.translate(116, bytes(4)).payload(), "the fifth option");
        assertNull(Translation.translate(116, bytes(5)).payload(), "an option past the five a client is sent");
    }

    @Test
    void packetsDeliveredByTheJoinTickWaitForTheTickAfter() {
        Translation.Conn c = new Translation.Conn(0);
        c.joinTick = 3;
        c.loginEnd = 100;
        c.sent.add(new Translation.Sent(0, 50, 100));
        c.sent.add(new Translation.Sent(187, 60, 110));
        c.sent.add(new Translation.Sent(187, 75, 120));
        c.sourceDeliveries.add(new Rec.Deliver(0, 2, 60));
        c.sourceDeliveries.add(new Rec.Deliver(0, 5, 70));
        c.sourceDeliveries.add(new Rec.Deliver(0, 6, 75));
        Translation.schedule(c);
        assertEquals(List.of(new Translation.Delivery(2, 100), new Translation.Delivery(4, 110), new Translation.Delivery(5, 110),
                new Translation.Delivery(6, 120)), c.deliveries, "a frame cut by a delivery waits for the one that ends it");
        assertEquals(1, c.held);
    }

    /** The login as LoginPacketHandler.java:117-141 and :238-271 at 273e630b6 read it. */
    @Test
    void aLegacyLoginReadsAsTheServerReadsIt() throws Exception {
        Client235.Rsa rsa = rsa();
        int[] keys = {5, -6, 7, 0x7fffffff};
        byte[] p = Client203.loginPayload(true, 201, "testbot1", "hunter2", keys, 99, rsa);
        assertArrayEquals(bytes(1, 0, 201, 0, 0), Arrays.copyOf(p, 5), "the reconnect byte, a 0, the version, the skipped short");
        byte[] block = rsa.decrypt(Arrays.copyOfRange(p, 5, p.length));
        ByteBuffer b = ByteBuffer.wrap(block);
        assertEquals(10, b.get());
        for (int k : keys) {
            assertEquals(k, b.getInt());
        }
        assertEquals(99, b.getInt(), "the uid");
        assertEquals("testbot1\nhunter2\n", new String(block, b.position(), b.remaining(), StandardCharsets.ISO_8859_1));
        assertArrayEquals(bytes(2, 0, 32), Client203.sessionIdRequest("a"), "a's hash is 1: its byte is 0");
        int hb = (int) (Logins.usernameToHash("wwwwwwwwwwww") >> 16 & 31);
        assertArrayEquals(bytes(2, hb, 32), Client203.sessionIdRequest("wwwwwwwwwwww"));
    }

    @Test
    void legacyLayoutsAreTheFamilysForms() {
        byte[] name = "Bob Two\n".getBytes(StandardCharsets.UTF_8);
        long hash = Logins.usernameToHash("Bob Two");
        Translation.Packet ignore = Translation.translate(132, name);
        Translation.Packet legacy = Legacy.translate(203, 132, ignore.payload(), name);
        assertArrayEquals(ByteBuffer.allocate(8).putLong(hash).array(), legacy.payload(), "a name is its hash");
        assertEquals(Opcodes.authenticIn(203, "SOCIAL_ADD_IGNORE"), legacy.opcode());

        byte[] chat = ChatCipher.encode("hello there");
        Translation.Packet said = Legacy.translate(199, 216, Translation.translate(216, chat).payload(), chat);
        assertEquals("Hello there ", ChatCompression.decompress(said.payload()), "an odd count of nibbles ends in a 0, a space");

        byte[] bank = bytes(0, 10, 0, 0, 0, 5);
        assertArrayEquals(bytes(0, 10, 0, 5), Legacy.translate(201, 22, Translation.translate(22, bank).payload(), bank).payload(),
                "no magic before 202");
        assertArrayEquals(bytes(0, 10, 0, 5, 0x87, 0x65, 0x43, 0x21), Legacy.translate(202, 23, Translation.translate(23, bank).payload(),
                bank).payload());
        byte[] lots = bytes(0, 10, 0, 1, 0, 0);
        assertNull(Legacy.translate(202, 22, Translation.translate(22, lots).payload(), lots).payload(), "65536 is no short");

        byte[] buy = bytes(0, 7, 0, 3, 0, 1);
        assertArrayEquals(bytes(0, 7, 0, 0, 0, 3), Legacy.translate(198, 236, buy, buy).payload(), "the stock as an int");
        assertNull(Legacy.translate(198, 236, bytes(0, 7, 0, 3, 0, 2), bytes(0, 7, 0, 3, 0, 2)).payload(), "one item a packet");

        byte[] command = bytes('g', 'o', 10);
        assertArrayEquals(command, Legacy.translate(196, 38, Translation.translate(38, command).payload(), command).payload());
        assertNull(Legacy.translate(203, 84, new byte[0], new byte[0]).payload(), "no tutorial skip");
        byte[] blink = bytes(0, 1, 0, 2);
        assertEquals(blink.length, Legacy.translate(203, 59, blink, blink).payload().length, "203 blinks");
        assertNull(Legacy.translate(202, 59, blink, blink).payload(), "202 does not");
    }

    @Test
    void aLegacyLoginWaitsForItsSessionId() {
        Translation.Conn c = new Translation.Conn(0);
        c.openDue = 10;
        c.joinTick = 11;
        c.closeDue = 20;
        c.sessionRequestEnd = 3;
        c.loginEnd = 100;
        c.sent.add(new Translation.Sent(32, 0, 3));
        c.sent.add(new Translation.Sent(0, 50, 100));
        c.sent.add(new Translation.Sent(187, 60, 110));
        c.sent.add(new Translation.Sent(187, 70, 120));
        c.sourceDeliveries.add(new Rec.Deliver(0, 10, 50));
        c.sourceDeliveries.add(new Rec.Deliver(0, 12, 60));
        c.sourceDeliveries.add(new Rec.Deliver(0, 16, 70));
        Translation.awaitSessionId(c);
        Translation.schedule(c);
        assertEquals(2, c.shift);
        assertEquals(13, c.joinTick);
        assertEquals(20, c.closeDue, "after the join, the close keeps its tick");
        assertEquals(List.of(new Translation.Delivery(10, 3), new Translation.Delivery(12, 100), new Translation.Delivery(12, 100),
                new Translation.Delivery(14, 110), new Translation.Delivery(16, 120)), c.deliveries,
                "the login two ticks after the open, the packet by the moved join held to the tick after, the next at its own tick");
        assertEquals(1, c.held);
        assertEquals(14, Cases.tickOf(c, 60));
        assertEquals(16, Cases.tickOf(c, 70));
    }

    @Test
    void aLegacyCloseByTheMovedJoinComesAfterItsHeldPackets() {
        Translation.Conn c = new Translation.Conn(0);
        c.openDue = 0;
        c.joinTick = 0;
        c.closeDue = 1;
        c.sessionRequestEnd = 3;
        c.loginEnd = 100;
        c.sent.add(new Translation.Sent(32, 0, 3));
        c.sent.add(new Translation.Sent(0, 50, 100));
        c.sent.add(new Translation.Sent(102, 60, 110));
        c.sourceDeliveries.add(new Rec.Deliver(0, 0, 50));
        c.sourceDeliveries.add(new Rec.Deliver(0, 1, 60));
        Translation.awaitSessionId(c);
        Translation.schedule(c);
        assertEquals(2, c.joinTick);
        assertEquals(3, c.closeDue);
        assertEquals(List.of(new Translation.Delivery(0, 3), new Translation.Delivery(2, 100), new Translation.Delivery(2, 100),
                new Translation.Delivery(3, 110)), c.deliveries);
    }

    /** The login as fastrsc's reading of LoginPacketHandler.java:316-361 at 273e630b6 takes it, as long for every session id. */
    @Test
    void aLoginOf115To177CarriesTheSessionId() throws Exception {
        Client235.Rsa rsa = rsa();
        for (int version : new int[] {115, 140, 177}) {
            int length = -1;
            for (int session : new int[] {0, 1, 0x7fffffff, 0x1234_5678, 99}) {
                byte[] p = Client177.loginPayload(version, "Test Bot", "hunter2", session, new SplittableRandom(session), rsa);
                fastrsc.server.protocol.rev177.LoginBlock b = fastrsc.server.protocol.rev177.LoginBlock.parse(p, p.length, rsa::decrypt,
                        session);
                assertEquals(version, b.version());
                assertEquals("Test Bot", b.username());
                assertEquals("hunter2", b.password());
                assertEquals(session, b.sessionId());
                assertTrue(!b.errored(), version + " for " + session);
                assertTrue(length < 0 || length == p.length, "the same length for every id");
                length = p.length;
            }
        }
    }

    @Test
    void layoutsOf115To177AreTheFamilysForms() {
        String[] words = {"hello", "there"};
        byte[] chat = ChatCipher.encode("hello there");
        byte[] as235 = Translation.translate(216, chat).payload();
        assertEquals("Hello there ", ChatCompression.decompress(Client177.translate(177, 216, as235, chat, words).payload()));
        String[] bad = new String[200];
        Arrays.fill(bad, "qq");
        assertEquals("Hello there ", fastrsc.server.protocol.rev177.Chat115.decode(Client177.translate(115, 216, as235, chat, words).payload(),
                new fastrsc.server.protocol.JagWords(words, bad)), "the server's decode, by the same words");
        assertArrayEquals(bytes(90, 91), Client177.translate(115, 216, as235, chat, words).payload(), "each word one byte");

        byte[] report = bytes('b', 'o', 'b', 10, 3, 1);
        byte[] reported = Translation.translate(206, report).payload();
        byte[] hash = ByteBuffer.allocate(8).putLong(Logins.usernameToHash("bob")).array();
        Translation.Packet r177 = Client177.translate(177, 206, reported, report, words);
        assertArrayEquals(concat(hash, bytes(3)), r177.payload(), "the reason after the name");
        assertEquals(Opcodes.authenticIn(177, "REPORT_ABUSE"), r177.opcode());
        assertArrayEquals(hash, Client177.translate(140, 206, reported, report, words).payload(), "140 sends no reason");

        byte[] bank = bytes(0, 10, 0, 0, 0, 5);
        assertArrayEquals(bytes(0, 10, 0, 5), Client177.translate(177, 22, Translation.translate(22, bank).payload(), bank, words).payload());
        byte[] buy = bytes(0, 7, 0, 3, 0, 1);
        assertArrayEquals(bytes(0, 7, 0, 0, 0, 3), Client177.translate(140, 236, buy, buy, words).payload());
        assertArrayEquals(bytes(0, 7, 0, 3), Client177.translate(115, 236, buy, buy, words).payload(), "115's stock a short");

        byte[] look = bytes(1, 2, 3, 4, 5, 6, 7, 8);
        assertArrayEquals(look, Client177.translate(177, 235, look, look, words).payload());
        assertArrayEquals(bytes(1, 2, 3, 4, 5, 6, 7, 8, 0), Client177.translate(140, 235, look, look, words).payload(), "a class");
        assertNull(Client177.translate(115, 111, bytes(3, 1), bytes(3, 1), words).payload(), "115 has no sound");
        assertEquals(Opcodes.authenticIn(140, "WALK_TO_POINT"), Client177.translate(140, 187, bytes(0, 1, 0, 2), bytes(0, 1, 0, 2), words).opcode());
        assertNull(Client177.translate(115, 45, bytes(0, 'a', 0), bytes('a', 10), words).payload(), "115 has no sleep word");
    }

    /**
     * The 38 and 69 logins as fastrsc's reading of LoginPacketHandler.java:403-465 at 273e630b6 takes them: 38's by its
     * protocol 5 (:971-1001).
     */
    @Test
    void aLoginOf38Or69IsPlain() {
        for (int version : new int[] {38, 69}) {
            byte[] p = Client69.loginPayload(version, "Test Bot", "hunter2");
            assertEquals(30, p.length, "the length the custom sniff leaves to the authentic login, read as a retro one");
            assertEquals(version == 38 ? 5 : 69, p[29], "the protocol short's low byte");
            fastrsc.server.protocol.rev69.LoginBlock b = fastrsc.server.protocol.rev69.LoginBlock.parse(p, p.length);
            assertEquals(version, b.version());
            assertEquals("Test Bot", b.username());
            assertEquals("hunter2", b.password());
            assertArrayEquals(bytes(0, 31, 0), Arrays.copyOf(Client69.frame(0, p), 3), "a u16 of the opcode and payload");
        }
    }

    @Test
    void layoutsOf69AreItsForms() {
        byte[] command = bytes('g', 'o', 10);
        Translation.Packet said = Client69.translate(69, 38, Translation.translate(38, command).payload(), command);
        assertEquals(Opcodes.authenticIn(69, "CHAT_MESSAGE"), said.opcode());
        assertArrayEquals(bytes(':', ':', 'g', 'o'), said.payload(), "a command is chat after ::");
        byte[] chat = ChatCipher.encode("hello there");
        assertArrayEquals("hello there".getBytes(StandardCharsets.ISO_8859_1),
                Client69.translate(69, 216, Translation.translate(216, chat).payload(), chat).payload());
        byte[] privacy = bytes(1, 0, 2, 1);
        assertArrayEquals(bytes(0, 1, 0, 2, 0), Client69.translate(69, 64, privacy, privacy).payload(), "the hidden status first");
        byte[] look = bytes(1, 2, 3, 4, 5, 6, 7, 8);
        assertArrayEquals(bytes(1, 2, 3, 4, 5, 6, 7, 8, 0, 0), Client69.translate(69, 235, look, look).payload(), "a class and a PK mode");
        byte[] offer = bytes(1, 0, 10, 0, 0, 0, 2, 0, 0);
        assertArrayEquals(bytes(1, 0, 10, 0, 2), Client69.translate(69, 46, Translation.translate(46, offer).payload(), offer).payload());
        byte[] lots = bytes(1, 0, 10, 0, 1, 0, 0, 0, 0);
        assertNull(Client69.translate(69, 46, Translation.translate(46, lots).payload(), lots).payload(), "65536 is no short");
        assertArrayEquals(bytes(1), Client69.translate(69, 55, new byte[0], new byte[0]).payload(), "accepted");
        assertNull(Client69.translate(69, 50, bytes(0, 1, 0, 2), bytes(0, 1, 0, 2)).payload(), "no spell");
        assertEquals(Opcodes.authenticIn(69, "CONFIRM_LOGOUT"), Client69.translate(69, 102, new byte[0], new byte[0]).opcode(),
                "69 has no logout request");
        assertEquals(Opcodes.authenticIn(38, "CONFIRM_LOGOUT"), Client69.translate(38, 102, new byte[0], new byte[0]).opcode(),
                "nor has 38");
        assertEquals("not in 38", Client69.translate(38, 22, bytes(0, 1, 0, 0, 0, 1), bytes(0, 1, 0, 0, 0, 1)).dropped().substring(3),
                "38 has no bank");
    }

    @Test
    void aCustomSessionIsKeptAsRecorded() {
        Translation.Conn c = new Translation.Conn(0);
        c.in.writeBytes(bytes(0, 1, 19, 0, 3, 67, 1, 2));
        c.sourceDeliveries.add(new Rec.Deliver(0, 1, 3));
        c.sourceDeliveries.add(new Rec.Deliver(0, 4, 8));
        Translation.keep(c);
        assertArrayEquals(bytes(0, 1, 19, 0, 3, 67, 1, 2), c.bytes);
        assertEquals(List.of(new Translation.Delivery(1, 3), new Translation.Delivery(4, 8)), c.deliveries);
    }

    @Test
    void everyFormItWritesIsTakenAtTheFirstDecode() {
        assertTrue(Client235.takenAtFirstDecode(67, 0));
        assertTrue(Client235.takenAtFirstDecode(247, 6));
        assertTrue(Client235.takenAtFirstDecode(247, 0));
        assertTrue(Client235.takenAtFirstDecode(22, Translation.translate(22, new byte[6]).payload().length));
        assertTrue(Client235.takenAtFirstDecode(45, Translation.translate(45, bytes('x', 10)).payload().length));
        assertTrue(Client235.takenAtFirstDecode(38, 500), "a two-byte length goes unchecked");
        assertTrue(!Client235.takenAtFirstDecode(38, 1));
        assertTrue(!Client235.takenAtFirstDecode(199, 3));
    }
}
