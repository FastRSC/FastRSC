package fastrsc.tools.rerecord;

import static fastrsc.tools.rerecord.Hostile.p;

import fastrsc.tools.rerecord.Hostile.Client;
import fastrsc.tools.rerecord.Hostile.Driver;
import java.util.Map;
import java.util.function.Consumer;

/**
 * The hostile sessions {@link Hostile} records, each a sequence of the custom client's packets (PayloadCustomParser.java's
 * map and shapes) carrying values no client sends: indices past their lists, negative and overflowing amounts, ids that do
 * not exist, targets out of view, options past a menu, and orders across ticks that race (an offer changed after the other
 * side accepted, a logout mid-trade, the same packet twice in one tick). The players start as {@code ::testreset} places
 * them and play as ordinary users.
 */
final class Scenarios {

    private Scenarios() {}

    // The custom client's opcodes (PayloadCustomParser.java:22-304).
    static final int WALK_TO_POINT = 187;
    static final int ITEM_COMMAND = 90;
    static final int ITEM_DROP = 246;
    static final int ITEM_USE_ITEM = 91;
    static final int ITEM_EQUIP = 169;
    static final int ITEM_UNEQUIP = 170;
    static final int ITEM_UNEQUIP_FROM_EQUIPMENT = 168;
    static final int ITEM_EQUIP_FROM_BANK = 172;
    static final int ITEM_REMOVE_TO_BANK = 173;
    static final int GROUND_ITEM_USE_ITEM = 53;
    static final int USE_ITEM_ON_SCENERY = 115;
    static final int USE_WITH_BOUNDARY = 161;
    static final int NPC_USE_ITEM = 135;
    static final int PLAYER_USE_ITEM = 113;
    static final int CAST_ON_INVENTORY_ITEM = 4;
    static final int NPC_TALK_TO = 153;
    static final int NPC_COMMAND = 202;
    static final int NPC_COMMAND2 = 203;
    static final int NPC_ATTACK = 190;
    static final int PLAYER_ATTACK = 171;
    static final int PLAYER_FOLLOW = 165;
    static final int PLAYER_TRADE = 142;
    static final int PLAYER_DUEL = 103;
    static final int OBJECT_COMMAND = 136;
    static final int OBJECT_COMMAND2 = 79;
    static final int BOUNDARY = 14;
    static final int BOUNDARY2 = 127;
    static final int GROUND_ITEM_TAKE = 247;
    static final int BLINK = 59;
    static final int CAST_ON_SELF = 137;
    static final int CAST_ON_LAND = 158;
    static final int CAST_ON_NPC = 50;
    static final int CAST_ON_SCENERY = 99;
    static final int CAST_ON_GROUND_ITEM = 249;
    static final int CAST_ON_BOUNDARY = 180;
    static final int PLAYER_CAST_PVP = 229;
    static final int PRAYER_ON = 60;
    static final int PRAYER_OFF = 254;
    static final int CHAT = 216;
    static final int ADD_FRIEND = 195;
    static final int REMOVE_FRIEND = 167;
    static final int ADD_IGNORE = 132;
    static final int REMOVE_IGNORE = 241;
    static final int PRIVATE_MESSAGE = 218;
    static final int PRIVACY = 64;
    static final int GAME_SETTING = 111;
    static final int COMBAT_STYLE = 29;
    static final int MENU_ANSWER = 116;
    static final int APPEARANCE = 235;
    static final int SLEEPWORD = 45;
    static final int SKIP_TUTORIAL = 84;
    static final int ON_BLACK_HOLE = 86;
    static final int INTERFACE_OPTIONS = 199;
    static final int CHANGE_RECOVERY_REQUEST = 197;
    static final int CHANGE_DETAILS_REQUEST = 247;
    static final int SET_RECOVERY = 208;
    static final int SET_DETAILS = 253;
    static final int CANCEL_RECOVERY = 196;
    static final int BANK_CLOSE = 212;
    static final int BANK_WITHDRAW = 22;
    static final int BANK_DEPOSIT = 23;
    static final int BANK_DEPOSIT_ALL = 24;
    static final int BANK_DEPOSIT_ALL_WORN = 26;
    static final int BANK_SAVE_PRESET = 27;
    static final int BANK_LOAD_PRESET = 28;
    static final int SHOP_CLOSE = 166;
    static final int SHOP_BUY = 236;
    static final int SHOP_SELL = 221;
    static final int TRADE_ACCEPT_FIRST = 55;
    static final int TRADE_DECLINE = 230;
    static final int TRADE_OFFER = 46;
    static final int TRADE_ACCEPT_SECOND = 104;
    static final int DUEL_FIRST_ACCEPTED = 176;
    static final int DUEL_OFFER = 33;
    static final int DUEL_SECOND_ACCEPTED = 77;
    static final int DUEL_SETTINGS = 8;
    static final int DUEL_DECLINE = 197;
    static final int LOGOUT = 102;
    static final int HEARTBEAT = 67;

    static final int COINS = 10;
    static final int BONES = 20;
    static final int BRONZE_LONG_SWORD = 70;
    static final int WOODEN_SHIELD = 4;
    static final int AIR_RUNE = 33;
    static final int MIND_RUNE = 35;
    static final int SLEEPING_BAG = 1263;
    static final int SHARK = 546;

    /** A pack of a stack, a few unstackables, runes and a sleeping bag, at Lumbridge's spawn. */
    static final String PACK = "\"tp\":[122,647],\"inv\":[[10,1000],[20,1],[70,1],[4,1],[33,100],[35,100],[1263,1],[546,1]]";

    static final int[] SHORTS = {-1, 0, 1, 29, 30, 31, 255, 1999, 2000, 4999, 5000, 32767, -32768};
    static final int[] AMOUNTS = {0, -1, 1, 1000, 1001, Integer.MAX_VALUE, Integer.MIN_VALUE, 0x7FFFFC18};

