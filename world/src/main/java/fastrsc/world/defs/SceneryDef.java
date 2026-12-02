package fastrsc.world.defs;

/** A scenery definition, upstream's {@code external/GameObjectDef.java}. Loaded from {@code defs/GameObjectDef.xml}; components are named after upstream's fields. */
public record SceneryDef(
        String name,
        String description,
        String command1,
        String command2,
        int groundItemVar,
        int height,
        String objectModel,
        int type,
        int width) {}
