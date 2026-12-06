package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.InputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.yaml.snakeyaml.LoaderOptions;
import org.yaml.snakeyaml.Yaml;
import org.yaml.snakeyaml.constructor.SafeConstructor;

/**
 * staff-api.yaml, the staff pages' contract: it reads, every path is under {@code /api/staff} and every operation a GET
 * with a capability of {@code StaffRules} and a rank rule, the answers for no session, a rank too low and the database
 * out of reach, and every reference resolves. Which operations are served is {@code StaffEndpointsTest}'s.
 */
class StaffApiContractTest {

    /** The ranks an x-rank names, by the staff group each is under the default rules. */
    private static final Map<String, Integer> RANKS = Map.of("player_moderator", fastrsc.server.staff.StaffRules.PLAYER_MOD,
            "moderator", fastrsc.server.staff.StaffRules.MOD, "super_moderator", fastrsc.server.staff.StaffRules.SUPER_MOD,
            "admin", fastrsc.server.staff.StaffRules.ADMIN);

    @SuppressWarnings("unchecked")
    private static Map<String, Object> spec() throws Exception {
        try (InputStream in = StaffApiContractTest.class.getResourceAsStream("staff-api.yaml")) {
            assertNotNull(in, "staff-api.yaml is on the class path");
            return (Map<String, Object>) new Yaml(new SafeConstructor(new LoaderOptions())).load(in);
        }
    }

    @Test
    @SuppressWarnings("unchecked")
    void everyOperationIsARankedReadWithTheSharedFailures() throws Exception {
        Map<String, Object> spec = spec();
        assertEquals("3.1.0", spec.get("openapi"));
        Map<String, Object> paths = (Map<String, Object>) spec.get("paths");
        assertFalse(paths.isEmpty());
        List<String> ops = new ArrayList<>();
        for (Map.Entry<String, Object> p : paths.entrySet()) {
            assertTrue(p.getKey().startsWith(StaffGuard.PATH + "/"), p.getKey() + " is under " + StaffGuard.PATH);
            for (Map.Entry<String, Object> op : ((Map<String, Object>) p.getValue()).entrySet()) {
                if (op.getKey().equals("parameters")) {
                    continue;
                }
                assertEquals("get", op.getKey(), p.getKey() + ": the staff API only reads");
                Map<String, Object> o = (Map<String, Object>) op.getValue();
                assertTrue(RANKS.containsKey(o.get("x-rank")), p.getKey() + ": a rank rule, not " + o.get("x-rank"));
                // The rank is the capability's under the default rules, the least group that may call it.
                fastrsc.server.staff.StaffRules.Capability c = fastrsc.server.staff.StaffRules.Capability.ofKey((String) o.get("x-capability"));
                assertEquals(fastrsc.server.staff.StaffRules.DEFAULT.minGroup(c), (int) RANKS.get(o.get("x-rank")),
                        p.getKey() + ": x-rank " + o.get("x-rank") + " is " + c + "'s default");
                Map<String, Object> responses = (Map<String, Object>) o.get("responses");
                for (String status : List.of("200", "401", "403", "503")) {
                    assertTrue(responses.containsKey(status), p.getKey() + " answers " + status);
                }
                ops.add((String) o.get("operationId"));
            }
        }
        assertEquals(List.of("player", "playerActivity", "playerSessions", "character", "characters", "characterPage", "characterStaff",
                "characterSessions", "characterHandovers", "characterLog", "characterLive", "logins", "actions",
                "actionKinds", "ips", "logs", "reports", "report"), ops);
    }

    @Test
    @SuppressWarnings("unchecked")
    void everyReferenceResolvesAndTheDatabasesAbsenceIsTheGuardsAnswer() throws Exception {
        Map<String, Object> spec = spec();
        List<String> refs = new ArrayList<>();
        collect(spec, refs);
        assertFalse(refs.isEmpty());
        for (String ref : refs) {
            assertTrue(ref.startsWith("#/"), ref);
            Object at = spec;
            for (String part : ref.substring(2).split("/")) {
                at = ((Map<String, Object>) at).get(part);
                assertNotNull(at, ref + " resolves");
            }
        }
        Map<String, Object> down = (Map<String, Object>) ((Map<String, Object>) ((Map<String, Object>) ((Map<String,
                Object>) spec.get("components")).get("responses")).get("DatabaseUnavailable")).get("content");
        Map<String, Object> example = (Map<String, Object>) ((Map<String, Object>) down.get("application/json"))
                .get("example");
        assertEquals(Map.of("error", StaffErrors.UNAVAILABLE, "message", StaffErrors.UNAVAILABLE_MESSAGE), example);
    }

    @SuppressWarnings("unchecked")
    private static void collect(Object node, List<String> refs) {
        if (node instanceof Map<?, ?> m) {
            for (Map.Entry<?, ?> e : m.entrySet()) {
                if (e.getKey().equals("$ref")) {
                    refs.add((String) e.getValue());
                } else {
                    collect(e.getValue(), refs);
                }
            }
        } else if (node instanceof List<?> l) {
            l.forEach(v -> collect(v, refs));
        }
    }
}
