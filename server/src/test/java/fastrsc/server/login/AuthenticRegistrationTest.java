package fastrsc.server.login;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.Handoff;
import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.net.Connection;
import fastrsc.server.net.Frame;
import fastrsc.server.net.FrameDecoder;
import fastrsc.server.net.PacketFilter;
import fastrsc.server.persist.CharacterStore;
import java.io.ByteArrayOutputStream;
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
import java.util.Map;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;

/**
 * An authentic client's registration (pre-login opcode 2; LoginPacketHandler.java:578-728,
 * CharacterCreateRequest.java:133-149, :222-315), gated on {@code want_packet_register} alone: each layout as its wire
 * bytes through the connection's decoder to the login handler, on Uranium's conf with the key on, on Uranium's conf as
 * it is (off) and on Cabbage's, against a Postgres store. The frames are the clients' own: 38's 80 bytes on its u16
 * frame (mudclient38-deob GameConnection.java:77-95), 177's blocks with its refer id and 127's without
 * (mudclient177-deob GameConnection.java:297-306), and the 204-and-above layout as RSC+ sends it at 235 with a session
 * id of 0 (RSC+ AccountManagement.java:86-114). The 80-byte layout's email is dropped: the store keeps none. Runs only
 * with {@code -Dfastrsc.dataRoot}.
 */
class AuthenticRegistrationTest {

    private static final int SESSION = 0x1357_9bdf;
    private static final String PASSWORD = "secret pass 1";

    private static GameWorld on;
    private static GameWorld off;
    private static GameWorld cabbage;
    private static RsaKeys rsa;
    private static OneWorld.Offline offline;
    private static CharacterStore store;

    private final List<String> log = new ArrayList<>();

    @BeforeAll
    static void worlds() throws Exception {
        on = TestWorld.of("uranium.conf", Map.of("want_packet_register", "true", "registration_limit_count", "2",
                "max_logins_per_second", "3"));
        off = TestWorld.of("uranium.conf");
        cabbage = TestWorld.of("rsccabbage.conf");
        assertTrue(on.config.custom().wantPacketRegister());
        assertFalse(off.config.custom().wantPacketRegister());
        assertTrue(cabbage.config.custom().wantPacketRegister(), "Cabbage's conf has the key on");
        KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
        g.initialize(512);
        KeyPair pair = g.generateKeyPair();
        rsa = new RsaKeys((RSAPublicKey) pair.getPublic(), (RSAPrivateKey) pair.getPrivate());
        offline = OneWorld.offline(TestPostgres.scratch("authreg"));
        store = offline.store();
    }

    @AfterAll
    static void close() {
        if (offline != null) {
            offline.close();
        }
    }

