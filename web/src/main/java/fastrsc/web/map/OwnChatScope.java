package fastrsc.web.map;

import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;

/**
 * {@code rows}' scope in all but its chat, which is that of a viewer whose own characters are {@code own} (names as
 * {@link ChatLine#name} folds them): with {@code everyLine}, each line {@code rows} hears, those that reach none of
 * them ({@link ChatLine#reaches}) marked {@link #distant}, and every line that reaches them, which {@code rows} may not
 * hear (a private line to a staff member who reads no others'); without, only the lines that reach them, unmarked. Two
 * such scopes of the same arguments are equal, so their viewers share each frame.
 */
record OwnChatScope(ViewScope rows, Set<String> own, boolean everyLine) implements ViewScope {

    OwnChatScope {
        Set<String> folded = new HashSet<>();
        for (String n : own) {
            folded.add(ChatLine.name(n));
        }
        own = Set.copyOf(folded);
    }

    @Override
    public @Nullable List<@Nullable Object> row(String cls, List<@Nullable Object> row) {
        return rows.row(cls, row);
    }

    @Override
    public boolean hears(ChatLine line, @Nullable List<@Nullable Object> sender) {
        return line.reaches(own) || (everyLine && rows.hears(line, sender));
    }

    @Override
    public boolean distant(ChatLine line) {
        return everyLine && !line.reaches(own);
    }

    @Override
    public WorldWire.@Nullable Bubble bubble(List<WorldWire.Bubble> records) {
        return rows.bubble(records);
    }

    @Override
    public List<WorldWire.TickTime> ticks(List<WorldWire.TickTime> ticks) {
        return rows.ticks(ticks);
    }

    @Override
    public List<WorldWire.Memory> memory(List<WorldWire.Memory> memory) {
        return rows.memory(memory);
    }

    @Override
    public @Nullable Map<String, Object> listing(FeedWorld world) {
        return rows.listing(world);
    }

    @Override
    public boolean ownIds(String cls) {
        return rows.ownIds(cls);
    }

    @Override
    public boolean details(List<@Nullable Object> row) {
        return rows.details(row);
    }

    // The audience's pool resights its scope; this one's rows are that one's.
    @Override
    public Map<String, Set<Long>> resight(FeedWorld world) {
        return Map.of();
    }
}
