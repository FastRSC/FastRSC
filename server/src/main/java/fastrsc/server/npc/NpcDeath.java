package fastrsc.server.npc;

import fastrsc.server.CheckResult;
import fastrsc.server.action.Triggers;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Experience;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.rng.Stream;
import fastrsc.world.defs.ItemDef;
import fastrsc.world.drops.DropTable;
import fastrsc.world.drops.NpcDrops;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.UUID;

/**
 * An NPC's death: {@code Npc.killedBy} (Npc.java:299-384), the kill trigger, the experience split over
 * its damagers ({@code handleXpDistribution}, :665-786), the drop pass ({@code dropItems}, :389-470, and
 * {@code DropTable.rollItem}, content/DropTable.java:139-210) on ({@code npc-drop}, the NPC), and
 * {@code Npc.remove}.
 */
public final class NpcDeath {

    private static final int KING_BLACK_DRAGON = 477;
    /** {@code Npc.removeHandledInPlugin} (Npc.java:48-59): the plugin removes these, the tutorial rat aside. */
    private static final int[] REMOVE_HANDLED_IN_PLUGIN = {473, 35, 96, 315, 276, 364, 401, 822, 827, 828};
    private static final int RAT_TUTORIAL = 473;

    private static final int COINS = 10;
    private static final int BONES = 20;
    private static final int RAW_CHICKEN = 133;
    private static final int ASHES = 181;
    private static final int BIG_BONES = 413;
    private static final int BAT_BONES = 604;
    private static final int DRAGON_BONES = 814;
    private static final int LIFE_RUNE = 37;
    private static final int UNHOLY_SYMBOL_MOULD = 1026;
    private static final int RING_OF_SPLENDOR = 1315;
    private static final int RING_OF_WEALTH = 1318;
    private static final int RING_OF_AVARICE = 1319;
    private static final int DRAGON_2_HANDED_SWORD = 1346;
    private static final int CROWN_OF_THE_HERBALIST = 1513;
    private static final int CROWN_OF_THE_OCCULT = 1514;
    private static final int OBSERVATORY_QUEST = 42;
    /** {@code Formulae.isGeneralMeat} (Formulae.java:594-597). */
    private static final int[] GENERAL_MEAT = {132, 133, 502, 503, 504};
    /** {@code Formulae.unidentifiedHerbs} (Formulae.java:57-73). */
    private static final int[] UNIDENTIFIED_HERBS = {165, 435, 436, 437, 438, 439, 440, 441, 442, 443, 933, 815, 817, 819, 821, 823};
    /** {@code MessageType.QUEST}. */
    private static final int QUEST = 3;
    /** {@code Skill.RANGED}. */
    private static final int RANGED = 4;
    /** {@code RING_OF_WEALTH_BOOST_NUMERATOR}, {@code _DENOMINATOR} (DropTable.java:32-33). */
    private static final int WEALTH_NUMERATOR = 1;
    private static final int WEALTH_DENOMINATOR = 128;

    /** What a death reads of players and their gear, from the server's other parts. */
    public interface Players {
        /** {@code World.getPlayerByUUID}: the player in the world with that username hash, else null. */
        Player online(long usernameHash);

        boolean equipped(Player p, int id);

        /** {@code new Player(world, usernameHash)}: a loot owner who is not in the world, with nothing carried. */
        Player offline(long usernameHash);

        /**
         * {@code Inventory.add(item)}: onto a stack of the same id and notedness, else a new slot, sent; whether it went
         * into the inventory, not to the ground or nowhere.
         */
        @CheckResult
        boolean give(Player p, int id, int amount, boolean noted);
    }

    private final GameWorld world;
    private final Triggers triggers;
    private final Experience experience;
    private final Players players;
    private final NpcDrops drops;

    public NpcDeath(GameWorld world, Triggers triggers, Experience experience, Players players) {
        this.world = world;
        this.triggers = triggers;
        this.experience = experience;
        this.players = players;
        this.drops = world.image.drops();
    }

