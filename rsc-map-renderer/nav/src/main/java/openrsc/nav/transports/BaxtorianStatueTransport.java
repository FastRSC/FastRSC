package openrsc.nav.transports;

import static openrsc.nav.transports.spec.Rows.to;
import static openrsc.nav.transports.spec.Rows.usesItem;
import static openrsc.nav.transports.spec.SceneryObstacle.obstacleAnywhere;

import java.util.ArrayList;
import java.util.List;
import openrsc.bot.api.cache.CacheValues;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.data.ItemId;
import openrsc.gamedata.data.SceneryId;
import openrsc.gamedata.geometry.Point;
import openrsc.nav.Transport;
import openrsc.nav.eligibility.EligibilityInputs.Fact;
import openrsc.nav.eligibility.Prereq;

/**
 * Glarial's amulet used on her statue in the Baxtorian cave, played by a hand-written script that
 * first lays an air, a water and an earth rune on each of the six stands ({@link #STANDS}). A rune
 * used on a stand is spent and stored under {@link #cacheKey}; one used on a stand that already
 * holds its kind is kept. Jagex's server, and fastrsc, open the statue only once all 18 are placed,
 * and fastrsc's quest reward clears them. Upstream's own test never runs, so there the amulet alone
 * opens it, and placing the runes costs nothing more.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/quests/members/Waterfall_Quest.java#L781-L796">Waterfall_Quest.onUseLoc, the stands</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/quests/members/Waterfall_Quest.java#L797-L819">Waterfall_Quest.onUseLoc, the statue</a>
 */
public final class BaxtorianStatueTransport implements Transport, DeclarativeTransport {

    public static final EngageSpec ENGAGE = EngageSpec.bespoke(EngageSpec.BespokeScript.BAXTORIAN_STATUE);

    public static final int STATUE_ID = SceneryId.STATUE_OF_GLARIAL.id();

    public static final List<SceneryId> STANDS = List.of(
            SceneryId.STONE_STAND_WATERFALL,
            SceneryId.STONE_STAND_WATERFALL2,
            SceneryId.STONE_STAND_WATERFALL3,
            SceneryId.STONE_STAND_WATERFALL4,
            SceneryId.STONE_STAND_WATERFALL5,
            SceneryId.STONE_STAND_WATERFALL6);

    public static final List<ItemId> RUNES = List.of(ItemId.AIR_RUNE, ItemId.WATER_RUNE, ItemId.EARTH_RUNE);

    public static final ItemId AMULET = ItemId.GLARIALS_AMULET;

    private static final List<Fare> FARES = clauses();

    private static final Point LANDING = Point.of(647, 3267);

    private static final int COST = 100;

    private String name;
    private String placementId;

    private final Point statue;
    private final List<Point> entries;

    /** One crossing per placement of the statue with a tile that reaches the landing only through it. */
    public static List<Transport> forWorld(ServerData env, String id) {
        List<Transport> out = new ArrayList<>();
        for (Transport arm : obstacleAnywhere(STATUE_ID, to(LANDING.x(), LANDING.y()), COST, usesItem(AMULET.id(), 0))
                .expand(env, id)) {
            out.add(new BaxtorianStatueTransport(arm.sceneryAnchor(), arm.entries()).withPlacement(id));
        }
        return out;
    }

    BaxtorianStatueTransport(Point statue, List<Point> entries) {
        this.statue = statue;
        this.entries = List.copyOf(entries);
    }

    /** The server's cache key for a rune of {@code rune}'s kind on {@code stand}. */
    public static String cacheKey(SceneryId stand, ItemId rune) {
        return "waterfall_" + stand.id() + "_" + rune.id();
    }

    public static boolean placed(CacheValues values, SceneryId stand, ItemId rune) {
        return values.bool(cacheKey(stand, rune), false);
    }

    private static List<Fare> clauses() {
        List<Fare> out = new ArrayList<>(RUNES.size() * STANDS.size());
        for (ItemId rune : RUNES) {
            for (SceneryId stand : STANDS) {
                out.add(new Fare(Prereq.fact(Fact.cacheBool(cacheKey(stand, rune), false)), new Consumed(rune, 1)));
            }
        }
        return List.copyOf(out);
    }

    /** How many stands still want a rune of {@code rune}'s kind: 0 to 6. */
    public static int missing(CacheValues values, ItemId rune) {
        int n = 0;
        for (SceneryId stand : STANDS) {
            if (!placed(values, stand, rune)) {
                n++;
            }
        }
        return n;
    }

    // The amulet and a full set of runes: the most one crossing spends, whatever the stands already hold.
    @Override
    public Prereq prereq() {
        List<Prereq> carried = new ArrayList<>(RUNES.size() + 1);
        carried.add(Prereq.fact(Fact.carriedAtLeast(AMULET.id(), 1)));
        for (ItemId rune : RUNES) {
            carried.add(Prereq.fact(Fact.carriedAtLeast(rune.id(), STANDS.size())));
        }
        return Prereq.all(carried.toArray(new Prereq[0]));
    }

    // A rune for each stand that still lacks one of its kind: what the server has placed stays.
    @Override
    public List<Fare> fares() {
        return FARES;
    }

    @Override
    public boolean isEntry(int x, int y) {
        for (Point e : entries) {
            if (e.x() == x && e.y() == y) {
                return true;
            }
        }
        return false;
    }

    @Override
    public List<Point> entries() {
        return entries;
    }

    @Override
    public Point destinationFrom(Point from) {
        return LANDING;
    }

    @Override
    public Point sceneryAnchor() {
        return statue;
    }

    @Override
    public int cost() {
        return COST;
    }

    @Override
    public EngageSpec engageSpec() {
        return ENGAGE;
    }

    @Override
    public String name() {
        return name;
    }

    @Override
    public void assignName(String name) {
        this.name = name;
    }

    public BaxtorianStatueTransport withPlacement(String id) {
        this.placementId = id;
        return this;
    }

    @Override
    public String costOverrideKey() {
        return placementId != null ? placementId : name;
    }
}
