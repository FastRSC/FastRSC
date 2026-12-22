package fastrsc.server.protocol;

import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import java.util.function.Consumer;

/**
 * The records the generator tests send a client of one version, each with what the reference sends for it: the struct
 * {@code ActionSender} fills for that client, a raw frame, nothing, or several packets in a row. Each record runs over
 * its edge values: empty and full lists, strings either side of the two-byte frame length, the int and short
 * boundaries, ids past the authentic items. What {@code ActionSender} fills differently for a client of 204 or below
 * (ActionSender.java:510-557, :604-619, :1255-1259, :1300-1316, PlayerTradeHandler.java:175-179) is filled so here.
 */
public final class GeneratorCases {

    /** A case upstream sends the client nothing for. */
    public static final String NOTHING = "nothing";

    /**
     * One record and what the reference sends for it: {@code opcode}'s struct, filled by {@code fill}; with no struct a
     * raw frame of that opcode; {@link #NOTHING}; or with {@code parts} each part's packet in turn.
     */
    public record Case(Outbound mine, String opcode, String struct, Consumer<Object> fill, List<Case> parts) {}

    private final Reference ref;
    private final int version;
    private final List<Case> cases = new ArrayList<>();
    private final Random r = new Random(235);

    public GeneratorCases(Reference ref, int version) {
        this.ref = ref;
        this.version = version;
    }

    private boolean legacy() {
        return version <= 204;
    }

    private ClientProfile.Family family() {
        return ClientProfile.Family.of(version);
    }

    /** fastrsc's wire opcode for {@code p} in this version's family; 69's by a generator whose item definitions no opcode reads. */
    private int legacyOpcode(Outbound p) {
        Generator g = family() == ClientProfile.Family.R69
                ? new fastrsc.server.protocol.rev69.Generator(id -> false, id -> false)
                : Codecs.generator(family(), null);
        return g.opcode(p);
    }

    private void add(Outbound mine, String opcode, String struct, Consumer<Object> fill) {
        cases.add(struct(mine, opcode, struct, fill));
    }

    private static Case struct(Outbound mine, String opcode, String struct, Consumer<Object> fill) {
        return new Case(mine, opcode, "com.openrsc.server.net.rsc.struct.outgoing." + struct, fill, null);
    }

    private static Case raw(Outbound mine, String opcode) {
        return new Case(mine, opcode, null, null, null);
    }

    private static void set(Object o, String field, Object v) {
        Reference.set(o, field, v);
    }

    private static final String[] STRINGS = {"", "a", "Zezima", "with spaces and @red@ colour", "x".repeat(158), "y".repeat(300), "naïve €"};
    private static final int[] SHORTS = {0, 1, 127, 128, 255, 256, 2047, 32767, 32768, 65535, -1};
    private static final int[] AMOUNTS = {0, 1, 32767, 32768, 65535, 1_000_000, Integer.MAX_VALUE, -1, Integer.MIN_VALUE};
    private static final int[] BYTES = {0, 1, 99, 127, 128, 255, -1, -128};

