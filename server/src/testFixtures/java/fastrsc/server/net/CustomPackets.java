package fastrsc.server.net;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;

/**
 * The custom client's packets as the custom parser reads them (fastrsc.server.protocol.custom.Parser), framed as a bot
 * channel's DATA and a map link's COMMAND carry them: a u16 length counting the opcode, the opcode, the payload. For a
 * test that plays a character as the page does (docs/2026-11-24-world-map.md §7.8).
 */
public final class CustomPackets {

    public static final int HEARTBEAT = 67;
    public static final int WALK = 187;
    public static final int LOGOUT = 102;
    public static final int CHAT = 216;
    public static final int PRIVATE_MESSAGE = 218;
    public static final int MENU_REPLY = 116;
    public static final int TALK = 153;
    public static final int TAKE = 247;
    public static final int ITEM_COMMAND = 90;
    public static final int EQUIP = 169;
    public static final int BANK_CLOSE = 212;
    public static final int BANK_WITHDRAW = 22;
    public static final int BANK_DEPOSIT = 23;
    public static final int SHOP_BUY = 236;
    public static final int SHOP_CLOSE = 166;
    public static final int TRADE_REQUEST = 142;
    public static final int TRADE_OFFER = 46;
    public static final int TRADE_ACCEPT = 55;
    public static final int TRADE_CONFIRM = 104;
    public static final int DUEL = 103;
    public static final int CAST_ON_SELF = 137;
    public static final int CAST_ON_NPC = 50;
    public static final int PRAYER_ON = 60;
    public static final int PRAYER_OFF = 254;
    public static final int SLEEPWORD = 45;
    public static final int COMMAND = 38;

    private final ByteArrayOutputStream out = new ByteArrayOutputStream();

    private CustomPackets() {}

    /** Packets to be framed one after another. */
    public static CustomPackets of() {
        return new CustomPackets();
    }

    /** The frames so far, one COMMAND's bytes. */
    public byte[] bytes() {
        return out.toByteArray();
    }

    /** {@code opcode} with {@code payload}. */
    public CustomPackets packet(int opcode, byte[] payload) {
        int length = payload.length + 1;
        out.write(length >> 8);
        out.write(length);
        out.write(opcode);
        out.writeBytes(payload);
        return this;
    }

    public CustomPackets heartbeat() {
        return packet(HEARTBEAT, new byte[0]);
    }

    public CustomPackets logout() {
        return packet(LOGOUT, new byte[0]);
    }

    /** A walk to ({@code x}, {@code y}), the client's path finding leaving the steps to the server. */
    public CustomPackets walk(int x, int y) {
        return packet(WALK, payload().s(x).s(y).done());
    }

    /** Public chat. */
    public CustomPackets chat(String text) {
        return packet(CHAT, fastrsc.server.protocol.ChatCipher.encode(text));
    }

    /** A private message to {@code to}. */
    public CustomPackets privateMessage(String to, String text) {
        return packet(PRIVATE_MESSAGE, payload().str(to).raw(fastrsc.server.protocol.ChatCipher.encode(text)).done());
    }

    /** A {@code ::command}, its text without the colons. */
    public CustomPackets command(String text) {
        return packet(COMMAND, payload().str(text).done());
    }

    /** A menu's option, from 0. */
    public CustomPackets menu(int option) {
        return packet(MENU_REPLY, payload().b(option).done());
    }

    /** Talk to the NPC of server index {@code index}. */
    public CustomPackets talk(int index) {
        return packet(TALK, payload().s(index).done());
    }

    /** Take item {@code id} off the ground at ({@code x}, {@code y}). */
    public CustomPackets take(int x, int y, int id) {
        return packet(TAKE, payload().s(x).s(y).s(id).done());
    }

    /** The inventory item in {@code slot}'s first command (eat, bury, ...). */
    public CustomPackets itemCommand(int slot) {
        return packet(ITEM_COMMAND, payload().s(slot).i(1).b(0).done());
    }

    /** Wield the inventory item in {@code slot}. */
    public CustomPackets equip(int slot) {
        return packet(EQUIP, payload().s(slot).done());
    }

    public CustomPackets bankClose() {
        return packet(BANK_CLOSE, new byte[0]);
    }

    /** Deposit {@code amount} of item {@code id}; {@code notes} on a world with bank notes. */
    public CustomPackets deposit(int id, int amount, boolean notes) {
        Payload p = payload().s(id).i(amount);
        return packet(BANK_DEPOSIT, (notes ? p.b(0) : p).done());
    }

    /** Withdraw {@code amount} of item {@code id}; {@code notes} on a world with bank notes, unnoted. */
    public CustomPackets withdraw(int id, int amount, boolean notes) {
        Payload p = payload().s(id).i(amount);
        return packet(BANK_WITHDRAW, (notes ? p.b(0) : p).done());
    }

    /** Buy {@code amount} of item {@code id} from the open shop, which holds {@code stock} of it. */
    public CustomPackets buy(int id, int stock, int amount) {
        return packet(SHOP_BUY, payload().s(id).s(stock).s(amount).done());
    }

    public CustomPackets shopClose() {
        return packet(SHOP_CLOSE, new byte[0]);
    }

    /** Ask the player of server index {@code index} to trade. */
    public CustomPackets tradeRequest(int index) {
        return packet(TRADE_REQUEST, payload().s(index).done());
    }

    /** Offer {@code amount} of item {@code id} in the trade. */
    public CustomPackets tradeOffer(int id, int amount) {
        return packet(TRADE_OFFER, payload().b(1).s(id).i(amount).s(0).done());
    }

    /** Accept the trade's first screen. */
    public CustomPackets tradeAccept() {
        return packet(TRADE_ACCEPT, new byte[0]);
    }

    /** Accept the trade's second screen. */
    public CustomPackets tradeConfirm() {
        return packet(TRADE_CONFIRM, new byte[0]);
    }

    /** Ask the player of server index {@code index} to duel. */
    public CustomPackets duel(int index) {
        return packet(DUEL, payload().s(index).done());
    }

    /** Cast spell {@code spell} on oneself. */
    public CustomPackets castOnSelf(int spell) {
        return packet(CAST_ON_SELF, payload().s(spell).done());
    }

    /** Cast spell {@code spell} on the NPC of server index {@code index}. */
    public CustomPackets castOnNpc(int index, int spell) {
        return packet(CAST_ON_NPC, payload().s(spell).s(index).done());
    }

    public CustomPackets prayerOn(int prayer) {
        return packet(PRAYER_ON, payload().b(prayer).done());
    }

    public CustomPackets prayerOff(int prayer) {
        return packet(PRAYER_OFF, payload().b(prayer).done());
    }

    /** The sleep word, as the sleep screen sends it. */
    public CustomPackets sleepword(String word) {
        return packet(SLEEPWORD, payload().str(word).done());
    }

    private static Payload payload() {
        return new Payload();
    }

    /** A payload under construction, big-endian. */
    private static final class Payload {
        private final ByteArrayOutputStream b = new ByteArrayOutputStream();

        Payload b(int v) {
            b.write(v);
            return this;
        }

        Payload s(int v) {
            b.write(v >> 8);
            b.write(v);
            return this;
        }

        Payload i(int v) {
            return s(v >> 16).s(v);
        }

        Payload raw(byte[] v) {
            b.writeBytes(v);
            return this;
        }

        /** A string as {@code readString} reads it: its bytes, then a newline. */
        Payload str(String v) {
            b.writeBytes(v.getBytes(StandardCharsets.ISO_8859_1));
            b.write(10);
            return this;
        }

        byte[] done() {
            return b.toByteArray();
        }
    }
}
