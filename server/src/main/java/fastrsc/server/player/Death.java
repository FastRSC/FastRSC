package fastrsc.server.player;

import fastrsc.server.action.Actions;
import fastrsc.server.combat.Combat;
import fastrsc.server.combat.Poison;
import fastrsc.server.event.GameEvent;
import fastrsc.server.login.Logins;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.npc.NpcAi;
import fastrsc.server.protocol.Outbound;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.TreeMap;
import java.util.function.Supplier;

/**
 * A player's death: {@code Player.killedBy} (Player.java:2194-2328) and {@code Inventory.dropOnDeath}
 * (Inventory.java:423-558). The items kept and dropped, the bones, the respawn at the world's spawn point,
 * the stats made whole, the skull taken off and the death's packets.
 */
public final class Death {

    /** {@code ItemId.BONES}, {@code NpcId.PETER_SKIPPIN}, {@code Quests.FAMILY_CREST}. */
    private static final int BONES = 20;
    private static final int PETER_SKIPPIN = 822;
    private static final int FAMILY_CREST = 23;
    /** {@code Gauntlets}: steel, goldsmithing, cooking, chaos, by the cache's {@code famcrest_gauntlets}. */
    private static final int[] GAUNTLETS = {698, 699, 700, 701};
    /** {@code ItemId.PHOENIX_CROSSBOW}, {@code CROSSBOW}. */
    private static final int PHOENIX_CROSSBOW = 59;
    private static final int CROSSBOW = 60;
    /** {@code Prayers.PROTECT_ITEMS}. */
    private static final int PROTECT_ITEMS = 8;
    private static final int HITS = 3;
    /** {@code IronmanMode}: Ironman, Ultimate, Hardcore. */
    private static final int IRONMAN = 1;
    private static final int ULTIMATE = 2;
    private static final int HARDCORE = 3;
    /** The death pile's {@code registerItem} delay, {@code GAME_TICK * 1000} ms: a thousand ticks. */
    private static final long PILE_TICKS = 1000;

    private final GameWorld world;
    private final Items items;
    private final WorldEntry entry;
    private final Combat combat;
    private final Actions actions;
    private final Supplier<List<Player>> players;
    /** {@code Player.skipTutorial} (Player.java:4105-4139), for the tutorial's skip by Peter Skippin. */
    public java.util.function.Consumer<Player> tutorialSkip = p -> {};
    /** {@code Duel.dropOnDeath}: the stake to the opponent, both saved (Duel.java:169-203). */
    public java.util.function.Consumer<Player> duelDrop = p -> {};

    public Death(GameWorld world, Items items, WorldEntry entry, Combat combat, Actions actions, Supplier<List<Player>> players) {
        this.world = world;
        this.items = items;
        this.entry = entry;
        this.combat = combat;
        this.actions = actions;
        this.players = players;
    }