    private Logins logins(GameWorld world) {
        Logins logins = new Logins(world, store, Handoff.waiting(world.notBuilt), SkillTable.of(world.config), false, 0, 0, 0,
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
        return logins;
    }

    /** The key on: each layout's account is made, and the answer is upstream's for its version. */
    @Test
    void with_the_key_on_each_layout_makes_its_account() throws Exception {
        Logins logins = logins(on);
        // 38: the handler's 00 00, then the success as translateNewToOld makes it below 93, 0, and the close, the byte
        // sent not being REGISTER_SUCCESSFUL (RegisterLoginResponse.java:83-85, CharacterCreateRequest.java:146-148).
        Wire w38 = submit(logins, "10.0.0.1", -1, u16Length(2, retro80("reg thirty8")));
        assertEquals(FrameDecoder.Client.UNKNOWN, w38.client(), "80 bytes after the opcode are no custom client's");
        w38.assertAnswered("000000", true, "38");
        assertMade("Reg thirty8", "10.0.0.1");
        // 177 and 127: 00, then REGISTER_SUCCESSFUL as it is from 93 on (RegisterLoginResponse.java:37-39), left open.
        submit(logins, "10.0.0.2", SESSION, twoByteLength(2, blocks(177, "reg oneseven", SESSION, SESSION))).assertAnswered("0002",
                false, "177");
        assertMade("Reg oneseven", "10.0.0.2");
        submit(logins, "10.0.0.3", SESSION, twoByteLength(2, blocks(127, "reg onetwo7", SESSION, SESSION))).assertAnswered("0002",
                false, "127");
        assertMade("Reg onetwo7", "10.0.0.3");
        // RSC+ at 235, its session id 0 on a connection the server has drawn none for: untranslated past 204.
        submit(logins, "10.0.0.4", -1, twoByteLength(2, blocks(235, "reg rscplus", 0, 0))).assertAnswered("0002", false, "235");
        assertMade("Reg rscplus", "10.0.0.4");
    }

    /** The key off, as on the Radium realm: the layout's first bytes, UNSUCCESSFUL, the close; no account. */
    @Test
    void with_the_key_off_each_layout_is_refused_as_upstream_refuses_it() throws Exception {
        Logins logins = logins(off);
        submit(logins, "10.0.1.1", -1, u16Length(2, retro80("off thirty8"))).assertAnswered("000064", true, "38");
        submit(logins, "10.0.1.2", SESSION, twoByteLength(2, blocks(177, "off oneseven", SESSION, SESSION))).assertAnswered("0064",
                true, "177");
        submit(logins, "10.0.1.3", -1, twoByteLength(2, blocks(235, "off rscplus", 0, 0))).assertAnswered("0064", true, "235");
        for (String name : List.of("Off thirty8", "Off oneseven", "Off rscplus")) {
            assertTrue(store.load(name).join().isEmpty(), name + " is not made");
        }
    }

    /**
     * From 178 to 203 upstream's handler takes no branch and answers nothing (LoginPacketHandler.java:622, :672); here the
     * registration is refused under either key, 00, UNSUCCESSFUL and the close, a
     * deliberate deviation (design §2, U65).
     */
    @Test
    void a_registration_of_178_to_203_is_refused_under_either_key() throws Exception {
        for (GameWorld world : List.of(on, off)) {
            for (int version : new int[] {178, 195, 203}) {
                Logins logins = logins(world);
                Wire wire = submit(logins, "10.0.2.1", -1, twoByteLength(2, blocks(version, "mid version", 0, 0)));
                wire.assertAnswered("0064", true, "version " + version);
                assertTrue(store.load("Mid version").join().isEmpty());
            }
        }
    }

    /**
     * A name's hash of 0 or a blank password, which upstream makes an account of (CharacterCreateRequest.java:222-297 tests
     * no length), is refused UNSUCCESSFUL in every layout, a
     * deliberate deviation (design §2, U163).
     */
    @Test
    void an_empty_name_or_password_is_refused_100_and_makes_no_account() throws Exception {
        Logins logins = logins(on);
        submit(logins, "10.0.10.1", -1, twoByteLength(2, blocks(235, "", 0, 0, PASSWORD))).assertAnswered("0064", true, "no name, 235");
        submit(logins, "10.0.10.2", SESSION, twoByteLength(2, blocks(177, "", SESSION, SESSION, PASSWORD))).assertAnswered("0064", true,
                "no name, 177");
        submit(logins, "10.0.10.3", -1, u16Length(2, retro80("", PASSWORD))).assertAnswered("000064", true, "no name, 38");
        assertTrue(store.load("").join().isEmpty(), "no account without a name");
        submit(logins, "10.0.10.4", -1, twoByteLength(2, blocks(235, "no password", 0, 0, ""))).assertAnswered("0064", true,
                "no password, 235");
        submit(logins, "10.0.10.5", SESSION, twoByteLength(2, blocks(177, "no password", SESSION, SESSION, ""))).assertAnswered("0064",
                true, "no password, 177");
        submit(logins, "10.0.10.6", -1, u16Length(2, retro80("no password", ""))).assertAnswered("000064", true, "no password, 38");
        assertTrue(store.load("No password").join().isEmpty(), "no account without a password");
    }

    /**
     * The 32-byte layout upstream guesses for 73 to 92 (LoginPacketHandler.java:604-617) is reached by no frame: on the
     * u16 frame fewer than 80 bytes after the opcode mark the connection custom (RSCProtocolDecoder.java:115-131), and on
     * the one-byte length {@code Packet.getLength} counts the opcode, so its last int is read past the end and the
     * connection closes unanswered.
     */
    @Test
    void the_32_byte_layout_closes_unanswered_and_is_a_custom_registration_on_the_u16_frame() throws Exception {
        Logins logins = logins(on);
        ByteBuffer b = ByteBuffer.allocate(31);
        b.putLong(Logins.usernameToHash("seventy four"));
        b.put(String.format("%-20s", PASSWORD).getBytes(StandardCharsets.ISO_8859_1));
        Wire wire = submit(logins, "10.0.3.1", -1, oneByteLength(2, b.array()));
        assertEquals(FrameDecoder.Client.UNKNOWN, wire.client());
        wire.assertAnswered("", true, "32 bytes with the opcode");
        Wire custom = feed("10.0.3.2", u16Length(2, ByteBuffer.allocate(32).put(b.array()).array()));
        assertEquals(FrameDecoder.Client.CUSTOM, custom.client());
        assertTrue(store.load("Seventy four").join().isEmpty());
    }

    /** A taken name is USERNAME_TAKEN_OR_INVALID, 3 for every version (RegisterLoginResponse.java:47-48, :88-90). */
    @Test
    void a_taken_name_is_answered_3_and_closed() throws Exception {
        Logins logins = logins(on);
        submit(logins, "10.0.4.1", -1, twoByteLength(2, blocks(235, "taken name", 0, 0))).assertAnswered("0002", false, "the first");
        submit(logins, "10.0.4.2", -1, twoByteLength(2, blocks(235, "taken name", 0, 0))).assertAnswered("0003", true, "235");
        submit(logins, "10.0.4.3", SESSION, twoByteLength(2, blocks(177, "taken name", SESSION, SESSION))).assertAnswered("0003",
                true, "177");
        submit(logins, "10.0.4.4", -1, u16Length(2, retro80("taken name"))).assertAnswered("000003", true, "38");
    }

    /**
     * A name not allowed is USERNAME_TAKEN_DISALLOWED, 13, past 204; {@code translateNewToOld} names no 13, so it is 100
     * at 204 and below (RegisterLoginResponse.java:40-80, :119).
     */
    @Test
    void a_name_not_allowed_is_13_past_204_and_100_below() throws Exception {
        Logins logins = logins(on);
        submit(logins, "10.0.5.1", -1, twoByteLength(2, blocks(235, "mod", 0, 0))).assertAnswered("000d", true, "235");
        submit(logins, "10.0.5.2", SESSION, twoByteLength(2, blocks(177, "mod", SESSION, SESSION))).assertAnswered("0064", true, "177");
        submit(logins, "10.0.5.3", -1, u16Length(2, retro80("mod"))).assertAnswered("000064", true, "38");
        assertTrue(store.load("Mod").join().isEmpty());
    }

    /**
     * A name only an Admin gives is answered as a name not allowed, in any case: 13 past 204, 100 below, and 8 to a custom
     * client, as "mod" is, the connection closed and no account made.
     * A deliberate deviation (design §2, D-admin-only-names).
     */
    @Test
    void a_name_only_an_admin_gives_is_answered_as_a_name_not_allowed() throws Exception {
        Logins logins = logins(on);
        submit(logins, "10.0.15.1", -1, u16Length(2, custom("mod"))).assertAnswered("08", true, "custom, mod");
        String[] names = {"shar", "Shar", "SHAR", "sHaR"};
        for (int i = 0; i < names.length; i++) {
            String n = names[i];
            int host = 10 + i * 4;
            submit(logins, "10.0.15." + host, -1, twoByteLength(2, blocks(235, n, 0, 0))).assertAnswered("000d", true, "235, " + n);
            submit(logins, "10.0.15." + (host + 1), SESSION, twoByteLength(2, blocks(177, n, SESSION, SESSION))).assertAnswered("0064",
                    true, "177, " + n);
            submit(logins, "10.0.15." + (host + 2), -1, u16Length(2, retro80(n))).assertAnswered("000064", true, "38, " + n);
            submit(logins, "10.0.15." + (host + 3), -1, u16Length(2, custom(n))).assertAnswered("08", true, "custom, " + n);
        }
        submit(logins, "10.0.15.30", -1, u16Length(2, custom("Shar_"))).assertAnswered("08", true, "custom, Shar_");
        assertTrue(store.load("Shar").join().isEmpty());
        submit(logins, "10.0.15.31", -1, u16Length(2, custom("Sharp"))).assertAnswered("00", false, "custom, Sharp");
    }

    /**
     * {@code registration_limit_count} registrations from one IP in the last hour refuse the next as
     * LOGIN_ATTEMPTS_EXCEEDED, 7 (CharacterCreateRequest.java:282-290), which 38 is sent as 100; another IP registers.
     */
    @Test
    void the_ip_limit_refuses_the_registration_past_it() throws Exception {
        Logins logins = logins(on);
        assertEquals(2, on.config.game().registrationLimitCount());
        submit(logins, "10.0.6.1", -1, twoByteLength(2, blocks(235, "limit one", 0, 0))).assertAnswered("0002", false, "the first");
        submit(logins, "10.0.6.1", -1, twoByteLength(2, blocks(235, "limit two", 0, 0))).assertAnswered("0002", false, "the second");
        submit(logins, "10.0.6.1", -1, twoByteLength(2, blocks(235, "limit three", 0, 0))).assertAnswered("0007", true, "the third");
        assertTrue(store.load("Limit three").join().isEmpty());
        Logins again = logins(on);
        submit(again, "10.0.6.1", -1, u16Length(2, retro80("limit four"))).assertAnswered("000064", true, "38 past the limit");
        submit(again, "10.0.6.2", -1, twoByteLength(2, blocks(235, "limit five", 0, 0))).assertAnswered("0002", false, "another IP");
    }

    /**
     * The limit counts the registrations of the last hour: upstream's timeout of 1 "minutes" (CharacterCreateRequest.java:
     * 181, :283) is multiplied by 60 into seconds (GameDatabase.java:404) and again by the query (MySqlGameDatabase.java:
     * 485), so it looks back 3,600 s. Two registrations from an IP refuse the next five minutes later, for a custom client
     * 5 and the close (:184-188) and for an authentic one LOGIN_ATTEMPTS_EXCEEDED, 7 (:287-288); once the hour has passed,
     * the IP registers again.
     */
    @Test
    void the_ip_limit_counts_the_registrations_of_the_last_hour() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", Map.of("want_packet_register", "true", "registration_limit_count", "2"));
        java.util.concurrent.atomic.AtomicLong tick = new java.util.concurrent.atomic.AtomicLong();
        world.clock = fastrsc.server.tick.GameClock.stepped(1_794_618_000_000L, world.gameTick, tick::get);
        java.util.function.LongConsumer after = ms -> tick.addAndGet((ms + world.gameTick - 1) / world.gameTick);
        Logins logins = logins(world);
        submit(logins, "10.0.11.1", -1, u16Length(2, custom("hour one"))).assertAnswered("00", false, "the first, custom");
        after.accept(2_000);
        submit(logins, "10.0.11.1", -1, twoByteLength(2, blocks(235, "hour two", 0, 0))).assertAnswered("0002", false, "the second");
        after.accept(300_000);
        submit(logins, "10.0.11.1", -1, u16Length(2, custom("hour three"))).assertAnswered("05", true, "custom, five minutes on");
        after.accept(2_000);
        submit(logins, "10.0.11.1", -1, twoByteLength(2, blocks(235, "hour four", 0, 0))).assertAnswered("0007", true,
                "235, five minutes on");
        assertTrue(store.load("Hour three").join().isEmpty());
        assertTrue(store.load("Hour four").join().isEmpty());
        after.accept(3_600_000);
        submit(logins, "10.0.11.1", -1, u16Length(2, custom("hour five"))).assertAnswered("00", false, "custom, an hour on");
        assertMadeOnce("Hour five");
    }