    static Map<String, Consumer<Driver>> all() {
        Map<String, Consumer<Driver>> m = Hostile.ordered();
        m.put("items", Scenarios::items);
        m.put("targets", Scenarios::targets);
        m.put("magic", Scenarios::magic);
        m.put("social", Scenarios::social);
        m.put("settings", Scenarios::settings);
        m.put("bank", Scenarios::bank);
        m.put("shop", Scenarios::shop);
        m.put("trade", Scenarios::trade);
        m.put("trade-races", Scenarios::tradeRaces);
        m.put("trade-logout", d -> tradeLogout(d, false));
        // A trade's completion and a logout in one tick: two saves of one character in one pass (docs/hardening.md).
        m.put("trade-logout-same-tick", d -> tradeLogout(d, true));
        m.put("duel", Scenarios::duel);
        m.put("twice", Scenarios::twice);
        m.put("sleeping", Scenarios::sleeping);
        m.put("walks", Scenarios::walks);
        m.put("contested", Scenarios::contested);
        m.put("custom", Scenarios::custom);
        m.put("menus", Scenarios::menus);
        // A packet the parser throws on, every tick: upstream never lets the player go; fastrsc drops the connection at the
        // third (a candidate deviation, docs/hardening.md), so this one diverges by design.
        m.put("parse-failures", Scenarios::parseFailures);
        m.put("duel-fight", Scenarios::duelFight);
        // A loot-sharing party beside a stranger's drop and a member's (U160).
        m.put("share-loot", Scenarios::shareLoot);
        // The staff tools, by staff of upstream's groups (Staff).
        m.put("staff-kick-jail", Staff::kickJail);
        m.put("staff-ban", Staff::ban);
        m.put("staff-mute", Staff::mute);
        m.put("staff-ip", Staff::ip);
        m.put("staff-rename-group", Staff::renameGroup);
        m.put("staff-update", Staff::update);
        m.put("staff-restart", Staff::restart);
        return m;
    }

    private static void items(Driver d) {
        Client a = d.login("hitems", PACK);
        for (int slot : SHORTS) {
            for (int command : new int[] {0, 1, -1, 7}) {
                byte[] body = slot == -1 ? p().u16(slot).i32(1).u16(0).u8(command).done() : p().u16(slot).i32(1).u8(command).done();
                a.send(ITEM_COMMAND, body);
            }
            d.tick();
        }
        for (int amount : AMOUNTS) {
            a = d.alive(a);
            a.send(ITEM_COMMAND, p().u16(0).i32(amount).u8(0).done());
            d.tick();
        }
        for (int slot : SHORTS) {
            a = d.alive(a);
            a.send(ITEM_USE_ITEM, p().u16(slot).u16(0).done());
            a.send(ITEM_USE_ITEM, p().u16(0).u16(slot).done());
            d.tick();
        }
        a.send(ITEM_USE_ITEM, p().u16(0).u16(0).done());
        d.tick();
        for (int slot : SHORTS) {
            a = d.alive(a);
            a.send(ITEM_EQUIP, p().u16(slot).done());
            d.tick();
            a.send(ITEM_UNEQUIP, p().u16(slot).done());
            d.tick();
        }
        for (int slot : new int[] {-1, 0, 4, 11, 12, 13, 50, 127}) {
            a = d.alive(a);
            a.send(ITEM_UNEQUIP_FROM_EQUIPMENT, p().u8(slot).done());
            a.send(ITEM_REMOVE_TO_BANK, p().u8(slot).done());
            a.send(ITEM_EQUIP_FROM_BANK, p().u16(slot).done());
            d.tick();
        }
        for (int slot : SHORTS) {
            a = d.alive(a);
            a.send(GROUND_ITEM_USE_ITEM, p().u16(122).u16(647).u16(slot).u16(COINS).done());
            a.send(USE_ITEM_ON_SCENERY, p().u16(122).u16(646).u16(slot).done());
            a.send(USE_WITH_BOUNDARY, p().u16(122).u16(646).u8(0).u16(slot).done());
            a.send(NPC_USE_ITEM, p().u16(0).u16(slot).done());
            a.send(PLAYER_USE_ITEM, p().u16(0).u16(slot).done());
            a.send(CAST_ON_INVENTORY_ITEM, p().u16(0).u16(slot).done());
            d.tick(2);
        }
        for (int slot : SHORTS) {
            a = d.alive(a);
            a.send(ITEM_DROP, slot == -1 ? p().u16(slot).u16(0).done() : p().u16(slot).u16(0).done());
            d.tick(2);
        }
        d.tick(4);
    }

    private static void targets(Driver d) {
        Client a = d.login("htargets", PACK);
        int man = d.npc(11, 122, 647);
        int[] npcs = {-1, 0, 1, 1999, 4999, 5000, 32767, -32768, man};
        for (int op : new int[] {NPC_TALK_TO, NPC_COMMAND, NPC_COMMAND2, NPC_ATTACK}) {
            for (int i : npcs) {
                a = d.alive(a);
                a.send(op, p().u16(i).done());
                d.tick(2);
            }
        }
        int[] players = {-1, 0, 1, 1999, 2000, 32767};
        for (int op : new int[] {PLAYER_ATTACK, PLAYER_FOLLOW, PLAYER_TRADE, PLAYER_DUEL}) {
            for (int i : players) {
                a = d.alive(a);
                a.send(op, p().u16(i).done());
                d.tick(2);
            }
        }
        int[][] tiles = {{-1, -1}, {0, 0}, {122, 646}, {122, 647}, {32767, 32767}, {-32768, 5}, {2000, 4000}, {130, 640}};
        for (int[] t : tiles) {
            a = d.alive(a);
            a.send(OBJECT_COMMAND, p().u16(t[0]).u16(t[1]).done());
            d.tick(2);
            a.send(OBJECT_COMMAND2, p().u16(t[0]).u16(t[1]).done());
            d.tick(2);
            for (int dir : new int[] {-1, 0, 4, 127}) {
                a = d.alive(a);
                a.send(BOUNDARY, p().u16(t[0]).u16(t[1]).u8(dir).done());
                a.send(BOUNDARY2, p().u16(t[0]).u16(t[1]).u8(dir).done());
                d.tick();
            }
            for (int id : new int[] {-1, COINS, 5000}) {
                a = d.alive(a);
                a.send(GROUND_ITEM_TAKE, p().u16(t[0]).u16(t[1]).u16(id).done());
                d.tick();
            }
            a.send(BLINK, p().u16(t[0]).u16(t[1]).done());
            d.tick();
        }
        d.tick(4);
    }