    /** {@code Npc.killedBy(mob)} (Npc.java:299-384) for a kill in combat. */
    public void killedBy(Npc n, Mob mob) {
        if (mob == null) {
            // No opponent (poison out of a fight): the NPC is cured and lives on (Npc.java:297-301).
            fastrsc.server.combat.Poison.cure(n);
            n.deathListeners.clear();
            return;
        }
        if (n.killed) {
            return;
        }
        Player owner = mob instanceof Player p ? players.online(p.usernameHash) : null;
        // An NPC killer counts only through a related player, which no core NPC has (Npc.java:309-315).
        fastrsc.server.combat.Poison.cure(n);
        if (owner == null) {
            n.deathListeners.clear();
            world.removeNpc(n);
            return;
        }
        triggers.handle(Triggers.Trigger.KILL_NPC, owner, n);
        for (int id : REMOVE_HANDLED_IN_PLUGIN) {
            if (n.id == id) {
                if (n.id == RAT_TUTORIAL) {
                    world.removeNpc(n);
                }
                return;
            }
        }
        owner.canRangeAgain = world.tick();
        int blocked = owner.trackedBlockedDamage(n);
        if (blocked > 0) {
            owner.send(new Outbound.ServerMessage(0, QUEST, "@dcy@Your defense cape blocked " + blocked + " damage!"));
        }
        owner.lastNpcKilledId = n.id;
        long lootOwner = xpDistribution(n, mob);
        owner = players.online(lootOwner);
        if (owner == null) {
            dropItems(n, players.offline(lootOwner));
            n.deathListeners.clear();
            world.removeNpc(n);
            return;
        }
        sound(owner, "victory");
        owner.npcKills++;
        if (world.config.kills().npcKillLogging()) {
            logNpcKill(n, owner);
        }
        owner.send(new Outbound.NpcKills(owner.npcKills, owner.lastNpcKilledId, owner.kills.getOrDefault(owner.lastNpcKilledId, 0)));
        dropItems(n, owner);
        // The killer as it hit, not the loot owner (Npc.java:371-373).
        for (java.util.function.BiConsumer<Player, Npc> listener : n.deathListeners) {
            listener.accept((Player) mob, n);
        }
        n.deathListeners.clear();
        world.removeNpc(n);
    }

    private void logNpcKill(Npc n, Player owner) {
        if (owner.cache.containsKey("npc_kc_messages") && owner.cacheBool("npc_kc_messages", false) && world.config.kills().npcKillMessages()) {
            // The list is one string, so the test is a substring's (ServerConfiguration.java:149).
            boolean named = !world.config.kills().npcKillMessagesFilter() || world.config.kills().npcKillMessagesNpcs().contains(n.def.name());
            addNpcKill(n, owner, named);
        } else {
            addNpcKill(n, owner, false);
        }
    }

    /** {@code Player.addNpcKill} (Player.java:3660-3665). */
    private static void addNpcKill(Npc n, Player p, boolean sendUpdate) {
        int kills = p.kills.containsKey(n.id) ? p.kills.get(n.id) + 1 : 1;
        p.putKills(n.id, kills);
        if (sendUpdate) {
            message(p, "Your " + n.def.name() + " kill count is: @red@" + kills + "@whi@.");
        }
    }

    // ---- experience (Npc.java:665-786) ----