    /** The cases, built once. */
    public List<Case> build() {
        if (!cases.isEmpty()) {
            return cases;
        }
        if (version < 93) {
            // A server message that closes the client (ActionSender.java:1130-1152).
            add(new Outbound.LogoutConfirm(), "SEND_SERVER_MESSAGE", "MessageStruct", s -> set(s, "message", "@sys@k"));
        } else {
            add(new Outbound.LogoutConfirm(), "SEND_LOGOUT_REQUEST_CONFIRM", "NoPayloadStruct", s -> {});
        }
        add(new Outbound.StopSleep(), "SEND_STOPSLEEP", "NoPayloadStruct", s -> {});
        add(new Outbound.CantLogout(), "SEND_CANT_LOGOUT", "NoPayloadStruct", s -> {});
        add(new Outbound.TradeClose(), "SEND_TRADE_CLOSE", "NoPayloadStruct", s -> {});
        add(new Outbound.DuelClose(), "SEND_DUEL_CLOSE", "NoPayloadStruct", s -> {});
        add(new Outbound.OpenPkPointsToGpRatio(), "SEND_OPENPK_POINTS_TO_GP_RATIO", "NoPayloadStruct", s -> {});
        add(new Outbound.Yoptin(), "SEND_YOPTIN", "NoPayloadStruct", s -> {});
        for (int action = 0; action <= 2; action++) {
            for (int type = 0; type <= 3; type++) {
                int a = action;
                int t = type;
                add(new Outbound.IronMan(2, a, t, t & 1), "SEND_IRONMAN", "IronManStruct", s -> {
                    set(s, "interfaceId", 2);
                    set(s, "actionId", a);
                    set(s, "ironmanType", t);
                    set(s, "ironmanRestriction", t & 1);
                });
            }
        }
        for (int[] bar : new int[][] {{2, 0, 0}, {1, 3, 1}, {1, 2, 28}, {1, 0, 255}}) {
            add(new Outbound.ProgressBar(bar[0], bar[1], bar[2]), "SEND_STATUS_PROGRESS_BAR", "ProgressBarStruct", s -> {
                set(s, "interfaceId", bar[0]);
                set(s, "delay", bar[1]);
                set(s, "timesRepeat", bar[2]);
            });
        }
        cases.add(raw(new Outbound.TickEnd(), "248"));
        for (int n : new int[] {0, 1, 2, 157, 158, 159, 160, 300}) {
            for (int op : new int[] {48, 79, 91, 99, 104, 117, 191, 211, 234}) {
                byte[] p = new byte[n];
                r.nextBytes(p);
                // A built packet goes under the family's opcode for the custom one it names.
                Outbound.Built built = new Outbound.Built(op, p);
                int wire = legacy() ? legacyOpcode(built) : op;
                cases.add(raw(built, wire < 0 ? NOTHING : Integer.toString(wire)));
            }
        }
        quests();
        for (int v : SHORTS) {
            add(new Outbound.WorldInfo(v, 2304, 1776, v & 3, 944), "SEND_WORLD_INFO", "WorldInfoStruct", s -> {
                set(s, "serverIndex", v);
                set(s, "planeWidth", 2304);
                set(s, "planeHeight", 1776);
                set(s, "planeFloor", v & 3);
                set(s, "distanceBetweenFloors", 944);
            });
            add(new Outbound.TradeWindow(v), "SEND_TRADE_WINDOW", "TradeShowWindowStruct", s -> set(s, "serverIndex", v));
            add(new Outbound.DuelWindow(v), "SEND_DUEL_WINDOW", "DuelShowWindowStruct", s -> set(s, "serverIndex", v));
            // SEND_SYSTEM_UPDATE is a deliberate deviation (design §2, U46) for a client of 196 to 235, catalogue P7:
            // SystemUpdateTest. Below 196 no family maps it.
            if (legacy() && family().ordinal() < ClientProfile.Family.R196.ordinal()) {
                add(new Outbound.SystemUpdate(v, v * 50 / 32), "SEND_SYSTEM_UPDATE", "SystemUpdateStruct", s -> set(s, "seconds", v));
            }
        }
        for (int dx : BYTES) {
            for (boolean grab : new boolean[] {false, true}) {
                add(new Outbound.TeleBubble(grab, dx, -dx), "SEND_BUBBLE", "TeleBubbleStruct", s -> {
                    set(s, "isGrab", grab ? 1 : 0);
                    set(s, "localPoint", ref.make("com.openrsc.server.model.Point", dx, -dx));
                });
            }
            // An authentic client is sent whether each setting blocks anything (getPrivacySettingValue, ActionSender.java:119-126).
            add(new Outbound.PrivacySettings(dx, dx & 1, 2, 0, -dx), "SEND_PRIVACY_SETTINGS", "PrivacySettingsStruct", s -> {
                set(s, "blockChat", dx != 0 ? 1 : 0);
                set(s, "blockPrivate", dx & 1);
                set(s, "blockTrade", 1);
                set(s, "blockDuel", 0);
                set(s, "hideStatus", dx != 0 ? 1 : 0);
            });
            add(new Outbound.InventoryRemoveItem(dx), "SEND_INVENTORY_REMOVE_ITEM", "InventoryUpdateStruct", s -> set(s, "slot", dx));
            add(new Outbound.EquipmentStats(dx, 1, -dx, 99, 0), "SEND_EQUIPMENT_STATS", "EquipmentStatsStruct", s -> {
                set(s, "armourPoints", dx);
                set(s, "weaponAimPoints", 1);
                set(s, "weaponPowerPoints", -dx);
                set(s, "magicPoints", 99);
                set(s, "prayerPoints", 0);
                // getHidingPoints, always 1 (ActionSender.java:443, Player.java:1645-1650): 38 sends it.
                set(s, "hidingPoints", 1);
            });
            add(new Outbound.GameSettings(dx, 1, 0, new byte[0], dx & 1, 2 - (dx & 1)), "SEND_GAME_SETTINGS", "GameSettingsStruct", s -> {
                set(s, "cameraModeAuto", dx);
                set(s, "mouseButtonOne", 1);
                set(s, "soundDisabled", 0);
                set(s, "playerKiller", dx & 1);
                set(s, "pkChangesLeft", 2 - (dx & 1));
            });
        }
        for (boolean b : new boolean[] {false, true}) {
            add(new Outbound.OnTutorial(b), "SEND_ON_TUTORIAL", "PlayerOnTutorialStruct", s -> set(s, "onTutorial", b ? 1 : 0));
            for (boolean other : new boolean[] {false, true}) {
                add(new Outbound.TradeAccept(other, b), other ? "SEND_TRADE_OTHER_ACCEPTED" : "SEND_TRADE_ACCEPTED", "TradeAcceptStruct",
                        s -> set(s, "accepted", b ? 1 : 0));
                add(new Outbound.DuelAccept(other, b), other ? "SEND_DUEL_OTHER_ACCEPTED" : "SEND_DUEL_ACCEPTED", "DuelAcceptStruct",
                        s -> set(s, "accepted", b ? 1 : 0));
            }
        }
        for (int f : new int[] {0, 1, 199, 200, 75000, 149999, 150000, 150001, -1}) {
            add(new Outbound.Fatigue(f), "SEND_FATIGUE", "FatigueStruct", s -> set(s, "serverFatigue", f));
            add(new Outbound.SleepFatigue(f, new byte[0]), "SEND_SLEEP_FATIGUE", "FatigueStruct", s -> set(s, "serverFatigue", f));
        }
        for (int count : new int[] {0, 1, 30, 49, 50, 255, 256, 300}) {
            List<int[]> items = new ArrayList<>();
            for (int i = 0; i < count; i++) {
                items.add(new int[] {SHORTS[i % SHORTS.length], AMOUNTS[i % AMOUNTS.length]});
            }
            for (int max : new int[] {48, 192, 255, 256, 1000}) {
                add(new Outbound.BankOpen(max, items), "SEND_BANK_OPEN", "BankStruct", s -> {
                    set(s, "itemsStoredSize", items.size());
                    set(s, "maxBankSize", max);
                    set(s, "catalogIDs", items.stream().mapToInt(i -> i[0]).toArray());
                    set(s, "amount", items.stream().mapToInt(i -> i[1]).toArray());
                });
            }
        }
        for (int slot : new int[] {0, 1, 191, 255, 256}) {
            for (int id : SHORTS) {
                for (int amount : AMOUNTS) {
                    add(new Outbound.BankUpdate(slot, id, amount), "SEND_BANK_UPDATE", "BankUpdateStruct", s -> {
                        set(s, "slot", slot);
                        set(s, "catalogID", id);
                        set(s, "amount", amount);
                    });
                }
            }
        }
        inventories();
        messages();
        offers();
        stats();
        statEdges();
        social();
        shops();
        for (String s0 : STRINGS) {
            add(new Outbound.PlaySound(s0), "SEND_PLAY_SOUND", "PlaySoundStruct", s -> set(s, "soundName", s0));
            add(new Outbound.Box(true, s0), "SEND_BOX", "MessageBoxStruct", s -> set(s, "message", s0));
            add(new Outbound.Box(false, s0), "SEND_BOX2", "MessageBoxStruct", s -> set(s, "message", s0));
        }
        String longBox = "z".repeat(5000);
        add(new Outbound.Box(true, longBox), "SEND_BOX", "MessageBoxStruct", s -> set(s, "message", longBox));
        for (int n : new int[] {0, 1, 5, 6, 9}) {
            List<String> options = new ArrayList<>();
            for (int i = 0; i < n; i++) {
                options.add(STRINGS[i % STRINGS.length]);
            }
            add(new Outbound.Menu(options), "SEND_OPTIONS_MENU_OPEN", "MenuOptionStruct", s -> {
                set(s, "numOptions", options.size());
                set(s, "optionTexts", options.toArray(new String[0]));
            });
        }
        for (int n : new int[] {0, 1, 14, 50}) {
            boolean[] active = new boolean[n];
            int[] ints = new int[n];
            for (int i = 0; i < n; i++) {
                active[i] = (i % 3) == 0;
                ints[i] = active[i] ? 1 : 0;
            }
            add(new Outbound.PrayersActive(active), "SEND_PRAYERS_ACTIVE", "PrayersActiveStruct", s -> set(s, "prayerActive", ints));
        }
        for (String ip : new String[] {"127.0.0.1", "255.255.255.255", "10.0.0", "", "not an ip", "::1", "2001:db8::ff00:42:8329", "fe80::1%lo",
            "1:2:3:4:5:6:7:8", "abcd:zz:12"}) {
            for (int days : new int[] {0, 1, 65535, -1}) {
                for (int recovery : new int[] {-1, 0, 13, 14, 200}) {
                    add(new Outbound.WelcomeInfo(ip, days, recovery), "SEND_WELCOME_INFO", "WelcomeInfoStruct", s -> {
                        set(s, "lastIp", ip);
                        set(s, "daysSinceLogin", days);
                        set(s, "daysSinceRecoveryChange", recovery);
                        set(s, "unreadMessages", 0);
                    });
                }
            }
        }
        tradeRequests();
        friendLists();
        return cases;
    }

