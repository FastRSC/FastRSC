package openrsc.nav.transports;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.bot.api.cache.CacheValues;
import openrsc.bot.api.eligibility.AccountFacts;
import openrsc.bot.api.quest.QuestId;
import openrsc.bot.api.stats.Skill;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.data.ItemId;
import openrsc.gamedata.geometry.Point;
import openrsc.nav.LoadoutSpec;
import openrsc.nav.NavPolicy;
import openrsc.nav.PlanRequest;
import openrsc.nav.PlanResult;
import openrsc.nav.RealDefs;
import openrsc.nav.Route;
import openrsc.nav.Transport;
import openrsc.nav.eligibility.RouteContext;
import openrsc.nav.planner.InputsProbeBot;
import org.junit.jupiter.api.Test;

class OldBridgeArrowFareTest {

    private static final ServerData ENV = RealDefs.serverData();

    private static final Point ARDOUGNE = Point.of(613, 593);

    private static final Point PAST_BRIDGE = Point.of(709, 3420);

    private static final LoadoutSpec KIT = new LoadoutSpec(List.of(
            new LoadoutSpec.Item(ItemId.SHORTBOW, 1, 1, 1, false), new LoadoutSpec.Item(ItemId.ROPE, 1, 1, 1, false)));

    @Test
    void exactlyThreeBankedArrowsAreDrawnAndNoneOfTheChainArrives() {
        Route route = assertInstanceOf(PlanResult.Planned.class, plan(Map.of(ItemId.BRONZE_ARROWS.id(), 10)))
                .route();
        Route.BankStop stop = null;
        Route.Hop crossing = null;
        Route.Arrive arrive = null;
        for (Route.Step s : route.steps()) {
            if (s instanceof Route.BankStop b && crossing == null) {
                stop = b;
            } else if (s instanceof Route.Hop h && h.transport().startsWith("UNDERGROUND_PASS_OLD_BRIDGE")) {
                crossing = h;
            } else if (s instanceof Route.Arrive a) {
                arrive = a;
            }
        }
        assertTrue(stop != null, "a bank stop before the bridge: " + route.steps());
        assertEquals(
                UndergroundPassOldBridgeTransport.LIT_ARROWS,
                stop.leaving().count(ItemId.BRONZE_ARROWS.id()),
                "it draws exactly three of the ten: " + stop);
        assertTrue(crossing != null, "the crossing: " + route.steps());
        assertEquals(Point.of(702, 3421), crossing.entry(), "from Koftik's floor, where the cloth and fire are");
        assertEquals(Map.of(ItemId.BRONZE_ARROWS.id(), 3L), crossing.fare(), "three arrows are the fare: " + crossing);
        assertTrue(arrive != null, "it arrives: " + route.steps());
        for (int id :
                new int[] {ItemId.BRONZE_ARROWS.id(), ItemId.LIT_ARROW.id(), ItemId.ARROW.id(), ItemId.DAMP_CLOTH.id()
                }) {
            assertEquals(0, arrive.pack().count(id), "with none of the chain: " + ItemId.nameOf(id));
        }
    }

    @Test
    void twoArrowsAreNoFare() {
        assertFalse(
                plan(Map.of(ItemId.BRONZE_ARROWS.id(), 2)) instanceof PlanResult.Planned,
                "two banked: the crossing makes three, so nothing crosses");
    }

    @Test
    void noArrowsAnywhereIsAnHonestNoRoute() {
        assertFalse(plan(Map.of()) instanceof PlanResult.Planned, "no arrow carried or banked: nothing crosses");
    }

    /** The gate opens on three arrows of one kind, and the fare is three of the first such kind. */
    @Test
    void theGateAndTheFareAgreeOnThreeOfOneKind() {
        int bronze = ItemId.BRONZE_ARROWS.id();
        int iron = ItemId.IRON_ARROWS.id();
        assertCrossing(Map.of(bronze, 2, iron, 2), null);
        assertCrossing(Map.of(bronze, 1), null);
        assertCrossing(Map.of(iron, 3), iron);
        assertCrossing(Map.of(bronze, 2, iron, 3), iron);
        assertCrossing(Map.of(bronze, 3, iron, 50), bronze);
        assertCrossing(Map.of(bronze, 10), bronze);
    }