    /**
     * {@code handleXpDistribution} (Npc.java:665-786): each melee damager in the world its share by combat
     * style, then the ranged damagers theirs; the loot goes to whoever did the most damage across the three maps in
     * melee, ranged, magic order, the first in {@code HashMap} order winning a tie, else to the one who
     * finished it off. Returns the loot owner's username hash.
     */
    private long xpDistribution(Npc n, Mob attacker) {
        int totalCombatXp = combatLevel(n) * 2 + 20;
        long hashWithMostDamage = attacker instanceof Player p ? p.usernameHash : 0;
        int currentHighestDamage = 0;
        if (world.config.retro().wantsKillStealing() && attacker.isPlayer()) {
            throw new UnsupportedOperationException("wants_kill_stealing's experience and loot are not modelled");
        }
        for (UUID id : new ArrayList<>(n.combatDamagers.keySet())) {
            long[] info = damageInfo(n, n.combatDamagers, id);
            int damage = (int) info[0];
            if (damage > currentHighestDamage) {
                hashWithMostDamage = info[1];
                currentHighestDamage = damage;
            }
            Player player = players.online(id.getLeastSignificantBits());
            if (player != null) {
                int totalXp = (int) (((double) totalCombatXp / (double) n.def.hits()) * (double) damage);
                experience.award(player, meleeDistribution(player), totalXp, true);
                player.resetTrackedDamage(n);
            }
        }
        for (UUID id : new ArrayList<>(n.rangeDamagers.keySet())) {
            long[] info = damageInfo(n, n.rangeDamagers, id);
            int damage = (int) info[0];
            if (damage > currentHighestDamage) {
                hashWithMostDamage = info[1];
                currentHighestDamage = damage;
            }
            Player player = players.online(id.getLeastSignificantBits());
            if (player != null) {
                // Four times the melee share, less what each hit already gave where hits give ranged experience.
                int maxTotalXp = (int) (((double) (totalCombatXp * 4) / (double) n.def.hits()) * (double) damage);
                int alreadyGivenXp = world.config.retro().rangedGivesXpHit() ? 16 * damage / 3 : 0;
                int remainderXp = maxTotalXp - alreadyGivenXp;
                if (remainderXp > 0) {
                    experience.award(player, RANGED, remainderXp, true, false);
                    player.send(new Outbound.Stat(RANGED, player.level[RANGED], player.maxLevel[RANGED], player.xp[RANGED]));
                }
            }
        }
        // Magic damage only claims the loot: each spell gave its own experience as it landed.
        for (UUID id : new ArrayList<>(n.mageDamagers.keySet())) {
            long[] info = damageInfo(n, n.mageDamagers, id);
            int damage = (int) info[0];
            if (damage > currentHighestDamage) {
                hashWithMostDamage = info[1];
                currentHighestDamage = damage;
            }
        }
        return hashWithMostDamage;
    }

    /** {@code get*DamageInfoBy}: the damage capped at the definition's hits, and the damager's hash. */
    private static long[] damageInfo(Npc n, HashMap<UUID, long[]> damagers, UUID id) {
        long[] v = damagers.get(id);
        if (v == null) {
            return new long[] {0, 0};
        }
        return new long[] {Math.min(v[0], n.def.hits()), v[1]};
    }

    /** The style's split: controlled one each to attack, defense and strength; the others three to theirs; hits one. */
    private static int[] meleeDistribution(Player p) {
        int[] dist = new int[4];
        switch (p.combatStyle) {
            case 0 -> {
                dist[0] = 1;
                dist[1] = 1;
                dist[2] = 1;
            }
            case 1 -> dist[2] = 3;
            case 2 -> dist[0] = 3;
            case 3 -> dist[1] = 3;
            default -> {}
        }
        dist[3] = 1;
        return dist;
    }

    /**
     * {@code Formulae.getCombatlevel(npc, maxStats, true)} (Formulae.java:400-444): an NPC's maximum stats,
     * hits counting half; an NPC has no magic or prayer, and its ranged counts where the mask says.
     */
    private int combatLevel(Npc n) {
        int accountRanged = world.config.game().combatLevelNonMeleeMask() & 0x1;
        int range = n.def.ranged() * accountRanged;
        double attack = 2 * (n.maxLevel[Npc.ATTACK] + n.maxLevel[Npc.STRENGTH]);
        double defense = 2 * n.maxLevel[Npc.DEFENSE] + n.maxLevel[Npc.HITS];
        double ranged = 2 * range;
        double level;
        if (attack < ranged * 1.5D) {
            level = (2 * defense + 3 * ranged) / 14D;
        } else {
            level = (attack + defense) / 7D;
        }
        return (int) Math.floor(level);
    }

    // ---- drops (Npc.java:389-663) ----

