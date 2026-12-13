package fastrsc.content.runtime;

/**
 * Makes the content's plugin classes by name, with no reflection: the content module's, found on the class path
 * ({@link java.util.ServiceLoader}), which its build writes from the plugins' sources.
 */
public interface PluginMaker {

    /**
     * A new instance of the plugin class {@code name} (binary name, under {@code fastrsc.content.plugins.}) through its
     * public no-argument constructor, as {@code getDeclaredConstructor().newInstance()} makes it; null for a name that
     * is no such class.
     */
    Object make(String name);
}
