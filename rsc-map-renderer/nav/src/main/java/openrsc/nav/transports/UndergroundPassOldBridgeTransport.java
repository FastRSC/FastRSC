package openrsc.nav.transports;

import static openrsc.nav.transports.spec.Rows.level;

import java.util.ArrayList;
import java.util.List;
import openrsc.bot.api.container.Inventory;
import openrsc.bot.api.eligibility.AccountFacts;
import openrsc.bot.api.quest.QuestId;
import openrsc.bot.api.stats.Skill;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.data.ItemId;
import openrsc.gamedata.data.NpcId;
import openrsc.gamedata.data.SceneryId;
import openrsc.gamedata.geometry.Point;
import openrsc.nav.Transport;
import openrsc.nav.eligibility.EligibilityInputs.Fact;
import openrsc.nav.eligibility.Kit;
import openrsc.nav.eligibility.Prereq;

/**
 * The Underground Pass old bridge, brought down with a lit arrow, as one crossing from Koftik's floor
 * to the far side, played by a hand-written script. Its fare is {@link #LIT_ARROWS} plain arrows of one
 * kind, the first of {@link Kit#ARROWS} carried that many of, else the first carried and owned that many of,
 * else the first owned that many of, each made into a lit arrow one at a time: Koftik gives a damp cloth
 * only while none is carried, the cloth wrapped round an arrow makes one wrapped arrow, and the fire lights
 * it. The shot needs a bow, current Ranged 25 and the {@link #LEDGE} tile; it spends the lit arrow and
 * misses one time in five, whatever the level. A hit lowers the bridge for 10 seconds and moves the player across.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassKoftik.java#L155">UndergroundPassKoftik.onTalkNpc</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L42">UndergroundPassMechanismMap1.onUseInv</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L67">UndergroundPassMechanismMap1.onUseLoc</a>
 */
public final class UndergroundPassOldBridgeTransport implements Transport, DeclarativeTransport {

    public static final EngageSpec ENGAGE = EngageSpec.bespoke(EngageSpec.BespokeScript.UNDERGROUND_PASS_OLD_BRIDGE);

    /** The lit arrows one crossing makes: a shot and two retries. */
    public static final int LIT_ARROWS = 3;

    /**
     * The free inventory slots the arrow chain needs at its peak, from none of it carried: the next
     * cloth beside the stack of lit arrows.
     */
    public static final int PEAK_ROOM = 2;

    public static final int BRIDGE_ID = 726;
    /** The lowered bridge, on the same tile for 10 seconds after a hit. */
    public static final int BRIDGE_DOWN_ID = 727;

    public static final Point BRIDGE = Point.of(704, 3417);
    /** The tile the script shoots from; the shot has effect only from {@code y == 3417} or {@code x >= 701}. */
    public static final Point LEDGE = Point.of(703, 3417);

    public static final Point LANDING = Point.of(709, 3420);
    private static final Point FLOOR = Point.of(702, 3421);

    public static final int FIRE_ID = SceneryId.FIRE.id();
    public static final Point FIRE = Point.of(701, 3420);
    public static final int KOFTIK_ID = NpcId.KOFTIK_CAVE1.id();
    /** The answer to Koftik's menu at quest stage 2; at later stages he gives the cloth without one. */
    public static final String KOFTIK_ANSWER = "not to worry";

    private static final int LIT = ItemId.LIT_ARROW.id();
    private static final int WRAPPED = ItemId.ARROW.id();
    private static final int CLOTH = ItemId.DAMP_CLOTH.id();

    private static final Prereq CROSSES = Prereq.all(
            level(Skill.RANGED, 25),
            Kit.BOW_GATE,
            Prereq.fact(Fact.questAtLeast(QuestId.UNDERGROUND_PASS.id(), 2)),
            // The server wraps any item whose name contains "arrows", which every kind's does.
            // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L31
            Prereq.named(
                    "three arrows of one kind",
                    Prereq.any(Kit.ARROWS.stream()
                            .map(a -> Prereq.fact(Fact.carriedAtLeast(a.id(), LIT_ARROWS)))
                            .toArray(Prereq[]::new))),
            Prereq.fact(Fact.roomFor(CLOTH, PEAK_ROOM)));

    private static final int COST = 560;

    private static final List<Fare> FARES = clauses();

    private String name;
    private String placementId;

