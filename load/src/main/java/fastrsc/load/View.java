package fastrsc.load;

import java.nio.charset.StandardCharsets;

/**
 * What one client knows of the world, from the frames the server sends it: its server index and tile, its inventory and
 * hits, the NPCs and ground items in view, an open menu, bank, shop or trade, and the last server message. Only the
 * frames that feed these are parsed; the rest are skipped by length. One client's reader thread owns it.
 */
final class View {

    /** Whether an item stacks, by id: the inventory frames carry an amount only for a stack or a note. */
    private final boolean[] stackable;
    private final boolean notes;
    private final Wire.Bits bits = new Wire.Bits();

    int index = -1;
    int x;
    int y;
    int sprite;
    /** The players this one had in view last tick: its local list's size, which the update starts with. */
    int inView;
    boolean placed;
    long tick;

    final int[] invId = new int[30];
    final int[] invAmount = new int[30];
    final boolean[] invWielded = new boolean[30];
    int invCount;
    int invChanges;

    int hits;
    int maxHits;

    static final int MAX_NPCS = 255;
    final int[] npcIndex = new int[MAX_NPCS];
    final int[] npcId = new int[MAX_NPCS];
    final int[] npcX = new int[MAX_NPCS];
    final int[] npcY = new int[MAX_NPCS];
    final int[] npcSprite = new int[MAX_NPCS];
    int npcCount;

    static final int MAX_ITEMS = 48;
    final int[] itemId = new int[MAX_ITEMS];
    final int[] itemX = new int[MAX_ITEMS];
    final int[] itemY = new int[MAX_ITEMS];
    int itemCount;

    int menuOptions;
    boolean bankOpen;
    boolean shopOpen;
    int tradeWith = -1;
    boolean tradeOffered;
    boolean tradeConfirm;
    int trades;
    boolean dead;
    boolean sleeping;
    String message = "";
    int messageType;
    /** The sender of the last message that names one (a trade request's, type 6, has no text). */
    String messageSender = "";
    int messages;
    int desyncs;

    View(boolean[] stackable, boolean notes) {
        this.stackable = stackable;
        this.notes = notes;
    }

    /** One frame: {@code len} bytes of payload at {@code at} in {@code b}. */
    void frame(int opcode, byte[] b, int at, int len) {
        switch (opcode) {
            case 25 -> index = u16(b, at);
            case 191 -> {
                bits.on(b, at, len);
                x = bits.read(11);
                y = bits.read(13);
                sprite = bits.read(4);
                inView = bits.read(8);
                placed = true;
                tick++;
            }
            case 79 -> npcs(b, at, len);
            case 99 -> groundItems(b, at, len);
            case 53 -> inventory(b, at, len);
            case 90 -> inventoryItem(b, at, len);
            case 123 -> inventoryRemove(b[at] & 0xFF);
            case 156 -> {
                int n = (len - 1) / 6;
                if (n > 3) {
                    hits = b[at + 3] & 0xFF;
                    maxHits = b[at + n + 3] & 0xFF;
                }
            }
            case 159 -> {
                if ((b[at] & 0xFF) == 3) {
                    hits = b[at + 1] & 0xFF;
                    maxHits = b[at + 2] & 0xFF;
                }
            }
            case 245 -> menuOptions = Math.max(1, b[at] & 0xFF);
            case 252 -> menuOptions = 0;
            case 42 -> bankOpen = true;
            case 203 -> bankOpen = false;
            case 101 -> shopOpen = true;
            case 137 -> shopOpen = false;
            case 92 -> {
                tradeWith = u16(b, at);
                tradeOffered = false;
                tradeConfirm = false;
            }
            case 97 -> tradeOffered = len > 2 && (b[at] & 0xFF) > 0;
            case 20 -> tradeConfirm = true;
            case 128 -> {
                if (tradeConfirm) {
                    trades++;
                }
                tradeWith = -1;
                tradeConfirm = false;
                tradeOffered = false;
            }
            case 83 -> dead = true;
            case 117 -> sleeping = true;
            case 84 -> sleeping = false;
            case 131 -> {
                // icon (int), type, the has-sender flag, the text up to its newline, then the sender's name twice.
                messageType = b[at + 4] & 0xFF;
                boolean sender = b[at + 5] != 0;
                int from = at + 6;
                int to = line(b, from, at + len);
                message = new String(b, from, to - from, StandardCharsets.UTF_8);
                if (sender && to < at + len) {
                    int nameEnd = line(b, to + 1, at + len);
                    messageSender = new String(b, to + 1, nameEnd - to - 1, StandardCharsets.UTF_8);
                } else {
                    messageSender = "";
                }
                messages++;
            }
            default -> {}
        }
    }

    /**
     * 79 (GameStateUpdater.java:144-287): the known NPCs in the order they were added, each kept, moved one step,
     * turned or removed, then the new ones with their index, offsets from this player, sprite and id.
     */
    private void npcs(byte[] b, int at, int len) {
        Wire.Bits r = bits.on(b, at, len);
        int known = r.read(8);
        if (known != npcCount) {
            desyncs++;
        }
        int kept = 0;
        for (int i = 0; i < known; i++) {
            boolean keep = i < npcCount;
            if (r.read(1) == 1) {
                if (r.read(1) == 0) {
                    int dir = r.read(3);
                    if (keep) {
                        npcX[i] += STEP_X[dir];
                        npcY[i] += STEP_Y[dir];
                        npcSprite[i] = dir;
                    }
                } else {
                    int s = r.read(2);
                    if (s == 3) {
                        keep = false;
                    } else {
                        int low = r.read(2);
                        if (keep) {
                            npcSprite[i] = s << 2 | low;
                        }
                    }
                }
            }
            if (keep) {
                npcIndex[kept] = npcIndex[i];
                npcId[kept] = npcId[i];
                npcX[kept] = npcX[i];
                npcY[kept] = npcY[i];
                npcSprite[kept] = npcSprite[i];
                kept++;
            }
        }
        npcCount = kept;
        while (r.left() >= 38 && npcCount < MAX_NPCS) {
            npcIndex[npcCount] = r.read(12);
            npcX[npcCount] = x + offset(r.read(6));
            npcY[npcCount] = y + offset(r.read(6));
            npcSprite[npcCount] = r.read(4);
            npcId[npcCount] = r.read(10);
            npcCount++;
        }
    }