    /** {@code Player.killedBy(mob)}; {@code mob} null for a death with no opponent (poison, the desert's heat). */
    public void killedBy(Player p, Mob mob) {
        if (!p.loggedIn || p.killed) {
            return;
        }
        p.killed = true;
        items.playSound(p, "death");
        // ActionSender.sendDied: the bank hidden, then the death (ActionSender.java:247-251).
        p.send(new Outbound.Built(203, new byte[0]));
        p.send(new Outbound.Built(83, new byte[0]));
        if (p.inBounds(190, 720, 240, 770)) {
            if (mob == null) {
                // Upstream's mob.isNpc() dereferences no opponent (Player.java:2204-2205): the death stops here,
                // the player left marked killed, as the caller's handler logs it.
                throw new NullPointerException("a death on tutorial island with no opponent");
            }
            if (mob instanceof Npc n && n.id == PETER_SKIPPIN) {
                // Cabbage's tutorial skip: no death, the fight ended, hits full and the tutorial skipped (Player.java:2203-2213).
                p.killed = false;
                if (p.inCombat()) {
                    combat.resetCombatEvent(p);
                }
                p.lastOpponent = null;
                Experience.setLevel(world, p, HITS, p.maxLevel[HITS]);
                p.busy = false;
                tutorialSkip.accept(p);
                return;
            }
        }
        p.attackedBy.clear();
        p.cache.put("last_death", world.wallTime());
        Player killer = mob instanceof Player k ? k : null;
        if (killer != null) {
            Items.message(killer, String.format("You have defeated %s!", p.username));
            items.playSound(killer, "victory");
            if (NpcAi.inWilderness(killer.x, killer.y)) {
                int killType = switch (killer.killType) {
                    case 0 -> {
                        int weapon = equippedWeapon(killer);
                        yield weapon == -1 || weapon == PHOENIX_CROSSBOW || weapon == CROSSBOW ? 16 : weapon;
                    }
                    case 2 -> -2;
                    default -> -1;
                };
                if (world.config.custom().wantKillFeed()) {
                    String victim = Logins.hashToUsername(p.usernameHash);
                    String attacker = Logins.hashToUsername(killer.usernameHash);
                    for (Player other : players.get()) {
                        other.send(new Outbound.KillAnnouncement(victim, attacker, killType));
                    }
                }
                killer.pkKills++;
                p.pkDeaths++;
                world.gameLog(fastrsc.server.persist.GameLogRow.Table.LIVE_FEEDS, killer, p, killer.username, String.format("has PKed %s", p.username));
            }
            int blocked = killer.trackedBlockedDamage(p);
            if (blocked > 0) {
                killer.send(new Outbound.ServerMessage(0, 3, "@dcy@Your defense cape blocked " + blocked + " damage!"));
            }
            // Player.java:2264-2269: everyone's tally of this player's hits goes.
            for (Player other : players.get()) {
                if (other.trackedDamageFrom(p) != -1) {
                    other.resetTrackedDamage(p);
                }
            }
        }
        world.dropItem(BONES, 1, false, killer, p.x, p.y, false, 200);
        if (p.duel.active || killer != null && killer.duel.active) {
            duelDrop.accept(p);
        } else if (!p.hasElevatedPrivileges()) {
            dropOnDeath(p, mob);
        }
        if (p.ironMan == HARDCORE) {
            // updateHCIronman(Ironman): the rank lost, sent, and the live feed's row (Player.java:512-515, :2281-2285).
            p.ironMan = IRONMAN;
            p.ironManHcDeath = IRONMAN;
            p.send(new Outbound.IronMan(2, 0, p.ironMan, p.ironManRestriction));
            world.gameLog(fastrsc.server.persist.GameLogRow.Table.LIVE_FEEDS, p, null, p.username, "has died and lost the HC Ironman Rank!");
        }
        if (p.inCombat()) {
            combat.resetCombatEvent(p);
        }
        p.lastOpponent = null;
        if (p.cache.containsKey("death_location_x") || p.cache.containsKey("death_location_y")) {
            // Nothing in upstream sets either key; a fixture's cache can (Player.java:2292-2294).
            respawnAt(p, cacheInt(p, "death_location_x"), cacheInt(p, "death_location_y"));
        } else {
            respawnAt(p, world.config.custom().respawnLocationX(), world.config.custom().respawnLocationY());
        }
        entry.sendWorldInfo(p);
        entry.sendEquipmentStats(p);
        entry.sendInventory(p);
        actions.resetPath(p);
        // The party is told before the cure and after the levels are back (Player.java:2305-2314).
        boolean party = world.config.party().wantParties() && p.party != null;
        if (party) {
            Parties.update(world, p);
        }
        Poison.cure(p);
        // Skills.normalize: every level to its maximum, then the whole table. Upstream sets prayer's points with it
        // (Skills.java:352); the drain's count is kept, a deliberate deviation (design §2, U200).
        System.arraycopy(p.maxLevel, 0, p.level, 0, p.level.length);
        p.send(entry.stats(p));
        if (party) {
            Parties.update(world, p);
        }
        // UpdateFlags.reset (UpdateFlags.java:169-181), then removeSkull's appearance change.
        p.actionBubble = -1;
        p.damageUpdate = fastrsc.server.model.Mob.NO_DAMAGE;
        p.projectile = null;
        p.chat = null;
        p.pluginChat = false;
        p.appearanceChanged = false;
        Skulls.removeSkull(p);
        world.events.add(new GameEvent(p, "Reset Killed", GameEvent.Dedup.ALLOW_MULTIPLE, 5) {
            @Override
            protected void run() {
                player().killed = false;
                stop();
            }
        });
    }

    /**
     * {@code Cache.getInt} (Cache.java:87-102): a missing key or one neither an Integer nor a String throws, a String is
     * parsed. The death then stops where upstream's does, inside the event that killed the player.
     */
    static int cacheInt(Player p, String key) {
        Object v = p.cache.get(key);
        if (v == null) {
            throw new java.util.NoSuchElementException("No object found for that key: " + key);
        }
        if (v instanceof String str) {
            return Integer.parseInt(str);
        }
        if (!(v instanceof Integer i)) {
            throw new IllegalArgumentException("Object found, but not an Integer: " + key);
        }
        return i;
    }