    private static void magic(Driver d) {
        Client a = d.login("hmagic", PACK + ",\"stats\":60");
        int man = d.npc(11, 122, 647);
        int[] spells = {-1, 0, 1, 15, 49, 50, 100, 255, 32767, -32768};
        for (int spell : spells) {
            a = d.alive(a);
            a.send(CAST_ON_SELF, p().u16(spell).done());
            d.tick(2);
            a.send(CAST_ON_NPC, p().u16(spell).u16(man).done());
            d.tick(2);
            a.send(CAST_ON_NPC, p().u16(spell).u16(5000).done());
            d.tick(2);
            a.send(CAST_ON_INVENTORY_ITEM, p().u16(spell).u16(0).done());
            a.send(CAST_ON_LAND, p().u16(spell).u16(123).u16(647).done());
            d.tick(2);
            a.send(CAST_ON_SCENERY, p().u16(spell).u16(122).u16(646).done());
            d.tick(2);
            a.send(CAST_ON_GROUND_ITEM, p().u16(spell).u16(122).u16(647).u16(COINS).done());
            d.tick(2);
            a.send(CAST_ON_BOUNDARY, p().u16(spell).u16(122).u16(646).u8(0).done());
            d.tick(2);
            a.send(PLAYER_CAST_PVP, p().u16(spell).u16(1).done());
            d.tick(2);
        }
        for (int prayer : new int[] {-1, 0, 7, 8, 13, 14, 50, 127, -128}) {
            a = d.alive(a);
            a.send(PRAYER_ON, p().u8(prayer).done());
            d.tick();
            a.send(PRAYER_OFF, p().u8(prayer).done());
            d.tick();
        }
        d.tick(4);
    }

    private static void social(Driver d) {
        Client a = d.login("hsocial", PACK);
        Client b = d.login("hfriend", "\"tp\":[123,647]");
        for (int n : new int[] {0, 1, 2, 80, 200, 1000, 4000}) {
            byte[] noise = new byte[n];
            new java.util.Random(n).nextBytes(noise);
            a.send(CHAT, noise);
            d.tick();
        }
        for (String name : new String[] {"", "hfriend", "hsocial", "x".repeat(20), "x".repeat(300), "nobody here",
                "@red@colour", "aéb"}) {
            a.send(ADD_FRIEND, p().line(name).done());
            d.tick();
            a.send(PRIVATE_MESSAGE, p().line(name).bytes(new byte[] {5, 1, 2, 3, 4, 5}).done());
            d.tick();
            a.send(ADD_IGNORE, p().line(name).done());
            d.tick();
            a.send(REMOVE_IGNORE, p().line(name).done());
            a.send(REMOVE_FRIEND, p().line(name).done());
            d.tick();
        }
        a.send(ADD_FRIEND, p().line("hfriend").done());
        d.tick();
        byte[] big = new byte[3000];
        new java.util.Random(7).nextBytes(big);
        a.send(PRIVATE_MESSAGE, p().line("hfriend").bytes(big).done());
        d.tick(2);
        for (String command : new String[] {"", " ", "item 10 1000", "quickbank", "tp 100 100", "x".repeat(2000), "online",
                "a b c d e f g h", "::", "testreset {\"group\":0}"}) {
            a.command(command);
            d.tick();
        }
        b.send(HEARTBEAT, new byte[0]);
        d.tick(4);
    }

    private static void settings(Driver d) {
        Client a = d.login("hsettings", PACK);
        for (int v : new int[] {-1, 0, 1, 2, 3, 127, -128}) {
            a = d.alive(a);
            a.send(PRIVACY, p().u8(v).u8(v).u8(v).u8(v).done());
            a.send(COMBAT_STYLE, p().u8(v).done());
            d.tick();
        }
        for (int index : new int[] {-1, 0, 1, 2, 3, 4, 46, 47, 99, 100, 127}) {
            for (int value : new int[] {-1, 0, 1, 127}) {
                a = d.alive(a);
                a.send(GAME_SETTING, p().u8(index).u8(value).done());
            }
            d.tick();
        }
        for (int option : new int[] {-1, 0, 4, 5, 30, 100, 127}) {
            a = d.alive(a);
            a.send(MENU_ANSWER, p().u8(option).done());
            d.tick();
        }
        byte[][] looks = {{1, 2, 3, 2, 4, 5, 6, 7, 0, 0}, {-1, -1, -1, -1, -1, -1, -1, -1, -1, -1}, {127, 127, 127, 127, 127, 127, 127, 127, 127,
                127}, {0, 0, 0, 0, 0, 0, 0, 0, 0, 0}};
        for (byte[] look : looks) {
            a = d.alive(a);
            a.send(APPEARANCE, look);
            d.tick();
        }
        a.send(SLEEPWORD, p().u8(0).line("word").done());
        a.send(SKIP_TUTORIAL, new byte[0]);
        a.send(ON_BLACK_HOLE, new byte[0]);
        d.tick();
        a.send(CHANGE_RECOVERY_REQUEST, new byte[0]);
        a.send(CHANGE_DETAILS_REQUEST, new byte[0]);
        a.send(CANCEL_RECOVERY, new byte[0]);
        d.tick();
        a.send(SET_RECOVERY, p().line("q").line("a").line("q").line("a").line("q").line("a").line("q").line("a").line("q").line("a").done());
        a.send(SET_DETAILS, p().line("a").line("b").line("c").line("d").done());
        d.tick(5);
        // Option 13, the OpenPK points, is not built. An option the parser has no case for throws there and leaves the packets
        // behind it for the next tick, so it goes alone, a tick with none after it: three in a row drop the connection
        // (PlayerTick.guard).
        a = d.alive(a);
        a.send(INTERFACE_OPTIONS, p().u8(-1).u8(0).i32(-1).i32(100).done());
        d.tick(2);
        for (int option = 0; option <= 12; option++) {
            for (int value : new int[] {-1, 0, 1, 5}) {
                a = d.alive(a);
                a.send(INTERFACE_OPTIONS, p().u8(option).u8(value).i32(-1).i32(100).done());
                d.tick(2);
            }
        }
        d.tick(4);
    }

