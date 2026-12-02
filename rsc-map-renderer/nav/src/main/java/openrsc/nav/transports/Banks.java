package openrsc.nav.transports;

import java.util.Collections;
import java.util.EnumSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.WeakHashMap;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.data.Location;
import openrsc.gamedata.geometry.Area;
import openrsc.gamedata.geometry.Dest;
import openrsc.gamedata.geometry.Point;
import openrsc.nav.BankSite;

/**
 * The bank stops the engine plans through: one {@link BankSite} per {@link Location.Kind#BANK}
 * entry but {@link #NO_STOP}, its tile a reachable tile beside a banker (or a bank chest). A bank
 * some worlds lack, such as a custom world's guild chest, is a bank only on the worlds that have it,
 * so planning asks for one world's banks; {@link #ALL} is every bank stop of every world.
 */
public final class Banks {

    /** A stop's cost in deci-ticks: the walk up to the banker, the dialogue and the withdraw. */
    private static final int DEFAULT_COST = 80;

    /**
     * The banks no stop is planned to. McGrubor's chest opens only through him, he talks to one
     * player at a time, and {@code ::b} is refused in the guild, outside every bank area, so a crowd
     * queues on him.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/misc/WoodcuttingGuild.java#L136">WoodcuttingGuild: McGrubor opens the chest</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/NpcTalkTo.java#L62">NpcTalkTo: busy at the moment</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/commands/RegularPlayer.java#L108">RegularPlayer: ::b inside a bank</a>
     */
    public static final Set<Location> NO_STOP =
            Collections.unmodifiableSet(EnumSet.of(Location.BANK_WOODCUTTING_GUILD));

    private static final List<Location> STOPS = List.copyOf(
            Location.BANKS.stream().filter(l -> !NO_STOP.contains(l)).toList());

    // List.copyOf, which NavInputs' own copy hands back unchanged: the engine caches its cluster graph
    // by the bank list's identity, so two engines over one world share one graph.
    public static final List<BankSite> ALL = List.copyOf(STOPS.stream()
            .map(l -> new BankSite(l.label(), l.point(), costFor(l)))
            .toList());

    private static final Map<ServerData, World> WORLDS = new WeakHashMap<>();

    private record World(List<BankSite> banks, List<Point> tiles, Dest any) {
        static World of(List<BankSite> banks) {
            List<Point> tiles = List.copyOf(banks.stream().map(BankSite::tile).toList());
            return new World(banks, tiles, Dest.anyOf(tiles.toArray(new Area[0])));
        }
    }

    private static final World EVERY = World.of(ALL);

    private static World world(ServerData world) {
        synchronized (WORLDS) {
            return WORLDS.computeIfAbsent(world, w -> {
                List<Location> here = STOPS.stream().filter(l -> l.existsIn(w)).toList();
                if (here.size() == STOPS.size()) {
                    return EVERY;
                }
                return World.of(List.copyOf(ALL.stream()
                        .filter(b -> here.stream().anyMatch(l -> l.label().equals(b.name())))
                        .toList()));
            });
        }
    }

    /**
     * The banks {@code world} has, in {@link #ALL}'s order. The same list instance for every call
     * with one world. Thread-safe.
     */
    public static List<BankSite> on(ServerData world) {
        return world(world).banks();
    }

    /** The tiles of {@link #on}, in its order. */
    public static List<Point> tiles(ServerData world) {
        return world(world).tiles();
    }

    /** Any bank of {@link #on} as one goal: whichever tile is cheapest to reach. */
    public static Dest any(ServerData world) {
        return world(world).any();
    }

    private Banks() {}

    /**
     * {@code bank}'s site, whether or not a given world has it.
     *
     * @throws IllegalArgumentException when {@code bank} is not a bank, or is one of {@link #NO_STOP}
     */
    public static BankSite of(Location bank) {
        for (BankSite b : ALL) {
            if (b.name().equals(bank.label())) {
                return b;
            }
        }
        throw new IllegalArgumentException(bank + " is no bank stop");
    }

    private static int costFor(Location bank) {
        return switch (bank) {
            default -> DEFAULT_COST;
        };
    }
}
