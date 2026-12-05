package fastrsc.gradle;

import org.gradle.api.InvalidUserDataException;
import org.gradle.api.Project;
import org.gradle.api.provider.Provider;

/**
 * The maintainers' directories for the build scripts, as tools/lab-env.sh gives them to the shell tools: each variable
 * ({@code FASTRSC_DATA}, {@code FASTRSC_CORPUS}, {@code OPENRSC_UPSTREAM}, {@code FASTRSC_REFERENCE}, {@code REPLAYS_ROOT})
 * from the environment, else from the checkout's {@value #FILE}, which only the maintainers' repository has. Both are
 * read through Gradle's providers, so the configuration cache sees them as inputs.
 */
public final class LabPaths {

    /** {@code KEY=value} lines, {@code $HOME} expanded. */
    public static final String FILE = "ops/paths.env";

    private LabPaths() {}

    /** {@code key}'s value for {@code project}'s build, or null where it is set nowhere. */
    public static String get(Project project, String key) {
        String env = project.getProviders().environmentVariable(key).getOrNull();
        if (env != null && !env.isEmpty()) {
            return env;
        }
        String text = project.getProviders()
                .fileContents(project.getRootProject().getLayout().getProjectDirectory().file(FILE)).getAsText().getOrNull();
        if (text == null) {
            return null;
        }
        for (String line : text.split("\n")) {
            int eq = line.indexOf('=');
            if (eq > 0 && line.substring(0, eq).strip().equals(key)) {
                String home = System.getProperty("user.home");
                return line.substring(eq + 1).strip().replace("${HOME}", home).replace("$HOME", home);
            }
        }
        return null;
    }

    /**
     * {@code key}'s value, read now, as a provider that fails naming the variable and the Gradle property
     * {@code property} that give it when it is set nowhere and something asks for it.
     */
    public static Provider<String> provider(Project project, String key, String property) {
        String value = get(project, key);
        return project.getProviders().provider(() -> {
            if (value == null) {
                throw new InvalidUserDataException("give -P" + property + "=<path>, or set " + key);
            }
            return value;
        });
    }
}