    private static void bank(Driver d) {
        Client a = d.login("hbank", PACK + ",\"bank\":[[10,2147483000],[20,5],[546,3],[33,100]]");
        a.send(BANK_WITHDRAW, p().u16(COINS).i32(1).done());
        a.send(BANK_DEPOSIT, p().u16(COINS).i32(1).done());
        d.tick(2);
        a.command("testreset {\"reset\":false,\"group\":1}");
        d.tick(2);
        a.command("quickbank");
        d.tick(2);
        a.command("testreset {\"reset\":false,\"group\":10}");
        d.tick(2);
        int[] ids = {-1, 0, COINS, BONES, SHARK, AIR_RUNE, 5000, 32767};
        for (int id : ids) {
            for (int amount : AMOUNTS) {
                a.send(BANK_WITHDRAW, p().u16(id).i32(amount).done());
                d.tick();
                a.send(BANK_DEPOSIT, p().u16(id).i32(amount).done());
                d.tick();
            }
        }
        a.send(BANK_DEPOSIT, p().u16(COINS).i32(1000).done());
        a.send(BANK_DEPOSIT, p().u16(COINS).i32(1000).done());
        d.tick();
        a.send(BANK_WITHDRAW, p().u16(SHARK).i32(30).done());
        d.tick();
        a.send(BANK_WITHDRAW, p().u16(BONES).i32(30).done());
        d.tick();
        a.send(BANK_DEPOSIT_ALL, new byte[0]);
        d.tick();
        a.send(BANK_DEPOSIT_ALL_WORN, new byte[0]);
        d.tick();
        for (int slot : new int[] {-1, 0, 1, 2, 3, 100, 32767}) {
            a.send(BANK_SAVE_PRESET, p().u16(slot).done());
            a.send(BANK_LOAD_PRESET, p().u16(slot).done());
            d.tick();
        }
        a.send(BANK_CLOSE, new byte[0]);
        d.tick();
        a.send(BANK_WITHDRAW, p().u16(COINS).i32(5).done());
        a.send(BANK_DEPOSIT, p().u16(AIR_RUNE).i32(5).done());
        d.tick(4);
    }

    private static void shop(Driver d) {
        Client a = d.login("hshop", "\"tp\":[133,642],\"inv\":[[10,5000],[20,1],[546,1],[70,1]]");
        a.send(SHOP_BUY, p().u16(COINS).u16(1).u16(1).done());
        a.send(SHOP_SELL, p().u16(BONES).u16(1).u16(1).done());
        d.tick(2);
        int keeper = d.npc(55, 133, 642);
        a.send(NPC_TALK_TO, p().u16(keeper).done());
        d.tick(8);
        a.send(MENU_ANSWER, p().u8(0).done());
        d.tick(8);
        int[] ids = {-1, 0, COINS, BONES, SHARK, 135, 156, 5000, 32767};
        for (int id : ids) {
            for (int amount : new int[] {0, 1, 2, 65535, 32768}) {
                for (int stock : new int[] {0, 1, 65535}) {
                    a.send(SHOP_BUY, p().u16(id).u16(stock).u16(amount).done());
                    a.send(SHOP_SELL, p().u16(id).u16(stock).u16(amount).done());
                }
                d.tick();
            }
        }
        a.send(SHOP_CLOSE, new byte[0]);
        d.tick();
        a.send(SHOP_BUY, p().u16(135).u16(1).u16(1).done());
        d.tick(4);
    }

    /** Two players beside each other, each with a pack, in a trade. */
    private static Client[] trading(Driver d, String suffix) {
        Client a = d.login("hta" + suffix, PACK);
        Client b = d.login("htb" + suffix, "\"tp\":[123,647],\"inv\":[[10,500],[20,1],[546,2]]");
        a.send(PLAYER_TRADE, p().u16(1).done());
        d.tick(2);
        b.send(PLAYER_TRADE, p().u16(0).done());
        d.tick(3);
        return new Client[] {a, b};
    }

    private static byte[] offer(int count, int[]... items) {
        Hostile.Payload p = p().u8(count);
        for (int[] i : items) {
            p.u16(i[0]).i32(i[1]).u16(i.length > 2 ? i[2] : 0);
        }
        return p.done();
    }