    /** {@code dropItems}, in the {@code npc-drop} scope; the crowns draw on the owner's own streams. */
    private void dropItems(Npc n, Player owner) {
        Stream rng = world.streams.stream("npc-drop", n.index);
        if (world.config.custom().wantCustomSprites() && !world.config.custom().wantOpenpkPoints() && n.id == KING_BLACK_DRAGON) {
            kingBlackDragonDrop(n, owner, rng);
        }
        int bones = bonesDrop(n);
        if (bones != -1) {
            // The occult crown destroys a bone of a tier its "bone_conf" bits pick, for the experience (Npc.java:396-417).
            boolean destroyBones = false;
            if (crown(owner, CROWN_OF_THE_OCCULT, "crown-occult", "occultcrown")) {
                int conf = owner.cache.containsKey("bone_conf") ? owner.cacheInt("bone_conf", 7) : 7;
                destroyBones = bitSet(conf, boneTier(bones) + 1);
            }
            if (!destroyBones) {
                drop(n, bones, 1, false, owner);
            } else {
                giveBonesExperience(owner, bones);
                owner.send(new Outbound.ServerMessage(0, 3, "Your crown shines and the bone gets destroyed"));
                useCrownCharge(owner, CROWN_OF_THE_OCCULT, "occultcrown");
            }
        }
        DropTable table = drops.table(n.id);
        if (table == null) {
            // Npc.java:420-426: with the listeners cleared, an NPC loot event's prize on it is not given (:371-373).
            n.deathListeners.clear();
            world.removeNpc(n);
            return;
        }
        Working drops = Working.of(table);
        for (Item item : invariableItems(drops, owner)) {
            if (!worldAllowsDrop(item.id)) {
                continue;
            }
            drop(n, item.id, item.amount, false, owner);
        }
        boolean ringOfWealth = world.config.custom().wantNewRareDropTables() && players.equipped(owner, RING_OF_WEALTH);
        if (drops.totalWeight > 0) {
            for (Item item : rollItem(drops.drops, drops.totalWeight, drops.dropTableId, ringOfWealth, owner, rng)) {
                if (!worldAllowsDrop(item.id)) {
                    continue;
                }
                if (def(item.id).isStackable()) {
                    dropStackItem(n, item.id, item.amount, owner);
                } else {
                    dropStandardItem(n, item, owner, rng);
                }
            }
        }
    }

    /** {@code calculateCustomKingBlackDragonDrop} (Npc.java:509-541). */
    private void kingBlackDragonDrop(Npc n, Player owner, Stream rng) {
        DropTable kbd = drops.kbdCustom();
        NpcDrops.BadLuck badLuck = drops.badLuck();
        if (kbd == null || badLuck == null) {
            throw new fastrsc.server.Unreachable("custom_sprites without want_custom_quests or want_openpk_points, which leaves the KBD's"
                    + " rare table null (NpcDrops.java:62-66), is refused at a live boot (UnsupportedSettings)");
        }
        boolean ringOfWealth = players.equipped(owner, RING_OF_WEALTH);
        String key = "bl_" + kbd.dropTableId() + "_" + DRAGON_2_HANDED_SWORD;
        if (badLuck.mitigates(kbd.dropTableId(), DRAGON_2_HANDED_SWORD)) {
            owner.cache.put(key, owner.cacheInt(key, 0) + 1);
        }
        if (rollAccess(kbd, n.id, ringOfWealth, rng)) {
            for (Item item : rollItem(kbd.drops(), kbd.totalWeight(), kbd.dropTableId(), ringOfWealth, owner, rng)) {
                world.dropItem(item.id, item.amount, false, owner, n.x, n.y, true, 200);
                dropLog(n, item.id, item.amount, owner);
                if (item.id == DRAGON_2_HANDED_SWORD) {
                    message(owner, "Congratulations! You have received a dragon 2-Handed Sword!");
                    if (badLuck.mitigates(kbd.dropTableId(), item.id)) {
                        owner.cache.remove(key);
                    }
                }
            }
        }
    }

    /** {@code DropTable.rollAccess} (DropTable.java:312-323): a ring of wealth adds 1/128 to the chance. */
    private static boolean rollAccess(DropTable t, int npcId, boolean ringOfWealth, Stream rng) {
        for (DropTable.Accessor a : t.accessors()) {
            if (a.npcId() == npcId) {
                int numerator = ringOfWealth ? WEALTH_NUMERATOR * a.denominator() + WEALTH_DENOMINATOR * a.numerator() : a.numerator();
                int denominator = ringOfWealth ? WEALTH_DENOMINATOR * a.denominator() : a.denominator();
                int hit = random(rng, 1, denominator);
                return hit <= numerator;
            }
        }
        return false;
    }

