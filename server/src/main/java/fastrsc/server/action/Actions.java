package fastrsc.server.action;

import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;

/**
 * What a player is doing beyond its walk, and upstream's resets of it ({@code Player.resetAll} and the
 * rest, Player.java:2583-2652): the walk-to action, the NPC it is busy with, the menu, the bank, the shop,
 * following, the shooting, the trade and the duel, a drop waiting on the walk, and content's cannon event.
 */
public final class Actions {

    public final Movement movement;
    public final Following following;

    public Actions(Movement movement) {
        this.movement = movement;
        this.following = new Following(movement);
    }

    /** {@code Player.resetAll()}. */
    public void resetAll(Player p) {
        resetAll(p, true, true);
    }

    /** {@code Player.interruptPlugins} (Player.java:858-870): the content's, which owns the plugin tasks. */
    public java.util.function.Consumer<Player> interruptPlugins = p -> {};

    /** {@code Player.resetAll(resetWalkAction, resetFollowing)} (Player.java:2587-2601). */
    public void resetAll(Player p, boolean resetWalkAction, boolean resetFollowing) {
        interruptPlugins.accept(p);
        Npc npc = p.interactingNpc;
        if (npc != null && npc.interactingPlayer == p) {
            npc.npcInteraction = null;
            npc.interactingPlayer = null;
        }
        p.npcInteraction = null;
        p.interactingNpc = null;
        resetAllExceptTradeOrDuel(p, true, resetWalkAction, resetFollowing);
        p.trade.resetAll();
        p.duel.resetAll();
        p.dropItemEvent = null;
        p.attributes.put("auctionhouse", false);
    }

    /** {@code Player.resetAllExceptTrading} (Player.java:2649-2652). */
    public void resetAllExceptTrading(Player p) {
        resetAllExceptTradeOrDuel(p, true, true, true);
        p.duel.resetAll();
    }

    /** {@code Player.resetAllExceptDueling} (Player.java:2609-2612). */
    public void resetAllExceptDueling(Player p) {
        resetAllExceptTradeOrDuel(p, true, true, true);
        p.trade.resetAll();
    }

    /** {@code Player.resetAllExceptBank} (Player.java:2603-2607). */
    public void resetAllExceptBank(Player p) {
        resetAllExceptTradeOrDuel(p, false, true, true);
        p.trade.resetAll();
        p.duel.resetAll();
    }

    /**
     * {@code resetAllExceptTradeOrDuel} (Player.java:2618-2647), of what is modelled: the cannon's firing
     * ({@code resetCannonEvent}, Player.java:598-603), a bank PIN being entered cancelled ({@code bank_pin_entered},
     * which content's {@code showbankpin} waits on, Functions.java:743-751), the walk-to action, the open menu (a 252),
     * the bank (a 203), the shop (a 137), the follow, a possession (Player.java:2641-2643), the shooting.
     */
    private void resetAllExceptTradeOrDuel(Player p, boolean resetBank, boolean resetWalkAction, boolean resetFollowing) {
        if (p.cannonEvent != null) {
            p.cannonEvent.stop();
            p.cannonEvent = null;
        }
        p.attributes.put("bank_pin_entered", "cancel");
        if (resetWalkAction && p.walkToAction != null) {
            p.walkToAction = null;
        }
        if (p.menuHandler != null) {
            resetMenuHandler(p);
        }
        if (p.accessingBank && resetBank) {
            resetBank(p);
        }
        if (p.shop != null) {
            resetShop(p);
        }
        if (resetFollowing && p.isFollowing()) {
            following.reset(p);
        }
        if (resetFollowing && p.possessing != null) {
            following.reset(p);
        }
        if (p.ranging()) {
            p.resetRange();
        }
    }

    /** {@code Player.resetMenuHandler} (Player.java:2659-2669): the menu hidden (a 252). */
    public void resetMenuHandler(Player p) {
        p.option = -1;
        p.menuHandler = null;
        p.send(new fastrsc.server.protocol.Outbound.Built(252, new byte[0]));
    }

    /** {@code Player.resetBank} (Player.java:2654-2657), with {@code ActionSender.hideBank} (ActionSender.java:133-136). */
    public void resetBank(Player p) {
        p.accessingBank = false;
        p.send(new fastrsc.server.protocol.Outbound.Built(203, new byte[0]));
    }

    /** {@code Player.resetShop} (Player.java:2690-2696), with {@code ActionSender.hideShop} (ActionSender.java:149-152). */
    public void resetShop(Player p) {
        if (p.shop != null) {
            p.shop.removePlayer(p);
            p.shop = null;
            p.send(new fastrsc.server.protocol.Outbound.Built(137, new byte[0]));
        }
    }

    /** {@code Mob.resetPath}. */
    public void resetPath(Player p) {
        movement.resetPath(p);
    }

    /** {@code NpcInteraction.setInteractions} (NpcInteraction.java). */
    public static void setInteractions(Npc npc, Player p, Npc.Interaction interaction) {
        npc.interactingPlayer = p;
        npc.npcInteraction = interaction;
        p.interactingNpc = npc;
        p.npcInteraction = interaction;
    }

    /**
     * {@code GameStateUpdater.executeWalkToActions} (GameStateUpdater.java:1293-1301): the action runs
     * once, the first tick it is in reach, right after the player's packets.
     */
    public void executeWalkToAction(Player p) {
        WalkToAction a = p.walkToAction;
        if (a != null && a.shouldExecute()) {
            a.execute();
        }
    }

    /**
     * {@code Player.updatePosition}'s tail (Player.java:2425-2451), after the step: facing the NPC a
     * talk, gnome-ball pass or item use is with once the path is done, then a follow's end on arrival.
     */
    public void afterStep(Player p, Npc npc, Npc.Interaction interaction) {
        if (npc != null && interaction != null) {
            switch (interaction) {
                case NPC_TALK_TO, NPC_GNOMEBALL_OP, NPC_USE_ITEM -> {
                    if (!p.inCombat() && p.walkQueue.isEmpty()) {
                        p.face(npc.x, npc.y);
                    }
                }
                default -> {}
            }
        }
        following.endOnArrival(p);
    }
}