    private static void trade(Driver d) {
        Client[] t = trading(d, "");
        Client a = t[0];
        Client b = t[1];
        a.send(TRADE_OFFER, offer(0));
        d.tick();
        a.send(TRADE_OFFER, offer(5, new int[] {COINS, 1000}));
        d.tick();
        a.send(TRADE_OFFER, offer(1, new int[] {COINS, Integer.MAX_VALUE}));
        d.tick();
        a.send(TRADE_OFFER, offer(1, new int[] {COINS, -5}));
        d.tick();
        a.send(TRADE_OFFER, offer(1, new int[] {COINS, 0}));
        d.tick();
        a.send(TRADE_OFFER, offer(2, new int[] {COINS, 1000}, new int[] {COINS, 1000}));
        d.tick();
        a.send(TRADE_OFFER, offer(1, new int[] {5000, 1}));
        d.tick();
        a.send(TRADE_OFFER, offer(1, new int[] {-1, 1}));
        d.tick();
        a.send(TRADE_OFFER, offer(1, new int[] {SHARK, 2}));
        d.tick();
        a.send(TRADE_OFFER, offer(1, new int[] {BONES, 1, 1}));
        d.tick();
        a.send(TRADE_OFFER, offer(3, new int[] {BRONZE_LONG_SWORD, 1}, new int[] {BRONZE_LONG_SWORD, 1}, new int[] {WOODEN_SHIELD, 1}));
        d.tick();
        int[][] many = new int[13][];
        for (int i = 0; i < many.length; i++) {
            many[i] = new int[] {AIR_RUNE, 1};
        }
        a.send(TRADE_OFFER, offer(13, many));
        d.tick();
        a.send(TRADE_OFFER, offer(2, new int[] {COINS, 600}, new int[] {AIR_RUNE, 50}));
        b.send(TRADE_OFFER, offer(1, new int[] {COINS, 500}));
        d.tick();
        a.send(TRADE_ACCEPT_FIRST, new byte[0]);
        b.send(TRADE_ACCEPT_FIRST, new byte[0]);
        d.tick();
        a.send(TRADE_ACCEPT_SECOND, new byte[0]);
        a.send(TRADE_ACCEPT_SECOND, new byte[0]);
        b.send(TRADE_ACCEPT_SECOND, new byte[0]);
        d.tick(3);
        // A full pack on completion: b holds 29 after the next testreset, a offers three.
        b.command("testreset {\"reset\":false,\"group\":1}");
        d.tick(2);
        b.command("testreset {\"reset\":true,\"tp\":[123,647],\"inv\":[[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],"
                + "[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],[20,1],"
                + "[20,1],[20,1],[20,1],[20,1]],\"group\":10}");
        d.tick(3);
        a.send(PLAYER_TRADE, p().u16(1).done());
        d.tick(2);
        b.send(PLAYER_TRADE, p().u16(0).done());
        d.tick(3);
        a.send(TRADE_OFFER, offer(3, new int[] {BONES, 1}, new int[] {BRONZE_LONG_SWORD, 1}, new int[] {SHARK, 1}));
        d.tick();
        a.send(TRADE_ACCEPT_FIRST, new byte[0]);
        b.send(TRADE_ACCEPT_FIRST, new byte[0]);
        d.tick();
        a.send(TRADE_ACCEPT_SECOND, new byte[0]);
        b.send(TRADE_ACCEPT_SECOND, new byte[0]);
        d.tick(4);
    }

    private static void tradeRaces(Driver d) {
        Client[] t = trading(d, "r");
        Client a = t[0];
        Client b = t[1];
        a.send(TRADE_OFFER, offer(1, new int[] {COINS, 1000}));
        d.tick();
        // b accepts, and a changes the offer in the same tick, a's packet behind b's or ahead of it.
        b.send(TRADE_ACCEPT_FIRST, new byte[0]);
        a.send(TRADE_OFFER, offer(1, new int[] {COINS, 1}));
        d.tick();
        a.send(TRADE_ACCEPT_FIRST, new byte[0]);
        d.tick();
        b.send(TRADE_ACCEPT_FIRST, new byte[0]);
        d.tick();
        // On the second screen, a drops what it offered before both accept.
        a.send(ITEM_DROP, p().u16(0).u16(0).done());
        d.tick();
        a.send(TRADE_ACCEPT_SECOND, new byte[0]);
        b.send(TRADE_ACCEPT_SECOND, new byte[0]);
        d.tick(3);
        // A new trade: the offer is changed after the first screen's accepts.
        a.send(PLAYER_TRADE, p().u16(1).done());
        d.tick(2);
        b.send(PLAYER_TRADE, p().u16(0).done());
        d.tick(3);
        a.send(TRADE_OFFER, offer(1, new int[] {AIR_RUNE, 100}));
        d.tick();
        a.send(TRADE_ACCEPT_FIRST, new byte[0]);
        b.send(TRADE_ACCEPT_FIRST, new byte[0]);
        d.tick();
        a.send(TRADE_OFFER, offer(1, new int[] {MIND_RUNE, 100}));
        a.send(ITEM_COMMAND, p().u16(4).i32(1).u8(0).done());
        a.send(ITEM_EQUIP, p().u16(2).done());
        d.tick();
        b.send(TRADE_ACCEPT_SECOND, new byte[0]);
        a.send(TRADE_ACCEPT_SECOND, new byte[0]);
        d.tick(3);
        // A trade with oneself, and with a player who is trading someone else.
        a.send(PLAYER_TRADE, p().u16(0).done());
        d.tick(2);
        a.send(TRADE_ACCEPT_FIRST, new byte[0]);
        a.send(TRADE_DECLINE, new byte[0]);
        a.send(TRADE_ACCEPT_SECOND, new byte[0]);
        d.tick(4);
    }

    private static void tradeLogout(Driver d, boolean sameTick) {
        Client[] t = trading(d, "l");
        Client a = t[0];
        Client b = t[1];
        a.send(TRADE_OFFER, offer(1, new int[] {COINS, 1000}));
        b.send(TRADE_OFFER, offer(1, new int[] {COINS, 500}));
        d.tick();
        a.send(TRADE_ACCEPT_FIRST, new byte[0]);
        b.send(TRADE_ACCEPT_FIRST, new byte[0]);
        d.tick();
        a.send(TRADE_ACCEPT_SECOND, new byte[0]);
        if (sameTick) {
            a.send(LOGOUT, new byte[0]);
            b.send(TRADE_ACCEPT_SECOND, new byte[0]);
        } else {
            a.send(LOGOUT, new byte[0]);
            d.tick();
            b.send(TRADE_ACCEPT_SECOND, new byte[0]);
        }
        d.tick(3);
        Client c = d.login("htcl", "\"tp\":[124,647],\"inv\":[[10,700]]");
        b.send(PLAYER_TRADE, p().u16(0).done());
        d.tick(2);
        c.send(PLAYER_TRADE, p().u16(1).done());
        d.tick(3);
        c.send(TRADE_OFFER, offer(1, new int[] {COINS, 700}));
        b.send(TRADE_OFFER, offer(1, new int[] {SHARK, 1}));
        d.tick();
        c.send(TRADE_ACCEPT_FIRST, new byte[0]);
        b.send(TRADE_ACCEPT_FIRST, new byte[0]);
        d.tick();
        c.send(TRADE_ACCEPT_SECOND, new byte[0]);
        c.close();
        d.tick();
        b.send(TRADE_ACCEPT_SECOND, new byte[0]);
        d.tick(6);
    }

