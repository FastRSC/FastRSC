package fastrsc.server.feed;

import java.util.Arrays;

/**
 * One sample of a world for its feed: the players, NPCs and ground items that changed since the last sample, or every one
 * of them in a full sample, those gone since, the places whose scenery or boundary changed against the world's boot (every
 * one that differs in a full sample), the chat said since, the teleport bubbles shown since, and the live ticks
 * timed and the JVM's memory read since, and the inventory and bank of each watched player whose changed (every watched
 * one's in a full sample).
 * The game thread fills it ({@link FeedRecorder})
 * and hands it to the feed's thread ({@link WorldFeed}), which reads it and hands it back to be filled again; neither
 * touches it while the other holds it, so from its hand-over to its return it does not change. It holds ints and
 * Strings only: nothing of the world's.
 */
final class FeedTick {

    // ---- a player: PLAYER ints, its name and its line over its head in PLAYER_REFS ----
    static final int P_INDEX = 0;
    static final int P_X = 1;
    static final int P_Y = 2;
    static final int P_SPRITE = 3;
    static final int P_HITS = 4;
    static final int P_MAX_HITS = 5;
    static final int P_COMBAT = 6;
    static final int P_BITS = 7;
    static final int P_GROUP = 8;
    /** The damage it took this tick, {@code Mob.NO_DAMAGE} for none. */
    static final int P_DAMAGE = 9;
    /** The item in its bubble this tick, -1 for none. */
    static final int P_BUBBLE = 10;
    /** 1 when its look follows (it changed, or the player is new to the feed), else 0 and the feed keeps the last. */
    static final int P_LOOK = 11;
    /** Its look ({@link fastrsc.server.player.Look}): {@code Player.wornItems}' 12 sprites, then the four colours. */
    static final int P_WORN = 12;
    static final int P_COLOURS = P_WORN + fastrsc.server.player.Look.SPRITES;
    /** 1 when what it wears follows (it changed, or the player is new to the feed), else 0 and the feed keeps the last. */
    static final int P_EQUIP_SET = 28;
    /**
     * What it wears by the equipment tab's {@link #EQUIP_SLOTS} slots ({@link WorldFeed#WORN}), two ints a slot: the
     * item's id, -1 for none, and its amount.
     */
    static final int P_EQUIP = 29;
    static final int EQUIP_SLOTS = 11;
    /** Its iron man mode ({@code Player.ironMan}), which the views' ground item tests read. */
    static final int P_IRON_MAN = P_EQUIP + 2 * EQUIP_SLOTS;
    /** Its party's {@link FeedRecorder#partyKey}, 0 for none. */
    static final int P_PARTY = P_IRON_MAN + 1;
    /** Its chat line this tick: {@link #LINE} and the rest, 0 for none; and whom it is said to, by index, -1 for none. */
    static final int P_LINE = P_PARTY + 1;
    static final int P_LINE_TO = P_LINE + 1;
    /** Whom it fights ({@code Mob.opponent}), as {@link FeedRecorder#mobRef} names a mob, 0 for none. */
    static final int P_OPPONENT = P_LINE_TO + 1;
    /** The bytes its appearance takes in the custom client's player update ({@code custom.ViewGenerator.appearanceBytes}). */
    static final int P_LOOK_BYTES = P_OPPONENT + 1;
    static final int PLAYER = P_LOOK_BYTES + 1;
    /** Its name, its line over its head (none for a muted one), and its chat line's text, muted or not. */
    static final int PLAYER_REFS = 3;
    /** A player's longs, in {@link #playerLong}: its username's hash, and its {@code Mob.lastMove}. */
    static final int PL_HASH = 0;
    static final int PL_MOVE = 1;
    static final int PLAYER_LONGS = 2;

    // ---- an NPC: NPC ints, its name and its line in NPC_REFS ----
    static final int N_INDEX = 0;
    static final int N_ID = 1;
    static final int N_X = 2;
    static final int N_Y = 3;
    static final int N_SPRITE = 4;
    static final int N_HITS = 5;
    static final int N_MAX_HITS = 6;
    static final int N_COMBAT = 7;
    static final int N_BITS = 8;
    static final int N_DAMAGE = 9;
    /** Its chat line this tick ({@link #LINE} and the rest, 0 for none), and whom it is said to, -1 for none. */
    static final int N_LINE = 10;
    static final int N_LINE_TO = 11;
    /** Whom it fights, as {@link #P_OPPONENT}. */
    static final int N_OPPONENT = 12;
    static final int NPC = 13;
    static final int NPC_REFS = 2;
    /** An NPC's long, in {@link #npcLong}: its {@code Mob.lastMove}. */
    static final int NPC_LONGS = 1;