    /** {@code getBonesDrop} (Npc.java:562-586): -1 for {@code ItemId.NOTHING}. */
    private int bonesDrop(Npc n) {
        if (drops.bigBoned().contains(n.id)) {
            return boneItem(BIG_BONES);
        } else if (drops.batBoned().contains(n.id)) {
            return boneItem(BAT_BONES);
        } else if (drops.dragons().contains(n.id)) {
            return boneItem(DRAGON_BONES);
        } else if (drops.ashes().contains(n.id)) {
            return ASHES;
        } else if (!drops.boneless().contains(n.id)) {
            return boneItem(BONES);
        }
        return -1;
    }

    private int boneItem(int id) {
        return world.config.retro().onlyRegularBones() ? BONES : id;
    }

    /**
     * {@code DropTable.handleRingOfAvarice} (DropTable.java:241-264): worn, a stackable drop goes onto the stack
     * carried, else onto the same item worn in the equipment tab (no update sent), else into a free slot;
     * a full inventory gets the line and the drop falls.
     */
    @CheckResult
    private boolean ringOfAvarice(Player owner, Item item) {
        if (!players.equipped(owner, RING_OF_AVARICE) || !def(item.id).isStackable()) {
            return false;
        }
        for (fastrsc.server.model.player.Item carried : owner.inventory) {
            if (carried.id == item.id) {
                // Onto the stack carried; one only noted wants a slot, and a full inventory drops it, as upstream's add
                // (DropTable.java:247).
                var _ = players.give(owner, item.id, item.amount, item.noted);
                return true;
            }
        }
        if (world.config.custom().wantEquipmentTab()) {
            int slot = fastrsc.server.player.Items.equipmentSlotOf(owner, item.id);
            if (slot != -1) {
                owner.equipment[slot].setAmount(owner.equipment[slot].amount + item.amount);
                world.audit.moved(owner, fastrsc.server.audit.AuditLog.EQUIPMENT, item.id, false, item.amount);
                return true;
            }
        }
        if (Player.INVENTORY_SIZE - owner.inventory.size() > 0) {
            var _ = players.give(owner, item.id, item.amount, item.noted);
            return true;
        }
        owner.send(new Outbound.ServerMessage(0, 0, "Your ring of Avarice tried to activate, but your inventory was full."));
        return false;
    }

    /** {@code worldAllowsDrop} (Npc.java:472-483). */
    private boolean worldAllowsDrop(int id) {
        int restrict = world.config.game().restrictItemId();
        if ((restrict >= 0 && id > restrict) || (world.config.retro().onlyBasicRunes() && def(id).name().endsWith("-Rune") && id >= LIFE_RUNE)) {
            return false;
        }
        return world.config.game().memberWorld() || !def(id).isMembersOnly();
    }

    /** {@code dropStackItem} (Npc.java:592-611). */
    private void dropStackItem(Npc n, int id, int amount, Player owner) {
        if (id == COINS && players.equipped(owner, RING_OF_SPLENDOR)) {
            // Formulae.getSplendorBoost (Formulae.java:708-711): nine times the coins, at most 1,000 more.
            amount += Math.min(amount * 9, 1000);
            owner.send(new Outbound.ServerMessage(0, 0, "Your ring of splendor shines brightly!"));
        }
        dropLog(n, id, amount, owner);
        if (ringOfAvarice(owner, new Item(id, amount, false))) {
            return;
        }
        drop(n, id, amount, false, owner);
    }

    /** {@code dropStandardItem} (Npc.java:613-656): one ground item per unit, or the whole of a noted stack. */
    private void dropStandardItem(Npc n, Item item, Player owner, Stream rng) {
        dropLog(n, item.id, item.amount, owner);
        int amount = item.amount;
        int loop = amount;
        if (item.noted) {
            loop = 1;
        } else {
            amount = 1;
        }
        for (int count = 0; count < loop; count++) {
            if (item.id != -1 && def(item.id).isMembersOnly() && !world.config.game().memberWorld()) {
                continue;
            } else if (item.id != -1) {
                // The herbalist crown destroys a herb of a tier its "herb_conf" bits pick (Npc.java:640-656).
                boolean destroyHerbs = false;
                if (contains(UNIDENTIFIED_HERBS, item.id) && crown(owner, CROWN_OF_THE_HERBALIST, "crown-herbalist", "herbalistcrown")) {
                    int conf = owner.cache.containsKey("herb_conf") ? owner.cacheInt("herb_conf", 7) : 7;
                    destroyHerbs = bitSet(conf, herbTier(item.id) + 1);
                }
                if (!destroyHerbs) {
                    drop(n, item.id, amount, item.noted, owner);
                } else {
                    fastrsc.world.defs.UnidentifiedHerbDef herb = world.image.definitions().itemUnIdentHerb().get(item.id);
                    if (herb != null) {
                        experience.award(owner, world.skills.index("Herblaw"), herb.exp(), true, false);
                    }
                    owner.send(new Outbound.ServerMessage(0, 3, "Your crown shines and the herb gets destroyed"));
                    useCrownCharge(owner, CROWN_OF_THE_HERBALIST, "herbalistcrown");
                }
            }
        }
    }

