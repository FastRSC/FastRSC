package fastrsc.world.defs;

import java.util.List;

/**
 * A spell definition, {@code external/SpellDef.java}, from {@code defs/SpellDef.xml} or, when
 * {@code lacks_prayers}, {@code defs/SpellDefRetro.xml} ({@code EntityHandler.java:183-188}).
 *
 * @param requiredRunes rune id and count, in the iteration order of the {@code HashMap} upstream reads
 *     them into: callers walk it to check and take runes, so it decides which missing rune is named
 */
public record SpellDef(
        String name,
        String description,
        int exp,
        int reqLevel,
        List<RuneCost> requiredRunes,
        int runeCount,
        int type,
        boolean members,
        boolean evil) {

    public record RuneCost(int rune, int count) {}
}
