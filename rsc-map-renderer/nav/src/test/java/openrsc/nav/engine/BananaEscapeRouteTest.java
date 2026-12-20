package openrsc.nav.engine;

import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.EnumMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.bot.api.cache.CacheValues;
import openrsc.bot.api.eligibility.AccountFacts;
import openrsc.bot.api.stats.Skill;
import openrsc.gamedata.data.ItemId;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.geometry.Rect;
import openrsc.nav.LoadoutSpec;
import openrsc.nav.NavPolicy;
import openrsc.nav.PlanRequest;
import openrsc.nav.PlanResult;
import openrsc.nav.RealDefs;
import openrsc.nav.Route;
import openrsc.nav.planner.InputsProbeBot;
import org.junit.jupiter.api.Test;

/** A bot on Karamja too poor for the ships and with no teleport still has a way off: the banana plantation. */
class BananaEscapeRouteTest {

    private static final Point PLANTATION = Point.of(340, 706);
    private static final Rect PORT_SARIM = Rect.of(266, 645, 272, 651);

    @Test
    void underTheFareTheWayOffIsThePlantation() {
        for (int coins : new int[] {0, 29}) {
            List<String> hops = hops(planned(account(coins)));
            assertTrue(hops.stream().anyMatch(h -> h.startsWith("BANANA_ESCAPE_")), coins + " coins: " + hops);
        }
    }

    @Test
    void withTheFareTheShipIsTheWay() {
        List<String> hops = hops(planned(account(30)));
        assertTrue(hops.stream().noneMatch(h -> h.startsWith("BANANA_ESCAPE_")), hops.toString());
    }

    private static Route planned(AccountFacts a) {
        PlanResult r = RealDefs.pathfinder()
                .nav()
                .plan(new PlanRequest(a, PLANTATION, PORT_SARIM, LoadoutSpec.any(), NavPolicy.DEFAULT));
        return assertInstanceOf(
                        PlanResult.Planned.class,
                        r,
                        () -> "no route: "
                                + openrsc.nav.diagnose.NoRouteReport.explain(
                                                RealDefs.pathfinder().nav(),
                                                a,
                                                RealDefs.serverData().collisionMap(),
                                                PLANTATION,
                                                PORT_SARIM,
                                                LoadoutSpec.any(),
                                                NavPolicy.DEFAULT,
                                                true)
                                        .line())
                .route();
    }

    private static List<String> hops(Route route) {
        return route.steps().stream()
                .filter(Route.Hop.class::isInstance)
                .map(s -> ((Route.Hop) s).transport())
                .toList();
    }

    private static AccountFacts account(int coins) {
        Map<Skill, Integer> skills = new EnumMap<>(Skill.class);
        for (Skill sk : Skill.values()) {
            skills.put(sk, 70);
        }
        return new InputsProbeBot(
                RealDefs.serverData(),
                skills,
                coins > 0 ? Map.of(ItemId.COINS.id(), coins) : Map.of(),
                Set.of(),
                Map.of(),
                Map.of(),
                CacheValues.EMPTY);
    }
}