    private void drop(Npc n, int id, int amount, boolean noted, Player owner) {
        world.dropItem(id, amount, noted, owner, n.x, n.y, true, 200);
    }

    /**
     * {@code addDropLog} (GameDatabase.java:784-791) for each item rolled (Npc.java:523-532, :600-607, :619-626): the
     * {@code droplogs} row by the loot owner's character, written before a ring of avarice or a crown takes the item.
     */
    private void dropLog(Npc n, int id, int amount, Player owner) {
        world.gameLog(fastrsc.server.persist.GameLogRow.Table.DROPLOGS, owner, null, id, owner.databaseId, amount, n.id);
    }

    /**
     * {@code EnchantedCrowns.shouldActivate} for the occult and herbalist crowns (EnchantedCrowns.java:23-48,
     * :176-192): on a custom-sprites world, worn, one U[1,99] roll on the wearer's stream, 4 or under
     * with a charge left.
     */
    private boolean crown(Player owner, int crown, String purpose, String cacheKey) {
        if (!world.config.custom().wantCustomSprites() || !players.equipped(owner, crown)) {
            return false;
        }
        int roll = (int) (world.streams.stream(purpose, owner.usernameHash).nextDouble() * 99) + 1;
        if (roll <= 4) {
            return owner.cache.containsKey(cacheKey) && 5 - owner.cacheInt(cacheKey, 0) > 0;
        }
        return false;
    }

    /** {@code MathUtil.isKthBitSet} (MathUtil.java:13-16). */
    static boolean bitSet(int number, int k) {
        return ((number >> (k - 1)) & 1) > 0;
    }

    /** {@code getBoneTier} (Npc.java:477-488). */
    static int boneTier(int id) {
        return switch (id) {
            case BIG_BONES -> 1;
            case DRAGON_BONES -> 2;
            default -> 0;
        };
    }

    /** {@code getHerbTier} (Npc.java:490-507): ranarr, irit and avantoe, then kwuarm, cadantine and dwarf weed. */
    static int herbTier(int id) {
        return switch (id) {
            case 438, 439, 440 -> 1;
            case 441, 442, 443 -> 2;
            default -> 0;
        };
    }

    /**
     * {@code EnchantedCrowns.giveBonesExperience} (EnchantedCrowns.java:199-236): a bone's prayer experience, in
     * both prayers where good and evil are split, divided by three with old prayer experience, else by two.
     */
    private void giveBonesExperience(Player p, int bone) {
        int xp = crownBoneXp(bone, world.config.retro().oldPrayXp());
        if (xp == 0) {
            p.send(new Outbound.ServerMessage(0, 0, "Nothing interesting happens"));
            return;
        }
        String[] skills = world.config.retro().dividedGoodEvil() ? new String[] {"PrayGood", "PrayEvil"} : new String[] {"Prayer"};
        for (String skill : skills) {
            experience.award(p, world.skills.index(skill), xp, true, false);
        }
    }

    /** The experience each prayer skill gets for a destroyed bone, 0 for a bone the crown has no rate for. */
    static int crownBoneXp(int bone, boolean oldPrayXp) {
        int xp = switch (bone) {
            case BONES -> 2 * 15;
            case BAT_BONES -> 2 * 18;
            case BIG_BONES -> 2 * 50;
            case DRAGON_BONES -> 2 * 240;
            default -> 0;
        };
        return xp / (oldPrayXp ? 3 : 2);
    }

