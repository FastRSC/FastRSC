package fastrsc.content.api.external;

import fastrsc.world.defs.SceneryDef;

/** Upstream's {@code GameObjectDef} (external/GameObjectDef.java), filled from the world image's record. */
public class GameObjectDef extends EntityDef {

    public String command1;
    public String command2;
    public int groundItemVar;
    public int height;
    public String objectModel;
    public int type;
    public int width;

    GameObjectDef(SceneryDef d) {
        super(d.name(), d.description());
        command1 = d.command1();
        command2 = d.command2();
        groundItemVar = d.groundItemVar();
        height = d.height();
        objectModel = d.objectModel();
        type = d.type();
        width = d.width();
    }

    public String getCommand1() {
        return command1;
    }

    public String getCommand2() {
        return command2;
    }

    public int getGroundItemVar() {
        return groundItemVar;
    }

    public int getHeight() {
        return height;
    }

    public String getObjectModel() {
        return objectModel;
    }

    public int getType() {
        return type;
    }

    public int getWidth() {
        return width;
    }
}