    private static void duel(Driver d) {
        Client a = d.login("hda", PACK + ",\"stats\":40");
        Client b = d.login("hdb", "\"tp\":[123,647],\"stats\":40,\"inv\":[[10,500],[546,2]]");
        a.send(PLAYER_DUEL, p().u16(1).done());
        d.tick(2);
        b.send(PLAYER_DUEL, p().u16(0).done());
        d.tick(3);
        for (int v : new int[] {-1, 0, 1, 2, 127}) {
            a.send(DUEL_SETTINGS, p().u8(v).u8(v).u8(v).u8(v).done());
            d.tick();
        }
        a.send(DUEL_SETTINGS, p().u8(0).u8(0).u8(0).u8(0).done());
        a.send(DUEL_OFFER, offer(1, new int[] {COINS, Integer.MAX_VALUE}));
        d.tick();
        a.send(DUEL_OFFER, offer(2, new int[] {COINS, 1000}, new int[] {COINS, 1000}));
        d.tick();
        a.send(DUEL_OFFER, offer(1, new int[] {5000, 1}));
        d.tick();
        a.send(DUEL_OFFER, offer(9, new int[] {AIR_RUNE, 1}));
        d.tick();
        a.send(DUEL_OFFER, offer(1, new int[] {COINS, 300}));
        b.send(DUEL_OFFER, offer(1, new int[] {COINS, 200}));
        d.tick();
        a.send(DUEL_FIRST_ACCEPTED, new byte[0]);
        b.send(DUEL_FIRST_ACCEPTED, new byte[0]);
        b.send(DUEL_OFFER, offer(1, new int[] {COINS, 1}));
        d.tick();
        a.send(DUEL_FIRST_ACCEPTED, new byte[0]);
        b.send(DUEL_FIRST_ACCEPTED, new byte[0]);
        d.tick();
        a.send(DUEL_SECOND_ACCEPTED, new byte[0]);
        a.send(DUEL_SECOND_ACCEPTED, new byte[0]);
        b.send(DUEL_SECOND_ACCEPTED, new byte[0]);
        d.tick(3);
        a.send(LOGOUT, new byte[0]);
        b.send(WALK_TO_POINT, p().u16(126).u16(647).done());
        d.tick(20);
    }

    /** The same packet twice in one tick, each once its first has changed what it acts on. */
    private static void twice(Driver d) {
        Client a = d.login("htwice", PACK + ",\"bank\":[[10,100],[546,1]]");
        a.send(ITEM_DROP, p().u16(0).u16(0).done());
        a.send(ITEM_DROP, p().u16(0).u16(0).done());
        d.tick(3);
        a.send(GROUND_ITEM_TAKE, p().u16(122).u16(647).u16(COINS).done());
        a.send(GROUND_ITEM_TAKE, p().u16(122).u16(647).u16(COINS).done());
        d.tick(3);
        a.send(ITEM_EQUIP, p().u16(2).done());
        a.send(ITEM_EQUIP, p().u16(2).done());
        a.send(ITEM_UNEQUIP, p().u16(2).done());
        a.send(ITEM_UNEQUIP, p().u16(2).done());
        d.tick();
        a.send(ITEM_COMMAND, p().u16(7).i32(1).u8(0).done());
        a.send(ITEM_COMMAND, p().u16(7).i32(1).u8(0).done());
        d.tick(3);
        a.command("testreset {\"reset\":false,\"group\":1}");
        d.tick(2);
        a.command("quickbank");
        d.tick(2);
        a.command("testreset {\"reset\":false,\"group\":10}");
        d.tick(2);
        a.send(BANK_WITHDRAW, p().u16(SHARK).i32(1).done());
        a.send(BANK_WITHDRAW, p().u16(SHARK).i32(1).done());
        a.send(BANK_DEPOSIT, p().u16(AIR_RUNE).i32(100).done());
        a.send(BANK_DEPOSIT, p().u16(AIR_RUNE).i32(100).done());
        d.tick();
        a.send(BANK_CLOSE, new byte[0]);
        a.send(BANK_WITHDRAW, p().u16(COINS).i32(1).done());
        d.tick(2);
        for (int i = 0; i < 60; i++) {
            a.send(HEARTBEAT, new byte[0]);
        }
        d.tick(4);
    }

    /** Packets while asleep: the sleeping bag's sleep, and what the sleep screen lets through. */
    private static void sleeping(Driver d) {
        Client a = d.login("hsleep", PACK + ",\"fatigue\":100");
        a.send(ITEM_COMMAND, p().u16(6).i32(1).u8(0).done());
        d.tick(4);
        a.send(WALK_TO_POINT, p().u16(125).u16(647).done());
        a.send(ITEM_DROP, p().u16(0).u16(0).done());
        a.send(ITEM_EQUIP, p().u16(2).done());
        a.send(CHAT, new byte[] {3, 1, 2, 3});
        a.send(NPC_TALK_TO, p().u16(d.npc(11, 122, 647)).done());
        d.tick(3);
        a.send(SLEEPWORD, p().u8(0).line("").done());
        d.tick(2);
        a.send(SLEEPWORD, p().u8(0).line("x".repeat(500)).done());
        d.tick(2);
        a.send(SLEEPWORD, p().u8(-1).line("wrong").done());
        d.tick(4);
        a.send(LOGOUT, new byte[0]);
        d.tick(4);
    }

