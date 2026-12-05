package fastrsc.content.api.external;

import fastrsc.world.defs.NpcDef;

/**
 * Upstream's {@code NPCDef} (external/NPCDef.java), filled from the world image's record. One per NPC
 * id ({@link EntityHandler#getNpcDef}), mutable as upstream's is.
 */
public class NPCDef extends EntityDef {

    public Boolean aggressive;
    public int attack;
    public Boolean attackable;
    public Boolean members;
    public int bottomColour;
    public int camera1;
    public int camera2;
    public String command1;
    public String command2;
    public int defense;
    public int ranged;
    public int hairColour;
    public int hits;
    public int respawnTime;
    public int skinColour;
    public int[] sprites = new int[12];
    public int strength;
    public int combatLevel;
    public int topColour;
    public int walkModel;
    public int combatModel;
    public int combatSprite;
    public int roundMode;

    NPCDef(NpcDef d) {
        super(d.name(), d.description());
        aggressive = d.aggressive();
        attack = d.attack();
        attackable = d.attackable();
        members = d.members();
        bottomColour = d.bottomColour();
        camera1 = d.camera1();
        camera2 = d.camera2();
        command1 = d.command1();
        command2 = d.command2();
        defense = d.defense();
        ranged = d.ranged();
        hairColour = d.hairColour();
        hits = d.hits();
        respawnTime = d.respawnTime();
        skinColour = d.skinColour();
        for (int i = 0; i < d.sprites().size() && i < sprites.length; i++) {
            sprites[i] = d.sprites().get(i);
        }
        strength = d.strength();
        combatLevel = d.combatLevel();
        topColour = d.topColour();
        walkModel = d.walkModel();
        combatModel = d.combatModel();
        combatSprite = d.combatSprite();
        roundMode = d.roundMode();
    }

    public int getAtt() {
        return attack;
    }

    public String getCommand1() {
        return command1;
    }

    public void setCommand1(String command) {
        command1 = command;
    }

    public String getCommand2() {
        return command2;
    }

    public void setCommand2(String command) {
        command2 = command;
    }

    public int getDef() {
        return defense;
    }

    public int getRanged() {
        return ranged;
    }

    public int getHits() {
        return hits;
    }

    public int getSprite(int index) {
        return sprites[index];
    }

    public int[] getStats() {
        return new int[] {attack, defense, strength};
    }

    public int getStr() {
        return strength;
    }

    /** NPCDef.java:191-193. */
    public boolean isAggressive() {
        return attackable && aggressive;
    }

    public boolean isAttackable() {
        return attackable;
    }

    public int respawnTime() {
        return respawnTime;
    }

    public boolean isMembers() {
        return members;
    }

    public int roundMode() {
        return roundMode;
    }
}
