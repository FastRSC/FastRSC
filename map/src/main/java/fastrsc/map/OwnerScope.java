package fastrsc.map;

import java.util.Collection;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;

/**
 * The scope of a viewer of a logged-in session that is not staff's: its rows are the anonymous audience's
 * ({@link ViewScope#PUBLIC}), whose frames it shares, and over them the page draws what its characters' game clients
 * are sent (docs/2026-11-24-world-map.md §7.5); its chat the lines that reach one of its characters ({@link
 * ChatLine#reaches}), sent apart from its audience's frames; the details of its own characters alone. Characters are owned by name, folded as the game folds one ({@link ChatLine#name}): the
 * names the session's login was given.
 */
public final class OwnerScope implements ViewScope {

    /**
     * How far a player sees players and NPCs, in tiles: {@code (int) sqrt(dx² + dz²)} at most {@code view_distance * 8 -
     * 1}, with {@code view_distance} 2 in every stock conf. The teleport bubbles a character's client is sent are those
     * within it.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/entity/Mob.java#L367-L372">Mob.withinRange</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/Point.java#L210-L217">Point.withinRange</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/default.conf#L103">default.conf: view_distance</a>
     */
    public static final int MOB_VIEW = 15;

    /** The characters' names as {@link ChatLine#name} folds them. */
    private final Set<String> owned;

    /** The scope of a session owning the characters named {@code characters}. */
    public OwnerScope(Collection<String> characters) {
        Set<String> names = new HashSet<>();
        for (String c : characters) {
            names.add(ChatLine.name(c));
        }
        this.owned = Set.copyOf(names);
    }

    /** The characters' names as {@link ChatLine#name} folds them. */
    Set<String> names() {
        return owned;
    }

    /** Whether {@code name} is one of the characters owned. */
    public boolean owns(@Nullable Object name) {
        return name instanceof String s && owned.contains(ChatLine.name(s));
    }

    /** Whether the player of a {@code players} row of the feed's is one of the characters owned. */
    public boolean ownsRow(List<@Nullable Object> row) {
        return row.size() > WorldWire.NAME && owns(row.get(WorldWire.NAME));
    }

    @Override
    public @Nullable List<@Nullable Object> row(String cls, List<@Nullable Object> row) {
        return ViewScope.PUBLIC.row(cls, row);
    }

    /** The lines that reach a character owned. */
    @Override
    public boolean hears(ChatLine line, @Nullable List<@Nullable Object> sender) {
        return line.reaches(owned);
    }

    @Override
    public boolean distant(ChatLine line) {
        return false;
    }

    @Override
    public ViewScope rows() {
        return this;
    }

    @Override
    public boolean details(List<@Nullable Object> row) {
        return ownsRow(row);
    }

    @Override
    public WorldWire.@Nullable Bubble bubble(List<WorldWire.Bubble> records) {
        return ViewScope.PUBLIC.bubble(records);
    }

    @Override
    public List<WorldWire.TickTime> ticks(List<WorldWire.TickTime> ticks) {
        return List.of();
    }

    @Override
    public List<WorldWire.Memory> memory(List<WorldWire.Memory> memory) {
        return List.of();
    }

    @Override
    public @Nullable Map<String, Object> listing(FeedWorld world) {
        return ViewScope.PUBLIC.listing(world);
    }

    @Override
    public boolean ownIds(String cls) {
        return ViewScope.PUBLIC.ownIds(cls);
    }
}
