package openrsc.nav.transports;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.bot.api.cache.CacheValues;
import openrsc.bot.api.eligibility.AccountFacts;
import openrsc.bot.api.quest.QuestId;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.data.ItemId;
import openrsc.gamedata.data.SceneryId;
import openrsc.nav.Charge;
import openrsc.nav.NavPolicy;
import openrsc.nav.RealDefs;
import openrsc.nav.Transport;
import openrsc.nav.Transport.Consumed;
import openrsc.nav.Transport.Fare;
import openrsc.nav.eligibility.EligibilityInputs.Fact;
import openrsc.nav.eligibility.Prereq;
import openrsc.nav.eligibility.RouteContext;
import openrsc.nav.planner.InputsProbeBot;
import org.junit.jupiter.api.Test;

/** A fare is its clauses: what each spends while its condition holds over the account, summed. */
class FareClausesTest {

    private static final ServerData ENV = RealDefs.serverData();

    @Test
    void theClausesThatHoldAreSummedPerIdInTheOrderNamed() {
        Transport t = new Clauses(List.of(
                Fare.always(new Consumed(ItemId.COINS, 5)),
                new Fare(Prereq.fact(Fact.carriedAtLeast(ItemId.ROPE.id(), 1)), new Consumed(ItemId.ROPE, 1)),
                Fare.always(new Consumed(Charge.DRAGONSTONE_AMULET, 1)),
                Fare.always(new Consumed(ItemId.COINS, 2))));
        assertEquals(
                List.of(new Consumed(ItemId.COINS, 7), new Consumed(Charge.DRAGONSTONE_AMULET, 1)),
                t.consumes(account(Map.of(), Map.of(), CacheValues.EMPTY)));
        assertEquals(
                List.of(
                        new Consumed(ItemId.COINS, 7),
                        new Consumed(ItemId.ROPE, 1),
                        new Consumed(Charge.DRAGONSTONE_AMULET, 1)),
                t.consumes(account(Map.of(ItemId.ROPE.id(), 1), Map.of(), CacheValues.EMPTY)));
    }

    @Test
    void aConditionMayNotReadThePolicy() {
        for (Fact f : List.of(Fact.teleportSpellsAllowed(), Fact.teleportJewelleryAllowed())) {
            assertThrows(IllegalArgumentException.class, () -> new Fare(Prereq.fact(f), new Consumed(ItemId.COINS, 1)));
        }
    }

    @Test
    void theAlKharidTollIsTenCoinsUntilPrinceAliIsAtStageThree() {
        Transport toll = AlKharidGateTransport.tollWestward();
        List<Consumed> ten = List.of(new Consumed(ItemId.COINS, 10));
        assertEquals(
                ten, toll.consumes(account(Map.of(), Map.of(QuestId.PRINCE_ALI_RESCUE.id(), 0), CacheValues.EMPTY)));
        assertEquals(
                ten, toll.consumes(account(Map.of(), Map.of(QuestId.PRINCE_ALI_RESCUE.id(), 2), CacheValues.EMPTY)));
        assertEquals(
                List.of(),
                toll.consumes(account(Map.of(), Map.of(QuestId.PRINCE_ALI_RESCUE.id(), 3), CacheValues.EMPTY)));
        assertEquals(
                List.of(),
                toll.consumes(account(Map.of(), Map.of(QuestId.PRINCE_ALI_RESCUE.id(), -1), CacheValues.EMPTY)));
        assertTrue(AlKharidGateTransport.freeWestward().fares().isEmpty());
    }

    @Test
    void theStatueSpendsARuneForEachStandStillWithoutOne() {
        Transport statue = only(BaxtorianStatueTransport.class);
        Map<String, Boolean> placed = new HashMap<>();
        for (SceneryId stand : BaxtorianStatueTransport.STANDS) {
            placed.put(BaxtorianStatueTransport.cacheKey(stand, ItemId.AIR_RUNE), true);
        }
        placed.put(BaxtorianStatueTransport.cacheKey(BaxtorianStatueTransport.STANDS.get(0), ItemId.WATER_RUNE), true);
        CacheValues cache = new CacheValues(placed, Map.of());
        assertEquals(
                List.of(new Consumed(ItemId.WATER_RUNE, 5), new Consumed(ItemId.EARTH_RUNE, 6)),
                statue.consumes(account(Map.of(), Map.of(), cache)));
        for (ItemId rune : BaxtorianStatueTransport.RUNES) {
            long spent = statue.consumes(account(Map.of(), Map.of(), cache)).stream()
                    .filter(c -> c.id() == rune.id())
                    .mapToLong(Consumed::count)
                    .sum();
            assertEquals(BaxtorianStatueTransport.missing(cache, rune), spent, rune.name());
        }
    }