    /** Walks to tiles off the map, past its edges, and with more steps than a client sends. */
    private static void walks(Driver d) {
        Client a = d.login("hwalks", PACK);
        int[][] firsts = {{-1, -1}, {0, 0}, {5000, 5000}, {32767, 32767}, {-32768, -32768}, {122, 3000}, {200, 647}, {123, 648}};
        for (int[] f : firsts) {
            a = d.alive(a);
            a.send(WALK_TO_POINT, p().u16(f[0]).u16(f[1]).done());
            d.tick(2);
        }
        Hostile.Payload steps = p().u16(123).u16(648);
        for (int i = 0; i < 200; i++) {
            steps.u8(i % 2 == 0 ? 127 : -128).u8(i % 3 == 0 ? -1 : 1);
        }
        a.send(WALK_TO_POINT, steps.done());
        d.tick(4);
        Hostile.Payload odd = p().u16(122).u16(647).u8(1);
        a.send(WALK_TO_POINT, odd.done());
        d.tick(2);
        a.send(16, p().u16(122).u16(648).u8(0).u8(1).done());
        d.tick(10);
    }

    /** Two players at one dropped stack, both taking it in the one tick, then a drop and a take in one tick. */
    private static void contested(Driver d) {
        Client a = d.login("hca", PACK);
        Client b = d.login("hcb", "\"tp\":[122,647]");
        a.send(ITEM_DROP, p().u16(0).u16(0).done());
        d.tick(3);
        b.send(GROUND_ITEM_TAKE, p().u16(122).u16(647).u16(COINS).done());
        a.send(GROUND_ITEM_TAKE, p().u16(122).u16(647).u16(COINS).done());
        d.tick(3);
        a.send(ITEM_DROP, p().u16(0).u16(0).done());
        b.send(GROUND_ITEM_TAKE, p().u16(122).u16(647).u16(COINS).done());
        d.tick(3);
        b.send(GROUND_ITEM_TAKE, p().u16(122).u16(647).u16(COINS).done());
        b.send(ITEM_DROP, p().u16(0).u16(0).done());
        a.send(GROUND_ITEM_TAKE, p().u16(122).u16(647).u16(COINS).done());
        d.tick(4);
    }

    /** A staked duel fought to a death, the loser's connection closed mid-fight. */
    private static void duelFight(Driver d) {
        Client a = d.login("hfa", PACK + ",\"stats\":60");
        Client b = d.login("hfb", "\"tp\":[123,647],\"stats\":3,\"cur\":{\"hits\":2},\"inv\":[[10,500],[546,2]]");
        a.send(PLAYER_DUEL, p().u16(1).done());
        d.tick(2);
        b.send(PLAYER_DUEL, p().u16(0).done());
        d.tick(3);
        a.send(DUEL_OFFER, offer(1, new int[] {COINS, 100}));
        b.send(DUEL_OFFER, offer(1, new int[] {COINS, 500}));
        d.tick();
        a.send(DUEL_FIRST_ACCEPTED, new byte[0]);
        b.send(DUEL_FIRST_ACCEPTED, new byte[0]);
        d.tick();
        a.send(DUEL_SECOND_ACCEPTED, new byte[0]);
        b.send(DUEL_SECOND_ACCEPTED, new byte[0]);
        d.tick(6);
        b.close();
        d.tick(40);
    }

    /**
     * A party that shares loot, on one tile with a player in no party (U160). The leader makes the party and invites the
     * second player, who accepts (U72's join line), and turns loot sharing on. The stranger drops coins and the leader
     * bones, together; within the droppers' private minute the member takes the coins, then the bones. Only the leader's
     * bones are the party's.
     */
    private static void shareLoot(Driver d) {
        Client a = d.login("hsla", "\"tp\":[121,647],\"inv\":[[10,1000],[20,1]]");
        Client b = d.login("hslb", "\"tp\":[121,647]");
        Client c = d.login("hslc", "\"tp\":[121,647],\"inv\":[[10,100]]");
        a.send(INTERFACE_OPTIONS, p().u8(12).u8(2).u16(1).line("party").line("tag").done());
        d.tick(2);
        b.send(INTERFACE_OPTIONS, p().u8(12).u8(3).done());
        d.tick(2);
        a.command("shareloot");
        d.tick(2);
        c.send(ITEM_DROP, p().u16(0).i32(100).done());
        a.send(ITEM_DROP, p().u16(1).i32(1).done());
        d.tick(4);
        b.send(GROUND_ITEM_TAKE, p().u16(121).u16(647).u16(COINS).done());
        d.tick(2);
        b.send(GROUND_ITEM_TAKE, p().u16(121).u16(647).u16(BONES).done());
        d.tick(6);
        d.audit("after the takes");
    }

    private static void parseFailures(Driver d) {
        Client a = d.login("hgarble", PACK);
        for (int i = 0; i < 6; i++) {
            a.send(1, new byte[0]);
            a.send(PRAYER_ON, p().u8(0).done());
            d.tick();
        }
        a.send(HEARTBEAT, new byte[0]);
        d.tick(4);
    }