    /** SEND_QUESTS as {@code ActionSender.sendQuestInfo} builds it (ActionSender.java:1158-1178). */
    private void quests() {
        for (int n : new int[] {49, 50, 51, 60}) {
            int[] ids = new int[n];
            int[] stages = new int[n];
            String[] names = new String[n];
            for (int i = 0; i < n; i++) {
                ids[i] = n - 1 - i;
                stages[i] = i % 3 == 0 ? -1 : i % 3;
                names[i] = "quest " + i;
            }
            java.util.function.Consumer<Object> whole = s -> {
                int[] completed = new int[n];
                for (int i = 0; i < n; i++) {
                    completed[ids[i]] = stages[i] < 0 ? 1 : 0;
                }
                set(s, "numberOfQuests", n);
                set(s, "questId", ids);
                set(s, "questStage", stages);
                set(s, "questName", names);
                set(s, "questCompleted", completed);
            };
            Outbound.Quests list = new Outbound.Quests(ids, stages, names);
            add(list, "SEND_QUESTS", "QuestInfoStruct", whole);
            // A stage is the whole list once the quest is complete, and nothing before (ActionSender.java:1183-1198).
            add(new Outbound.QuestUpdate(ids[0], -1, list), "SEND_QUESTS", "QuestInfoStruct", whole);
            cases.add(raw(new Outbound.QuestUpdate(ids[0], 2, null), NOTHING));
        }
    }

