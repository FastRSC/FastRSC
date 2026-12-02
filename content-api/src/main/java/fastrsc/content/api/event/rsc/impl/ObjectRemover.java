package fastrsc.content.api.event.rsc.impl;

import fastrsc.content.api.event.rsc.DuplicationStrategy;
import fastrsc.content.api.event.rsc.GameTickEvent;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.world.World;

/** Upstream's {@code ObjectRemover} (com/openrsc/server/event/rsc/impl/ObjectRemover.java): an object taken away once due. */
public class ObjectRemover extends GameTickEvent {

    private final GameObject object;

    /** ObjectRemover.java:13-16: no owner, any number at once. */
    public ObjectRemover(World world, GameObject object, int ticks) {
        super(world, null, ticks, "Object Remover", DuplicationStrategy.ALLOW_MULTIPLE);
        this.object = object;
    }

    /** ObjectRemover.java:18-23: by the object removed. */
    @Override
    public boolean equals(Object o) {
        if (o instanceof ObjectRemover) {
            return ((ObjectRemover) o).getObject().equals(getObject());
        }
        return false;
    }

    public GameObject getObject() {
        return object;
    }

    /** ObjectRemover.java:29-32. */
    public void run() {
        getWorld().unregisterGameObject(object);
        stop();
    }
}
