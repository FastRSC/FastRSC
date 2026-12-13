package openrsc.nav;

import java.util.ServiceLoader;
import openrsc.nav.engine.Engine;

/**
 * Builds planners. The system property {@value #BACKEND} picks which: {@code java} (the default) for {@link Engine}, or
 * the {@link PlannerBackend#name} of a backend on the class path.
 */
public final class Navigation {

    /** The system property naming the planner {@link #load} builds. */
    public static final String BACKEND = "openrsc.nav.backend";

    private Navigation() {}

    /**
     * Builds the planner {@value #BACKEND} names over {@code inputs}, reading them once; it then serves every account
     * on that world.
     *
     * @throws IllegalStateException when the property names no backend on the class path
     */
    public static Planner load(NavInputs inputs) {
        String name = System.getProperty(BACKEND, "java");
        if (name.equals("java")) {
            return loadJava(inputs);
        }
        for (PlannerBackend b : ServiceLoader.load(PlannerBackend.class)) {
            if (b.name().equals(name)) {
                return b.load(inputs);
            }
        }
        throw new IllegalStateException("-D" + BACKEND + "=" + name + " names no planner on the class path");
    }

    /** Builds the Java planner over {@code inputs}, whatever {@value #BACKEND} says. */
    public static Planner loadJava(NavInputs inputs) {
        return new Engine(inputs);
    }
}
