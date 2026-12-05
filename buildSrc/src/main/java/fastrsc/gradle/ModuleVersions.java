package fastrsc.gradle;

import java.util.ArrayDeque;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import org.gradle.api.artifacts.ModuleVersionIdentifier;
import org.gradle.api.artifacts.component.ModuleComponentIdentifier;
import org.gradle.api.artifacts.result.DependencyResult;
import org.gradle.api.artifacts.result.ResolvedComponentResult;
import org.gradle.api.artifacts.result.ResolvedDependencyResult;

/** The external modules of a resolved graph and the version each resolved to. */
public final class ModuleVersions {

    private ModuleVersions() {}

    /** {@code group:name} to version, for every external module reachable from {@code root}. */
    public static Map<String, String> of(ResolvedComponentResult root) {
        Map<String, String> out = new TreeMap<>();
        Set<ResolvedComponentResult> seen = new HashSet<>();
        ArrayDeque<ResolvedComponentResult> todo = new ArrayDeque<>();
        todo.add(root);
        while (!todo.isEmpty()) {
            ResolvedComponentResult c = todo.removeFirst();
            if (!seen.add(c)) {
                continue;
            }
            ModuleVersionIdentifier id = c.getModuleVersion();
            if (id != null && c.getId() instanceof ModuleComponentIdentifier) {
                out.put(id.getGroup() + ":" + id.getName(), id.getVersion());
            }
            for (DependencyResult d : c.getDependencies()) {
                if (d instanceof ResolvedDependencyResult r) {
                    todo.add(r.getSelected());
                }
            }
        }
        return out;
    }
}