    /** The crossing as declared by constant {@code id}, or none when the world has no old bridge. */
    public static List<Transport> forWorld(ServerData env, String id) {
        boolean placed = env.sceneryLocs().stream()
                .anyMatch(l -> l.id() == BRIDGE_ID
                        && l.pos().x() == BRIDGE.x()
                        && l.pos().y() == BRIDGE.y());
        if (!placed) {
            return List.of();
        }
        return List.of(new UndergroundPassOldBridgeTransport().withPlacement(id));
    }

    /**
     * The free slots the chain still needs from {@code pack} part-way through it: 0 once three arrows
     * are lit, or once some are lit and a cloth or wrapped arrow is carried; else 1 once any link of
     * the chain is carried; else {@link #PEAK_ROOM}.
     */
    public static int roomWanted(Inventory pack) {
        long lit = pack.count(LIT);
        boolean link = pack.count(WRAPPED) > 0 || pack.count(CLOTH) > 0;
        if (lit >= LIT_ARROWS || (lit > 0 && link)) {
            return 0;
        }
        return lit > 0 || link ? 1 : PEAK_ROOM;
    }

    @Override
    public Prereq prereq() {
        return CROSSES;
    }

    @Override
    public List<Fare> fares() {
        return FARES;
    }

    // Three of the first kind at the first tier any kind reaches: carried, then carried and owned (a stop
    // draws the rest), then owned. Each tier holds wherever the one before it does, so a clause need only
    // rule out the tier before for every kind, and its own for the kinds ahead.
    private static List<Fare> clauses() {
        List<Fare> out = new ArrayList<>(3 * Kit.ARROWS.size());
        for (int tier = 0; tier < 3; tier++) {
            List<Prereq> when = new ArrayList<>();
            for (int j = 0; tier > 0 && j < Kit.ARROWS.size(); j++) {
                when.add(notAt(tier - 1, Kit.ARROWS.get(j).id()));
            }
            for (ItemId arrows : Kit.ARROWS) {
                List<Prereq> clause = new ArrayList<>(when);
                clause.add(at(tier, arrows.id()));
                out.add(new Fare(Prereq.all(clause.toArray(Prereq[]::new)), new Consumed(arrows, LIT_ARROWS)));
                when.add(notAt(tier, arrows.id()));
            }
        }
        return List.copyOf(out);
    }

    private static Prereq at(int tier, int arrows) {
        return switch (tier) {
            case 0 -> Prereq.fact(Fact.carriedAtLeast(arrows, LIT_ARROWS));
            case 1 ->
                Prereq.all(
                        Prereq.fact(Fact.carriedAtLeast(arrows, 1)),
                        Prereq.fact(Fact.ownedAtLeast(arrows, LIT_ARROWS)));
            default -> Prereq.fact(Fact.ownedAtLeast(arrows, LIT_ARROWS));
        };
    }

    private static Prereq notAt(int tier, int arrows) {
        return switch (tier) {
            case 0 -> Prereq.notFact(Fact.carriedAtLeast(arrows, LIT_ARROWS));
            case 1 ->
                Prereq.any(
                        Prereq.notFact(Fact.carriedAtLeast(arrows, 1)),
                        Prereq.notFact(Fact.ownedAtLeast(arrows, LIT_ARROWS)));
            default -> Prereq.notFact(Fact.ownedAtLeast(arrows, LIT_ARROWS));
        };
    }

    /**
     * Whether {@code account} holds a crossing's fare: a chain already under way, or {@link #LIT_ARROWS}
     * arrows of one kind, carried or banked.
     */
    public static boolean fareOwned(AccountFacts account) {
        Inventory pack = account.inventory();
        if (pack.count(LIT) > 0 || pack.count(WRAPPED) > 0 || pack.count(CLOTH) > 0) {
            return true;
        }
        for (ItemId a : Kit.ARROWS) {
            if (pack.count(a.id()) + account.bank().count(a.id()) >= LIT_ARROWS) {
                return true;
            }
        }
        return false;
    }

    @Override
    public boolean isEntry(int x, int y) {
        return x == FLOOR.x() && y == FLOOR.y();
    }

    @Override
    public List<Point> entries() {
        return List.of(FLOOR);
    }

    @Override
    public Point destinationFrom(Point from) {
        return LANDING;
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

    public UndergroundPassOldBridgeTransport withPlacement(String id) {
        this.placementId = id;
        return this;
    }

    @Override
    public String costOverrideKey() {
        return placementId != null ? placementId : name;
    }
}
