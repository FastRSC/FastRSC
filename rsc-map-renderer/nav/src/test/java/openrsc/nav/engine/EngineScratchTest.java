package openrsc.nav.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import openrsc.bot.api.eligibility.AccountFacts;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.data.Location;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.geometry.Rect;
import openrsc.nav.LoadoutSpec;
import openrsc.nav.NavPolicy;
import openrsc.nav.Pathfinder;
import openrsc.nav.PlanRequest;
import openrsc.nav.PlanResult;
import openrsc.nav.RealDefs;
import openrsc.nav.probe.NavProbe;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.parallel.Isolated;

// The census counts every scratch set of the engine RealDefs shares, so no other test may query it meanwhile.
@Isolated
class EngineScratchTest {

    private static final int CALLERS = 400;

    private record Query(Point from, Rect to) {}

    /** What a bot asks of the engine about one leg: its estimate, its plan's cost and steps, and its walk. */
    private static String answer(Pathfinder pf, ServerData env, Query q) {
        AccountFacts facts = NavProbe.onFootFacts(env, q.from().x(), q.from().y());
        long estimate =
                pf.nav().estimate(facts, q.from(), q.to(), NavPolicy.DEFAULT).deci();
        PlanResult plan = pf.nav().plan(new PlanRequest(facts, q.from(), q.to(), LoadoutSpec.any(), NavPolicy.DEFAULT));
        String route = plan instanceof PlanResult.Planned p
                ? p.route().totalCostDeci() + " " + p.route().steps()
                : plan.getClass().getSimpleName();
        var walk = pf.nav().walk(q.from(), q.to());
        return estimate + " | " + route + " | " + (walk == null ? "no walk" : walk.toString());
    }

    @Test
    @DisplayName("many threads querying at once get the answers one thread gets, from a few scratch sets")
    void concurrentCallersMatchOneCallerAndShareScratch() throws Exception {
        ServerData env = RealDefs.serverData();
        Pathfinder pf = RealDefs.pathfinder();
        Engine engine = (Engine) pf.nav();
        List<Location> banks = Location.BANKS.stream()
                .filter(b -> b.bankArea() != null)
                .limit(12)
                .toList();
        List<Query> queries = new ArrayList<>();
        for (Location from : banks) {
            for (Location to : banks) {
                if (from != to) {
                    queries.add(new Query(
                            Point.of(from.x(), from.z()), to.bankArea().boxes().getFirst()));
                }
            }
        }
        List<String> alone = new ArrayList<>();
        for (Query q : queries) {
            alone.add(answer(pf, env, q));
        }
        int[] before = engine.scratchCensus();
        ConcurrentHashMap<Integer, String> together = new ConcurrentHashMap<>();
        try (ExecutorService callers = Executors.newVirtualThreadPerTaskExecutor()) {
            List<Future<?>> done = new ArrayList<>();
            for (int c = 0; c < CALLERS; c++) {
                int caller = c;
                done.add(callers.submit(() -> {
                    for (int i = caller % queries.size(); i < queries.size(); i += CALLERS / 4) {
                        together.put(i, answer(pf, env, queries.get(i)));
                    }
                }));
            }
            for (Future<?> f : done) {
                f.get();
            }
        }
        for (int i = 0; i < queries.size(); i++) {
            assertEquals(
                    alone.get(i), Objects.requireNonNull(together.get(i), "query " + i + " answered"), "query " + i);
        }
        int[] after = engine.scratchCensus();
        assertEquals(before[1], after[1], "no caller kept a scratch set outside a query");
        assertTrue(
                after[0] - before[0] < CALLERS / 4,
                (after[0] - before[0]) + " scratch sets for " + CALLERS
                        + " callers: one per caller inside a query at once");
    }
}
