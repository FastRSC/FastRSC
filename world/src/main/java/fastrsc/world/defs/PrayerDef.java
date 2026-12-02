package fastrsc.world.defs;

/** A prayer definition, {@code external/PrayerDef.java}. Loaded from {@code defs/PrayerDef.xml}; components are named after upstream's fields. */
public record PrayerDef(
        String name,
        String description,
        int drainRate,
        int reqLevel) {}
