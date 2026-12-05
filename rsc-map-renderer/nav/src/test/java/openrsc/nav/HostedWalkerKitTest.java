package openrsc.nav;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;

import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class HostedWalkerKitTest {

    @ParameterizedTest(name = "{0}")
    @ValueSource(strings = {"uranium", "rsccoleslaw"})
    @DisplayName("the kit's transports by name are the registry's, each name once, the one map for every follower")
    void transportsByNameIsTheRegistry(String world) {
        Pathfinder pf = RealDefs.pathfinder(world);
        HostedWalkerKit kit = pf.walkerKit();
        List<Transport> registry = kit.registry();
        Map<String, Transport> lastWins = new HashMap<>();
        for (Transport t : registry) {
            lastWins.put(t.name(), t);
        }
        assertEquals(registry.size(), lastWins.size(), "no two transports share a name, so first and last agree");
        assertEquals(lastWins, kit.transportsByName());
        assertSame(kit.transportsByName(), pf.walkerKit().transportsByName());
    }
}