    /**
     * {@code EnchantedCrowns.useCharge} for the herbalist and occult crowns (EnchantedCrowns.java:44-142): worn
     * with a count, the count up, its fifth use clearing it; a crown with no count is left as it is.
     */
    private void useCrownCharge(Player p, int crown, String key) {
        if (!world.config.custom().wantCustomSprites() || !players.equipped(p, crown) || !p.cache.containsKey(key)) {
            return;
        }
        int uses = p.cacheInt(key, 0);
        if (uses + 1 == 5) {
            p.cache.remove(key);
            p.send(new Outbound.ServerMessage(0, 0, "Your crown has used its last charge"));
            p.send(new Outbound.ServerMessage(0, 0, "You need to recharge it to continue having its effects"));
        } else {
            p.cache.put(key, uses + 1);
        }
    }

    // ---- DropTable (content/DropTable.java) ----

    /** A drop in a roll's result: {@code new Item(id, amount, noted)}. */
    private record Item(int id, int amount, boolean noted) {}

    /**
     * {@code DropTable.clone(description)} (DropTable.java:74-88): the entries copied, the total summed
     * anew as they are added, the accessors and the drop-table id left behind.
     */
    private static final class Working {
        final List<DropTable.Drop> drops = new ArrayList<>();
        int totalWeight;
        final String dropTableId = "";

        static Working of(DropTable t) {
            Working w = new Working();
            for (DropTable.Drop d : t.drops()) {
                if (d.kind() == DropTable.Kind.NOTHING && d.weight() < 0) {
                    throw new fastrsc.server.Unreachable("no drop table of a world upstream boots has a negative empty weight: upstream exits on one (DropTable.java:105)");
                }
                w.drops.add(d);
                w.totalWeight += d.weight();
            }
            return w;
        }
    }

    /**
     * {@code invariableItems} (DropTable.java:212-239): every weight-0 item, raw chicken for any meat
     * before config 50, each taken out of the table as it drops.
     */
    private List<Item> invariableItems(Working t, Player owner) {
        List<Item> items = new ArrayList<>();
        for (var it = t.drops.iterator(); it.hasNext(); ) {
            DropTable.Drop d = it.next();
            if (d.weight() == 0 && d.id() != -1) {
                Item item;
                if (world.config.game().basedConfigData() < 50 && contains(GENERAL_MEAT, d.id())) {
                    item = new Item(RAW_CHICKEN, d.amount(), d.noted());
                } else {
                    item = new Item(d.id(), d.amount(), d.noted());
                }
                it.remove();
                if (ringOfAvarice(owner, item)) {
                    continue;
                }
                items.add(item);
            }
        }
        return items;
    }