    private void inventories() {
        for (int count : new int[] {0, 1, 30, 31}) {
            List<Outbound.Shown> items = new ArrayList<>();
            for (int i = 0; i < count; i++) {
                int id = SHORTS[i % SHORTS.length] & 0x7FFF;
                int amount = i % 2 == 0 ? 0 : AMOUNTS[i % AMOUNTS.length];
                items.add(new Outbound.Shown(id, amount, i % 5 == 0, i % 4 == 1));
            }
            Case inventory = struct(new Outbound.Inventory(items), "SEND_INVENTORY", "InventoryStruct", s -> {
                set(s, "inventorySize", items.size());
                set(s, "catalogIDs", items.stream().mapToInt(Outbound.Shown::id).toArray());
                set(s, "amount", items.stream().mapToInt(Outbound.Shown::amount).toArray());
                set(s, "wielded", items.stream().mapToInt(i -> i.wielded() ? 1 : 0).toArray());
                set(s, "noted", items.stream().mapToInt(i -> i.noted() ? 1 : 0).toArray());
            });
            // A 69 client's inventory is a deliberate deviation (design §2, U48): rev69.InventoryTest.
            if (family() != ClientProfile.Family.R69) {
                cases.add(inventory);
            }
            // The whole inventory after a bank withdraw is the custom client's alone (Bank.java:627-629).
            cases.add(raw(new Outbound.InventoryAfterWithdraw(new Outbound.Inventory(items)), NOTHING));
        }
        for (int slot : new int[] {0, 29, 255}) {
            for (int id : new int[] {0, 1, 10, 1289, 32767}) {
                for (int amount : new int[] {0, 1, 32768, Integer.MAX_VALUE}) {
                    for (boolean wielded : new boolean[] {false, true}) {
                        add(new Outbound.InventoryUpdateItem(slot, new Outbound.Shown(id, amount, false, wielded)), "SEND_INVENTORY_UPDATEITEM",
                                "InventoryUpdateStruct", s -> {
                                    set(s, "slot", slot);
                                    set(s, "catalogID", id);
                                    set(s, "amount", amount);
                                    set(s, "wielded", wielded ? 1 : 0);
                                });
                    }
                }
            }
        }
    }