    // ---- a ground item ----
    static final int G_KEY = 0;
    static final int G_ID = 1;
    static final int G_X = 2;
    static final int G_Y = 3;
    static final int G_AMOUNT = 4;
    static final int G_NOTED = 5;
    /** 1 when every player sees it ({@code ViewUpdater.itemVisibleFrom} with no player), else 0. */
    static final int G_PUBLIC = 6;
    /** 1 when its id is only ever its owner's to see ({@code ViewUpdater.itemOwnerOnly}), else 0. */
    static final int G_OWNER_ONLY = 7;
    static final int ITEM = 8;
    /**
     * A ground item's longs, in {@link #itemLong}: its owner's hash (0 for none), its killer's and the dead player's whose
     * pile it is ({@code killerHash}, {@code killedByMob}, -1 for none), its spawn game time, and the game time from which
     * every player sees it ({@code ViewUpdater.itemVisibleFrom} with no player: {@code Long.MIN_VALUE} always,
     * {@code Long.MAX_VALUE} never).
     */
    static final int GL_OWNER = 0;
    static final int GL_KILLER = 1;
    static final int GL_KILLED_BY = 2;
    static final int GL_SPAWNED = 3;
    static final int GL_PUBLIC_FROM = 4;
    static final int ITEM_LONGS = 5;

    // ---- a place whose object differs from the one the world booted with, or no longer does: its kind (0 scenery,
    // keyed by its tile, 1 a boundary, keyed by its tile and side), its tile, a boundary's side, the object there now and
    // the one booted there, each as its id times 8 plus its direction (SC_NONE none); the object's name in sceneryName ----
    static final int S_KIND = 0;
    static final int S_X = 1;
    static final int S_Y = 2;
    static final int S_SIDE = 3;
    static final int S_NOW = 4;
    static final int S_BAKED = 5;
    static final int SCENERY = 6;
    static final int SC_NONE = -1;

    // ---- bits ----
    static final int IN_COMBAT = 1;
    static final int SKULLED = 2;
    /** Hidden from the public map: the user's {@code map_hidden}, or upstream's {@code setting_hide_online}. */
    static final int OPTED_OUT = 4;
    /** Staff made invisible ({@code invisible} in the cache). */
    static final int HIDDEN = 8;
    /** Shows no sprites of its own: a moderator possessing a mob (GameStateUpdater.java:863-870). */
    static final int NO_SPRITES = 16;
    /** A mob new at its index since the last sample: its row replaces whatever the index held. */
    static final int NEW = 32;
    /** Its line over its head this tick was typed in public chat ({@code Mob.ChatLine.typed}), not said for it. */
    static final int TYPED_LINE = 64;
    /** Teleporting this tick ({@code Mob.teleporting}), which the views' tests read. */
    static final int TELEPORTING = 128;
    /** An NPC waiting to respawn ({@code Npc.respawning}), which no view shows. */
    static final int RESPAWNING = 256;
    /** A player that took a step this tick ({@code Mob.hasMoved}), which leaves the players' views to be shown anew. */
    static final int MOVED = 512;
    /** A player sharing its party's loot ({@code GroundItem.sharesLoot}). */
    static final int SHARES_LOOT = 1024;
    /** A player not logged in ({@code Player.loggedIn} false), which no view shows. */
    static final int LOGGED_OUT = 2048;
    /**
     * A player's hits sent this tick to those who see it, apart from a hit's damage: a party member's restore
     * ({@code Player.hpUpdate}). An event of its tick, in {@link #P_BITS} alone.
     */
    static final int HITS_SHOWN = 4096;
    /**
     * A player whose appearance id moved since its last sample ({@code Player.appearanceId}): the viewers that hold it are
     * sent its appearance. An event of its tick, in {@link #P_BITS} alone.
     */
    static final int LOOK_SENT = 8192;
    /** A player with an action bubble this tick ({@code Player.actionBubble}). An event of its tick, in {@link #P_BITS} alone. */
    static final int BUBBLED = 16384;
    /** A player with a projectile this tick ({@code Player.projectile}). An event of its tick, in {@link #P_BITS} alone. */
    static final int SHOT = 32768;