    /**
     * {@code rollItem} (DropTable.java:139-210). One draw, then the first entry whose running sum passes
     * it. An item skipped there (weight 0, a members item on a free world, the unholy mould for a player
     * who wants symbols) passes the hit to the next entry; bad-luck mitigation raises one entry's
     * threshold without moving the sum. Nothing rolls again under a ring of wealth; a table rolls a
     * clone of itself, or each of its own tables when it holds nothing else.
     */
    private List<Item> rollItem(List<DropTable.Drop> drops, int totalWeight, String dropTableId, boolean ringOfWealth, Player owner,
            Stream rng) {
        int hit = random(rng, 0, totalWeight - 1);
        int sum = 0;
        List<Item> items = new ArrayList<>();
        for (DropTable.Drop drop : drops) {
            sum += drop.weight();
            int threshold = sum;
            if (world.config.custom().wantCustomQuests()) {
                NpcDrops.BadLuck badLuck = this.drops.badLuck();
                if (drop.kind() == DropTable.Kind.ITEM && badLuck.mitigates(dropTableId, drop.id())) {
                    int kills = owner.cacheInt("bl_" + dropTableId + "_" + drop.id(), 0);
                    threshold += badLuck.modifier(dropTableId, drop.id(), kills);
                }
            }
            if (threshold > hit) {
                if (drop.kind() == DropTable.Kind.NOTHING) {
                    if (ringOfWealth) {
                        items.addAll(rollItem(drops, totalWeight, dropTableId, false, owner, rng));
                    }
                    break;
                } else if (drop.kind() == DropTable.Kind.ITEM) {
                    if (drop.weight() == 0) {
                        continue;
                    }
                    if (def(drop.id()).isMembersOnly() && !world.config.game().memberWorld()) {
                        continue;
                    }
                    if (drop.id() == UNHOLY_SYMBOL_MOULD && wantUnholySymbols(owner)) {
                        continue;
                    }
                    if (world.config.kills().valuableDropMessages()) {
                        valuableDrop(drop.id(), drop.amount(), drop.weight(), totalWeight, owner);
                    }
                    items.add(new Item(drop.id(), drop.amount(), drop.noted()));
                    break;
                } else {
                    Working newTable = Working.of(drop.table());
                    List<Item> invariable = invariableItems(newTable, owner);
                    items.addAll(invariable);
                    // A table holding only tables: a special case, perhaps only the chaos druids' (:183-187).
                    boolean onlyTables = invariable.isEmpty() && newTable.totalWeight == 0;
                    if (newTable.totalWeight > 0) {
                        List<Item> add = rollItem(newTable.drops, newTable.totalWeight, newTable.dropTableId, false, owner, rng);
                        if (!add.isEmpty() && ringOfWealth && drop.table().rare()) {
                            owner.send(new Outbound.ServerMessage(0, QUEST, "@ora@Your ring of wealth shines brightly!"));
                            sound(owner, "foundgem");
                        }
                        items.addAll(add);
                    } else if (onlyTables) {
                        for (DropTable.Drop sub : newTable.drops) {
                            if (sub.kind() == DropTable.Kind.TABLE) {
                                DropTable t = sub.table();
                                items.addAll(rollItem(t.drops(), t.totalWeight(), t.dropTableId(), ringOfWealth, owner, rng));
                            }
                        }
                    }
                    break;
                }
            }
        }
        return items;
    }

    /**
     * {@code Player.wantUnholySymbols} (Player.java:3923-3934): a quest stage defaults to 0, so anyone who
     * has not finished the Observatory quest wants them.
     */
    private boolean wantUnholySymbols(Player p) {
        if (p.quests.getOrDefault(OBSERVATORY_QUEST, 0) > -1) {
            return true;
        }
        return world.config.custom().wantCustomQuests() && p.cache.containsKey("want_unholy_symbol_drops")
                && p.cacheBool("want_unholy_symbol_drops", false);
    }

    /** {@code checkValuableDrop} (DropTable.java:266-292), the owner told and the live feed's row written. */
    private void valuableDrop(int id, int amount, int weight, int weightTotal, Player owner) {
        double ratio = (double) weight / (double) weightTotal;
        ItemDef d = def(id);
        if (id != -1 && amount > 0 && (ratio > world.config.kills().valuableDropRatio()
                || (world.config.kills().valuableDropExtras() && world.config.kills().valuableDrops().contains(d.name())))) {
            if (amount > 1) {
                message(owner, "@red@Valuable drop: " + amount + " x " + d.name() + " (" + (d.defaultPrice() * amount) + " coins)");
                world.gameLog(fastrsc.server.persist.GameLogRow.Table.LIVE_FEEDS, owner, null, owner.username, "has obtained " + amount + " x " + d.name() + "!");
            } else {
                message(owner, "@red@Valuable drop: " + d.name() + " (" + d.defaultPrice() + " coins)");
                world.gameLog(fastrsc.server.persist.GameLogRow.Table.LIVE_FEEDS, owner, null, owner.username, "has obtained a " + d.name() + "!");
            }
        }
    }

    // ---- helpers ----

    private ItemDef def(int id) {
        return world.image.definitions().item(id);
    }

    /** {@code ActionSender.sendSound}: members worlds only (ActionSender.java:1343-1352). */
    private void sound(Player p, String name) {
        if (world.config.game().memberWorld()) {
            p.send(new Outbound.PlaySound(name));
        }
    }

    private static void message(Player p, String text) {
        p.send(new Outbound.ServerMessage(0, 0, text));
    }

    /** {@code DataConversions.random(low, high)}: {@code low + nextInt(high - low + 1)}. */
    private static int random(Stream s, int low, int high) {
        return low + s.nextInt(high - low + 1);
    }

    private static boolean contains(int[] a, int v) {
        for (int x : a) {
            if (x == v) {
                return true;
            }
        }
        return false;
    }
}