    /**
     * SEND_SERVER_MESSAGE as {@code ActionSender.sendMessage} fills it (ActionSender.java:1241-1263), "@que@" before a
     * quest line for a client of 204 or below.
     */
    private void messages() {
        for (String m : STRINGS) {
            for (int type : new int[] {0, 1, 3, 7}) {
                String text = legacy() && type == 3 ? "@que@" + m : m;
                add(new Outbound.ServerMessage(0, type, m), "SEND_SERVER_MESSAGE", "MessageStruct", s -> message(s, type, text, null, null));
                for (String sender : new String[] {"", "Zezima"}) {
                    add(new Outbound.ServerMessageFrom(0, type, m, sender), "SEND_SERVER_MESSAGE", "MessageStruct",
                            s -> message(s, type, text, sender, null));
                    for (String colour : new String[] {"", "@red@"}) {
                        add(new Outbound.ServerMessageColoured(0, type, m, sender, colour), "SEND_SERVER_MESSAGE", "MessageStruct",
                                s -> message(s, type, text, sender, colour));
                    }
                }
            }
        }
    }

    /**
     * The trade request the other player is shown (PlayerTradeHandler.java:175-179): past 204 a TRADE message with the
     * sender and its icon, up to 204 an INVENTORY message naming the sender.
     */
    private void tradeRequests() {
        for (String sender : new String[] {"", "Zezima", "with spaces", "x".repeat(158)}) {
            for (int icon : new int[] {0, 1, 2}) {
                add(new Outbound.TradeRequest(icon, sender), "SEND_SERVER_MESSAGE", "MessageStruct", s -> {
                    if (legacy()) {
                        message(s, 7, sender + ": wishes to trade with you", sender, null);
                    } else {
                        message(s, 6, "", sender, null);
                        set(s, "iconSprite", icon);
                    }
                });
            }
        }
    }

    /** The world {@code ActionSender} fills for a friend of this status for a client of 204 or below (:532-547, :606-619). */
    private int legacyWorld(int status, int otherWorld) {
        return status == 6 ? (version == 203 ? 255 : 99) : status != 0 ? otherWorld : 0;
    }

    /**
     * The friend list at login (ActionSender.java:510-573): for a client of 204 or below one SEND_FRIEND_LIST, for any
     * other one SEND_FRIEND_UPDATE a friend.
     */
    private void friendLists() {
        for (int n : new int[] {0, 1, 3, 200}) {
            List<Outbound.FriendUpdate> friends = new ArrayList<>();
            for (int i = 0; i < n; i++) {
                int status = new int[] {0, 6, 4}[i % 3];
                friends.add(new Outbound.FriendUpdate(STRINGS[i % STRINGS.length] + i, i % 2 == 0 ? "" : "former" + i, status,
                        status == 0 ? "" : "Uranium", status == 4 ? 7 : 0));
            }
            Outbound.FriendList list = new Outbound.FriendList(friends);
            if (legacy()) {
                add(list, "SEND_FRIEND_LIST", "FriendListStruct", s -> {
                    set(s, "listSize", n);
                    set(s, "name", friends.stream().map(Outbound.FriendUpdate::name).toArray(String[]::new));
                    set(s, "formerName", friends.stream().map(Outbound.FriendUpdate::formerName).toArray(String[]::new));
                    set(s, "onlineStatus", friends.stream().mapToInt(Outbound.FriendUpdate::onlineStatus).toArray());
                    set(s, "worldNumber", friends.stream().mapToInt(f -> legacyWorld(f.onlineStatus(), f.worldNumber())).toArray());
                });
            } else {
                List<Case> parts = new ArrayList<>();
                for (Outbound.FriendUpdate f : friends) {
                    parts.add(struct(f, "SEND_FRIEND_UPDATE", "FriendUpdateStruct", s -> {
                        set(s, "name", f.name());
                        set(s, "formerName", f.formerName());
                        set(s, "onlineStatus", f.onlineStatus());
                        set(s, "worldName", f.worldName());
                    }));
                }
                cases.add(new Case(list, null, null, null, parts));
            }
        }
    }

    private static void message(Object s, int type, String message, String sender, String colour) {
        boolean coloured = colour != null && !colour.equals("");
        set(s, "messageTypeRsId", type);
        set(s, "infoContained", (sender != null ? 1 : 0) + (coloured ? 2 : 0));
        set(s, "message", message);
        set(s, "senderName", sender);
        set(s, "colorString", colour);
    }