    @Test
    void theRopeDownSpendsARopeOnlyUntilTheBeamIsTied() {
        List<Transport> roping = RealDefs.pathfinder(RealDefs.COLESLAW).transports().stream()
                .filter(t -> t instanceof ViyeldiRopeDownTransport && !t.fares().isEmpty())
                .toList();
        assertFalse(roping.isEmpty(), "a world that keeps post-quest regions open ties the rope");
        for (Transport t : roping) {
            assertEquals(
                    List.of(new Consumed(ItemId.ROPE, 1)), t.consumes(account(Map.of(), Map.of(), CacheValues.EMPTY)));
            CacheValues tied = new CacheValues(Map.of(ViyeldiRopeDownTransport.BEAM_KEY, true), Map.of());
            assertEquals(List.of(), t.consumes(account(Map.of(), Map.of(), tied)), t.name());
        }
    }

    @Test
    void aDragonstoneRubSpendsOneChargeAndNoItem() {
        List<Transport> rubs = RealDefs.pathfinder().transports().stream()
                .filter(t -> t.name().startsWith("DRAGONSTONE_AMULET_"))
                .toList();
        assertEquals(4, rubs.size(), rubs.toString());
        for (Transport t : rubs) {
            assertEquals(
                    List.of(new Consumed(Charge.DRAGONSTONE_AMULET, 1)),
                    t.consumes(account(Map.of(ItemId.CHARGED_DRAGONSTONE_AMULET.id(), 1), Map.of(), CacheValues.EMPTY)),
                    t.name());
        }
    }

    /** The pickup needs a slot for the nightshade, carried one or not, and spends none: the guard's is the one it takes. */
    @Test
    void theNightshadePickupWantsRoomForOneAndHasNoFare() {
        List<Transport> pickups = RealDefs.pathfinder(RealDefs.COLESLAW).transports().stream()
                .filter(NightshadePickupTransport.class::isInstance)
                .toList();
        assertFalse(pickups.isEmpty());
        ServerData coleslaw = RealDefs.serverData(RealDefs.COLESLAW);
        Map<Integer, Integer> quests = Map.of(QuestId.WATCHTOWER.id(), -1);
        Map<Integer, Integer> carrying = Map.of(ItemId.NIGHTSHADE.id(), 1);
        Map<Integer, Integer> full = Map.of(ItemId.LOGS.id(), 30);
        for (Transport t : pickups) {
            assertTrue(t.fares().isEmpty(), t.name());
            assertTrue(t.prereq().test(ctx(coleslaw, Map.of(), quests)), t.name());
            assertTrue(t.prereq().test(ctx(coleslaw, carrying, quests)), "one carried still picks up: " + t.name());
            assertFalse(t.prereq().test(ctx(coleslaw, full, quests)), "no room: " + t.name());
        }
    }

    private static RouteContext ctx(ServerData env, Map<Integer, Integer> pack, Map<Integer, Integer> quests) {
        AccountFacts a = new InputsProbeBot(env, Map.of(), pack, Set.of(), Map.of(), quests, CacheValues.EMPTY);
        return new RouteContext(a, NavPolicy.DEFAULT, env);
    }

    private static Transport only(Class<?> kind) {
        List<Transport> of = RealDefs.pathfinder().transports().stream()
                .filter(kind::isInstance)
                .toList();
        assertFalse(of.isEmpty(), kind.getSimpleName());
        return of.get(0);
    }

    private static AccountFacts account(Map<Integer, Integer> pack, Map<Integer, Integer> quests, CacheValues cache) {
        return new InputsProbeBot(ENV, Map.of(), pack, Set.of(), Map.of(), quests, cache);
    }

    private record Clauses(List<Fare> fares) implements Transport {
        @Override
        public boolean isEntry(int x, int y) {
            return false;
        }

        @Override
        public List<openrsc.gamedata.geometry.Point> entries() {
            return List.of();
        }

        @Override
        public openrsc.gamedata.geometry.Point destinationFrom(openrsc.gamedata.geometry.Point from) {
            return from;
        }

        @Override
        public int cost() {
            return 0;
        }

        @Override
        public String name() {
            return "CLAUSES";
        }
    }
}
