package fastrsc.world.defs;

/** A boundary definition, upstream's {@code external/DoorDef.java}. Loaded from {@code defs/DoorDef.xml}; components are named after upstream's fields. */
public record BoundaryDef(
        String name,
        String description,
        String command1,
        String command2,
        int doorType,
        int modelVar1,
        int modelVar2,
        int modelVar3,
        int unknown) {}
