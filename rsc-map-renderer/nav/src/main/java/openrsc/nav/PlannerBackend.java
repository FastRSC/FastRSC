package openrsc.nav;

/**
 * A planner {@link Navigation#load} builds when the system property {@value Navigation#BACKEND} names it, found by
 * {@link java.util.ServiceLoader}.
 */
public interface PlannerBackend {

    /** The value of {@value Navigation#BACKEND} that picks it. */
    String name();

    /** Builds its planner over {@code inputs}, as {@link Navigation#load} does. */
    Planner load(NavInputs inputs);
}
