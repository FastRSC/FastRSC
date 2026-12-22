package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import fastrsc.server.net.Frame;
import fastrsc.server.protocol.HostedCommandSamples.Sample;
import fastrsc.server.protocol.HostedCommandSamples.State;
import fastrsc.server.protocol.Inbound.Op;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.EnumSet;
import java.util.List;
import java.util.Set;
import java.util.SplittableRandom;
import java.util.TreeSet;
import org.junit.jupiter.api.Test;

/**
 * A hosted bot's typed commands read into the records the custom client's packets for the same fields make, in every
 * parse state. A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedDecoderTest {

    private static final State IN_WORLD = new State(true, false, false, false, false);

    /**
     * The custom parser's ops no command makes, and why: a moderator's teleport; reporting abuse; a cast on a boundary,
     * whose packet the custom client writes in an order the parser does not read; the definitions the parser makes
     * nothing of; and the login and the account's security, which a hosted token's session never changes.
     */
    static final Set<Op> LEFT_OUT = EnumSet.of(Op.BLINK, Op.REPORT_ABUSE, Op.CAST_ON_BOUNDARY, Op.NPC_DEFINITION_REQUEST, Op.LOGIN,
            Op.REGISTER_ACCOUNT, Op.FORGOT_PASSWORD, Op.RECOVERY_ATTEMPT, Op.CHANGE_PASS, Op.SET_RECOVERY, Op.SET_DETAILS,
            Op.CANCEL_RECOVERY_REQUEST, Op.CHANGE_DETAILS_REQUEST);

    /** The interface options the commands send: the bank's modes and moves, a batch's cancel, the bank PIN, auctions. */
    static final Set<Integer> OPTIONS = Set.of(0, 1, 2, 3, 4, 5, 6, 8, 10);

    private static Inbound hosted(int kind, byte[] fields) {
        return HostedDecoder.INSTANCE.decode(new Frame(kind, fields, fields.length + 1, true, fields.length, null, false, true), IN_WORLD);
    }

    private static Inbound custom(int opcode, byte[] payload) {
        return Codecs.decoder(ClientProfile.Family.CUSTOM).decode(new Frame(opcode, payload, payload.length + 3, true, payload.length),
                IN_WORLD);
    }

    @Test
    void a_walk_is_the_custom_clients_walk_to_a_point() {
        // The first step at (130, 650), then corners 3 west and 2 south of it, and 5 east.
        byte[] fields = {0, (byte) 130, 2, (byte) 138, 2, 3, 2, (byte) -5, 0};
        byte[] packet = {0, (byte) 130, 2, (byte) 138, 3, 2, (byte) -5, 0};
        Inbound walk = hosted(HostedDecoder.WALK, fields);
        assertEquals(custom(187, packet), walk);
        assertEquals(new Inbound.Walk(Op.WALK_TO_POINT, new Inbound.Point(130, 650),
                List.of(new Inbound.Point(3, 2), new Inbound.Point(-5, 0))), walk);
    }

    @Test
    void a_heartbeat_and_a_logout_are_the_custom_clients() {
        assertEquals(custom(67, new byte[0]), hosted(HostedDecoder.HEARTBEAT, new byte[0]));
        assertEquals(custom(102, new byte[0]), hosted(HostedDecoder.LOGOUT, new byte[0]));
    }

    @Test
    void a_take_is_the_custom_clients_take_of_a_ground_item() {
        byte[] fields = {0, (byte) 130, 2, (byte) 138, 0, 10};
        Inbound take = hosted(HostedDecoder.TAKE, fields);
        assertEquals(custom(247, fields), take);
        assertEquals(new Inbound.TargetPosition(Op.GROUND_ITEM_TAKE, new Inbound.Point(130, 650), 10), take);
    }

    /**
     * Every command, its fields drawn at random, in every parse state: the record the custom parser makes of the client's
     * packet for the same fields. Together they make every op the custom parser makes, but those left out.
     */
    @Test
    void every_command_in_every_state_is_the_record_of_the_clients_packet() {
        SplittableRandom r = new SplittableRandom(5);
        Set<Op> made = EnumSet.noneOf(Op.class);
        Set<Integer> options = new TreeSet<>();
        int compared = 0;
        for (int kind = 1; kind <= HostedDecoder.LAST; kind++) {
            for (int i = 0; i < 100; i++) {
                Sample s = HostedCommandSamples.sample(kind, r);
                for (State c : State.all()) {
                    Inbound want = s.custom(c);
                    Inbound got = s.hosted(c);
                    if (!HostedCommandSamples.same(want, got)) {
                        fail("command " + kind + " in " + c + ": " + HostedCommandSamples.show(got) + ", the client's packet "
                                + HostedCommandSamples.show(want));
                    }
                    compared++;
                    if (got != null) {
                        made.add(got.op());
                        assertTrue(Codecs.sends(ClientProfile.Family.CUSTOM, got.op()), got.op() + " a custom client sends");
                        if (got instanceof Inbound.Options o) {
                            options.add(o.index());
                        }
                    }
                }
            }
        }
        System.out.println("HostedDecoderTest: " + HostedDecoder.LAST + " commands, " + compared + " compared, " + made.size() + " ops");
        Set<Op> all = fastrsc.server.protocol.custom.Parser.ops();
        Set<Op> missing = EnumSet.copyOf(all);
        missing.removeAll(made);
        missing.removeAll(LEFT_OUT);
        assertEquals(Set.of(), missing, "the parser's ops no command makes and not left out");
        Set<Op> both = EnumSet.copyOf(made);
        both.retainAll(LEFT_OUT);
        assertEquals(Set.of(), both, "ops left out that a command makes");
        assertTrue(all.containsAll(LEFT_OUT), "every op left out is the parser's");
        assertEquals(new TreeSet<>(OPTIONS), options, "the interface options the commands send");
    }

    /**
     * The relabel replay's input half: the record the parser made of a client's packet back into a command, which reads
     * into the same record in the same state, for every command's packets in every state.
     */
    @Test
    void every_record_of_a_clients_packet_is_a_commands() {
        SplittableRandom r = new SplittableRandom(6);
        int encoded = 0;
        for (int kind = 1; kind <= HostedDecoder.LAST; kind++) {
            for (int i = 0; i < 50; i++) {
                Sample s = HostedCommandSamples.sample(kind, r);
                for (State c : State.all()) {
                    Inbound want = s.custom(c);
                    if (want == null) {
                        continue;
                    }
                    byte[] command = HostedEncoder.command(want, c);
                    if (command == null) {
                        fail("no command for " + HostedCommandSamples.show(want) + " in " + c);
                    }
                    byte[] fields = java.util.Arrays.copyOfRange(command, 1, command.length);
                    Inbound got = HostedDecoder.INSTANCE.decode(new Frame(command[0] & 0xFF, fields, command.length, true, fields.length, null,
                            false, true), c);
                    assertTrue(HostedCommandSamples.same(want, got), HostedCommandSamples.show(got) + ", wanted " + HostedCommandSamples.show(want));
                    encoded++;
                }
            }
        }
        System.out.println("HostedDecoderTest: " + encoded + " records back into commands");
        for (Op op : LEFT_OUT) {
            assertNull(HostedEncoder.command(new Inbound.NoPayload(op), new State(true, false, false, false, false)), op + " left out");
        }
    }

    /** The vector the engine's command writer is held to: one of each command, in kind order (bot-lang-rs/engine's link::command). */
    @Test
    void the_engines_commands_are_the_vectors_records() throws java.io.IOException {
        byte[] frame;
        try (java.io.InputStream in = HostedDecoderTest.class.getResourceAsStream("/fastrsc/server/net/engine-link-vectors.txt")) {
            String line = new String(in.readAllBytes(), StandardCharsets.UTF_8).lines().filter(l -> l.startsWith("every-command\t"))
                    .findFirst().orElseThrow();
            frame = java.util.HexFormat.of().parseHex(line.substring(line.indexOf('\t') + 1));
        }
        java.nio.ByteBuffer b = java.nio.ByteBuffer.wrap(frame);
        assertEquals(frame.length - 4, b.getInt());
        assertEquals(2, b.get(), "COMMANDS");
        assertEquals(3, b.getShort(), "world");
        assertEquals(1, b.getInt(), "join");
        int count = b.getInt();
        // Logged in, a duel to decline, bank notes, drop amounts and the equipment tab.
        State c = new State(true, true, true, true, true);
        List<Inbound> want = List.of(new Inbound.NoPayload(Op.HEARTBEAT),
                new Inbound.Walk(Op.WALK_TO_POINT, new Inbound.Point(122, 647), List.of(new Inbound.Point(3, 0), new Inbound.Point(5, -2))),
                new Inbound.NoPayload(Op.LOGOUT), new Inbound.TargetPosition(Op.GROUND_ITEM_TAKE, new Inbound.Point(130, 650), 10),
                new Inbound.Walk(Op.WALK_TO_ENTITY, new Inbound.Point(125, 650), List.of(new Inbound.Point(-1, 1))),
                new Inbound.NoPayload(Op.CONFIRM_LOGOUT), new Inbound.MenuOption(Op.QUESTION_DIALOG_ANSWER, 2),
                new Inbound.CombatStyle(Op.COMBAT_STYLE_CHANGED, 3), new Inbound.Sleep(Op.SLEEPWORD_ENTERED, 100, "\u0001\0wool\0"),
                new Inbound.TargetMob(Op.NPC_TALK_TO, 17), new Inbound.TargetMob(Op.NPC_COMMAND, 18), new Inbound.TargetMob(Op.NPC_COMMAND2, 19),
                new Inbound.TargetMob(Op.NPC_ATTACK, 300), new Inbound.ItemOnMob(Op.NPC_USE_ITEM, 21, 4),
                new Inbound.Spell(Op.CAST_ON_NPC, 1, 22, null, 0), new Inbound.TargetObject(Op.OBJECT_COMMAND, new Inbound.Point(131, 651), 0),
                new Inbound.TargetObject(Op.OBJECT_COMMAND2, new Inbound.Point(132, 652), 0),
                new Inbound.ItemOnObject(Op.USE_ITEM_ON_SCENERY, new Inbound.Point(133, 653), 0, 5, 0),
                new Inbound.Spell(Op.CAST_ON_SCENERY, 16, 0, new Inbound.Point(134, 654), 0),
                new Inbound.TargetObject(Op.INTERACT_WITH_BOUNDARY, new Inbound.Point(135, 655), 1),
                new Inbound.TargetObject(Op.INTERACT_WITH_BOUNDARY2, new Inbound.Point(136, 656), 0),
                new Inbound.ItemOnObject(Op.USE_WITH_BOUNDARY, new Inbound.Point(137, 657), 1, -1, 1277),
                new Inbound.ItemOnGroundItem(Op.GROUND_ITEM_USE_ITEM, new Inbound.Point(138, 658), 6, 14),
                new Inbound.Spell(Op.CAST_ON_GROUND_ITEM, 16, 15, new Inbound.Point(139, 659), 0),
                new Inbound.Spell(Op.CAST_ON_LAND, 47, 0, new Inbound.Point(140, 660), 0), new Inbound.Spell(Op.CAST_ON_SELF, 12, 0, null, 0),
                new Inbound.Spell(Op.CAST_ON_INVENTORY_ITEM, 21, 7, null, 0), new Inbound.ItemOnItem(Op.ITEM_USE_ITEM, 8, 9),
                new Inbound.ItemCommand(Op.ITEM_COMMAND, 2, 1, 0, 1), new Inbound.ItemCommand(Op.ITEM_DROP, -1, 1, 1277, 0),
                new Inbound.Equip(Op.ITEM_EQUIP_FROM_INVENTORY, 3), new Inbound.Equip(Op.ITEM_UNEQUIP_FROM_INVENTORY, 4),
                new Inbound.Equip(Op.ITEM_UNEQUIP_FROM_EQUIPMENT, 5), new Inbound.Prayer(Op.PRAYER_ACTIVATED, 6),
                new Inbound.Prayer(Op.PRAYER_DEACTIVATED, 7), new Inbound.Bank(Op.BANK_CLOSE, 0, 0, false, 0, 0),
                new Inbound.Bank(Op.BANK_WITHDRAW, 10, 70000, true, 0, 0), new Inbound.Bank(Op.BANK_DEPOSIT, 546, 28, false, 0, 0),
                new Inbound.Bank(Op.BANK_DEPOSIT_ALL_FROM_INVENTORY, 0, 0, false, 0, 0),
                new Inbound.Bank(Op.BANK_DEPOSIT_ALL_FROM_EQUIPMENT, 0, 0, false, 0, 0), new Inbound.Equip(Op.ITEM_EQUIP_FROM_BANK, 9),
                new Inbound.Equip(Op.ITEM_REMOVE_TO_BANK, 4), new Inbound.Bank(Op.BANK_SAVE_PRESET, 0, 0, false, 0, 0),
                new Inbound.Bank(Op.BANK_LOAD_PRESET, 0, 0, false, 0, 1), option(0, 1, 0, 0, null, 0, 0, 0), option(1, 0, 0, 0, null, 0, 0, 0),
                option(4, 0, 3, 11, null, 0, 0, 0), option(6, 0, 0, 0, null, 0, 0, 0), option(8, 0, 0, 0, "1234", 0, 0, 0),
                option(10, 1, 0, 0, null, 10, 500, 9000), new Inbound.Shop(Op.SHOP_CLOSE, 0, 0, 0, 0), new Inbound.Shop(Op.SHOP_BUY, 135, 4, 0, 1),
                new Inbound.Shop(Op.SHOP_SELL, 136, 0, 0, 2), new Inbound.TargetMob(Op.PLAYER_ATTACK, 40),
                new Inbound.TargetMob(Op.PLAYER_FOLLOW, 41), new Inbound.ItemOnMob(Op.PLAYER_USE_ITEM, 42, 1),
                new Inbound.Spell(Op.PLAYER_CAST_PVP, 1, 43, null, 0),
                new Inbound.PlayerTrade(Op.PLAYER_INIT_TRADE_REQUEST, 44, 0, null, null, null, 0),
                new Inbound.PlayerTrade(Op.PLAYER_ACCEPTED_INIT_TRADE_REQUEST, 0, 0, null, null, null, 0),
                new Inbound.PlayerTrade(Op.PLAYER_ACCEPTED_TRADE, 0, 0, null, null, null, 0),
                new Inbound.PlayerTrade(Op.PLAYER_DECLINED_TRADE, 0, 0, null, null, null, 0),
                new Inbound.PlayerTrade(Op.PLAYER_ADDED_ITEMS_TO_TRADE_OFFER, 0, 2, new int[] {10, 546}, new int[] {1000, 3},
                        new boolean[] {false, true}, 0),
                new Inbound.PlayerDuel(Op.PLAYER_DUEL, 45, 0, null, null, null, 0, 0, 0, 0),
                new Inbound.PlayerDuel(Op.DUEL_FIRST_SETTINGS_CHANGED, 0, 0, null, null, null, 1, 0, 1, 0),
                new Inbound.PlayerDuel(Op.DUEL_OFFER_ITEM, 0, 2, new int[] {10, 546}, new int[] {1000, 3}, new boolean[] {false, true}, 0, 0,
                        0, 0),
                new Inbound.PlayerDuel(Op.DUEL_FIRST_ACCEPTED, 0, 0, null, null, null, 0, 0, 0, 0),
                new Inbound.PlayerDuel(Op.DUEL_SECOND_ACCEPTED, 0, 0, null, null, null, 0, 0, 0, 0),
                new Inbound.PlayerDuel(Op.DUEL_DECLINED, 0, 0, null, null, null, 0, 0, 0, 0), new Inbound.Chat(Op.CHAT_MESSAGE, "Hello \u00e9"),
                new Inbound.Command(Op.COMMAND, "onlinelist"),
                new Inbound.Friend(Op.SOCIAL_SEND_PRIVATE_MESSAGE, "Zo" + (char) (byte) 0xC3 + (char) (byte) 0xAB, "hi"),
                new Inbound.Friend(Op.SOCIAL_ADD_FRIEND, "Ann", null), new Inbound.Friend(Op.SOCIAL_REMOVE_FRIEND, "\0Ann\0", null),
                new Inbound.Friend(Op.SOCIAL_ADD_IGNORE, "Bob", null), new Inbound.Friend(Op.SOCIAL_REMOVE_IGNORE, "\0Bob\0", null),
                new Inbound.Friend(Op.SOCIAL_ADD_DELAYED_IGNORE, "Cy", null), new Inbound.PrivacySettings(Op.PRIVACY_SETTINGS_CHANGED, 0, 1, 0, 1, 0),
                new Inbound.GameSetting(Op.GAME_SETTINGS_CHANGED, 2, 1, 0, 0, 1, 0),
                new Inbound.PlayerAppearance(Op.PLAYER_APPEARANCE_CHANGE, 2, 5, 1, 2, 8, 14, 0, 2, -1, 0, 0, 1),
                new Inbound.NoPayload(Op.SKIP_TUTORIAL), new Inbound.NoPayload(Op.ON_BLACK_HOLE));
        assertEquals(HostedDecoder.LAST, count, "one of each command");
        assertEquals(HostedDecoder.LAST, want.size());
        for (int i = 0; i < count; i++) {
            assertEquals(3, b.get(), "a COMMAND");
            assertEquals(7, b.getInt(), "seat");
            byte[] body = new byte[b.getShort()];
            b.get(body);
            int kind = body[0] & 0xFF;
            assertEquals(i + 1, kind, "kind order");
            byte[] fields = java.util.Arrays.copyOfRange(body, 1, body.length);
            Inbound got = HostedDecoder.INSTANCE.decode(new Frame(kind, fields, body.length, true, fields.length, null, false, true), c);
            assertTrue(HostedCommandSamples.same(want.get(i), got), "command " + kind + ": " + HostedCommandSamples.show(got) + ", wanted "
                    + HostedCommandSamples.show(want.get(i)));
        }
        assertEquals(0, b.remaining());
    }

    private static Inbound option(int index, int value, int slot, int to, String pin, int id, int amount, int price) {
        return new Inbound.Options(Op.INTERFACE_OPTIONS, index, value, 0, 0, slot, to, pin, id, amount, price, null, null, null);
    }

    @Test
    void a_state_shapes_the_record_as_it_shapes_the_packets() {
        State loggedOut = new State(false, false, false, false, false);
        assertNull(HostedDecoder.INSTANCE.decode(frame(HostedDecoder.ITEM_CAST, 0, 1, 0, 2), loggedOut), "4 is not a cast logged out");
        Inbound declined = HostedDecoder.INSTANCE.decode(frame(HostedDecoder.DUEL_DECLINE), new State(true, true, false, false, false));
        assertEquals(Op.DUEL_DECLINED, declined.op());
        assertEquals(Op.CHANGE_RECOVERY_REQUEST, HostedDecoder.INSTANCE.decode(frame(HostedDecoder.DUEL_DECLINE), IN_WORLD).op(),
                "197 with no duel to decline");
        // A worn item dropped: slot -1, 1,000 of it, item 1277. Without drop amounts the parser reads one, and the id from
        // the amount's high half.
        Frame drop = frame(HostedDecoder.ITEM_DROP, 0xFF, 0xFF, 0, 0, 3, 0xE8, 0x04, 0xFD);
        assertEquals(new Inbound.ItemCommand(Op.ITEM_DROP, -1, 1000, 1277, 0),
                HostedDecoder.INSTANCE.decode(drop, new State(true, false, false, true, false)));
        assertEquals(new Inbound.ItemCommand(Op.ITEM_DROP, -1, 1, 0, 0), HostedDecoder.INSTANCE.decode(drop, IN_WORLD));
    }

    @Test
    void names_and_lines_read_as_the_clients() {
        // Each of the text's UTF-8 bytes a char, as the parser reads a byte.
        assertEquals(new Inbound.Friend(Op.SOCIAL_ADD_FRIEND, "Zo" + (char) (byte) 0xC3 + (char) (byte) 0xAB, null),
                hosted(HostedDecoder.FRIEND_ADD, str("Zo\u00eb")));
        assertEquals(new Inbound.Friend(Op.SOCIAL_REMOVE_FRIEND, "\0Zo" + (char) (byte) 0xEB + "\0", null),
                hosted(HostedDecoder.FRIEND_REMOVE, str("Zo\u00eb")));
        assertEquals(new Inbound.Sleep(Op.SLEEPWORD_ENTERED, 100, "\u0001\0wool?\0"), hosted(HostedDecoder.SLEEP_WORD, str("wool\u4e2d")));
        assertEquals(new Inbound.Chat(Op.CHAT_MESSAGE, "Hello \u20ac?"), hosted(HostedDecoder.CHAT, str("Hello \u20ac\u4e2d")));
    }

    @Test
    void a_command_cut_short_or_too_long_or_of_no_kind_is_malformed() {
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.WALK, new byte[] {0, 1, 0, 2, 1, 5}));
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.WALK, new byte[] {0, 1, 0, 2, 0, 9}));
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.HEARTBEAT, new byte[] {1}));
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.TAKE, new byte[] {0, 1, 0, 2, 0}));
        assertThrows(MalformedPacket.class, () -> hosted(0, new byte[0]));
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.LAST + 1, new byte[0]));
    }

    @Test
    void a_command_no_client_could_write_is_malformed() {
        // A newline ends the client's name early; the client refuses a zero in a null-led one; a string not UTF-8.
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.FRIEND_ADD, str("a\nb")));
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.FRIEND_REMOVE, str("a\nb")));
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.FRIEND_REMOVE, str("a\0b")));
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.FRIEND_ADD, new byte[] {0, 1, (byte) 0xC3}));
        // An offer of 128 items, whose count the parser reads negative.
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.TRADE_OFFER, new byte[] {(byte) 128}));
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.ITEM_MOVE, new byte[] {6, 0, 0, 0, 0, 0, 0, 0, 0}));
        // A moderator's delete from the auction house.
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.AUCTION, new byte[] {5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0}));
        assertThrows(MalformedPacket.class, () -> hosted(HostedDecoder.CHAT, str("x".repeat(5000))));
    }

    private static Frame frame(int kind, int... fields) {
        byte[] b = new byte[fields.length];
        for (int i = 0; i < b.length; i++) {
            b[i] = (byte) fields[i];
        }
        return new Frame(kind, b, b.length + 1, true, b.length, null, false, true);
    }

    private static byte[] str(String s) {
        byte[] b = s.getBytes(StandardCharsets.UTF_8);
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        o.write(b.length >> 8);
        o.write(b.length);
        o.writeBytes(b);
        return o.toByteArray();
    }
}
