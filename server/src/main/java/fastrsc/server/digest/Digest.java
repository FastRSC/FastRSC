package fastrsc.server.digest;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Streams;
import fastrsc.world.map.WorldArea;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;

/**
 * Digest v2 (record/replay §10.6): one 64-bit hash per category of game state. A category is the
 * wrapping sum over its entities of {@code XXH64(seed = category, canonical bytes)}, so the order the
 * world keeps entities in never shows; one with no entities hashes to 0. Scenery, the PID order and
 * the counts are single values. Reads only: no draw, no clock.
 */
public final class Digest {

    public static final int VERSION = 2;
    public static final int CATEGORIES = 16;

    public static final int PLAYERS_POS = 0;
    public static final int PLAYERS_STATS = 1;
    public static final int PLAYERS_VITALS = 2;
    public static final int PLAYERS_INV = 3;
    public static final int PLAYERS_WORN = 4;
    public static final int PLAYERS_BANK = 5;
    public static final int PLAYERS_PROGRESS = 6;
    public static final int PLAYERS_CACHE = 7;
    public static final int PLAYERS_INTERACTION = 8;
    public static final int NPCS = 9;
    public static final int GROUND = 10;
    public static final int SCENERY = 11;
    public static final int PID = 12;
    public static final int RNG = 13;
    public static final int COUNTS = 14;
    public static final int MARKET = 15;

    public static final String[] NAMES = {
        "players.pos", "players.stats", "players.vitals", "players.inv", "players.worn", "players.bank",
        "players.progress", "players.cache", "players.interaction", "npcs", "ground", "scenery", "pid",
        "rng", "counts", "market"
    };

    /** A drop turns public once older than this, in game ms at the authentic tick (GroundItem.java:165). */
    private static final long DROP_PRIVATE_MS = 64000;

    private final Canon canon = new Canon();

    /**
     * A saved character's digest (record/replay §10.6, SAVED): one value per category, not a sum. Position
     * and vitals hash only the stored fields, (username, x, y) and (username, fatigue, combat style); stats,
     * inventory, equipment (tab worlds only), bank, progress and cache are the entity hashes as online.
     */
    public long[] saved(GameWorld world, Player p) {
        long[] h = new long[CATEGORIES];
        canon.reset();
        canon.writeString(p.username);
        canon.writeVarint(p.x);
        canon.writeVarint(p.y);
        h[PLAYERS_POS] = canon.hash(PLAYERS_POS);
        canon.reset();
        canon.writeString(p.username);
        canon.writeVarint(p.fatigue);
        canon.writeVarint(p.combatStyle);
        h[PLAYERS_VITALS] = canon.hash(PLAYERS_VITALS);
        for (int c : new int[] {PLAYERS_STATS, PLAYERS_INV, PLAYERS_WORN, PLAYERS_BANK, PLAYERS_PROGRESS, PLAYERS_CACHE}) {
            if (c != PLAYERS_WORN || world.config.custom().wantEquipmentTab()) {
                PlayerFields.write(c, p, world, canon.reset());
                h[c] = canon.hash(c);
            }
        }
        return h;
    }

