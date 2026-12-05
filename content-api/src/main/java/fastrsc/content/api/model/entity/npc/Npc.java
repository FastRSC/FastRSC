package fastrsc.content.api.model.entity.npc;

import fastrsc.content.api.external.NPCDef;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.runtime.Script;
import java.util.ArrayList;
import fastrsc.content.api.external.NPCLoc;

/**
 * Upstream's {@code Npc} (model/entity/npc/Npc.java), as ported content reaches it: a view over the
 * engine's NPC, made once per NPC object ({@link World#npc}).
 */
public final class Npc extends Mob {

    private final fastrsc.server.model.Npc n;
    private final fastrsc.content.api.model.Skills skills;

    public Npc(World world, fastrsc.server.model.Npc n) {
        super(world, n);
        this.n = n;
        this.skills = new fastrsc.content.api.model.Skills(this);
    }

    @Override
    public fastrsc.content.api.model.Skills getSkills() {
        return skills;
    }

    /** The engine's NPC this views. */
    public fastrsc.server.model.Npc engine() {
        return n;
    }

    public boolean isRemoved() {
        return n.removed;
    }

    @Override
    public int getID() {
        return n.id;
    }

    @Override
    public int getIndex() {
        return n.index;
    }

    @Override
    public Point getLocation() {
        return Point.location(n.x, n.y);
    }

    @Override
    public int getX() {
        return n.x;
    }

    @Override
    public int getY() {
        return n.y;
    }

    @Override
    public boolean isNpc() {
        return true;
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof Npc other && other.n == n;
    }

    @Override
    public int hashCode() {
        return n.index;
    }

    /** Npc.java:100-102: in a box of the radius around the start, not yet in the world (the engine's {@code newNpc}). */
    public Npc(World world, int id, int x, int y, int radius) {
        this(world, id, x, y, x - radius, x + radius, y - radius, y + radius);
    }

    /** Npc.java:104-106: not yet in the world until {@code World.registerNpc}. */
    public Npc(World world, int id, int startX, int startY, int minX, int maxX, int minY, int maxY) {
        this(world, world.engine().newNpc(new fastrsc.world.spawn.NpcLoc(id, startX, startY, minX, maxX, minY, maxY)));
        engine().content = this;
    }

    /** Npc.java:217-219. */
    public int getCombatStyle() {
        return 0;
    }

    /** Npc.java:221-223. */
    public NPCDef getDef() {
        return getWorld().getServer().getEntityHandler().getNpcDef(getID());
    }

    /** Npc.java:912-915. */
    @Override
    public String toString() {
        return "[NPC:" + getIndex() + ":" + getDef().getName() + " @ (" + getX() + ", " + getY() + ")]";
    }

    /** Npc.java:294-384, the engine's death (its {@code NpcDeath.killedBy}). */
    public void killedBy(Mob mob) {
        getWorld().handlers().combat().deaths.killed(n, mob == null ? null : mob.engineMob());
    }

    public static ArrayList<Item> calculateCustomKingBlackDragonDropTest(Script script, Player owner, boolean ringOfWealth) {
        throw new fastrsc.server.Unreachable("::droptest, the only caller, is refused before its plugin runs (UnsupportedCommands)");
    }

    /**
     * Npc.java:791-803: in the next pass of the event phase, the talk's interactions, the menu's timeout and
     * the player's claim cleared, then {@code TalkNpc} dispatched with no walk-to action, as a talk is.
     */
    public void initializeTalkScript(Player player) {
        Npc npc = this;
        getWorld().getServer().getGameEventHandler().add(new fastrsc.content.api.event.rsc.ImmediateEvent(getWorld(), "Init Talk Script") {
            @Override
            public void action() {
                NpcInteraction interaction = NpcInteraction.NPC_TALK_TO;
                NpcInteraction.setInteractions(npc, player, interaction);
                npc.setMultiTimeout(-1);
                npc.setPlayerWantsNpc(false);
                getWorld().triggers().handle(fastrsc.server.action.Triggers.Trigger.TALK_NPC, player.engine(), npc.engine());
            }
        });
    }