    /**
     * Past three of one kind carried, a kind carried with three owned beats an earlier kind owned, so the stop
     * tops up what is carried.
     */
    @Test
    void aKindCarriedWithThreeOwnedBeatsAnEarlierKindBanked() {
        int bronze = ItemId.BRONZE_ARROWS.id();
        int iron = ItemId.IRON_ARROWS.id();
        Map<Integer, Integer> banked = Map.of(iron, 50, bronze, 50);
        assertEquals(List.of(new Transport.Consumed(iron, 3)), bridge().consumes(holder(Map.of(iron, 1), banked)));
        assertEquals(
                List.of(new Transport.Consumed(bronze, 3)),
                bridge().consumes(holder(Map.of(iron, 1, bronze, 3), banked)),
                "three carried come first");
        assertEquals(
                List.of(new Transport.Consumed(bronze, 3)),
                bridge().consumes(holder(Map.of(), banked)),
                "none carried: the first kind owned");
        assertEquals(
                List.of(new Transport.Consumed(bronze, 3)),
                bridge().consumes(holder(Map.of(iron, 1), Map.of(bronze, 50))),
                "the iron carried is not three owned");

        Route route = assertInstanceOf(PlanResult.Planned.class, plan(Map.of(iron, 1), banked))
                .route();
        Route.Hop crossing = route.steps().stream()
                .filter(st -> st instanceof Route.Hop h && h.transport().startsWith("UNDERGROUND_PASS_OLD_BRIDGE"))
                .map(Route.Hop.class::cast)
                .findFirst()
                .orElseThrow(() -> new AssertionError("the crossing: " + route.steps()));
        assertEquals(Map.of(iron, 3L), crossing.fare(), route.toString());
        assertEquals(3, crossing.pack().count(iron), "the stop drew two iron: " + route);
        assertEquals(0, crossing.pack().count(bronze), "and no bronze: " + route);
    }

    @Test
    void theFareIsOwnedAsThreeOfOneKindOrAChainUnderWay() {
        int bronze = ItemId.BRONZE_ARROWS.id();
        int iron = ItemId.IRON_ARROWS.id();
        assertFalse(UndergroundPassOldBridgeTransport.fareOwned(holder(Map.of(bronze, 2), Map.of(iron, 2))));
        assertTrue(UndergroundPassOldBridgeTransport.fareOwned(holder(Map.of(bronze, 2), Map.of(bronze, 1))));
        assertTrue(UndergroundPassOldBridgeTransport.fareOwned(holder(Map.of(ItemId.LIT_ARROW.id(), 1), Map.of())));
        assertTrue(UndergroundPassOldBridgeTransport.fareOwned(holder(Map.of(ItemId.DAMP_CLOTH.id(), 1), Map.of())));
    }

    private static void assertCrossing(Map<Integer, Integer> arrows, Integer paid) {
        Map<Integer, Integer> pack = new LinkedHashMap<>(arrows);
        pack.put(ItemId.SHORTBOW.id(), 1);
        AccountFacts bot = holder(pack, Map.of());
        Transport bridge = bridge();
        boolean open = bridge.prereq().test(new RouteContext(bot, NavPolicy.DEFAULT, ENV));
        assertEquals(paid != null, open, "the gate for " + arrows);
        if (paid != null) {
            assertEquals(
                    List.of(new Transport.Consumed(paid, UndergroundPassOldBridgeTransport.LIT_ARROWS)),
                    bridge.consumes(bot),
                    "the fare for " + arrows);
        }
    }

    private static Transport bridge() {
        return RealDefs.pathfinder().transports().stream()
                .filter(UndergroundPassOldBridgeTransport.class::isInstance)
                .findFirst()
                .orElseThrow();
    }

    private static AccountFacts holder(Map<Integer, Integer> pack, Map<Integer, Integer> bank) {
        Map<Integer, Integer> quests = new LinkedHashMap<>();
        quests.put(QuestId.BIOHAZARD.id(), -1);
        quests.put(QuestId.UNDERGROUND_PASS.id(), 2);
        return new InputsProbeBot(ENV, Map.of(Skill.RANGED, 40), pack, Set.of(), bank, quests, CacheValues.EMPTY);
    }

    private static PlanResult plan(Map<Integer, Integer> bank) {
        return plan(Map.of(), bank);
    }

    private static PlanResult plan(Map<Integer, Integer> carried, Map<Integer, Integer> bank) {
        Map<Integer, Integer> quests = new LinkedHashMap<>();
        for (QuestId q : QuestId.values()) {
            quests.put(q.id(), 0);
        }
        quests.put(QuestId.BIOHAZARD.id(), -1);
        quests.put(QuestId.UNDERGROUND_PASS.id(), 2); // the stage the crossing asks for
        Map<Integer, Integer> pack = new LinkedHashMap<>(carried);
        pack.put(ItemId.SHORTBOW.id(), 1);
        pack.put(ItemId.ROPE.id(), 1);
        InputsProbeBot holdings = new InputsProbeBot(ENV, Map.of(), pack, Set.of(), bank, quests, CacheValues.EMPTY);
        AccountFacts bot = new AccountFacts.Snapshot(
                ENV, holdings.inventory(), holdings.bank(), holdings.stats(), holdings.quests(), ARDOUGNE);
        return RealDefs.pathfinder().nav().plan(new PlanRequest(bot, ARDOUGNE, PAST_BRIDGE, KIT, NavPolicy.DEFAULT));
    }
}