    /** {@code Player.setLocation(point, true)} (Player.java:2953-2967), then {@code Mob.setLocation} (Mob.java:667-677). */
    private void respawnAt(Player p, int x, int y) {
        Walking.morphWalk(world, p, x, y);
        p.appearanceChanged = true;
        p.teleporting = true;
        p.lastMoved = world.gameTime();
        p.warnedToMove = false;
        p.x = x;
        p.y = y;
        world.regions.moved(p);
    }

    private static boolean worn(Player p, Item item) {
        for (Item e : p.equipment) {
            if (e == item) {
                return true;
            }
        }
        return false;
    }

    /** {@code Player.getEquippedWeaponID} (Player.java:2330-2344): the weapon slot's item, -1 for none. */
    private int equippedWeapon(Player p) {
        if (world.config.custom().wantEquipmentTab()) {
            Item i = p.equipment[4];
            return i == null ? -1 : i.id;
        }
        for (Item i : p.inventory) {
            if (i.wielded && items.def(i.id).wornItemIndex() == 4) {
                return i.id;
            }
        }
        return -1;
    }

    /**
     * {@code Inventory.dropOnDeath(mob)}: the worn items on a tab world, then the inventory, by default price
     * high to low (a stack or a note always lost, at -1), each price's items by id then amount. Three kept
     * unless skulled or an ultimate iron man, a fourth with Protect Items, each count ending early at a
     * stackable item; a note at the list's end can be kept. The rest go to the ground for a thousand ticks:
     * an untradable item to its owner, the rest to the world after a death to an NPC or nothing, else to the
     * killer (the dead player if the killer is an iron man).
     */
    void dropOnDeath(Player p, Mob mob) {
        java.util.function.IntFunction<ItemDef> defs = items::def;
        List<Item> all = deathList(world.config.custom().wantEquipmentTab() ? p.equipment : new Item[0], p.inventory, defs);
        boolean protect = PROTECT_ITEMS < p.prayers.length && p.prayers[PROTECT_ITEMS];
        int next = keptCount(all, !p.skulled() && p.ironMan != ULTIMATE, protect, defs);
        DeathLog deathLog = new DeathLog(p, mob, false);
        for (; next < all.size(); next++) {
            Item item = all.get(next);
            int id = item.id;
            int amount = item.amount;
            boolean noted = item.noted;
            if (worn(p, item)) {
                // A worn entry comes off the equipment itself. Upstream removes by id, the inventory first while it holds
                // enough (CarriedItems.java:98-124, Inventory.java:495-499), so a worn stack listed before a bigger carried
                // stack of its id is paid from the carried one, which pays twice, and the worn one is kept. A deliberate deviation (design §2, D-death-drops-worn-ammo).
                if (items.equipmentRemove(p, item, amount, true) == -1) {
                    continue;
                }
            } else if (!items.carriedRemove(p, id, amount, noted, false)) {
                continue;
            }
            deathLog.dropped(id, items.def(id).name(), amount);
            if (items.def(id).isUntradable()) {
                world.left(world.dropItem(id, amount, noted, p, p.x, p.y, false, PILE_TICKS), p, fastrsc.server.audit.AuditLog.DEATH);
                continue;
            }
            if (mob == null || mob.isNpc()) {
                GroundItem g = world.left(world.dropItem(id, amount, noted, null, p.x, p.y, false, PILE_TICKS), p, fastrsc.server.audit.AuditLog.DEATH);
                g.killedByMob = p.usernameHash;
                continue;
            }
            Player killer = (Player) mob;
            GroundItem g = world.left(world.dropItem(id, amount, noted, killer.ironMan == 0 ? killer : p, p.x, p.y, false, PILE_TICKS), p, fastrsc.server.audit.AuditLog.DEATH);
            g.playerKill = true;
            g.killerHash = killer.usernameHash;
        }
        world.gameLog(fastrsc.server.persist.GameLogRow.Table.GENERIC_LOGS, p, mob instanceof Player killer ? killer : null, deathLog.message());
        if (p.quests.getOrDefault(FAMILY_CREST, 0) == -1) {
            if (p.cache.get("famcrest_gauntlets") instanceof Integer which) {
                int id = which >= 0 && which < GAUNTLETS.length ? GAUNTLETS[which] : GAUNTLETS[0];
                if (p.bank.stream().noneMatch(i -> i.id == id) && !carries(p, id)) {
                    // A death leaves the pack room; Inventory.java:547 reads no answer either.
                    var _ = items.inventoryAdd(p, id, 1, false, false);
                }
            }
        }
        entry.sendInventory(p);
        entry.sendEquipmentStats(p);
        p.appearanceChanged = true;
    }

