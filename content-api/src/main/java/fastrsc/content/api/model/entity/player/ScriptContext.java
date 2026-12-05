package fastrsc.content.api.model.entity.player;

import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.world.World;
import fastrsc.content.runtime.Script;

/**
 * Upstream's {@code ScriptContext} (model/entity/player/ScriptContext.java): what a plugin task knows
 * besides its code. Starting it makes the owner busy, records the plugin and takes the trigger's second
 * argument as the interaction; ending it lets them go (ScriptContext.java:397-445). The owner is held
 * here, where upstream looks it up by index ({@code getContextPlayer}, :56-61): the two differ only once
 * the owner has left the world, and a logout stops its scripts first.
 */
public final class ScriptContext {

    /** {@code EntityType} (model/states/EntityType.java). */
    public enum EntityType { NONE, PLAYER, NPC, LOCATION, BOUNDARY, GROUND_ITEM, INVENTORY_ITEM, COORDINATE }

    private final World world;
    private final Player owner;
    private final EntityType defaultEntityType;
    private EntityType entityType = EntityType.NONE;
    private Integer entityInteractingIndex;
    private Point entityInteractingCoordinate;
    private Point interactingCoordinate;
    private boolean stopping;
    private boolean interrupted;
    private Object batch;

    /**
     * @param defaultEntityType the trigger's {@code Action} default entity (states/Action.java), which the
     *     trigger's second argument is
     */
    public ScriptContext(World world, Player owner, EntityType defaultEntityType) {
        this.world = world;
        this.owner = owner;
        this.defaultEntityType = defaultEntityType;
    }

    public World getWorld() {
        return world;
    }

    public Player getContextPlayer() {
        return owner;
    }

    /** ScriptContext.java:81-95: an NPC only while the interaction is one, looked up by its index. */
    public Npc getInteractingNpc() {
        if (owner == null && !stopping) {
            return null;
        }
        if (entityType != EntityType.NPC) {
            return null;
        }
        if (entityInteractingIndex == null) {
            return null;
        }
        return world.getNpc(entityInteractingIndex);
    }

    public boolean getInterrupted() {
        return interrupted;
    }

    public void setInterrupted(boolean interrupted) {
        this.interrupted = interrupted;
    }

    /** ScriptContext.java:478-484. */
    public void setBatch(Object batch) {
        if (owner == null) {
            return;
        }
        this.batch = batch;
    }

    public Object getBatch() {
        return owner == null ? null : batch;
    }

    /** ScriptContext.java:207-213. */
    public void setInteractingCoordinate(Point coordinate) {
        if (owner == null) {
            return;
        }
        this.interactingCoordinate = coordinate;
    }

    /** The NPC an interaction held lets go: not busy, and not this owner's any more (ScriptContext.java:220-227). */
    private void releaseOldNpc() {
        Npc oldNpc = getInteractingNpc();
        if (oldNpc != null) {
            oldNpc.setBusy(false);
            if (oldNpc.getInteractingPlayer() == owner) {
                oldNpc.setNpcInteraction(null);
                oldNpc.setInteractingPlayer(null);
            }
        }
    }

    /** ScriptContext.java:215-235: the NPC becomes busy. */
    public void setInteractingNpc(Npc npc) {
        if (owner == null && !stopping) {
            return;
        }
        releaseOldNpc();
        npc.setBusy(true);
        entityInteractingIndex = npc.getIndex();
        entityInteractingCoordinate = null;
        entityType = EntityType.NPC;
    }

    /** ScriptContext.java:97-111: a player only while the interaction is one, looked up by its index. */
    public Player getInteractingPlayer() {
        if (owner == null) {
            return null;
        }
        if (entityType != EntityType.PLAYER) {
            return null;
        }
        if (entityInteractingIndex == null) {
            return null;
        }
        fastrsc.server.model.player.Player p = world.handlers().byIndex().apply(entityInteractingIndex);
        return p == null ? null : world.player(p);
    }

    /**
     * ScriptContext.java:63-79: the coordinate a script set, else the interacting entity's location, else the
     * owner's. With no coordinate set, the location, boundary and ground item interactions are null, as each
     * of their lookups needs one (:113-163).
     */
    public Point getInteractingCoordinate() {
        if (interactingCoordinate != null) {
            return interactingCoordinate;
        }
        fastrsc.content.api.model.entity.Entity entity = switch (entityType) {
            case PLAYER -> getInteractingPlayer();
            case NPC -> getInteractingNpc();
            default -> null;
        };
        if (entity != null) {
            return entity.getLocation();
        }
        if (owner != null) {
            return owner.getLocation();
        }
        return null;
    }

    /** ScriptContext.java:36: set by {@code nodefault}; upstream reads it nowhere (:502-504 has no caller). */
    private Boolean shouldBlockDefault;

    /** ScriptContext.java:506-508. */
    public void setShouldBlockDefault(Boolean shouldBlockDefault) {
        this.shouldBlockDefault = shouldBlockDefault;
    }

    public Boolean getShouldBlockDefault() {
        return shouldBlockDefault;
    }