    /** A 6-bit mob offset: 0 to 31 as it is, 32 to 63 less 64 (DataConversions.getMobCoordOffset). */
    private static int offset(int v) {
        return v > 31 ? v - 64 : v;
    }

    /** The step each walking sprite stands for ({@code Formulae.getDirection}, Mob.direction). */
    static final int[] STEP_X = {0, 1, 1, 1, 0, -1, -1, -1};
    static final int[] STEP_Y = {-1, -1, 0, 1, 1, 1, 0, -1};

    /** 99: a tile cleared (255 and its offsets), an item gone (its id + 32768) or one placed, each at an offset. */
    private void groundItems(byte[] b, int at, int len) {
        int end = at + len;
        int entry = notes ? 5 : 4;
        int p = at;
        while (p < end) {
            if ((b[p] & 0xFF) == 255) {
                if (p + entry - 1 > end) {
                    break;
                }
                int gx = x + b[p + 1];
                int gy = y + b[p + 2];
                for (int i = itemCount - 1; i >= 0; i--) {
                    if (itemX[i] == gx && itemY[i] == gy) {
                        removeItem(i);
                    }
                }
                p += entry - 1;
            } else {
                if (p + entry > end) {
                    break;
                }
                int id = u16(b, p);
                int gx = x + b[p + 2];
                int gy = y + b[p + 3];
                if (id >= 32768) {
                    id -= 32768;
                    for (int i = 0; i < itemCount; i++) {
                        if (itemId[i] == id && itemX[i] == gx && itemY[i] == gy) {
                            removeItem(i);
                            break;
                        }
                    }
                } else if (itemCount < MAX_ITEMS) {
                    itemId[itemCount] = id;
                    itemX[itemCount] = gx;
                    itemY[itemCount] = gy;
                    itemCount++;
                }
                p += entry;
            }
        }
    }

    private void removeItem(int i) {
        itemCount--;
        itemId[i] = itemId[itemCount];
        itemX[i] = itemX[itemCount];
        itemY[i] = itemY[itemCount];
    }

    /** 53: the count, then per item its id, wielded and noted bytes, and an amount for a stack or a note. */
    private void inventory(byte[] b, int at, int len) {
        int n = b[at] & 0xFF;
        int p = at + 1;
        int end = at + len;
        invCount = 0;
        for (int i = 0; i < n && i < 30 && p + 4 <= end; i++) {
            int id = u16(b, p);
            boolean wielded = b[p + 2] != 0;
            boolean noted = b[p + 3] != 0;
            p += 4;
            int amount = 1;
            if ((noted || stacks(id)) && p + 4 <= end) {
                amount = s32(b, p);
                p += 4;
            }
            invId[i] = id;
            invAmount[i] = amount;
            invWielded[i] = wielded;
            invCount++;
        }
        invChanges++;
    }

    /** 90: the slot, then the id (+32768 when wielded) and noted byte and a stack's amount; an empty slot all zeros. */
    private void inventoryItem(byte[] b, int at, int len) {
        int slot = b[at] & 0xFF;
        if (slot >= 30) {
            return;
        }
        int raw = u16(b, at + 1);
        boolean wielded = raw >= 32768;
        int id = raw & 0x7FFF;
        int amount = 1;
        if (len == 9) {
            // An emptied slot: three zero fields.
            id = -1;
            amount = 0;
        } else if (len >= 8 && (b[at + 3] != 0 || stacks(id))) {
            amount = s32(b, at + 4);
        }
        invId[slot] = id;
        invAmount[slot] = amount;
        invWielded[slot] = wielded;
        if (slot >= invCount) {
            invCount = slot + 1;
        }
        invChanges++;
    }

    private void inventoryRemove(int slot) {
        if (slot >= invCount) {
            return;
        }
        for (int i = slot; i < invCount - 1; i++) {
            invId[i] = invId[i + 1];
            invAmount[i] = invAmount[i + 1];
            invWielded[i] = invWielded[i + 1];
        }
        invCount--;
        invChanges++;
    }

    private boolean stacks(int id) {
        return id >= 0 && id < stackable.length && stackable[id];
    }

    /** The first slot holding {@code id}, or -1. */
    int slotOf(int id) {
        for (int i = 0; i < invCount; i++) {
            if (invId[i] == id) {
                return i;
            }
        }
        return -1;
    }

    int amountOf(int id) {
        int n = 0;
        for (int i = 0; i < invCount; i++) {
            if (invId[i] == id) {
                n += invAmount[i];
            }
        }
        return n;
    }

    boolean full() {
        return invCount >= 30;
    }

    boolean fighting() {
        return sprite == 8 || sprite == 9;
    }

    private static int line(byte[] b, int from, int end) {
        int to = from;
        while (to < end && b[to] != 10) {
            to++;
        }
        return to;
    }

    static int u16(byte[] b, int at) {
        return (b[at] & 0xFF) << 8 | b[at + 1] & 0xFF;
    }

    static int s32(byte[] b, int at) {
        return (b[at] & 0xFF) << 24 | (b[at + 1] & 0xFF) << 16 | (b[at + 2] & 0xFF) << 8 | b[at + 3] & 0xFF;
    }
}