    /** Npc.java:817-863, the engine's. */
    public void remove() {
        getWorld().engine().removeNpc(n);
    }

    /** Npc.java:1102-1104: the event told of this NPC's death by a player, the engine's listener. */
    public boolean addDeathListener(fastrsc.content.api.event.custom.NpcLootEvent event) {
        World world = getWorld();
        return n.deathListeners.add((killer, npc) -> event.onLootNpcDeath(world.player(killer), world.npc(npc)));
    }

    /** Npc.java:900-902. */
    public void setShouldRespawn(boolean respawn) {
        n.shouldRespawn = respawn;
    }

    /** Npc.java:908-910. */
    public void teleport(int x, int y) {
        setLocation(Point.location(x, y), true);
    }

    /**
     * Mob.java:667-677: moved for a step of a tile, else teleporting; the region's move order the engine's
     * ({@code Pathing.moveTo}). An NPC's last move and move warning are read only for a player's idle
     * timeout (GameStateUpdater.java:120-130), so the engine keeps neither.
     */
    @Override
    public void setLocation(Point point, boolean teleported) {
        if (!teleported && Math.abs(n.x - point.getX()) <= 1 && Math.abs(n.y - point.getY()) <= 1) {
            n.hasMoved = true;
        } else {
            n.teleporting = true;
        }
        n.x = point.getX();
        n.y = point.getY();
        getWorld().engine().regions.moved(n);
    }

    /** Npc.java:1078-1080, NpcBehavior.java:426-429. */
    public void setChasing(Player player) {
        fastrsc.server.model.Npc n = engine();
        n.state = fastrsc.server.npc.NpcAi.State.AGGRO;
        n.target = player.engine();
    }

    /** Npc.java:1082-1084, NpcBehavior.java:431-434. */
    public void setChasing(Npc npc) {
        fastrsc.server.model.Npc n = engine();
        n.state = fastrsc.server.npc.NpcAi.State.AGGRO;
        n.target = npc.engine();
    }

    /** Npc.java:182-188: the bubble to every player in its view, then it moves as a teleport. */
    public void displayNpcTeleportBubble(int x, int y) {
        for (Player player : getViewArea().getPlayersInView()) {
            fastrsc.content.api.net.rsc.ActionSender.sendTeleBubble(player, x, y, false);
        }
        n.teleporting = true;
    }

    private NPCLoc loc;

    /** Npc.java:225-227: the spawn it was made from, the engine's, one object per NPC. */
    public NPCLoc getLoc() {
        if (loc == null) {
            loc = new NPCLoc(n.loc);
        }
        return loc;
    }

    /** Npc.java:809-811. */
    public void setInteractingPlayer(Player player) {
        n.interactingPlayer = player == null ? null : player.engine();
    }

    /** Npc.java:1155-1157. */
    public Player getInteractingPlayer() {
        return getWorld().player(n.interactingPlayer);
    }

    /** Npc.java:805-807: when a menu with it opened, on the clock of {@code multi}'s start. */
    public void setMultiTimeout(long time) {
        n.multiTimeout = time;
    }

    public long getMultiTimeout() {
        return n.multiTimeout;
    }

    /** Npc.java:813-819. */
    public void setPlayerWantsNpc(boolean wantsNpc) {
        n.playerWantsNpc = wantsNpc;
    }

    public boolean getPlayerWantsNpc() {
        return n.playerWantsNpc;
    }

    /** Npc.java:1074-1076, NpcBehavior.java:422-424: in the aggro state, the engine's. */
    public boolean isChasing() {
        return n.state == fastrsc.server.npc.NpcAi.State.AGGRO;
    }

    private NpcBehavior behavior;

    /** Npc.java:1086-1088: one per NPC, as upstream's is made with it (Npc.java:127). */
    public NpcBehavior getBehavior() {
        if (behavior == null) {
            behavior = new NpcBehavior(this);
        }
        return behavior;
    }

    /** Npc.java:1153-1155: towards its spawn tile by the A* search. */
    public void walkToRespawn() {
        walkToEntityAStar(n.loc.startX(), n.loc.startY());
    }
}