    /** ScriptContext.java:237-256. */
    public void setInteractingPlayer(Player player) {
        if (owner == null) {
            return;
        }
        releaseOldNpc();
        entityInteractingIndex = player.getIndex();
        entityInteractingCoordinate = null;
        entityType = EntityType.PLAYER;
    }

    /** ScriptContext.java:258-277. */
    public void setInteractingGroundItem(fastrsc.content.api.model.entity.GroundItem groundItem) {
        if (owner == null) {
            return;
        }
        releaseOldNpc();
        entityInteractingIndex = groundItem.getID();
        entityInteractingCoordinate = groundItem.getLocation();
        entityType = EntityType.GROUND_ITEM;
    }

    /** ScriptContext.java:279-298. */
    public void setInteractingLocation(GameObject location) {
        if (owner == null) {
            return;
        }
        releaseOldNpc();
        entityInteractingIndex = location.getID();
        entityInteractingCoordinate = location.getLocation();
        entityType = EntityType.LOCATION;
    }

    /** ScriptContext.java:300-319. */
    public void setInteractingBoundary(GameObject boundary) {
        if (owner == null) {
            return;
        }
        releaseOldNpc();
        entityInteractingIndex = boundary.getID();
        entityInteractingCoordinate = boundary.getLocation();
        entityType = EntityType.BOUNDARY;
    }

    /** ScriptContext.java:321-340. */
    public void setInteractingInventory(Integer index) {
        if (owner == null) {
            return;
        }
        releaseOldNpc();
        entityInteractingIndex = index;
        entityInteractingCoordinate = owner.getLocation();
        entityType = EntityType.INVENTORY_ITEM;
    }

    /**
     * ScriptContext.java:342-365: an NPC another player took from a menu keeps its busy flag, the owner's
     * {@code multiEndedEarly} cleared instead.
     */
    public void setInteractingNothing() {
        if (owner == null && !stopping) {
            return;
        }
        Npc oldNpc = getInteractingNpc();
        if (oldNpc != null) {
            if (owner.getMultiEndedEarly()) {
                owner.setMultiEndedEarly(false);
            } else {
                oldNpc.setBusy(false);
                if (oldNpc.getInteractingPlayer() == owner) {
                    oldNpc.setNpcInteraction(null);
                    oldNpc.setInteractingPlayer(null);
                }
            }
        }
        entityInteractingIndex = null;
        entityInteractingCoordinate = null;
        entityType = EntityType.NONE;
    }

    /**
     * ScriptContext.java:367-395. A coordinate, which upstream lets fall through to nothing, its {@code break}s
     * missing, is the entity of no trigger.
     */
    private void setInitialInteraction(Object interactingObject) {
        switch (defaultEntityType) {
            case PLAYER -> setInteractingPlayer((Player) interactingObject);
            case GROUND_ITEM -> setInteractingGroundItem((fastrsc.content.api.model.entity.GroundItem) interactingObject);
            case NPC -> setInteractingNpc((Npc) interactingObject);
            case LOCATION -> setInteractingLocation((GameObject) interactingObject);
            case BOUNDARY -> setInteractingBoundary((GameObject) interactingObject);
            case INVENTORY_ITEM -> setInteractingInventory((Integer) interactingObject);
            case NONE -> setInteractingNothing();
            default -> throw new fastrsc.server.Unreachable("no trigger of the registry starts a script on a " + defaultEntityType
                    + " (ScriptContext.java:367-395)");
        }
    }

    /** ScriptContext.java:397-409. */
    public void startScript(Script task, Object[] scriptData) {
        if (owner != null) {
            owner.setBusy(true);
            owner.addOwnedPlugin(task);
        }
        if (scriptData.length > 1) {
            setInitialInteraction(scriptData[1]);
        }
    }

    /** ScriptContext.java:411-445: the owner is free once its last plugin ends, and lets its NPC go. */
    public void endScript(Script task) {
        stopping = true;
        setInteractingNothing();
        if (owner != null) {
            owner.removeOwnedPlugin(task);
            if (owner.getOwnedPlugins().isEmpty()) {
                fastrsc.server.model.player.Player p = owner.engine();
                p.busy = false;
                p.npcInteraction = null;
                if (p.interactingNpc != null && p.interactingNpc.interactingPlayer == p) {
                    p.interactingNpc.interactingPlayer = null;
                }
                p.interactingNpc = null;
            }
        }
        interactingCoordinate = null;
        // ScriptContext.java:436-442: a running batch's bar is closed, and the batch dropped.
        if (getBatch() != null) {
            fastrsc.server.player.Batch b = (fastrsc.server.player.Batch) batch;
            if (b.isShowingBar()) {
                b.stop();
            }
            batch = null;
        }
        stopping = false;
    }

    public EntityType getEntityType() {
        return entityType;
    }

    /** ScriptContext.java:34, :50: false until a test sets it. */
    private Boolean executionFlag = false;

    /** ScriptContext.java:494-496: the last RuneScript test's answer. */
    public Boolean getExecutionFlag() {
        return executionFlag;
    }

    /** ScriptContext.java:498-500. */
    public void setExecutionFlag(Boolean set) {
        executionFlag = set;
    }

    public Integer getEntityInteractingIndex() {
        return entityInteractingIndex;
    }
}
