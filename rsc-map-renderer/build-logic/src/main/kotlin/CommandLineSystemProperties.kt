import java.lang.management.ManagementFactory
import org.gradle.api.Project
import org.gradle.api.provider.MapProperty
import org.gradle.api.provider.SetProperty
import org.gradle.api.provider.ValueSource
import org.gradle.api.provider.ValueSourceParameters
import org.gradle.kotlin.dsl.of

// The -D system properties given on the command line, org.gradle.* aside, obtained as an input of the
// configuration cache. Gradle tracks the system properties a build reads, not
// StartParameter.systemPropertiesArgs, so a configuration that copies that map is reused with the
// previous run's -Ds. A later build re-obtains this from the daemon's system properties: the -Ds named
// at configuration, plus any other property that is new or has changed since, as a -D added since is.
// One that is gone since was set by build logic during that configuration, and is left out. A -D that
// repeats a value the daemon already had from elsewhere (the client's JAVA_OPTS) goes unseen.
abstract class CommandLineSystemProperties : ValueSource<Map<String, String>, CommandLineSystemProperties.Params> {
    interface Params : ValueSourceParameters {
        val named: SetProperty<String>
        val others: MapProperty<String, String>
    }

    override fun obtain(): Map<String, String> {
        val named = parameters.named.get()
        val others = parameters.others.get()
        return systemProperties()
            .filter { (k, v) -> !k.startsWith("org.gradle.") && (k in named || (k !in PER_BUILD && others[k] != v)) }
            .toSortedMap()
    }

    companion object {
        private const val EXTRA = "openrsc.commandLineSystemProperties"

        // Set by the daemon for every build, to the directory Gradle was started in, which the
        // configuration cache does not key on when the tasks are named by path.
        private val PER_BUILD = setOf("user.dir")

        // Obtained once per build, shared by its projects.
        @Suppress("UNCHECKED_CAST")
        fun of(project: Project): Map<String, String> {
            val extra = project.gradle.extensions.extraProperties
            if (!extra.has(EXTRA)) {
                val named = project.gradle.startParameter.systemPropertiesArgs.keys
                val others = systemProperties().filterKeys { it !in named }
                extra.set(EXTRA, project.providers.of(CommandLineSystemProperties::class) {
                    parameters.named.set(named)
                    parameters.others.set(others)
                }.get())
            }
            return extra.get(EXTRA) as Map<String, String>
        }

        // Through the MXBean, which the configuration cache does not instrument: through
        // System.getProperties() each property read would become an input of its own.
        private fun systemProperties(): Map<String, String> = ManagementFactory.getRuntimeMXBean().systemProperties
    }
}
