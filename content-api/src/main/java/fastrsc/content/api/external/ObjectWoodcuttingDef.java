package fastrsc.content.api.external;

import fastrsc.world.defs.WoodcuttingDef;

/** Upstream's {@code ObjectWoodcuttingDef} (external/ObjectWoodcuttingDef.java) over the world image's record. */
public final class ObjectWoodcuttingDef {

    private final WoodcuttingDef def;

    ObjectWoodcuttingDef(WoodcuttingDef def) {
        this.def = def;
    }

    public int getExp() {
        return def.exp();
    }

    public int getFell() {
        return def.fell();
    }

    public int getLogId() {
        return def.logId();
    }

    public int getReqLevel() {
        return def.requiredLevel();
    }

    public int getRespawnTime() {
        return def.respawnTime();
    }

    /** ObjectWoodcuttingDef.java:81-101: the axe's table, a bronze axe's for any other id. */
    public double getRate(int level, int axe) {
        return switch (axe) {
            case 12 -> def.rateIron().rate(level);
            case 88 -> def.rateSteel().rate(level);
            case 428 -> def.rateBlack().rate(level);
            case 203 -> def.rateMithril().rate(level);
            case 204 -> def.rateAdamantite().rate(level);
            case 405 -> def.rateRune().rate(level);
            case 1480 -> def.rateDragon().rate(level);
            default -> def.rateBronze().rate(level);
        };
    }
}
