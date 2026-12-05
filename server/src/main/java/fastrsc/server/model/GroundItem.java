package fastrsc.server.model;

import fastrsc.world.spawn.ItemLoc;

/**
 * An item on the ground. {@code owner} is the dropping player's username hash, 0 for none; another
 * player sees it once it is older than 64 s of game time ({@code GroundItem.java:129, :165}).
 */
public final class GroundItem {

    public final int id;
    public int amount;
    public final boolean noted;
    public final long owner;
    public final long spawnedTime;
    public final int x;
    public final int y;
    /** Taken or gone: still in a view until the next update removes it there. */
    public boolean removed;
    /** The {@code npcdrop} attribute: an NPC dropped it (Npc.java:410). */
    public boolean npcDrop;
    /** The {@code isTransferIronmanItem} attribute: a Transfer Ironman owns it (GroundItem.java:68-73). */
    public boolean transferIronman;
    /**
     * The player whose pack or stake it left, null when it came from the world (an NPC's drop, a spawn), and the save
     * pass it left in ({@code GameWorld.savePass}): taken by another before that player is saved without it, the two
     * are saved together (docs/item-integrity.md §14).
     */
    public Source from;
    public long leftAt;
    /** How many items had been placed in its region before it ({@code Regions.itemsPlaced}), set as it is placed. */
    public long placed;
    /** Its number in the world's audit log, which the lines of its leaving a pack and of its taking share; 0 before either. */
    public long number;
    /** The world spawn it stands for, null for a drop. */
    public final ItemLoc loc;
    /** The content port's view of it, made once. */
    public Object content;
    /**
     * The {@code killedByMob} attribute: the username hash of a player whose death left it to the world, -1
     * for none (Inventory.java:518).
     */
    public long killedByMob = -1;
    /** The {@code playerKill} attribute: a player's death left it to the killer (Inventory.java:531). */
    public boolean playerKill;
    /** The {@code killerHash} attribute: the killer's username hash, -1 for none (Inventory.java:532). */
    public long killerHash = -1;

    public GroundItem(int id, int amount, boolean noted, long owner, long spawnedTime, int x, int y, ItemLoc loc) {
        this.loc = loc;
        this.id = id;
        this.amount = amount;
        this.noted = noted;
        this.owner = owner;
        this.spawnedTime = spawnedTime;
        this.x = x;
        this.y = y;
    }

    /**
     * {@code GroundItem.belongsTo} (GroundItem.java:107-130): to a member of a party of more than one whose leader shares
     * loot, an item whose owner is online ({@code World.getPlayer}, World.java:276-278) and in the same party; an iron
     * man's own death pile only, if it is one; else the owner's or nobody's. Upstream's party clause asks every world
     * player in the same party (:108-116), of which the player itself is one, so it gives such a member every item. The
     * owner test is upstream's own fix of it, {@code dc246fad1} on {@code perf/ground-item-crowds}, not on {@code develop}:
     * a deliberate deviation (design §2, U160).
     */
    public boolean belongsTo(GameWorld world, fastrsc.server.model.player.Player p) {
        if (sharesLoot(p)) {
            fastrsc.server.model.player.Player online = world.onlinePlayer.apply(owner);
            if (online != null && online.party == p.party) {
                return true;
            }
        }
        if (p.ironMan != 0 && killedByMob != -1) {
            return killedByMob == p.usernameHash;
        }
        return p.usernameHash == owner || owner == 0;
    }

    /**
     * A player whose pack or stake an item left, as the item keeps it: the player while it is in the world, then only its
     * character's id, so an item and the events and logs holding it do not keep a player gone from the world.
     */
    public static final class Source {
        private fastrsc.server.model.player.Player player;
        private long databaseId;

        public Source(fastrsc.server.model.player.Player player) {
            this.player = player;
        }

        /** The player; null once it has left the world. */
        public fastrsc.server.model.player.Player player() {
            return player;
        }

        public long databaseId() {
            return player != null ? player.databaseId : databaseId;
        }

        /** The player has left the world. */
        public void gone() {
            if (player != null) {
                databaseId = player.databaseId;
                player = null;
            }
        }
    }

    /** {@code p} is a member of a party of more than one whose leader shares loot (GroundItem.java:108-111). */
    public static boolean sharesLoot(fastrsc.server.model.player.Player p) {
        return p.party != null && p.party.members.size() > 1 && p.party.leader.shareLoot > 0;
    }
}