    /**
     * {@code DeathLog} (DeathLog.java:16-64): the {@code generic_logs} row of a death or a lost duel, made before the
     * drops (Inventory.java:491, Duel.java:170) and queued after them (Inventory.java:537-538, Duel.java:195-196). The
     * killer is its {@code toString} as the log is made (Player.java:2991-2993, Npc.java:913-915), "null" for none, so
     * the "World" of :53-56 is never written; the tile is the death's (Point.java:398-400); each item removed is listed
     * with its amount in US digit groups (DataConversions.java:668-671), and the list keeps its last comma, since :48
     * drops the shortened copy.
     */
    static final class DeathLog {
        private final String head;
        private final StringBuilder dropped = new StringBuilder();

        DeathLog(Player killed, Mob killer, boolean duel) {
            String by = switch (killer) {
                case null -> "null";
                case Player k -> "[Player:" + k.index + ":" + k.username + " @ (" + k.x + ", " + k.y + ")]";
                case Npc n -> "[NPC:" + n.index + ":" + n.def.name() + " @ (" + n.x + ", " + n.y + ")]";
                default -> throw new IllegalStateException("a mob that is neither a player nor an NPC");
            };
            this.head = killed.username + " was killed (duel:" + duel + ") by " + by + " on (" + killed.x + ", " + killed.y + ") and dropped ";
        }

        void dropped(int id, String name, int amount) {
            dropped.append("([id:").append(id).append("] ").append(name).append(" x ")
                    .append(java.text.NumberFormat.getNumberInstance(java.util.Locale.US).format(amount)).append("),");
        }

        String message() {
            return head + (dropped.length() > 0 ? dropped : "Nothing");
        }
    }

    /**
     * The death list (Inventory.java:426-470): the worn items, then the inventory, keyed by default price high
     * to low, a stack or a note at -1, each key's items by id then amount, worn before carried at a tie.
     */
    static List<Item> deathList(Item[] worn, List<Item> inventory, java.util.function.IntFunction<ItemDef> defs) {
        TreeMap<Integer, List<Item>> byValue = new TreeMap<>(Collections.reverseOrder());
        for (Item item : worn) {
            if (item != null) {
                byValue.computeIfAbsent(value(item, defs), k -> new ArrayList<>()).add(item);
            }
        }
        for (Item item : inventory) {
            byValue.computeIfAbsent(value(item, defs), k -> new ArrayList<>()).add(item);
        }
        List<Item> all = new ArrayList<>();
        for (List<Item> list : byValue.values()) {
            list.sort((a, b) -> a.id != b.id ? a.id - b.id : a.amount - b.amount);
            all.addAll(list);
        }
        return all;
    }

    /**
     * How many of the death list's first items are kept (Inventory.java:472-489): up to three, a fourth with
     * Protect Items; each stops at an item whose definition stacks, which is lost, but not at a note of an
     * item that does not stack.
     */
    static int keptCount(List<Item> all, boolean keepThree, boolean protect, java.util.function.IntFunction<ItemDef> defs) {
        int next = 0;
        if (keepThree) {
            for (int kept = 1; kept <= 3 && next < all.size(); kept++) {
                if (defs.apply(all.get(next++).id).isStackable()) {
                    next--;
                    break;
                }
            }
        }
        if (protect && next < all.size()) {
            if (defs.apply(all.get(next++).id).isStackable()) {
                next--;
            }
        }
        return next;
    }

    /** The death list's key: -1 for a stack or a note, which are always lost; else the default price. */
    private static int value(Item item, java.util.function.IntFunction<ItemDef> defs) {
        ItemDef def = defs.apply(item.id);
        return def.isStackable() || item.noted ? -1 : def.defaultPrice();
    }

    /** {@code CarriedItems.hasCatalogID(id)}: an unnoted one in the inventory, or one worn (CarriedItems.java:46-64). */
    private boolean carries(Player p, int id) {
        for (Item i : p.inventory) {
            if (i.id == id && !i.noted) {
                return true;
            }
        }
        return Items.equipmentSlotOf(p, id) != -1;
    }
}