    // ---- a chat line's bits ----
    static final int LINE = 1;
    /** Muted ({@code Mob.ChatLine.muted}). */
    static final int LINE_MUTED = 2;
    /** Said for the mob by a plugin ({@code Mob.pluginChat}). */
    static final int LINE_PLUGIN = 4;
    /** Said to a player, or to an NPC: its index is the line's recipient's. */
    static final int LINE_TO_PLAYER = 8;
    static final int LINE_TO_NPC = 16;
    /** A player's line as the custom client is sent it from Tutorial Island ({@code ViewGenerator.tutorialPlayer}). */
    static final int LINE_TUTORIAL = 32;

    /** The chat kinds. */
    static final String PUBLIC = "public";
    static final String PRIVATE = "private";
    static final String CLAN = "clan";
    static final String GLOBAL = "global";
    /** Per line: its kind, who said it, to whom (a name, a clan's, or null), the line. */
    static final int CHAT_REFS = 4;

    // ---- a teleport or telegrab bubble: its tile, its kind, its flags, the tile of the player it gives away ----
    static final int B_X = 0;
    static final int B_Y = 1;
    /** The bubble packet's own: 0 a teleport, 1 a telegrab or Iban's magic (ActionSender.java:1660). */
    static final int B_KIND = 2;
    /** The flags column's hiding bits ({@link WorldFeed#WILDERNESS}, {@link WorldFeed#OPTED_OUT}, {@link WorldFeed#HIDDEN_STAFF}). */
    static final int B_FLAGS = 3;
    static final int B_ABOUT_X = 4;
    static final int B_ABOUT_Y = 5;
    static final int BUBBLE = 6;

    // ---- a projectile launched: bit 0 its caster an NPC, bit 1 its victim one, the caster's index, the victim's, its
    // type (the client's projectile sprite) ----
    static final int R_KINDS = 0;
    static final int R_FROM = 1;
    static final int R_TO = 2;
    static final int R_TYPE = 3;
    static final int PROJECTILE = 4;

    // ---- a live tick timed: its tick, its time on the game thread and how late it started, in ns, the bytes the game
    // thread allocated in it (-1 unknown), the players online after it ----
    static final int T_TICK = 0;
    static final int T_NANOS = 1;
    static final int T_LATE = 2;
    static final int T_ALLOCATED = 3;
    static final int T_PLAYERS = 4;
    static final int TIMED = 5;

    // ---- the JVM's memory, read after a live tick: the tick, the heap used and committed in bytes, the collections and
    // their pauses' ms since the last read, the last pause's ms (-1 for none yet) ----
    static final int M_TICK = 0;
    static final int M_USED = 1;
    static final int M_COMMITTED = 2;
    static final int M_COLLECTIONS = 3;
    static final int M_PAUSED_MS = 4;
    static final int M_LAST_PAUSE_MS = 5;
    static final int MEMORY = 6;

    long tick;
    /** The world's game time at the sample. */
    long gameTime;
    boolean full;

    int players;
    int[] player = new int[64 * PLAYER];
    Object[] playerRefs = new Object[64 * PLAYER_REFS];
    long[] playerLong = new long[64 * PLAYER_LONGS];
    int playersGone;
    int[] playerGone = new int[16];

    int npcs;
    int[] npc = new int[64 * NPC];
    Object[] npcRefs = new Object[64 * NPC_REFS];
    long[] npcLong = new long[64 * NPC_LONGS];
    int npcsGone;
    int[] npcGone = new int[16];

    int items;
    int[] item = new int[64 * ITEM];
    long[] itemLong = new long[64 * ITEM_LONGS];
    int itemsGone;
    int[] itemGone = new int[16];

    int sceneries;
    int[] scenery = new int[16 * SCENERY];
    String[] sceneryName = new String[16];

    int chats;
    Object[] chat = new Object[16 * CHAT_REFS];
    /** Each line's speaker's index, -1 where it is not in this world. */
    int[] chatFrom = new int[16];
    /** Each line's players whose game clients were sent it, by index, ascending: none known for an empty one. */
    int[][] chatHeard = new int[16][];

    int bubbles;
    int[] bubble = new int[4 * BUBBLE];

    int projectiles;
    int[] projectile = new int[4 * PROJECTILE];

    int timed;
    long[] time = new long[4 * TIMED];

    int memories;
    long[] memory = new long[2 * MEMORY];

