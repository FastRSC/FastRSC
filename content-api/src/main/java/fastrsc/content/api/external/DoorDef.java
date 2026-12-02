package fastrsc.content.api.external;

import fastrsc.world.defs.BoundaryDef;

/** Upstream's {@code DoorDef} (external/DoorDef.java), filled from the world image's record. */
public class DoorDef extends EntityDef {

    public String command1;
    public String command2;
    public int doorType;
    public int modelVar1;
    public int modelVar2;
    public int modelVar3;
    public int unknown;

    DoorDef(BoundaryDef d) {
        super(d.name(), d.description());
        command1 = d.command1();
        command2 = d.command2();
        doorType = d.doorType();
        modelVar1 = d.modelVar1();
        modelVar2 = d.modelVar2();
        modelVar3 = d.modelVar3();
        unknown = d.unknown();
    }

    public String getCommand1() {
        return command1;
    }

    public String getCommand2() {
        return command2;
    }

    public int getDoorType() {
        return doorType;
    }

    public int getModelVar1() {
        return modelVar1;
    }

    public int getModelVar2() {
        return modelVar2;
    }

    public int getModelVar3() {
        return modelVar3;
    }

    public int getUnknown() {
        return unknown;
    }
}
