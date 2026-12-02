package fastrsc.server.player;

import fastrsc.server.action.Actions;
import fastrsc.server.action.Triggers;
import fastrsc.server.action.Triggers.Trigger;
import fastrsc.server.action.WalkToAction;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Inbound;
import fastrsc.world.defs.BoundaryDef;
import fastrsc.world.defs.SceneryDef;
import java.util.function.IntFunction;

/**
 * The walk-to handlers: a packet that names an NPC or an object sets a follow where upstream sets one
 * and a walk-to action, and the action hands its trigger to the plugin seam on arrival. Upstream's
 * {@code NpcTalkTo}, {@code NpcCommand}, {@code GameObjectAction}, {@code GameObjectWallAction},
 * {@code ItemUseOnPlayer}, {@code ItemUseOnNpc} and {@code ItemUseOnObject}; and {@code PlayerFollowRequest}.
 */
final class Interactions {

    /** {@code ItemId.TINDERBOX}. */
    private static final int TINDERBOX = 166;

    private final GameWorld world;
    private final Actions actions;
    private final IntFunction<Player> byIndex;
    private final Ranged ranged;
    private final Magic magic;
    final Spells spells;
    private Triggers triggers;

    Interactions(GameWorld world, Actions actions, IntFunction<Player> byIndex, Items items, fastrsc.server.combat.Combat combat) {
        this.world = world;
        this.actions = actions;
        this.byIndex = byIndex;
        this.triggers = Triggers.none(world);
        this.ranged = new Ranged(world, actions, items, combat, this::triggers, this::checkAttack);
        this.magic = new Magic(world, actions, items, combat, this::triggers, this::checkAttack, byIndex);
        this.spells = new Spells(magic);
    }

    void triggers(Triggers t) {
        this.triggers = t;
    }

    Triggers triggers() {
        return triggers;
    }

    /** NPC_TALK_TO, NPC_COMMAND, NPC_COMMAND2, NPC_ATTACK, PLAYER_ATTACK and PLAYER_FOLLOW. */
    void handle(Player p, Inbound.TargetMob t) {
        int index = t.serverIndex();
        switch (t.op()) {
            case NPC_TALK_TO -> talkTo(p, index);
            case NPC_COMMAND, NPC_COMMAND2 -> npcCommand(p, t.op() == Inbound.Op.NPC_COMMAND, index);
            case NPC_ATTACK, PLAYER_ATTACK -> attack(p, t.op() == Inbound.Op.PLAYER_ATTACK, index);
            case PLAYER_FOLLOW -> follow(p, index);
            default -> throw new IllegalArgumentException("not a mob packet: " + t.op());
        }
    }

    /** OBJECT_COMMAND, OBJECT_COMMAND2, INTERACT_WITH_BOUNDARY and INTERACT_WITH_BOUNDARY2. */
    void handle(Player p, Inbound.TargetObject t) {
        int x = t.coordObject().x();
        int y = t.coordObject().y();
        switch (t.op()) {
            case OBJECT_COMMAND, OBJECT_COMMAND2 -> objectCommand(p, t.op() == Inbound.Op.OBJECT_COMMAND, x, y);
            case INTERACT_WITH_BOUNDARY, INTERACT_WITH_BOUNDARY2 ->
                boundaryCommand(p, t.op() == Inbound.Op.INTERACT_WITH_BOUNDARY, x, y, t.direction());
            default -> throw new IllegalArgumentException("not an object packet: " + t.op());
        }
    }

    void handle(Player p, Inbound.Spell s) {
        magic.handle(p, s);
    }

    /** NPC_USE_ITEM and PLAYER_USE_ITEM. */
    void handle(Player p, Inbound.ItemOnMob u) {
        if (u.op() == Inbound.Op.PLAYER_USE_ITEM) {
            useOnPlayer(p, u.serverIndex(), u.slotIndex());
        } else {
            useOnNpc(p, u.serverIndex(), u.slotIndex());
        }
    }

    /** USE_ITEM_ON_SCENERY and USE_WITH_BOUNDARY. */
    void handle(Player p, Inbound.ItemOnObject u) {
        int x = u.coordObject().x();
        int y = u.coordObject().y();
        if (u.op() == Inbound.Op.USE_ITEM_ON_SCENERY) {
            useOnScenery(p, x, y, u.slotID());
        } else {
            useOnBoundary(p, x, y, u.direction(), u.slotID(), u.itemID());
        }
    }

    void handle(Player p, Inbound.ItemOnGroundItem u) {
        useOnGroundItem(p, u.groundItemCoord().x(), u.groundItemCoord().y(), u.slotIndex(), u.groundItemId());
    }

    /** {@code World.getNpc(index)}: any NPC at that index, seen or not. */
    private Npc npc(int index) {
        return index >= 0 && index < GameWorld.NPC_CAPACITY ? world.npcs[index] : null;
    }