    // ---- a watched player's details: at its offset in detail, its index, the watch's generation it was copied under,
    // the inventory's count and three ints an item (id, amount, DETAIL_ bits), then the bank's the same, a count of
    // UNCHANGED and no items for a list as the last copy under that generation left it; its name in detailName ----
    static final int D_INDEX = 0;
    static final int D_GEN = 1;
    static final int D_INV = 2;
    /** A list's count in a details record: the list as the record before it under the same generation left it. */
    static final int UNCHANGED = -1;
    /** An item's bits: a bank note, wielded. */
    static final int DETAIL_NOTED = 1;
    static final int DETAIL_WIELDED = 2;

    int details;
    int[] detailAt = new int[4];
    String[] detailName = new String[4];
    /** Each record's parts past the inventory and bank, for a probed player; null where none changed. */
    More[] detailMore = new More[4];
    int[] detail = new int[256];
    int detailEnd;

    void reset(long tick, boolean full) {
        this.tick = tick;
        this.full = full;
        Arrays.fill(playerRefs, 0, players * PLAYER_REFS, null);
        Arrays.fill(npcRefs, 0, npcs * NPC_REFS, null);
        Arrays.fill(chat, 0, chats * CHAT_REFS, null);
        Arrays.fill(sceneryName, 0, sceneries, null);
        sceneries = 0;
        Arrays.fill(chatHeard, 0, chats, null);
        players = 0;
        playersGone = 0;
        npcs = 0;
        npcsGone = 0;
        items = 0;
        itemsGone = 0;
        chats = 0;
        bubbles = 0;
        projectiles = 0;
        timed = 0;
        memories = 0;
        Arrays.fill(detailName, 0, details, null);
        Arrays.fill(detailMore, 0, details, null);
        details = 0;
        detailEnd = 0;
    }

    /**
     * A probed player's details past its inventory and bank, copied under the probe's generation {@code gen}: those of
     * {@code parts} ({@link FeedWire#DETAIL_SKILLS} to {@link FeedWire#DETAIL_EQUIPMENT}) its sample changed, the others
     * null. The skills by skill: {@code level}, {@code max} and {@code xp} as the world holds them; the quests' ids and
     * stages in pairs, ascending by id; the cache's keys and values in pairs, ascending by key, as a save writes them;
     * the equipment's slot, id, amount and {@link #DETAIL_NOTED} bit, four ints a worn item. The arrays are never
     * written after.
     */
    record More(int gen, int parts, int[] level, int[] max, long[] xp, int[] quests, Object[] cache, int fatigue, int[] equipment) {}

    /**
     * A watched player's details: {@code invN} items of three ints in {@code inv}, {@code bankN} in {@code bank}, as
     * {@link #D_INV} lays them out; a count of {@link #UNCHANGED} for a list left as it was; {@code more} its other parts
     * changed, null for none.
     */
    void detail(int index, int gen, String name, int[] inv, int invN, int[] bank, int bankN, More more) {
        if (details == detailAt.length) {
            detailAt = Arrays.copyOf(detailAt, details * 2);
            detailName = Arrays.copyOf(detailName, details * 2);
            detailMore = Arrays.copyOf(detailMore, details * 2);
        }
        detailMore[details] = more;
        int need = detailEnd + 4 + 3 * (Math.max(0, invN) + Math.max(0, bankN));
        if (need > detail.length) {
            detail = Arrays.copyOf(detail, Math.max(detail.length * 2, need));
        }
        detailAt[details] = detailEnd;
        detailName[details++] = name;
        int o = detailEnd;
        detail[o++] = index;
        detail[o++] = gen;
        detail[o++] = invN;
        if (invN > 0) {
            System.arraycopy(inv, 0, detail, o, 3 * invN);
            o += 3 * invN;
        }
        detail[o++] = bankN;
        if (bankN > 0) {
            System.arraycopy(bank, 0, detail, o, 3 * bankN);
            o += 3 * bankN;
        }
        detailEnd = o;
    }

    /** The offset of a new player's ints, room made. */
    int addPlayer() {
        if ((players + 1) * PLAYER > player.length) {
            player = Arrays.copyOf(player, player.length * 2);
            playerRefs = Arrays.copyOf(playerRefs, playerRefs.length * 2);
            playerLong = Arrays.copyOf(playerLong, playerLong.length * 2);
        }
        return players++ * PLAYER;
    }