    /**
     * The custom client's own screens, which a Cabbage-family world turns on: bank and inventory swaps and inserts with
     * slots past their lists, the equipment tab's slots, notes, drop-X amounts, and the party, clan and auction options
     * with ids and names no client sends (PayloadCustomParser.java:875-1022, InterfaceOptionHandler.java).
     */
    private static void custom(Driver d) {
        String setup = PACK + ",\"worn\":[[70,1],[4,1]],\"bank\":[[10,1000],[546,5],[20,3],[33,50]]";
        Client a = d.login("hcustom", setup);
        Client b = d.login("hcustom2", "\"tp\":[123,647]");
        int[] slots = {-1, 0, 1, 7, 29, 30, 200, Integer.MAX_VALUE, Integer.MIN_VALUE};
        for (int option : new int[] {4, 5}) {
            for (int from : slots) {
                a = d.alive(a);
                for (int to : new int[] {-1, 0, 3, 30, Integer.MAX_VALUE}) {
                    a.send(INTERFACE_OPTIONS, p().u8(option).i32(from).i32(to).done());
                }
                d.tick();
            }
        }
        for (int slot : new int[] {-1, 0, 4, 10, 11, 12, 13, 50, 127}) {
            a = d.alive(a);
            a.send(ITEM_UNEQUIP_FROM_EQUIPMENT, p().u8(slot).done());
            a.send(ITEM_EQUIP_FROM_BANK, p().u16(slot).done());
            d.tick(2);
        }
        for (int amount : AMOUNTS) {
            a = d.alive(a);
            a.send(ITEM_DROP, p().u16(0).i32(amount).done());
            d.tick(2);
        }
        a = d.alive(a);
        a.command("testreset {\"reset\":false,\"group\":1}");
        d.tick(2);
        a.command("quickbank");
        d.tick(2);
        a.command("testreset {\"reset\":false,\"group\":10}");
        d.tick(2);
        for (int option : new int[] {2, 3}) {
            for (int from : slots) {
                a = d.alive(a);
                for (int to : new int[] {-1, 0, 2, 3, 400, Integer.MAX_VALUE}) {
                    a.send(INTERFACE_OPTIONS, p().u8(option).i32(from).i32(to).done());
                }
                d.tick();
            }
        }
        for (int noted : new int[] {0, 1, 2}) {
            for (int amount : new int[] {1, 5, 1000, Integer.MAX_VALUE, -1}) {
                a = d.alive(a);
                a.send(BANK_WITHDRAW, p().u16(SHARK).i32(amount).u8(noted).done());
                a.send(BANK_WITHDRAW, p().u16(COINS).i32(amount).u8(noted).done());
                d.tick();
            }
        }
        a.send(INTERFACE_OPTIONS, p().u8(0).u8(1).done());
        a.send(INTERFACE_OPTIONS, p().u8(1).u8(1).done());
        d.tick();
        a.send(BANK_DEPOSIT, p().u16(SHARK).i32(5).done());
        d.tick();
        a.send(BANK_CLOSE, new byte[0]);
        d.tick();
        for (int sub : new int[] {0, 1, 3, 4, 8}) {
            a = d.alive(a);
            a.send(INTERFACE_OPTIONS, p().u8(12).u8(sub).done());
            d.tick();
        }
        for (int id : new int[] {-1, 1, 2000, 32767}) {
            a = d.alive(a);
            a.send(INTERFACE_OPTIONS, p().u8(12).u8(2).u16(id).line("party").line("tag").done());
            d.tick(2);
        }
        for (String name : new String[] {"", "hcustom2", "nobody", "x".repeat(300)}) {
            a = d.alive(a);
            a.send(INTERFACE_OPTIONS, p().u8(12).u8(5).line(name).done());
            a.send(INTERFACE_OPTIONS, p().u8(12).u8(6).line(name).u8(3).done());
            a.send(INTERFACE_OPTIONS, p().u8(12).u8(9).line(name).line("n").line("t").done());
            d.tick(2);
        }
        for (int v2 : new int[] {-1, 0, 3, 4, 127}) {
            a = d.alive(a);
            a.send(INTERFACE_OPTIONS, p().u8(12).u8(7).u8(v2).u8(5).done());
            a.send(INTERFACE_OPTIONS, p().u8(11).u8(7).u8(v2).u8(5).done());
            d.tick(2);
        }
        for (String name : new String[] {"", "clan", "x".repeat(100)}) {
            for (String tag : new String[] {"", "TAG", "toolongtag"}) {
                a = d.alive(a);
                a.send(INTERFACE_OPTIONS, p().u8(11).u8(0).line(name).line(tag).done());
                d.tick(2);
            }
        }
        for (int sub : new int[] {1, 3, 4, 8}) {
            a = d.alive(a);
            a.send(INTERFACE_OPTIONS, p().u8(11).u8(sub).done());
            a.send(INTERFACE_OPTIONS, p().u8(11).u8(2).line("hcustom2").done());
            a.send(INTERFACE_OPTIONS, p().u8(11).u8(6).line("hcustom2").u8(9).done());
            d.tick(2);
        }
        for (int[] auction : new int[][] {{0, -1, 1}, {0, 5000, Integer.MAX_VALUE}, {1, COINS, 0}, {1, SHARK, -1}, {2, -1, 0}, {5, 0, 0}}) {
            a = d.alive(a);
            Hostile.Payload q = p().u8(10).u8(auction[0]).i32(auction[1]);
            if (auction[0] <= 1) {
                q.i32(auction[2]);
            }
            if (auction[0] == 1) {
                q.i32(auction[2]);
            }
            a.send(INTERFACE_OPTIONS, q.done());
            a.send(INTERFACE_OPTIONS, p().u8(10).u8(3).done());
            d.tick(2);
        }
        b.send(HEARTBEAT, new byte[0]);
        d.tick(4);
    }

    /** A shopkeeper's menu open, answered past its options, before them, with 30, and twice in one tick. */
    private static void menus(Driver d) {
        Client a = d.login("hmenus", "\"tp\":[133,642],\"inv\":[[10,100]]");
        int keeper = d.npc(55, 133, 642);
        for (int[] answers : new int[][] {{2}, {5}, {-1}, {30}, {127}, {-128}, {1, 0}, {0, 0}}) {
            a = d.alive(a);
            a.send(NPC_TALK_TO, p().u16(keeper).done());
            d.tick(8);
            for (int answer : answers) {
                a.send(MENU_ANSWER, p().u8(answer).done());
            }
            d.tick(6);
            a.send(SHOP_CLOSE, new byte[0]);
            d.tick(2);
        }
        d.tick(4);
    }
}