    private List<Outbound.Offered> offer(int n, int maxId) {
        List<Outbound.Offered> out = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            out.add(new Outbound.Offered(i == n - 1 ? maxId : SHORTS[i % SHORTS.length] & 0x7FF, AMOUNTS[i % AMOUNTS.length], i % 2 == 0));
        }
        return out;
    }

    private static int[] ids(List<Outbound.Offered> l) {
        return l.stream().mapToInt(Outbound.Offered::id).toArray();
    }

    private static int[] amounts(List<Outbound.Offered> l) {
        return l.stream().mapToInt(Outbound.Offered::amount).toArray();
    }

    private void offers() {
        for (int n : new int[] {0, 1, 12, 14}) {
            for (int maxId : new int[] {0, 1289, 1290, 2000}) {
                List<Outbound.Offered> theirs = offer(n, maxId);
                List<Outbound.Offered> mine = offer(Math.max(0, n - 1), 1290);
                add(new Outbound.TradeItems(theirs, mine, false), "SEND_TRADE_OTHER_ITEMS", "TradeTransactionStruct", s -> {
                    set(s, "opponentTradeCount", theirs.size());
                    set(s, "opponentCatalogIDs", ids(theirs));
                    set(s, "opponentAmounts", amounts(theirs));
                });
                for (String with : new String[] {"", "Zezima"}) {
                    add(new Outbound.TradeConfirm(with, theirs, false, mine, false), "SEND_TRADE_OPEN_CONFIRM", "TradeConfirmStruct", s -> {
                        set(s, "targetPlayer", with);
                        set(s, "opponentTradeCount", theirs.size());
                        set(s, "opponentCatalogIDs", ids(theirs));
                        set(s, "opponentAmounts", amounts(theirs));
                        set(s, "myCount", mine.size());
                        set(s, "myCatalogIDs", ids(mine));
                        set(s, "myAmounts", amounts(mine));
                    });
                    boolean[] options = {n % 2 == 0, true, false, n > 1};
                    add(new Outbound.DuelConfirm(with, theirs, mine, false, options), "SEND_DUEL_CONFIRMWINDOW", "DuelConfirmStruct", s -> {
                        set(s, "targetPlayer", with);
                        set(s, "opponentDuelCount", theirs.size());
                        set(s, "opponentCatalogIDs", ids(theirs));
                        set(s, "opponentAmounts", amounts(theirs));
                        set(s, "myCount", mine.size());
                        set(s, "myCatalogIDs", ids(mine));
                        set(s, "myAmounts", amounts(mine));
                        set(s, "disallowRetreat", options[0] ? 1 : 0);
                        set(s, "disallowMagic", options[1] ? 1 : 0);
                        set(s, "disallowPrayer", options[2] ? 1 : 0);
                        set(s, "disallowWeapons", options[3] ? 1 : 0);
                    });
                }
                add(new Outbound.DuelOpponentItems(theirs, false), "SEND_DUEL_OPPONENTS_ITEMS", "DuelStakeStruct", s -> {
                    set(s, "count", theirs.size());
                    set(s, "catalogIDs", ids(theirs));
                    set(s, "amounts", amounts(theirs));
                });
            }
        }
        for (int bits = 0; bits < 16; bits++) {
            boolean[] o = {(bits & 1) != 0, (bits & 2) != 0, (bits & 4) != 0, (bits & 8) != 0};
            add(new Outbound.DuelSettings(o), "SEND_DUEL_SETTINGS", "DuelSettingsStruct", s -> {
                set(s, "disallowRetreat", o[0] ? 1 : 0);
                set(s, "disallowMagic", o[1] ? 1 : 0);
                set(s, "disallowPrayer", o[2] ? 1 : 0);
                set(s, "disallowWeapons", o[3] ? 1 : 0);
            });
        }
    }

    /** The authentic eighteen skills in the client's order, as SEND_STATS writes them (Payload235Generator.java:164-227). */
    private static final String[] SKILLS = {"Attack", "Defense", "Strength", "Hits", "Ranged", "Prayer", "Magic", "Cooking", "Woodcutting",
        "Fletching", "Fishing", "Firemaking", "Crafting", "Smithing", "Mining", "Herblaw", "Agility", "Thieving"};

    /**
     * SEND_STATS as {@code sendStats} fills it (ActionSender.java:1382-1657): the levels by name, the quest points, the
     * prayer drain where the world has prayers, and the influence the quest points make under a level limit of 99, which
     * only 38 sends. Then the edges of the prayer and magic getters (StatInfoStruct.java:132-188), each family but 69
     * writing through them: a prayer and a magic below 1, current and max, with and without prayers.
     */
    private void stats() {
        for (int base : new int[] {0, 1, 99, 127, 255}) {
            int[] current = new int[18];
            int[] max = new int[18];
            int[] xp = new int[18];
            for (int i = 0; i < 18; i++) {
                current[i] = (base + i) & 0xFF;
                max[i] = (base * 2 + i) & 0xFF;
                xp[i] = AMOUNTS[(base + i) % AMOUNTS.length];
            }
            for (int qp : new int[] {0, 1, 127, 255}) {
                stats(current, max, xp, qp, true);
            }
            for (int skill : new int[] {0, 5, 17, 18}) {
                add(new Outbound.Stat(skill, current[0], max[0], xp[0]), "SEND_STAT", "StatUpdateStruct", s -> {
                    set(s, "statId", skill);
                    set(s, "currentLevel", current[0]);
                    set(s, "maxLevel", max[0]);
                    set(s, "experience", xp[0]);
                });
                add(new Outbound.Experience(skill, xp[1]), "SEND_EXPERIENCE", "ExperienceStruct", s -> {
                    set(s, "statId", skill);
                    set(s, "experience", xp[1]);
                });
                // An authentic client is sent the experience where the custom client is sent the stat (Skills.java:236-242).
                add(new Outbound.ExperienceChange(skill, current[0], max[0], xp[1]), "SEND_EXPERIENCE", "ExperienceStruct", s -> {
                    set(s, "statId", skill);
                    set(s, "experience", xp[1]);
                });
            }
        }
    }

    private void statEdges() {
        for (int prayer : new int[] {-1, 0, 1, 2}) {
            for (int magic : new int[] {-1, 0, 1}) {
                for (int maxBelow : new int[] {-1, 0, 1}) {
                    for (boolean prayDrain : new boolean[] {true, false}) {
                        int[] current = new int[18];
                        int[] max = new int[18];
                        int[] xp = new int[18];
                        for (int i = 0; i < 18; i++) {
                            current[i] = 10 + i;
                            max[i] = 20 + i;
                            xp[i] = i * 1000;
                        }
                        current[Outbound.Stats.PRAYER] = prayer;
                        current[Outbound.Stats.MAGIC] = magic;
                        max[Outbound.Stats.PRAYER] = maxBelow;
                        max[Outbound.Stats.MAGIC] = maxBelow + 1;
                        stats(current, max, xp, prayer + 30, prayDrain);
                    }
                }
            }
        }
    }

    /** One SEND_STATS case, the struct filled as {@code sendStats} fills it. */
    private void stats(int[] current, int[] max, int[] xp, int qp, boolean prayDrain) {
        // With no reference (the hosted generator's test) no client is sent the influence.
        int influence = ref == null ? 0
                : (Integer) ref.callStatic("com.openrsc.server.util.rsc.DataConversions", "questPointsToInfluence", qp, 99);
        add(new Outbound.Stats(current, max, java.util.Arrays.stream(xp).asLongStream().toArray(), qp, prayDrain, influence), "SEND_STATS", "StatInfoStruct", s -> {
            for (int i = 0; i < 18; i++) {
                set(s, "current" + SKILLS[i], current[i]);
                set(s, "max" + SKILLS[i], max[i]);
                set(s, "experience" + SKILLS[i], xp[i]);
            }
            set(s, "questPoints", qp);
            set(s, "hasPrayDrain", prayDrain);
            set(s, "computedInfluence", influence);
        });
    }

    private void social() {
        for (String name : STRINGS) {
            for (String former : new String[] {"", "Old name"}) {
                for (int status : legacy() ? new int[] {0, 4, 6} : new int[] {0, 2, 4, 6}) {
                    for (String world : new String[] {"", "Uranium"}) {
                        // Another world of the deployment is numbered; this one is not (Outbound.FriendUpdate).
                        int otherWorld = legacy() && status == 4 ? 7 : 0;
                        add(new Outbound.FriendUpdate(name, former, status, world, otherWorld), "SEND_FRIEND_UPDATE", "FriendUpdateStruct",
                                s -> {
                                    set(s, "name", name);
                                    set(s, "formerName", former);
                                    set(s, "onlineStatus", status);
                                    set(s, "worldName", world);
                                    set(s, "worldNumber", legacy() ? legacyWorld(status, otherWorld) : 0);
                                });
                    }
                }
                for (String m : new String[] {"", "hi", "Hello there, how are you?", "w".repeat(80), "@ran@ shouting!"}) {
                    for (int icon : new int[] {0, 1, 2, 4}) {
                        for (int sent : new int[] {0, 1, 0xFFFFFF, 0x1000000, -1}) {
                            add(new Outbound.PrivateMessage(name, former, 0x02FFFFFF, icon, m, sent & 0xFFFF, sent), "SEND_PRIVATE_MESSAGE",
                                    "PrivateMessageStruct", s -> {
                                        set(s, "playerName", name);
                                        set(s, "formerName", former);
                                        // getIcon up to 204, getIconAuthentic past it (ActionSender.java:1318).
                                        set(s, "iconSprite", legacy() ? 0x02FFFFFF : icon);
                                        set(s, "message", m);
                                        set(s, "worldNumber", sent & 0xFFFF);
                                        set(s, "totalSentMessages", sent);
                                    });
                        }
                    }
                    for (int sent : new int[] {0, 0xFFFFFF, -1}) {
                        // A global chat line read as a private one (ActionSender.java:1291-1320).
                        add(new Outbound.GlobalPrivateMessage(name, 0x02FFFFFF, 2, m, 7, sent), "SEND_PRIVATE_MESSAGE", "PrivateMessageStruct",
                                s -> {
                                    // 233 to 235 "Global$" and the coloured line, 177 "Global" and the name in brackets, 38
                                    // to 69 "Global" and the coloured line, the others the sender's name after "Global$" and
                                    // the line as it is (ActionSender.java:1301-1316).
                                    String global = !legacy() ? "Global$" : version == 177 || version < 93 ? "Global" : "Global$" + name;
                                    set(s, "playerName", global);
                                    set(s, "formerName", global);
                                    set(s, "iconSprite", legacy() ? 0x02FFFFFF : 2);
                                    set(s, "message", !legacy() || version < 93 ? "@ora@[@gre@" + name + "@ora@]:@cya@ " + m
                                            : version == 177 ? "[" + name + "]: " + m : m);
                                    set(s, "worldNumber", 7);
                                    set(s, "totalSentMessages", sent);
                                });
                    }
                    add(new Outbound.PrivateMessageSent(name, m), "SEND_PRIVATE_MESSAGE_SENT", "PrivateMessageStruct", s -> {
                        set(s, "playerName", name);
                        set(s, "message", m);
                    });
                }
            }
        }
        for (int n : new int[] {0, 1, 3, 100}) {
            List<String> names = new ArrayList<>();
            List<String> formers = new ArrayList<>();
            for (int i = 0; i < n; i++) {
                names.add(STRINGS[i % STRINGS.length]);
                formers.add(i % 2 == 0 ? "" : "former" + i);
            }
            add(new Outbound.IgnoreList(names, formers), "SEND_IGNORE_LIST", "IgnoreListStruct", s -> {
                set(s, "listSize", names.size());
                set(s, "name", names.toArray(new String[0]));
                set(s, "formerName", formers.toArray(new String[0]));
            });
        }
    }

    private void shops() {
        for (int n : new int[] {0, 1, 40, 255}) {
            int[] ids = new int[n];
            int[] amounts = new int[n];
            int[] base = new int[n];
            for (int i = 0; i < n; i++) {
                ids[i] = SHORTS[i % SHORTS.length];
                amounts[i] = AMOUNTS[i % AMOUNTS.length];
                base[i] = SHORTS[(i + 3) % SHORTS.length];
            }
            for (boolean general : new boolean[] {false, true}) {
                for (int mod : BYTES) {
                    add(new Outbound.ShopOpen(general, mod, 130 - mod, 3, ids, amounts, base), "SEND_SHOP_OPEN", "ShopStruct", s -> {
                        set(s, "itemsStockSize", n);
                        set(s, "isGeneralStore", general ? 1 : 0);
                        set(s, "sellModifier", mod);
                        set(s, "buyModifier", 130 - mod);
                        set(s, "stockSensitivity", 3);
                        set(s, "catalogIDs", ids);
                        set(s, "amount", amounts);
                        set(s, "baseAmount", base);
                    });
                }
            }
        }
    }
}
