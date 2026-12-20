package openrsc.nav.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.bot.api.cache.CacheValues;
import openrsc.bot.api.eligibility.AccountFacts;
import openrsc.gamedata.data.ItemId;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.geometry.Rect;
import openrsc.nav.Charge;
import openrsc.nav.LoadoutSpec;
import openrsc.nav.NavPolicy;
import openrsc.nav.Pathfinder;
import openrsc.nav.PlanRequest;
import openrsc.nav.PlanResult;
import openrsc.nav.RealDefs;
import openrsc.nav.Route;
import openrsc.nav.Transport;
import openrsc.nav.planner.InputsProbeBot;
import org.junit.jupiter.api.Test;

/**
 * A rub of the dragonstone amulet spends one of its charges, which the account holds as four an amulet less the
 * rubs {@code charged_ds_amulet} counts: a route never rubs more than that, and the amulet stays in the pack.
 */
class DragonstoneChargeTest {

    private static final int AMULET = ItemId.CHARGED_DRAGONSTONE_AMULET.id();
    private static final int CHARGE = Charge.DRAGONSTONE_AMULET.id();
    private static final Point LUMBRIDGE = Point.of(120, 648);
    private static final Rect KARAMJA = Rect.of(358, 694, 362, 698);
    private static final NavPolicy RUBS = new NavPolicy(NavPolicy.DEFAULT.danger(), false, true, Map.of(), false);

    @Test
    void aRubIsOneChargeAndTheAmuletStays() {
        Route route = assertInstanceOf(
                        PlanResult.Planned.class,
                        RealDefs.pathfinder()
                                .nav()
                                .plan(new PlanRequest(account(1, 3), LUMBRIDGE, KARAMJA, LoadoutSpec.any(), RUBS)))
                .route();
        Route.Hop rub = route.steps().stream()
                .filter(s -> s instanceof Route.Hop h && h.transport().startsWith("DRAGONSTONE_AMULET_"))
                .map(Route.Hop.class::cast)
                .findFirst()
                .orElseThrow(() -> new AssertionError("the last charge rubs to Karamja: " + route));
        assertEquals(Map.of(CHARGE, 1L), rub.fare(), route.toString());
        assertEquals(Map.of(CHARGE, 1L), route.debits(), route.toString());
        Route.Step last = route.steps().get(route.steps().size() - 1);
        assertEquals(1, last.pack().count(AMULET), "the pack keeps the amulet: " + route);
    }

    @Test
    void aRouteNeverRubsMoreThanTheChargesHeld() {
        assertNull(twoRubs(account(1, 3)), "one amulet on its last rub");
        assertNotNull(twoRubs(account(1, 2)), "one amulet with two rubs left");
        assertNotNull(twoRubs(account(1, 0)), "a fresh amulet");
        assertNotNull(twoRubs(accountUntracked(1)), "an untracked key is a fresh amulet");
        assertNotNull(twoRubs(account(2, 3)), "the other amulet's four");
        assertNull(twoRubs(account(1, 3, 1)), "a banked amulet's four are no use until a stop draws it");
        Route r = twoRubs(account(2, 3));
        assertEquals(Map.of(CHARGE, 2L), r.debits(), r.toString());
    }

    /**
     * The planner budgets charges as the route walker does, from the pack: an amulet whose charges the cache
     * says are spent pays no rub though another is banked, so the way to Karamja is the ship, its fare drawn.
     */
    @Test
    void aBankedAmuletPaysNoRubTheCarriedOneCannot() {
        AccountFacts account = new InputsProbeBot(
                RealDefs.serverData(),
                Map.of(),
                Map.of(AMULET, 1),
                Set.of(),
                Map.of(AMULET, 1, ItemId.COINS.id(), 100),
                Map.of(),
                new CacheValues(Map.of(), Map.of(Charge.DRAGONSTONE_AMULET.usesKey(), 4)));
        Route route = assertInstanceOf(
                        PlanResult.Planned.class,
                        RealDefs.pathfinder()
                                .nav()
                                .plan(new PlanRequest(account, LUMBRIDGE, KARAMJA, LoadoutSpec.any(), RUBS)))
                .route();
        for (Route.Step s : route.steps()) {
            if (s instanceof Route.Hop h) {
                assertFalse(h.transport().startsWith("DRAGONSTONE_AMULET_"), "no rub: " + route);
            }
        }
        assertFalse(route.debits().containsKey(CHARGE), route.toString());
    }

    private static Route twoRubs(AccountFacts account) {
        Pathfinder pf = RealDefs.pathfinder();
        Engine engine = (Engine) pf.nav();
        List<Engine.Waypoint> way = new ArrayList<>();
        way.add(new Engine.Waypoint.Walk(LUMBRIDGE));
        Point draynor = rub(pf, "DRAGONSTONE_AMULET_DRAYNOR", way, LUMBRIDGE);
        Point karamja = rub(pf, "DRAGONSTONE_AMULET_KARAMJA", way, draynor);
        PlanRequest request = new PlanRequest(account, LUMBRIDGE, KARAMJA, LoadoutSpec.any(), RUBS);
        return engine.assemble(request, way, 0, karamja);
    }

    private static Point rub(Pathfinder pf, String name, List<Engine.Waypoint> way, Point from) {
        for (int i = 0; i < pf.transports().size(); i++) {
            Transport t = pf.transports().get(i);
            if (t.name().equals(name)) {
                Point to = t.destinationFrom(from);
                way.add(new Engine.Waypoint.Take(i, from, to));
                way.add(new Engine.Waypoint.Walk(to));
                return to;
            }
        }
        throw new AssertionError("no " + name);
    }

    private static AccountFacts account(int amulets, int rubs) {
        return account(amulets, rubs, 0);
    }

    private static AccountFacts account(int amulets, int rubs, int banked) {
        return new InputsProbeBot(
                RealDefs.serverData(),
                Map.of(),
                Map.of(AMULET, amulets),
                Set.of(),
                Map.of(AMULET, banked),
                Map.of(),
                new CacheValues(Map.of(), Map.of(Charge.DRAGONSTONE_AMULET.usesKey(), rubs)));
    }

    private static AccountFacts accountUntracked(int amulets) {
        return new InputsProbeBot(
                RealDefs.serverData(),
                Map.of(),
                Map.of(AMULET, amulets),
                Set.of(),
                Map.of(),
                Map.of(),
                CacheValues.EMPTY);
    }
}
