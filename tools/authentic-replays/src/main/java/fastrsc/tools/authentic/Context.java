package fastrsc.tools.authentic;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * What the player was doing when a server packet arrived, for reviewing a text by hand: the last
 * action the client sent (talk, use, open, cast, with its target's name) and the last NPC that
 * spoke, each within 30 seconds. Fed the server and client packets of one replay in frame order.
 * It keeps the player's position, the scenery and boundaries around it, the inventory and the NPC
 * ids by index, as far as the packets tell them. It never keeps chat or names.
 */
final class Context {

    private static final int RECENT = 50 * 30;

    private final Defs defs;
    private int px = -1;
    private int py = -1;
    private final Map<Long, Integer> scenery = new HashMap<>();
    private final Map<Long, Integer> boundaries = new HashMap<>();
    private final List<Integer> inventory = new ArrayList<>();
    private final Map<Integer, Integer> npcIds = new HashMap<>();
    private String action;
    private int actionFrame;
    private String speaker;
    private int speakerFrame;
    private final List<String> menu = new ArrayList<>();

    Context(Defs defs) {
        this.defs = defs;
    }

    private static long at(int x, int y) {
        return (long) x << 20 | y;
    }

    /** The last action and the last NPC to speak, within 30 seconds of {@code frame}. */
    String describe(int frame) {
        String a = action != null && frame - actionFrame <= RECENT ? action : "-";
        String s = speaker != null && frame - speakerFrame <= RECENT ? speaker : "-";
        return a + "; npc " + s;
    }

    int npcId(int index) {
        return npcIds.getOrDefault(index, -1);
    }

    private String npc(int index) {
        int id = npcIds.getOrDefault(index, -1);
        return id < 0 ? "npc ?" : defs.npcs.getOrDefault(id, "?") + " (" + id + ")";
    }

    private String item(int slot) {
        if (slot < 0 || slot >= inventory.size()) {
            return "item ?";
        }
        int id = inventory.get(slot);
        return defs.items.getOrDefault(id, "?") + " (" + id + ")";
    }

    private String sceneryAt(int x, int y) {
        Integer id = scenery.get(at(x, y));
        return id == null ? "scenery ?" : defs.scenery.getOrDefault(id, "?") + " (" + id + ")";
    }

    private String boundaryAt(int x, int y) {
        Integer id = boundaries.get(at(x, y));
        return id == null ? "boundary ?" : defs.boundaries.getOrDefault(id, "?") + " (" + id + ")";
    }

    void server(Packet p) {
        if (p.connect()) {
            scenery.clear();
            boundaries.clear();
            inventory.clear();
            npcIds.clear();
            return;
        }
        Payload d = p.read();
        try {
            switch (p.opcode()) {
                case 191 -> {
                    d.startBits();
                    px = d.bits(11);
                    py = d.bits(13);
                }
                case 48 -> {
                    while (!d.done() && px >= 0) {
                        if (d.peek() == 255) {
                            d.skip(3);
                        } else {
                            int id = d.u16();
                            long k = at(px + d.s8(), py + d.s8());
                            if (id == 60000) {
                                scenery.remove(k);
                            } else {
                                scenery.put(k, id);
                            }
                        }
                    }
                }
                case 91 -> {
                    while (!d.done() && px >= 0) {
                        if (d.peek() == 255) {
                            d.skip(3);
                        } else {
                            int id = d.u16();
                            long k = at(px + d.s8(), py + d.s8());
                            d.u8();
                            boundaries.put(k, id);
                        }
                    }
                }
                case 53 -> {
                    inventory.clear();
                    int n = d.u8();
                    for (int i = 0; i < n; i++) {
                        int id = d.u16() & 0x7FFF;
                        if (defs.isStackable(id)) {
                            d.shortInt();
                        }
                        inventory.add(id);
                    }
                }
                case 90 -> {
                    int slot = d.u8();
                    int id = d.u16() & 0x7FFF;
                    if (slot < inventory.size()) {
                        inventory.set(slot, id);
                    } else if (slot == inventory.size()) {
                        inventory.add(id);
                    }
                }
                case 123 -> {
                    int slot = d.u8();
                    if (slot < inventory.size()) {
                        inventory.remove(slot);
                    }
                }
                case 79 -> {
                    d.startBits();
                    int known = d.bits(8);
                    for (int k = 0; k < known; k++) {
                        if (d.bits(1) == 1) {
                            if (d.bits(1) == 0) {
                                d.bits(3);
                            } else if (d.bits(2) != 3) {
                                d.bits(2);
                            }
                        }
                    }
                    while (d.bitsLeft() >= 36) {
                        int index = d.bits(12);
                        d.bits(5);
                        d.bits(5);
                        d.bits(4);
                        npcIds.put(index, d.bits(10));
                    }
                }
                case 104 -> {
                    int n = d.u16();
                    for (int i = 0; i < n; i++) {
                        int index = d.u16();
                        int type = d.u8();
                        if (type == 1) {
                            d.u16();
                            d.rscString();
                            speaker = npc(index);
                            speakerFrame = p.frame();
                        } else {
                            d.skip(3);
                        }
                    }
                }
                case 245 -> {
                    menu.clear();
                    int n = d.u8();
                    for (int i = 0; i < n; i++) {
                        menu.add(d.quoted());
                    }
                }
                default -> { }
            }
        } catch (Payload.Overrun | Layouts.Invalid e) {
            return;
        }
    }

    /** Takes a client packet in; returns the action it is, with its target's name, or null for none. */
    String client(Packet p) {
        if (p.connect() || p.scrubbed()) {
            return null;
        }
        Payload d = p.read();
        String a;
        try {
            a = switch (p.opcode()) {
                case 153, 202, 190 -> p.name() + " " + npc(d.u16());
                case 135 -> {
                    int index = d.u16();
                    yield "NPC_USE_ITEM " + item(d.u16()) + " on " + npc(index);
                }
                case 136, 79 -> {
                    int x = d.u16();
                    yield p.name() + " " + sceneryAt(x, d.u16());
                }
                case 115 -> {
                    int x = d.u16();
                    int y = d.u16();
                    yield "USE_ITEM_ON_SCENERY " + item(d.u16()) + " on " + sceneryAt(x, y);
                }
                case 14, 127 -> {
                    int x = d.u16();
                    yield p.name() + " " + boundaryAt(x, d.u16());
                }
                case 161 -> {
                    int x = d.u16();
                    int y = d.u16();
                    d.u8();
                    yield "USE_WITH_BOUNDARY " + item(d.u16()) + " on " + boundaryAt(x, y);
                }
                case 90, 169, 170, 246 -> p.name() + " " + item(d.u16());
                case 91 -> {
                    int a1 = d.u16();
                    yield "ITEM_USE_ITEM " + item(a1) + " with " + item(d.u16());
                }
                case 53 -> {
                    d.u16();
                    d.u16();
                    int ground = d.u16();
                    yield "GROUND_ITEM_USE_ITEM " + item(d.u16()) + " on " + defs.items.getOrDefault(ground, "?") + " (" + ground + ")";
                }
                case 247 -> {
                    if (p.payload().length < 6) {
                        yield null;
                    }
                    d.u16();
                    d.u16();
                    int id = d.u16();
                    yield "GROUND_ITEM_TAKE " + defs.items.getOrDefault(id, "?") + " (" + id + ")";
                }
                case 50 -> {
                    int index = d.u16();
                    yield "CAST_ON_NPC spell " + d.u16() + " on " + npc(index);
                }
                case 4 -> {
                    int slot = d.u16();
                    yield "CAST_ON_INVENTORY_ITEM spell " + d.u16() + " on " + item(slot);
                }
                case 137 -> "CAST_ON_SELF spell " + d.u16();
                case 99 -> {
                    int x = d.u16();
                    int y = d.u16();
                    yield "CAST_ON_SCENERY spell " + d.u16() + " on " + sceneryAt(x, y);
                }
                case 249 -> {
                    d.u16();
                    d.u16();
                    int id = d.u16();
                    yield "CAST_ON_GROUND_ITEM spell " + d.u16() + " on " + defs.items.getOrDefault(id, "?") + " (" + id + ")";
                }
                case 116 -> {
                    int option = d.u8();
                    yield "QUESTION_DIALOG_ANSWER " + (option < menu.size() ? "\"" + menu.get(option) + "\"" : Integer.toString(option));
                }
                case 60, 254 -> p.name() + " " + d.u8();
                case 236, 221 -> p.name() + " " + defs.items.getOrDefault(d.u16(), "?");
                case 171, 103, 142, 229 -> p.name();
                default -> null;
            };
        } catch (Payload.Overrun e) {
            return null;
        }
        if (a != null) {
            action = a;
            actionFrame = p.frame();
        }
        return a;
    }
}