    /** {@code NpcTalkTo.process} (handlers/NpcTalkTo.java:16-78). */
    private void talkTo(Player p, int index) {
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            actions.resetPath(p);
            return;
        }
        // In a duel past the confirm screen nothing else is done (NpcTalkTo.java:24-26).
        if (p.duel.dueling()) {
            return;
        }
        if (p.busy) {
            actions.resetPath(p);
            return;
        }
        actions.resetAll(p);
        Npc npc = npc(index);
        if (npc == null) {
            return;
        }
        actions.following.set(p, npc, 1, false, true);
        p.walkToAction = new WalkToAction.ToMob(actions.movement, p, npc, 1) {
            @Override
            protected void run() {
                if (player.busy || player.ranging()) {
                    return;
                }
                actions.resetAll(player, true, false);
                Player other = npc.interactingPlayer;
                if (npc.busy || world.gameTime() - npc.combatTimer < world.gameTick * 5L) {
                    if (npc.busy && npc.npcInteraction == Npc.Interaction.NPC_TALK_TO && other != null && other.menuHandler != null
                            && npc.multiTimeout != -1 && world.gameTime() - npc.multiTimeout >= world.scaledGameMs(20000L)) {
                        // A menu another player has held open for twenty seconds is taken from it (reference NpcTalkTo.java:49-58).
                        other.multiEndedEarly = true;
                        actions.resetMenuHandler(other);
                        npc.interactingPlayer = null;
                    } else {
                        // The talking player's own dialogue ends when it sees this flag, whether or not this player comes back.
                        npc.playerWantsNpc = true;
                        Items.message(player, npc.def.name() + " is busy at the moment");
                        return;
                    }
                }
                Actions.setInteractions(npc, player, Npc.Interaction.NPC_TALK_TO);
                npc.multiTimeout = -1;
                npc.playerWantsNpc = false;
                triggers.handle(Trigger.TALK_NPC, player, npc);
                if (!world.config.game().memberWorld() && npc.def.members()) {
                    Items.message(player, "you must be on a members' world to do that");
                }
            }
        };
    }

    /** {@code ItemId.GNOME_BALL}: passed from up to ten tiles away. */
    private static final int GNOME_BALL = 981;

    /**
     * {@code ItemUseOnPlayer.process} (handlers/ItemUseOnPlayer.java:14-65): the item at the
     * slot, not a note, at a player past its reattack immunity; a follow and a walk to it, then, with the
     * item still carried and the player reachable, {@code UsePlayer} with the target and the item.
     */
    private void useOnPlayer(Player p, int serverIndex, int slot) {
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            return;
        }
        // In a duel past the confirm screen nothing else is done (ItemUseOnPlayer.java:20-22).
        if (p.duel.dueling()) {
            return;
        }
        if (p.busy) {
            actions.resetPath(p);
            return;
        }
        actions.resetAll(p);
        // World.getPlayer: an index past the list of 2000 throws (World.java:263-265, EntityList.java:75-80).
        Player target = byIndex.apply(serverIndex);
        fastrsc.server.model.player.Item item = slot >= 0 && slot < p.inventory.size() ? p.inventory.get(slot) : null;
        if (target == null || item == null || item.noted) {
            Items.message(p, "Nothing interesting happens");
            return;
        }
        if (!target.canBeReattacked(world)) {
            actions.resetPath(p);
            return;
        }
        int radius = item.id == GNOME_BALL ? 10 : 1;
        // Mob.setFollowing(mob): radius 1, interruptible (Mob.java:1111-1113, :428-430).
        actions.following.set(p, target, 1, true, false);
        p.walkToAction = new WalkToAction.ToMob(actions.movement, p, target, radius) {
            @Override
            protected void run() {
                actions.resetPath(player);
                actions.following.reset(player);
                if (!inventoryContains(player, item.id) || !actions.movement.reach.canReach(player, target) || player.busy || player.ranging()) {
                    return;
                }
                actions.resetAll(player);
                player.face(target.x, target.y);
                if (world.image.definitions().item(item.id).isMembersOnly() && !world.config.game().memberWorld()) {
                    Items.message(player, "This feature is only available for members only");
                    return;
                }
                triggers.handle(Trigger.USE_PLAYER, player, target, item);
            }
        };
    }

    /** {@code ItemId.RESETCRYSTAL}: used on a busy NPC or with none carried all the same. */
    private static final int RESET_CRYSTAL = 978;
    /** The bankers and the certers, who alone take a note (ItemUseOnNpc.java:59-64). */
    private static final int[] TAKES_NOTES = {95, 224, 268, 540, 617, 225, 226, 227, 466, 467, 299, 341, 369, 370, 267, 348, 778, 823, 824};

    /**
     * {@code ItemUseOnNpc.process} (handlers/ItemUseOnNpc.java:20-85): the NPC and the
     * inventory slot's item (a worn one asked to come off first), a follow and a walk to it, then with the
     * item still carried and neither side busy the interaction, a note refused but to the bankers and the
     * certers, and {@code UseNpc} with the NPC and the item.
     */
    private void useOnNpc(Player p, int index, int slot) {
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            return;
        }
        // In a duel past the confirm screen nothing else is done (ItemUseOnNpc.java:26-28).
        if (p.duel.dueling()) {
            return;
        }
        if (p.busy) {
            actions.resetPath(p);
            return;
        }
        actions.resetAll(p);
        Npc npc = npc(index);
        if (world.config.custom().wantEquipmentTab() && slot > INVENTORY_SIZE) {
            Items.message(p, "Please unequip your item and try again.");
            return;
        }
        fastrsc.server.model.player.Item item = slot >= 0 && slot < p.inventory.size() ? p.inventory.get(slot) : null;
        if (npc == null || item == null) {
            return;
        }
        actions.following.set(p, npc, 1, false, true);
        p.walkToAction = new WalkToAction.ToMob(actions.movement, p, npc, 1) {
            @Override
            protected void run() {
                if ((!inventoryContains(player, item.id) || player.busy || player.ranging() || npc.busy) && item.id != RESET_CRYSTAL) {
                    return;
                }
                actions.resetAll(player, true, false);
                Actions.setInteractions(npc, player, Npc.Interaction.NPC_USE_ITEM);
                boolean takesNotes = false;
                for (int id : TAKES_NOTES) {
                    takesNotes |= npc.id == id;
                }
                if (item.noted && !takesNotes) {
                    Items.message(player, "Nothing interesting happens");
                    return;
                }
                if (membersOnly(player, item)) {
                    return;
                }
                triggers.handle(Trigger.USE_NPC, player, npc, item);
            }
        };
    }

    /** {@code NpcCommand.process} (handlers/NpcCommand.java:16-56). */
    private void npcCommand(Player p, boolean first, int index) {
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            return;
        }
        if (p.busy) {
            return;
        }
        p.click = first ? 0 : 1;
        Npc npc = npc(index);
        if (npc == null) {
            return;
        }
        String command = (first ? npc.def.command1() : npc.def.command2()).toLowerCase();
        boolean pickpocket = command.equalsIgnoreCase("pickpocket");
        boolean gnomeball = command.equalsIgnoreCase("tackle") || command.equalsIgnoreCase("pass to");
        int followRadius = pickpocket && p.withinRange(npc, 1)
                && actions.movement.reach.adjacentDistance(p.x, p.y, npc.x, npc.y, true) ? 0 : 1;
        if (!pickpocket || !p.at(npc.x, npc.y)) {
            actions.following.set(p, npc, followRadius, true, true);
        }
        p.walkToAction = new WalkToAction.ToMob(actions.movement, p, npc, 1) {
            @Override
            protected void run() {
                if (player.busy || player.ranging()) {
                    return;
                }
                actions.resetAll(player, true, false);
                Actions.setInteractions(npc, player, gnomeball ? Npc.Interaction.NPC_GNOMEBALL_OP : Npc.Interaction.NPC_OP);
                triggers.handle(Trigger.OP_NPC, player, npc, command);
            }
        };
    }

    /** {@code AttackHandler.process} (handlers/AttackHandler.java:23-222); its ranged branch is {@link Ranged}. */
    private void attack(Player p, boolean playerAttack, int index) {
        if (p.inCombat()) {
            Items.message(p, "You are already busy fighting!");
            actions.resetPath(p);
            return;
        }
        // In a duel past the confirm screen nothing else is done (AttackHandler.java:33-35).
        if (p.duel.dueling()) {
            return;
        }
        if (p.busy) {
            actions.resetPath(p);
            return;
        }
        actions.resetAll(p);
        // World.getPlayer throws for an index past the list; World.getNpc catches that (World.java:204-210, :263-265).
        fastrsc.server.model.Mob target = playerAttack ? byIndex.apply(index) : npc(index);
        if (target == null || target == p) {
            actions.resetPath(p);
            return;
        }
        if (target instanceof Player victim) {
            attackPlayer(p, victim);
            return;
        }
        Npc n = (Npc) target;
        long curTick = world.tick();
        long runTick = n.ranAwayTimer;
        if (n.respawning) {
            return;
        }
        if (n.x == 0 && n.y == 0) {
            return;
        }
        if (n.id == OGRE_TRAINING_CAMP) {
            boolean melee = !ranged.armed(p);
            boolean inPen = p.x >= 663 && p.x <= 668 && p.y >= 531 && p.y <= 535;
            if (melee || inPen) {
                Items.message(p, "these ogres are for range combat training only");
                return;
            }
        } else if ((n.id == BATTLE_MAGE_GUTHIX || n.id == BATTLE_MAGE_ZAMORAK || n.id == BATTLE_MAGE_SARADOMIN)
                && (!p.cache.containsKey("mage_arena") || CacheRead.getInt(p, "mage_arena") < 2)) {
            Items.message(p, "you are not yet ready to fight the battle mages");
            return;
        } else if (curTick <= runTick || (curTick <= runTick + 1 && !n.finishedPath())) {
            // A retreating NPC still moving is out of reach a tick longer (AttackHandler.java:84-88).
            actions.resetPath(p);
            return;
        }
        if (ranged.armed(p)) {
            ranged.attack(p, n);
            return;
        }
        actions.following.set(p, n, 0, false, true);
        int radius = world.config.game().pvmCatchingDistance();
        p.walkToAction = new WalkToAction.ToMob(actions.movement, p, n, radius, true, WalkToAction.Type.ATTACK) {
            @Override
            protected void run() {
                actions.following.reset(player);
                if (mob.inCombat()) {
                    Items.message(player, "I can't get close enough");
                    return;
                }
                if (player.busy || mob.busy || !n.def.attackable()) {
                    return;
                }
                Actions.setInteractions(n, player, Npc.Interaction.NPC_ATTACK);
                triggers.handle(Trigger.ATTACK_NPC, player, n);
            }
        };
    }

    /** {@code PlayerFollowRequest.process} (PlayerFollowRequest.java:10-34): a follow at radius 1 that a walk interrupts. */
    private void follow(Player p, int index) {
        // World.getPlayer: an index past the list throws (PlayerFollowRequest.java:12, World.java:263-265).
        Player target = byIndex.apply(index);
        if (target == null) {
            world.log("player " + p.username + " suspicious for tried following null player");
            return;
        }
        if (p.inCombat() || p.duel.dueling()) {
            return;
        }
        if (p.busy) {
            actions.resetPath(p);
            return;
        }
        // The reattack immunity after a retreat keeps a player from being followed too (Player.java:4552-4554).
        if (!target.canBeReattacked(world)) {
            return;
        }
        actions.resetAll(p);
        actions.following.set(p, target, 1, true, false);
        Items.message(p, "Following " + target.username);
    }

    /** {@code AttackHandler.process} for a player target (AttackHandler.java:55-63, :92-221). */
    private void attackPlayer(Player p, Player victim) {
        // Immune players cannot be attacked until their immunity wears off.
        if (!victim.canBeReattacked(world)) {
            if (fastrsc.server.npc.NpcAi.inWilderness(victim.x, victim.y) || world.config.retro().usesPkMode()) {
                actions.resetPath(p);
            }
            return;
        }
        if (ranged.armed(p)) {
            ranged.attack(p, victim);
            return;
        }
        if (!actions.movement.finishedPath(p) && !actions.movement.finishedPath(victim)) {
            int offset = 0;
            if (world.pidlessCatching.getAsBoolean() && !processedBefore(p, victim)) {
                // The other player has already moved this tick, so the gap is one more than either client shows.
                offset += 1;
            }
            // Point.getDistancePythagoras truncates to an int (Point.java:408-410), so sqrt(5) is 2.
            int d = (int) Math.sqrt(Math.pow(p.x - victim.x, 2) + Math.pow(p.y - victim.y, 2));
            // Authentically an attack while both are moving and more than a couple of tiles apart only resets the path.
            if (d > world.config.game().maxPvpMeleeAttackDistance() + offset) {
                actions.resetPath(p);
                return;
            }
        }
        actions.following.set(p, victim, 0, false, true);
        int radius = world.config.game().pvpCatchingDistance();
        p.walkToAction = new WalkToAction.ToMob(actions.movement, p, victim, radius, true, WalkToAction.Type.ATTACK) {
            @Override
            protected void run() {
                actions.following.reset(player);
                if (mob.inCombat()) {
                    Items.message(player, "I can't get close enough");
                    return;
                }
                if (player.busy || mob.busy || !checkAttack(player, victim, false)) {
                    return;
                }
                triggers.handle(Trigger.ATTACK_PLAYER, player, victim);
            }
        };
    }

    /** {@code Player.checkAttack} (Player.java:872-948): an NPC its definition's attackable flag. */
    boolean checkAttack(Player p, fastrsc.server.model.Mob mob, boolean missile) {
        if (mob instanceof Player victim) {
            return checkAttack(p, victim, missile);
        }
        return ((Npc) mob).def.attackable();
    }

    /**
     * {@code Player.checkAttack} on a player (Player.java:872-948), without PK mode: never one of the same party;
     * a duel's opponent, both fighting in it, may be attacked; else the reattack immunity for melee, then both in
     * the wilderness and within its level of each other.
     */
    private boolean checkAttack(Player p, Player victim, boolean missile) {
        if (p.party != null && victim.party != null && p.party == victim.party) {
            Items.message(p, "You can't attack your party members");
            return false;
        }
        if (p.inCombat() && p.duel.active && victim.inCombat() && victim.duel.active && victim == p.opponent) {
            return true;
        }
        if (!missile && !victim.canBeReattacked(world)) {
            return false;
        }
        if (world.config.retro().usesPkMode()) {
            throw new UnsupportedOperationException("PK mode's attack tests are not modelled");
        }
        int myWildLvl = wildernessLevel(p.x, p.y);
        int victimWildLvl = wildernessLevel(victim.x, victim.y);
        if (myWildLvl < 1 || victimWildLvl < 1) {
            Items.message(p, "You can't attack other players here. Move to the wilderness");
            return false;
        }
        int combDiff = Math.abs(fastrsc.server.view.ViewUpdater.combatLevel(world, p) - fastrsc.server.view.ViewUpdater.combatLevel(world, victim));
        if (combDiff > myWildLvl) {
            Items.message(p, "You can only attack players within " + myWildLvl + " levels of your own here");
            Items.message(p, "Move further into the wilderness for less restrictions");
            return false;
        }
        if (combDiff > victimWildLvl) {
            Items.message(p, "You can only attack players within " + victimWildLvl + " levels of your own here");
            Items.message(p, "Move further into the wilderness for less restrictions");
            return false;
        }
        if (fastrsc.server.view.ViewUpdater.invulnerableTo(victim, p) || fastrsc.server.view.ViewUpdater.invisibleTo(victim, p)) {
            Items.message(p, "You are not allowed to attack that person");
            return false;
        }
        return true;
    }

    /** {@code Point.wildernessLevel} (Point.java:372-381). */
    static int wildernessLevel(int x, int y) {
        return fastrsc.server.npc.NpcAi.wildernessLevel(x, y);
    }

    /** {@code Player.willBeProcessedBefore} (Player.java:4576-4600): first of the two in the order players are processed. */
    private boolean processedBefore(Player p, Player other) {
        if (world.shufflePidOrder.getAsBoolean()) {
            for (int pid : world.pid.order()) {
                if (pid == p.index) {
                    return true;
                }
                if (pid == other.index) {
                    return false;
                }
            }
            return false;
        }
        return p.index < other.index;
    }

    /** {@code NpcId.OGRE_TRAINING_CAMP} and the three battle mages. */
    private static final int OGRE_TRAINING_CAMP = 525;
    private static final int BATTLE_MAGE_GUTHIX = 789;
    private static final int BATTLE_MAGE_ZAMORAK = 790;
    private static final int BATTLE_MAGE_SARADOMIN = 791;

    /** {@code ViewArea.getGameObject(point)}: the first scenery in view on the tile. */
    private WorldObject sceneryAt(Player p, int x, int y) {
        return fastrsc.server.view.ViewUpdater.objectInView(world, p, x, y, false, 0);
    }

    /** {@code ViewArea.getWallObjectWithDir}: the first boundary in view on the tile with that direction. */
    private WorldObject boundaryAt(Player p, int x, int y, int dir) {
        return fastrsc.server.view.ViewUpdater.objectInView(world, p, x, y, true, dir);
    }

    /**
     * {@code GroundItemTake.process} (handlers/GroundItemTake.java:17-104): a walk
     * onto the item's tile, or next to it where scenery stands there or an NPC there blocks, then the
     * take trigger if the item is still there and reachable. {@code Region.getPlayer(x, y, player, true)}
     * finds only the player itself (Region.java:228-235), out of combat by then, so it never widens the walk.
     */
    void take(Player p, int x, int y, int itemId) {
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            return;
        }
        // In a duel past the confirm screen nothing else is done (GroundItemTake.java:23-25).
        if (p.duel.dueling()) {
            return;
        }
        if (p.busy) {
            actions.resetPath(p);
            return;
        }
        actions.resetAll(p);
        if (x < 0 || y < 0) {
            return;
        }
        if (itemId < 0 || itemId >= world.image.definitions().items().size()) {
            return;
        }
        GroundItem item = fastrsc.server.view.ViewUpdater.visibleGroundItem(world, p, p, itemId, x, y);
        if (item == null) {
            actions.resetPath(p);
            return;
        }
        int distance = sceneryOnTile(x, y) ? 1 : 0;
        if (actions.movement.pathing.blocksPlayer(p, x, y)) {
            distance = 1;
        }
        p.walkToAction = new WalkToAction.ToPoint(p, item.x, item.y, distance) {
            @Override
            protected void run() {
                if (fastrsc.server.view.ViewUpdater.itemInvisibleTo(world, item, player)) {
                    return;
                }
                // The item's own region, a deliberate deviation (design §2, U33): upstream looks in the taker's
                // (GroundItemTake.java:65), so an item over a region edge, beside the taker, could not be taken.
                if (player.busy || player.ranging() || item.removed
                        || regionItem(fastrsc.server.model.Regions.regionOf(x, y), itemId, x, y) == null
                        || !actions.movement.reach.canReach(player, item) || item.amount < 1) {
                    return;
                }
                boolean belongs = item.belongsTo(world, player);
                if (fastrsc.server.npc.NpcAi.inWilderness(item.x, item.y) && !belongs && item.playerKill && player.ironMan >= 1 && player.ironMan <= 4) {
                    Items.message(player, "You're an Ironman, so you can't loot items from players.");
                    return;
                }
                if (!belongs && player.ironMan >= 1 && player.ironMan <= 4) {
                    Items.message(player, "You're an Ironman, so you can't take items that other players have dropped.");
                    return;
                }
                if (!belongs && item.transferIronman) {
                    Items.message(player, "That belongs to a Transfer Ironman player.");
                    return;
                }
                // GroundItemTake.java:93-97.
                if (Items.isCert(item.id) && player.cache.containsKey("cert_optout") && item.owner != 0 && !belongs) {
                    Items.message(player, "You have opted out of taking certs that other players have dropped.");
                    return;
                }
                actions.resetAll(player);
                triggers.handle(Trigger.TAKE_OBJ, player, item);
            }
        };
    }

    /**
     * {@code ItemUseOnGroundItem.process} (handlers/ItemUseOnGroundItem.java:20-87): the inventory item and the
     * first ground item of the id on the tile, seen or not ({@link #regionItem}); neither noted; a walk onto the
     * item's tile for a tinderbox, else next to it; on arrival, the item still there and reachable, the members test,
     * then {@code UseObj} through the seam.
     */
    private void useOnGroundItem(Player p, int x, int y, int slot, int groundItemId) {
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            return;
        }
        // In a duel past the confirm screen nothing else is done (ItemUseOnGroundItem.java:23-25).
        if (p.duel.dueling()) {
            return;
        }
        if (p.busy) {
            actions.resetPath(p);
            return;
        }
        actions.resetAll(p);
        if (world.config.custom().wantEquipmentTab() && slot > Player.INVENTORY_SIZE) {
            Items.message(p, "Please unequip your item and try again.");
            return;
        }
        fastrsc.server.model.player.Item myItem = slot < 0 || slot >= p.inventory.size() ? null : p.inventory.get(slot);
        if (myItem == null) {
            return;
        }
        // The item's own region here and on arrival, a deliberate deviation (design §2, U33): upstream looks in the
        // player's (ItemUseOnGroundItem.java:48, :67), so an item over a region edge from the player could not be used on.
        GroundItem item = regionItem(fastrsc.server.model.Regions.regionOf(x, y), groundItemId, x, y);
        if (item == null) {
            world.log("player " + p.username + " suspicious for item use on ground item null item");
            actions.resetPath(p);
            return;
        }
        if (myItem.noted || item.noted) {
            Items.message(p, "Nothing interesting happens");
            return;
        }
        boolean firemaking = myItem.id == TINDERBOX;
        p.walkToAction = new WalkToAction.ToPoint(p, item.x, item.y, firemaking ? 0 : 1) {
            @Override
            protected void run() {
                if (player.busy || player.ranging()
                        || regionItem(fastrsc.server.model.Regions.regionOf(item.x, item.y), groundItemId, item.x, item.y) == null
                        || !actions.movement.reach.canReach(player, item)) {
                    return;
                }
                if ((world.image.definitions().item(myItem.id).isMembersOnly() || world.image.definitions().item(item.id).isMembersOnly())
                        && !world.config.game().memberWorld()) {
                    Items.message(player, "This feature is only available for members only");
                    return;
                }
                triggers.handle(Trigger.USE_OBJ, player, item, myItem);
            }
        };
    }

    /** {@code Region.getGameObject(tile, player)}: scenery whose tile it is (Region.java:194-210). */
    private boolean sceneryOnTile(int x, int y) {
        for (WorldObject o : world.regions.objects(fastrsc.server.model.Regions.regionOf(x, y))) {
            if (o.type() == 0 && o.x() == x && o.y() == y) {
                return true;
            }
        }
        return false;
    }

    /**
     * {@code Region.getItem(id, tile, player)} (Region.java:241-248): the first of the id on the tile, in the order the
     * items were placed, looked for in {@code region}; an item over its edge is not in it. Whether the player can see it
     * is not asked: the observer is an {@code Entity}, so its test is {@code Entity.isInvisibleTo(Entity)}, which always
     * answers false (Entity.java:181-183), not the {@code Player} overload of {@code GroundItem} (GroundItem.java:147).
     */
    private GroundItem regionItem(int region, int id, int x, int y) {
        for (GroundItem g : world.regions.items(region)) {
            if (g.id == id && g.x == x && g.y == y) {
                return g;
            }
        }
        return null;
    }

    /** {@code GameObjectAction.process} (handlers/GameObjectAction.java:21-84). */
    private void objectCommand(Player p, boolean first, int x, int y) {
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            return;
        }
        // In a duel past the confirm screen nothing else is done (GameObjectAction.java:29-31).
        if (p.duel.dueling()) {
            return;
        }
        if (p.busy) {
            actions.resetPath(p);
            return;
        }
        p.click = first ? 0 : 1;
        actions.resetAll(p);
        if (x < 0 || y < 0) {
            return;
        }
        WorldObject object = sceneryAt(p, x, y);
        if (object == null) {
            return;
        }
        // The scenery on the clicked tile is looked up again at each arrival test and acted on as it is then,
        // a deliberate deviation (design §2, U234): a rock emptied during the walk is an empty rock on arrival, and a
        // tile whose scenery is gone ends the action and the walk at once. Upstream keeps the object of the click and
        // runs its command on arrival whatever the tile holds by then (GameObjectAction.java:55, :61-80,
        // WalkToObjectAction.java:16-18).
        p.walkToAction = new WalkToAction.ToObject(actions.movement, p, object) {
            @Override
            protected boolean ready() {
                WorldObject now = sceneryAt(player, x, y);
                return now == null || actions.movement.reach.atObject(player, now, player.walkQueue.isEmpty());
            }

            @Override
            protected void run() {
                actions.resetPath(player);
                WorldObject now = sceneryAt(player, x, y);
                if (now == null) {
                    return;
                }
                SceneryDef def = world.image.definitions().scenery(now.id());
                if (player.busy || !actions.movement.reach.atObject(player, now, player.walkQueue.isEmpty()) || def == null) {
                    return;
                }
                actions.resetAll(player);
                String command = (player.click == 0 ? def.command1() : def.command2()).toLowerCase();
                int direction = player.sprite;
                if (triggers.handle(Trigger.OP_LOC, player, now, command)) {
                    player.setSprite(direction);
                }
            }
        };
    }

    /** {@code GameObjectWallAction.process} (handlers/GameObjectWallAction.java:15-86). */
    private void boundaryCommand(Player p, boolean first, int x, int y, int dir) {
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            return;
        }
        // In a duel past the confirm screen nothing else is done (GameObjectWallAction.java:22-24).
        if (p.duel.dueling()) {
            return;
        }
        if (p.busy) {
            actions.resetPath(p);
            return;
        }
        actions.resetAll(p);
        p.click = first ? 0 : 1;
        if (x < 0 || y < 0 || dir < 0) {
            return;
        }
        WorldObject object = boundaryAt(p, x, y, dir);
        if (object == null) {
            return;
        }
        p.walkToAction = new WalkToAction.ToObject(actions.movement, p, object) {
            @Override
            protected void run() {
                BoundaryDef def = world.image.definitions().boundary(object.id());
                if (player.busy || player.ranging() || def == null) {
                    return;
                }
                if (triggers.handle(Trigger.OP_BOUND, player, object, player.click)) {
                    return;
                }
                // GameObjectWallAction.java:76-83 and EntityHandler.java:968-977: nobody blocked, so the default ran; then the tile's tele point for the command.
                actions.resetAll(player);
                String command = (player.click == 0 ? def.command1() : def.command2()).toLowerCase();
                fastrsc.world.defs.TelePoint telePoint = world.image.definitions().objectTelePoints()
                        .get(fastrsc.world.defs.Definitions.tileKey(object.x(), object.y()));
                if (telePoint != null && telePoint.command().equalsIgnoreCase(command)) {
                    actions.movement.walking.teleport(player, telePoint.x(), telePoint.y(), false);
                }
            }
        };
    }

    /** {@code Inventory.MAX_SIZE}: a 115 slot past it is an equipment slot on a tab world. */
    private static final int INVENTORY_SIZE = 30;

    /**
     * {@code ItemUseOnObject.process} for 115 USE_ITEM_ON_SCENERY (handlers/ItemUseOnObject.java:80-95,
     * :132-157): the scenery in view on the tile and the slot's item, a note refused but on
     * the Seers party hall's chests, then {@code handleObject}.
     */
    private void useOnScenery(Player p, int x, int y, int slot) {
        if (!useOnObjectAllowed(p)) {
            return;
        }
        WorldObject object = sceneryAt(p, x, y);
        if (object == null) {
            actions.resetPath(p);
            return;
        }
        fastrsc.server.model.player.Item item;
        if (world.config.custom().wantEquipmentTab() && slot > INVENTORY_SIZE) {
            int worn = slot - INVENTORY_SIZE;
            item = worn < Player.EQUIPMENT_SLOTS ? p.equipment[worn] : null;
        } else {
            item = slot >= 0 && slot < p.inventory.size() ? p.inventory.get(slot) : null;
        }
        if (item == null) {
            return;
        }
        boolean partyChest = (object.id() == 18 || object.id() == 17) && (object.x() >= 490 && object.x() <= 500)
                && ((object.y() >= 1408 && object.y() <= 1415) || (object.y() >= 464 && object.y() <= 471));
        if (item.noted && !partyChest) {
            Items.message(p, "Nothing interesting happens");
            return;
        }
        // handleObject (ItemUseOnObject.java:46-78): two of the scenery take the item from two tiles off with no walk.
        if ((object.id() == 226 || object.id() == 232) && withinRange(p, object, 2)) {
            actions.resetPath(p);
            actions.resetAll(p);
            if (triggers.handle(Trigger.USE_LOC, p, object, item)) {
                return;
            }
        }
        p.walkToAction = new WalkToAction.ToObject(actions.movement, p, object) {
            @Override
            protected void run() {
                actions.resetPath(player);
                if (!sceneryInView(player, object) || player.busy || player.ranging() || !inventoryContains(player, item.id)
                        || !actions.movement.reach.atObject(player, object, player.walkQueue.isEmpty())) {
                    return;
                }
                actions.resetAll(player);
                if (membersOnly(player, item)) {
                    return;
                }
                triggers.handle(Trigger.USE_LOC, player, object, item);
            }
        };
    }

    /**
     * {@code ItemUseOnObject.process} for 161 USE_WITH_BOUNDARY (handlers/ItemUseOnObject.java:80-131):
     * the boundary in view on the tile with the direction and the slot's item, or with slot -1 on a tab world the
     * worn item of the id, a custom client's only (:113-124), not a note, then {@code handleDoor}.
     */
    private void useOnBoundary(Player p, int x, int y, int dir, int slot, int itemId) {
        if (!useOnObjectAllowed(p)) {
            return;
        }
        WorldObject object = boundaryAt(p, x, y, dir);
        if (object == null) {
            actions.resetPath(p);
            return;
        }
        fastrsc.server.model.player.Item item;
        if (world.config.custom().wantEquipmentTab() && slot == -1) {
            if (!p.profile.equipmentTab()) {
                Items.message(p, "only custom clients can use items from the equipment slots.");
                return;
            }
            int worn = Items.equipmentSlotOf(p, itemId);
            if (worn == -1) {
                return;
            }
            item = p.equipment[worn];
        } else {
            item = slot >= 0 && slot < p.inventory.size() ? p.inventory.get(slot) : null;
        }
        if (item == null || item.noted) {
            return;
        }
        // handleDoor (ItemUseOnObject.java:17-44).
        p.walkToAction = new WalkToAction.ToObject(actions.movement, p, object) {
            @Override
            protected void run() {
                actions.resetPath(player);
                WorldObject now = boundaryAt(player, object.x(), object.y(), object.direction());
                if (player.busy || player.ranging() || !carriesUnnoted(player, item.id) || now == null || !sameObject(now, object)) {
                    return;
                }
                actions.resetAll(player);
                if (membersOnly(player, item)) {
                    return;
                }
                triggers.handle(Trigger.USE_BOUND, player, object, item);
            }
        };
    }

    /** {@code ItemUseOnObject.process}'s opening tests (ItemUseOnObject.java:80-95), then its {@code resetAll}. */
    private boolean useOnObjectAllowed(Player p) {
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            return false;
        }
        // In a duel past the confirm screen nothing else is done (ItemUseOnObject.java:86-88).
        if (p.duel.dueling()) {
            return false;
        }
        if (p.busy) {
            actions.resetPath(p);
            return false;
        }
        actions.resetAll(p);
        return true;
    }

    private boolean membersOnly(Player p, fastrsc.server.model.player.Item item) {
        if (world.image.definitions().item(item.id).isMembersOnly() && !world.config.game().memberWorld()) {
            Items.message(p, "This feature is only available for members only");
            return true;
        }
        return false;
    }

    /** {@code ViewArea.getGameObject(id, x, y)}: scenery or boundary of the id still in view on the tile. */
    private boolean sceneryInView(Player p, WorldObject object) {
        return fastrsc.server.view.ViewUpdater.objectOfIdInView(world, p, object.id(), object.x(), object.y()) != null;
    }

    /** {@code GameObject.equals} (GameObject.java:167-176). */
    private static boolean sameObject(WorldObject a, WorldObject b) {
        return a.x() == b.x() && a.y() == b.y() && a.id() == b.id() && a.direction() == b.direction() && a.type() == b.type();
    }

    /**
     * {@code Inventory.contains(item)}, which is {@code hasCatalogID(id)}: one of the id in the inventory,
     * noted or not, else on a tab world worn (Inventory.java:582-587, :650-662).
     */
    private boolean inventoryContains(Player p, int id) {
        for (fastrsc.server.model.player.Item i : p.inventory) {
            if (i.id == id) {
                return true;
            }
        }
        return world.config.custom().wantEquipmentTab() && Items.equipmentSlotOf(p, id) != -1;
    }

    /** {@code CarriedItems.hasCatalogID(id)}: an unnoted one in the inventory, else worn (CarriedItems.java:46-65). */
    private static boolean carriesUnnoted(Player p, int id) {
        for (fastrsc.server.model.player.Item i : p.inventory) {
            if (i.id == id && !i.noted) {
                return true;
            }
        }
        return Items.equipmentSlotOf(p, id) != -1;
    }

    /**
     * {@code Entity.withinRange(gameObject, radius)} (Entity.java:54-56): the object's closest covered tile
     * by the sum of the axes, the last tile in its order unless an earlier is strictly closer
     * (GameObject.java:115-143), within the radius on both axes.
     */
    private boolean withinRange(Player p, WorldObject o, int radius) {
        int[] b = actions.movement.reach.boundary(o);
        int bestX = b[2];
        int bestY = b[3];
        int best = Math.abs(bestX - p.x) + Math.abs(bestY - p.y);
        for (int x = b[0]; x <= b[2]; x++) {
            for (int y = b[1]; y <= b[3]; y++) {
                int d = Math.abs(x - p.x) + Math.abs(y - p.y);
                if (d < best) {
                    best = d;
                    bestX = x;
                    bestY = y;
                }
            }
        }
        return Math.abs(p.x - bestX) <= radius && Math.abs(p.y - bestY) <= radius;
    }
}