    int addNpc() {
        if ((npcs + 1) * NPC > npc.length) {
            npc = Arrays.copyOf(npc, npc.length * 2);
            npcRefs = Arrays.copyOf(npcRefs, npcRefs.length * 2);
            npcLong = Arrays.copyOf(npcLong, npcLong.length * 2);
        }
        return npcs++ * NPC;
    }

    int addItem() {
        if ((items + 1) * ITEM > item.length) {
            item = Arrays.copyOf(item, item.length * 2);
            itemLong = Arrays.copyOf(itemLong, itemLong.length * 2);
        }
        return items++ * ITEM;
    }

    /** A place's record, as {@link #S_KIND} lays it out; {@code name} the object's there now, null for none. */
    void scenery(int kind, int x, int y, int side, int now, int baked, String name) {
        if ((sceneries + 1) * SCENERY > scenery.length) {
            scenery = Arrays.copyOf(scenery, scenery.length * 2);
            sceneryName = Arrays.copyOf(sceneryName, sceneryName.length * 2);
        }
        int o = sceneries * SCENERY;
        scenery[o + S_KIND] = kind;
        scenery[o + S_X] = x;
        scenery[o + S_Y] = y;
        scenery[o + S_SIDE] = side;
        scenery[o + S_NOW] = now;
        scenery[o + S_BAKED] = baked;
        sceneryName[sceneries++] = name;
    }

    void playerGone(int index) {
        if (playersGone == playerGone.length) {
            playerGone = Arrays.copyOf(playerGone, playerGone.length * 2);
        }
        playerGone[playersGone++] = index;
    }

    void npcGone(int index) {
        if (npcsGone == npcGone.length) {
            npcGone = Arrays.copyOf(npcGone, npcGone.length * 2);
        }
        npcGone[npcsGone++] = index;
    }

    void itemGone(int key) {
        if (itemsGone == itemGone.length) {
            itemGone = Arrays.copyOf(itemGone, itemGone.length * 2);
        }
        itemGone[itemsGone++] = key;
    }

    void chat(String kind, String from, int fromIndex, String to, String line) {
        chat(kind, from, fromIndex, to, line, new int[0]);
    }

    /** A line, {@code heard} the indices of the players whose game clients were sent it, ascending. */
    void chat(String kind, String from, int fromIndex, String to, String line, int[] heard) {
        if ((chats + 1) * CHAT_REFS > chat.length) {
            chat = Arrays.copyOf(chat, chat.length * 2);
            chatFrom = Arrays.copyOf(chatFrom, chatFrom.length * 2);
            chatHeard = Arrays.copyOf(chatHeard, chatHeard.length * 2);
        }
        int b = chats * CHAT_REFS;
        chat[b] = kind;
        chat[b + 1] = from;
        chat[b + 2] = to;
        chat[b + 3] = line;
        chatHeard[chats] = heard;
        chatFrom[chats++] = fromIndex;
    }

    /** {@code n} records of {@link #TIMED} longs from {@code from}: the ticks timed. */
    void timed(long[] from, int n) {
        if (n * TIMED > time.length) {
            time = Arrays.copyOf(time, Math.max(time.length * 2, n * TIMED));
        }
        System.arraycopy(from, 0, time, 0, n * TIMED);
        timed = n;
    }

    /** {@code n} records of {@link #MEMORY} longs from {@code from}: the memory read. */
    void memory(long[] from, int n) {
        if (n * MEMORY > memory.length) {
            memory = Arrays.copyOf(memory, Math.max(memory.length * 2, n * MEMORY));
        }
        System.arraycopy(from, 0, memory, 0, n * MEMORY);
        memories = n;
    }

    /** A projectile: {@code kinds} (bit 0 an NPC's, bit 1 at an NPC), the caster's index, the victim's, its type. */
    void projectile(int kinds, int from, int to, int type) {
        if ((projectiles + 1) * PROJECTILE > projectile.length) {
            projectile = Arrays.copyOf(projectile, projectile.length * 2);
        }
        int o = projectiles++ * PROJECTILE;
        projectile[o + R_KINDS] = kinds;
        projectile[o + R_FROM] = from;
        projectile[o + R_TO] = to;
        projectile[o + R_TYPE] = type;
    }

    /** {@link #BUBBLE} ints of {@code from} at {@code at}: one bubble. */
    void bubble(int[] from, int at) {
        if ((bubbles + 1) * BUBBLE > bubble.length) {
            bubble = Arrays.copyOf(bubble, bubble.length * 2);
        }
        System.arraycopy(from, at, bubble, bubbles++ * BUBBLE, BUBBLE);
    }
}