    /**
     * The host's players are counted against the world's limit as {@code ::setmaxplayersperip} leaves it, not the conf's
     * (CharacterCreateRequest.java:264 reads {@code MAX_PLAYERS_PER_IP}, which the command sets, Admins.java:375):
     * IP_IN_USE, 6, at a limit of 1 for a host with one player in.
     */
    @Test
    void the_ip_in_use_test_reads_the_worlds_limit_as_it_stands() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", Map.of("want_packet_register", "true"));
        assertTrue(world.config.game().maxPlayersPerIp() > 1, "the conf's limit lets a second player in");
        Logins logins = logins(world);
        logins.playersOnIp = ip -> ip.equals("10.0.12.1") ? 1 : 0;
        world.maxPlayersPerIp = () -> 1;
        submit(logins, "10.0.12.1", -1, twoByteLength(2, blocks(235, "in use", 0, 0))).assertAnswered("0006", true, "at the limit");
        assertTrue(store.load("In use").join().isEmpty());
        world.maxPlayersPerIp = () -> 2;
        submit(logins, "10.0.12.1", -1, twoByteLength(2, blocks(235, "in use", 0, 0))).assertAnswered("0002", false, "the limit raised");
        assertMadeOnce("In use");
    }

    /**
     * 127.0.0.1 while localhost is restricted is IP_IN_USE, 6 (CharacterCreateRequest.java:263-266), which a client below
     * 93 is sent as 4 (RegisterLoginResponse.java:91-94).
     */
    @Test
    void localhost_restricted_is_answered_6_and_4_below_93() throws Exception {
        Logins logins = logins(on);
        assertTrue(on.config.game().isLocalhostRestricted());
        submit(logins, "127.0.0.1", -1, twoByteLength(2, blocks(235, "local one", 0, 0))).assertAnswered("0006", true, "235");
        submit(logins, "127.0.0.1", -1, u16Length(2, retro80("local two"))).assertAnswered("000004", true, "38");
    }

    /**
     * Cabbage's conf has the key on and custom sprites: a version that is not the world's is CLIENT_UPDATED, 5
     * (CharacterCreateRequest.java:239-249), so no authentic client registers there.
     */
    @Test
    void on_cabbage_an_authentic_version_is_answered_5() throws Exception {
        Logins logins = logins(cabbage);
        submit(logins, "10.0.7.1", SESSION, twoByteLength(2, blocks(177, "cabbage reg", SESSION, SESSION))).assertAnswered("0005", true,
                "177");
        submit(logins, "10.0.7.2", -1, twoByteLength(2, blocks(235, "cabbage reg", 0, 0))).assertAnswered("0005", true, "235");
        submit(logins, "10.0.7.3", -1, u16Length(2, retro80("cabbage reg"))).assertAnswered("000005", true, "38");
        assertTrue(store.load("Cabbage reg").join().isEmpty());
    }

    /**
     * A block that is not the connection's session id is answered 00, UNSUCCESSFUL and closed where it is read, under
     * either key (LoginPacketHandler.java:665-671, :719-725): RSC+'s 0 once the server has drawn an id among them. Blocks
     * that run past the packet throw, and the connection closes unanswered.
     */
    @Test
    void a_failed_block_is_00_100_and_a_short_packet_closes_unanswered() throws Exception {
        for (GameWorld world : List.of(on, off)) {
            Logins logins = logins(world);
            submit(logins, "10.0.8.1", SESSION, twoByteLength(2, blocks(177, "bad block", SESSION, SESSION + 1))).assertAnswered("0064",
                    true, "177");
            submit(logins, "10.0.8.2", SESSION, twoByteLength(2, blocks(235, "bad block", 0, 0))).assertAnswered("0064", true, "235");
            byte[] whole = blocks(235, "bad block", 0, 0);
            submit(logins, "10.0.8.3", -1, twoByteLength(2, java.util.Arrays.copyOf(whole, whole.length - 3))).assertAnswered("", true,
                    "a short packet");
        }
        assertTrue(store.load("Bad block").join().isEmpty());
    }

    /**
     * Past {@code max_logins_per_second} from one IP the request is not queued: an RSA layout is answered 00, UNSUCCESSFUL
     * and closed (LoginPacketHandler.java:665-671), the 80-byte one its 00 00 and no more, left open (:598-603).
     */
    @Test
    void past_the_login_rate_an_rsa_layout_is_refused_and_the_80_byte_one_left_unanswered() throws Exception {
        Logins logins = logins(on);
        assertEquals(3, on.config.game().maxLoginsPerSecond());
        for (int i = 0; i < 3; i++) {
            submit(logins, "10.0.9.1", -1, twoByteLength(2, blocks(235, "rate filler", 0, 0)));
        }
        submit(logins, "10.0.9.1", -1, twoByteLength(2, blocks(235, "rate one", 0, 0))).assertAnswered("0064", true, "235");
        submit(logins, "10.0.9.1", -1, u16Length(2, retro80("rate two"))).assertAnswered("0000", false, "38");
        assertTrue(store.load("Rate one").join().isEmpty());
        assertTrue(store.load("Rate two").join().isEmpty());
    }

    /** {@code translateNewToOld(code, version, true)} for every code {@code validateRegister} returns. */
    @Test
    void the_codes_are_translated_as_upstream_translates_them() {
        int[] codes = {2, 3, 4, 5, 6, 7, 11, 12, 13, 14, 100};
        int[] from93 = {2, 3, 4, 5, 6, 7, 11, 12, 100, 14, 100};
        int[] below93 = {0, 3, 4, 5, 4, 100, 100, 100, 100, 2, 100};
        for (int i = 0; i < codes.length; i++) {
            assertEquals(codes[i], Logins.registerCode(codes[i], 235), "235, " + codes[i]);
            assertEquals(codes[i], Logins.registerCode(codes[i], 205), "205, " + codes[i]);
            assertEquals(from93[i], Logins.registerCode(codes[i], 204), "204, " + codes[i]);
            assertEquals(from93[i], Logins.registerCode(codes[i], 93), "93, " + codes[i]);
            assertEquals(below93[i], Logins.registerCode(codes[i], 74), "74, " + codes[i]);
            assertEquals(below93[i], Logins.registerCode(codes[i], 38), "38, " + codes[i]);
        }
    }

    /**
     * Under public_clients_only a registration from an address not public is refused, as a restricted localhost's is (the
     * custom client's 5, an authentic one's IP_IN_USE), whatever its name: the operator's tools make the accounts of
     * operator_local_accounts. No registration takes one of their names, from a public address either: it is answered as
     * a name not allowed (the custom client's 8, 13 past 204). One from a public address is made at it.
     * A deliberate deviation (design §2, D-public-clients).
     */
    @Test
    void under_public_clients_only_a_registration_from_an_address_not_public_is_refused() throws Exception {
        Logins logins = logins(on);
        logins.addresses = fastrsc.server.net.ClientAddresses.of("", "", "off", true, "Opsreg*");
        submit(logins, "127.0.0.1", -1, u16Length(2, custom("loop custom"))).assertAnswered("05", true, "custom, loopback");
        submit(logins, "192.168.7.1", -1, twoByteLength(2, blocks(235, "lan rscplus", 0, 0))).assertAnswered("0006", true,
                "235, a private address");
        assertTrue(store.load("Loop custom").join().isEmpty());
        assertTrue(store.load("Lan rscplus").join().isEmpty());
        assertTrue(log.contains("refusing the registration of loop custom from 127.0.0.1: not a public address"
                + " (public_clients_only)"), log.toString());
        submit(logins, "10.0.30.2", -1, u16Length(2, custom("opsreg one"))).assertAnswered("08", true,
                "custom, the operator's name: a name not allowed, tested before the address as the name's rules are");
        submit(logins, "10.0.30.1", -1, twoByteLength(2, blocks(235, "opsreg two", 0, 0))).assertAnswered("0006", true,
                "235, the operator's name");
        submit(logins, "5.6.7.7", -1, u16Length(2, custom("opsreg three"))).assertAnswered("08", true, "custom, a public address");
        submit(logins, "5.6.7.6", -1, twoByteLength(2, blocks(235, "OPSREG four", 0, 0))).assertAnswered("000d", true,
                "235, a public address");
        for (String n : List.of("Opsreg one", "Opsreg two", "Opsreg three", "Opsreg four")) {
            assertTrue(store.load(n).join().isEmpty(), n);
        }
        submit(logins, "5.6.7.8", -1, u16Length(2, custom("pub custom"))).assertAnswered("00", false, "custom, a public address");
        assertMadeOnce("Pub custom");
        assertEquals(1, store.registeredSince("5.6.7.8", -1).join(), "made at its public address");
    }

    private void assertMade(String name, String ip) {
        var row = store.load(name).join().orElseThrow(() -> new AssertionError(name + " is not made"));
        assertEquals(Logins.hashToUsername(Logins.usernameToHash(name)), row.username());
        var data = store.loginData(name).join().orElseThrow();
        assertTrue(BCrypt.checkpw(PASSWORD, data.password()), name + "'s password");
        assertEquals(1, store.registeredSince(ip, -1).join(), "made from " + ip);
    }

    private void assertMadeOnce(String name) {
        store.load(name).join().orElseThrow(() -> new AssertionError(name + " is not made"));
        assertTrue(BCrypt.checkpw(PASSWORD, store.loginData(name).join().orElseThrow().password()), name + "'s password");
    }

    /** A custom client's registration (LoginPacketHandler.java:729-743): the name, the password and an email, as lines. */
    private static byte[] custom(String name) {
        return (name + "\n" + PASSWORD + "\nsomeone@example.com\n").getBytes(StandardCharsets.ISO_8859_1);
    }

    /** Feeds the bytes to a fresh connection's decoder. */
    private Wire feed(String host, byte[] bytes) {
        Wire wire = new Wire(host);
        wire.decoder.feed(bytes, bytes.length, false, wire.frames::add);
        assertEquals(1, wire.frames.size(), "one frame");
        return wire;
    }

    /** Hands a fresh connection's one frame to the login handler, then runs the executor's passes. */
    private Wire submit(Logins logins, String host, int sessionId, byte[] bytes) {
        Wire wire = feed(host, bytes);
        Session s = new Session(wire);
        s.sessionId = sessionId;
        s.loginFrame = wire.frames.getFirst();
        logins.submit(s, rsa);
        logins.runBetweenTicks();
        logins.tickDone();
        logins.runBetweenTicks();
        assertNull(s.player);
        assertEquals(List.of(), logins.takeJoins());
        return wire;
    }

    /** 38's registration: the hash, the password on 20 bytes, an email on 40, three ints. */
    private static byte[] retro80(String name) {
        return retro80(name, PASSWORD);
    }

    private static byte[] retro80(String name, String password) {
        ByteBuffer b = ByteBuffer.allocate(80);
        b.putLong(Logins.usernameToHash(name));
        b.put(String.format("%-20s", password).getBytes(StandardCharsets.ISO_8859_1));
        b.put(String.format("%-40s", "someone@example.com").getBytes(StandardCharsets.ISO_8859_1));
        b.putInt(0).putInt(1).putInt(0);
        return b.array();
    }

    /**
     * The RSA layouts: the version, the hash, a refer id from 136 to 177, three blocks of four nonces, the session id and
     * seven characters of the password, then the random.dat int.
     */
    private static byte[] blocks(int version, String name, int session, int secondSession) {
        return blocks(version, name, session, secondSession, PASSWORD);
    }

    private static byte[] blocks(int version, String name, int session, int secondSession, String password) {
        ByteArrayOutputStream p = new ByteArrayOutputStream();
        p.write(version >> 8);
        p.write(version);
        p.writeBytes(ByteBuffer.allocate(8).putLong(Logins.usernameToHash(name)).array());
        if (version > 135 && version <= 177) {
            p.write(0);
            p.write(0);
        }
        byte[] text = String.format("%-21s", password).getBytes(StandardCharsets.UTF_8);
        for (int i = 0; i < 3; i++) {
            ByteBuffer plain = ByteBuffer.allocate(15);
            plain.put((byte) 1).put((byte) 2).put((byte) 3).put((byte) 4);
            plain.putInt(i == 1 ? secondSession : session).put(text, i * 7, 7);
            byte[] block = new BigInteger(1, plain.array()).modPow(rsa.exponent(), rsa.modulus()).toByteArray();
            p.write(block.length);
            p.writeBytes(block);
        }
        p.writeBytes(new byte[] {9, 8, 7, 6});
        return p.toByteArray();
    }

    /** A u16 length counting the opcode, the opcode, the payload: the frame below 93. */
    private static byte[] u16Length(int opcode, byte[] payload) {
        ByteBuffer b = ByteBuffer.allocate(3 + payload.length);
        b.putShort((short) (payload.length + 1)).put((byte) opcode).put(payload);
        return b.array();
    }

    /** An authentic frame under 160 bytes: the length, the payload's last byte, the opcode, the rest of the payload. */
    private static byte[] oneByteLength(int opcode, byte[] payload) {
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
        final List<Frame> frames = new ArrayList<>();
        final String host;
        int writtenAtClose = -1;

        Wire(String host) {
            this.host = host;
        }

        /** Exactly {@code hex} written; then the close and nothing after it, or the connection left open. */
        void assertAnswered(String hex, boolean closed, String what) {
            assertEquals(hex, HexFormat.of().formatHex(written.toByteArray()), what + ": what is written");
            assertEquals(closed ? written.size() : -1, writtenAtClose, what + (closed ? ": closed after its answer" : ": left open"));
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
            return host;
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
