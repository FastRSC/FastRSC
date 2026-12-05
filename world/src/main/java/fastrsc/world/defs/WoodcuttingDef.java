package fastrsc.world.defs;

/**
 * A tree, {@code external/ObjectWoodcuttingDef.java}, from {@code defs/extras/ObjectWoodcutting.xml}.
 * The {@code rate} tables are what {@code calculateWoodRates} computes from each axe's low and high
 * rates ({@code ObjectWoodcuttingDef.java:215-266}).
 */
public record WoodcuttingDef(
        int exp,
        int fell,
        int logId,
        int requiredLevel,
        int respawnTime,
        int lowBronze,
        int highBronze,
        RateTable rateBronze,
        int lowIron,
        int highIron,
        RateTable rateIron,
        int lowSteel,
        int highSteel,
        RateTable rateSteel,
        int lowBlack,
        int highBlack,
        RateTable rateBlack,
        int lowMithril,
        int highMithril,
        RateTable rateMithril,
        int lowAdamantite,
        int highAdamantite,
        RateTable rateAdamantite,
        int lowRune,
        int highRune,
        RateTable rateRune,
        int lowDragon,
        int highDragon,
        RateTable rateDragon) {}