    /** Every category's hash; {@code rows} are the streams drawn in the digest's span. */
    public long[] compute(GameWorld world, List<Player> players, List<Streams.Row> rows, fastrsc.server.market.Market market) {
        long[] h = new long[CATEGORIES];
        boolean worn = world.config.custom().wantEquipmentTab();
        for (Player p : players) {
            for (int c = PLAYERS_POS; c <= PLAYERS_INTERACTION; c++) {
                if (c != PLAYERS_WORN || worn) {
                    PlayerFields.write(c, p, world, canon.reset());
                    h[c] += canon.hash(c);
                }
            }
        }
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n != null) {
                npc(n, canon.reset());
                h[NPCS] += canon.hash(NPCS);
            }
        }
        long now = world.gameTime();
        long privateMs = world.scaledGameMs(DROP_PRIVATE_MS);
        long[] ground = new long[1];
        world.ground.forEachTile((tile, items) -> {
            tile(WorldArea.x(tile), WorldArea.y(tile), items, now, privateMs, canon.reset());
            ground[0] += canon.hash(GROUND);
        });
        h[GROUND] = ground[0];
        h[SCENERY] = world.scenery.sum();
        pid(world.pid.order(), canon.reset());
        h[PID] = canon.hash(PID);
        for (Streams.Row row : rows) {
            stream(row, canon.reset());
            h[RNG] += canon.hash(RNG);
        }
        counts(players.size(), npcCount(world), world.ground.count(), world.scenery.count(), canon.reset());
        h[COUNTS] = canon.hash(COUNTS);
        if (market != null) {
            for (fastrsc.server.market.Listing l : market.auctionItems()) {
                listing(l, canon.reset());
                h[MARKET] += canon.hash(MARKET);
            }
        }
        return h;
    }

    /** The dump (record/replay §10.6): every category's entities as JSON, sorted by key. */
    public String dump(GameWorld world, List<Player> players, List<Streams.Row> rows, fastrsc.server.market.Market market) {
        DumpJson j = new DumpJson();
        j.item();
        j.num("version", VERSION);
        j.num("tick", world.tick());
        j.object("categories");
        List<Player> sorted = new ArrayList<>(players);
        sorted.sort(Comparator.comparing(Player::username));
        boolean worn = world.config.custom().wantEquipmentTab();
        for (int c = PLAYERS_POS; c <= PLAYERS_INTERACTION; c++) {
            j.array(NAMES[c]);
            if (c != PLAYERS_WORN || worn) {
                for (Player p : sorted) {
                    j.item();
                    PlayerFields.write(c, p, world, j);
                    j.close();
                }
            }
            j.close();
        }
        j.array(NAMES[NPCS]);
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n != null) {
                j.item();
                npc(n, j);
                j.close();
            }
        }
        j.close();
        List<long[]> tiles = new ArrayList<>();
        List<List<GroundItem>> piles = new ArrayList<>();
        world.ground.forEachTile((tile, items) -> {
            tiles.add(new long[] {WorldArea.x(tile), WorldArea.y(tile), piles.size()});
            piles.add(items);
        });
        tiles.sort(Comparator.<long[]>comparingLong(t -> t[0]).thenComparingLong(t -> t[1]));
        long now = world.gameTime();
        long privateMs = world.scaledGameMs(DROP_PRIVATE_MS);
        j.array(NAMES[GROUND]);
        for (long[] t : tiles) {
            j.item();
            tile((int) t[0], (int) t[1], piles.get((int) t[2]), now, privateMs, j);
            j.close();
        }
        j.close();
        j.array(NAMES[SCENERY]);
        j.item();
        j.hex("sum", world.scenery.sum());
        j.close();
        j.close();
        j.array(NAMES[PID]);
        j.item();
        pid(world.pid.order(), j);
        j.close();
        j.close();
        j.array(NAMES[RNG]);
        for (Streams.Row row : rows) {
            j.item();
            stream(row, j);
            j.close();
        }
        j.close();
        j.array(NAMES[COUNTS]);
        j.item();
        counts(players.size(), npcCount(world), world.ground.count(), world.scenery.count(), j);
        j.close();
        j.close();
        j.array(NAMES[MARKET]);
        if (market != null) {
            List<fastrsc.server.market.Listing> listings = new ArrayList<>(market.auctionItems());
            listings.sort(Comparator.comparingInt(fastrsc.server.market.Listing::auctionId));
            for (fastrsc.server.market.Listing l : listings) {
                j.item();
                listing(l, j);
                j.close();
            }
        }
        j.close();
        j.close();
        j.close();
        return j.toString();
    }

    private static int npcCount(GameWorld world) {
        int n = 0;
        for (int i = 0; i < world.npcCount; i++) {
            if (world.npcs[i] != null) {
                n++;
            }
        }
        return n;
    }

    /** A killed NPC that respawns stays in the list, removed, until it respawns (Npc.java:836-843). */
    private static void npc(Npc n, Fields o) {
        o.num("key", n.index);
        o.num("id", n.id);
        o.num("x", n.x);
        o.num("y", n.y);
        o.num("hits", n.level[Npc.HITS]);
        o.bool("removed", n.removed);
        PlayerFields.mob("opponentKind", "opponentIndex", n.opponent, o);
        o.num("direction", n.sprite);
    }

    private static void tile(int x, int y, List<GroundItem> items, long now, long privateMs, Fields o) {
        o.num("x", x);
        o.num("y", y);
        o.list("items", items.size());
        for (GroundItem item : items) {
            o.item();
            o.num("id", item.id);
            o.num("amount", item.amount);
            o.bool("noted", item.noted);
            o.num("owner", item.owner);
            o.bool("public", item.owner == 0 || now - item.spawnedTime > privateMs);
            o.close();
        }
        o.close();
    }

    private static void pid(int[] order, Fields o) {
        o.list("order", order.length);
        for (int v : order) {
            o.num(null, v);
        }
        o.close();
    }

    private static void stream(Streams.Row row, Fields o) {
        o.str("purpose", row.purpose());
        o.num("owner", row.owner());
        o.num("counter", row.counter());
    }

    /**
     * A listing in the cache, what a client is sent of it less the hours left, the seller by name (record/replay
     * §10.6; reference Digest.java:704-714).
     */
    private static void listing(fastrsc.server.market.Listing l, Fields o) {
        o.num("key", l.auctionId());
        o.num("id", l.catalogId());
        o.num("amountLeft", l.amountLeft());
        o.num("price", l.price());
        o.optStr("seller", l.sellerName());
    }

    private static void counts(int players, int npcs, long ground, long scenery, Fields o) {
        o.num("players", players);
        o.num("npcs", npcs);
        o.num("ground", ground);
        o.num("scenery", scenery);
    }

    /**
     * {@code digest()}'s bytes (record/replay §10.8): u8 version, uvarint tick, svarint wall time (the recorded clock), u8
     * category count, a u64 per category, then the RNG rows grouped by purpose.
     */
    public static byte[] encode(long tick, long nowMs, long[] hashes, List<Streams.Row> rows) {
        Wire out = new Wire();
        out.u8(VERSION);
        out.uvarint(tick);
        out.svarint(nowMs);
        out.u8(hashes.length);
        for (long h : hashes) {
            out.u64(h);
        }
        int groups = 0;
        for (int i = 0; i < rows.size(); i++) {
            if (i == 0 || !rows.get(i).purpose().equals(rows.get(i - 1).purpose())) {
                groups++;
            }
        }
        out.uvarint(groups);
        int i = 0;
        while (i < rows.size()) {
            String purpose = rows.get(i).purpose();
            int end = i;
            while (end < rows.size() && rows.get(end).purpose().equals(purpose)) {
                end++;
            }
            out.string(purpose);
            out.uvarint(end - i);
            long owner = 0;
            for (int k = i; k < end; k++) {
                Streams.Row r = rows.get(k);
                out.svarint(r.owner() - owner);
                out.uvarint(r.counter());
                owner = r.owner();
            }
            i = end;
        }
        return out.toArray();
    }

    /** The record format's primitives: big-endian fixed widths, LEB128 varints. */
    static final class Wire {
        private byte[] buf = new byte[256];
        private int len;

        private void room(int n) {
            if (len + n > buf.length) {
                buf = java.util.Arrays.copyOf(buf, Math.max(buf.length * 2, len + n));
            }
        }

        void u8(int v) {
            room(1);
            buf[len++] = (byte) v;
        }

        void u64(long v) {
            room(8);
            for (int shift = 56; shift >= 0; shift -= 8) {
                buf[len++] = (byte) (v >>> shift);
            }
        }

        void uvarint(long v) {
            room(10);
            while ((v & ~0x7FL) != 0) {
                buf[len++] = (byte) ((v & 0x7F) | 0x80);
                v >>>= 7;
            }
            buf[len++] = (byte) v;
        }

        void svarint(long v) {
            uvarint((v << 1) ^ (v >> 63));
        }

        void string(String s) {
            byte[] b = s.getBytes(java.nio.charset.StandardCharsets.UTF_8);
            uvarint(b.length);
            room(b.length);
            System.arraycopy(b, 0, buf, len, b.length);
            len += b.length;
        }

        byte[] toArray() {
            return java.util.Arrays.copyOf(buf, len);
        }
    }
}
